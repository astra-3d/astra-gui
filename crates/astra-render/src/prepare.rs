//! Turns a display list into GPU instances: scaling to physical pixels, pixel snapping,
//! resolving the clip stack, and culling. Pure CPU work, tested without a GPU.

// `bytemuck`'s derive macros expand to `unsafe impl Pod`/`Zeroable`. The derive checks at
// compile time that the struct is `repr(C)`, has no padding and contains only `Pod` fields,
// which is what makes those impls sound.
#![allow(unsafe_code)]

use astra_core::{CornerRadii, Rect, Size};
use bytemuck::{Pod, Zeroable};

use crate::display_list::{Command, DisplayList};

/// Instance kind: a filled rounded rectangle with an optional border.
pub(crate) const KIND_RECT: f32 = 0.0;
/// Instance kind: the soft shadow of a rounded rectangle.
pub(crate) const KIND_SHADOW: f32 = 1.0;

/// How far beyond the Gaussian's standard deviation a shadow is drawn. Past three standard
/// deviations the shadow is below 0.2% of its peak opacity, invisible in 8-bit output.
const SHADOW_EXTENT_SIGMAS: f32 = 3.0;

/// One shape as the shader sees it. Every field is in physical pixels except colours.
/// Must match `InstanceIn` in `shapes.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub(crate) struct Instance {
    /// The quad to rasterise, `[x0, y0, x1, y1]`: the shape plus room for antialiasing or
    /// blur, already intersected with the clip.
    pub bounds: [f32; 4],
    /// The shape, `[x0, y0, x1, y1]`.
    pub shape: [f32; 4],
    /// Corner radii `[top_left, top_right, bottom_right, bottom_left]`.
    pub radii: [f32; 4],
    /// Fill colour, premultiplied.
    pub fill: [f32; 4],
    /// Border colour, premultiplied.
    pub border_color: [f32; 4],
    /// `[border width, shadow sigma, kind, unused]`.
    pub params: [f32; 4],
    /// The clip rectangle, `[x0, y0, x1, y1]`.
    pub clip: [f32; 4],
    /// Corner radii of the clip.
    pub clip_radii: [f32; 4],
}

/// A resolved clip: the intersection of every pushed clip, with the radii that apply.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Clip {
    rect: Rect,
    radii: CornerRadii,
}

/// Counters describing one prepared frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PrepareStats {
    /// Shapes sent to the GPU.
    pub instances: usize,
    /// Shapes skipped because they were empty, fully transparent, or entirely outside the
    /// target or the clip.
    pub culled: usize,
}

/// Reusable buffers for [`prepare`]. Keeping one across frames makes preparation
/// allocation-free once the buffers have grown to the scene size.
#[derive(Debug, Default)]
pub(crate) struct Prepared {
    pub instances: Vec<Instance>,
    clips: Vec<Clip>,
}

/// Converts `list` into instances for a target of `target` physical pixels at `scale`
/// physical pixels per logical pixel.
pub(crate) fn prepare(
    list: &DisplayList,
    scale: f32,
    target: Size,
    out: &mut Prepared,
) -> PrepareStats {
    out.instances.clear();
    out.clips.clear();
    let mut stats = PrepareStats::default();
    let viewport = Clip {
        rect: Rect::from_xywh(0.0, 0.0, target.width, target.height),
        radii: CornerRadii::ZERO,
    };

    for command in list.commands() {
        let clip = out.clips.last().copied().unwrap_or(viewport);
        match *command {
            Command::PushClip { rect, radii } => {
                let rect = snap(rect.scale(scale));
                out.clips
                    .push(intersect_clip(clip, rect, radii.scale(scale)));
            }
            Command::PopClip => {
                out.clips.pop();
            }
            Command::RoundedRect {
                rect,
                radii,
                fill,
                border,
            } => {
                let shape = snap(rect.scale(scale));
                let radii = radii.scale(scale).clamp_to(shape.size());
                let (border_width, border_color) = match border {
                    Some(b) if b.width > 0.0 && b.color.a > 0.0 => {
                        let w = (b.width * scale).round().max(1.0);
                        (w, b.color.premultiplied())
                    }
                    _ => (0.0, [0.0; 4]),
                };
                if shape.is_empty() || (fill.a <= 0.0 && border_width == 0.0) {
                    stats.culled += 1;
                    continue;
                }
                // One pixel of margin so the antialiased edge is rasterised.
                let bounds = shape.inflate(1.0, 1.0).intersect(clip.rect);
                if bounds.is_empty() {
                    stats.culled += 1;
                    continue;
                }
                out.instances.push(Instance {
                    bounds: rect_array(bounds),
                    shape: rect_array(shape),
                    radii: radii.to_array(),
                    fill: fill.premultiplied(),
                    border_color,
                    params: [border_width, 0.0, KIND_RECT, 0.0],
                    clip: rect_array(clip.rect),
                    clip_radii: clip.radii.to_array(),
                });
            }
            Command::Shadow {
                rect,
                radii,
                shadow,
            } => {
                let spread = shadow.spread * scale;
                let shape = rect
                    .translate(shadow.offset)
                    .scale(scale)
                    .inflate(spread, spread);
                let radii = radii.scale(scale).expand(spread).clamp_to(shape.size());
                // CSS defines the blur radius as twice the standard deviation.
                let sigma = (shadow.blur * scale * 0.5).max(0.0);
                if shape.is_empty() || shadow.color.a <= 0.0 {
                    stats.culled += 1;
                    continue;
                }
                let extent = sigma * SHADOW_EXTENT_SIGMAS + 1.0;
                let bounds = shape.inflate(extent, extent).intersect(clip.rect);
                if bounds.is_empty() {
                    stats.culled += 1;
                    continue;
                }
                out.instances.push(Instance {
                    bounds: rect_array(bounds),
                    shape: rect_array(shape),
                    radii: radii.to_array(),
                    fill: shadow.color.premultiplied(),
                    border_color: [0.0; 4],
                    params: [0.0, sigma, KIND_SHADOW, 0.0],
                    clip: rect_array(clip.rect),
                    clip_radii: clip.radii.to_array(),
                });
            }
        }
    }

    stats.instances = out.instances.len();
    stats
}

/// Aligns a rectangle with the physical pixel grid so its edges are crisp. A rectangle
/// thinner than half a pixel would round away to nothing; it is kept unsnapped and drawn
/// faint by antialiasing instead.
fn snap(rect: Rect) -> Rect {
    let snapped = rect.round();
    if snapped.is_empty() && !rect.is_empty() {
        rect
    } else {
        snapped
    }
}

/// Combines the clip in effect with a newly pushed one.
///
/// The shader evaluates one rounded clip per shape. When one clip lies inside the other,
/// the inner clip and its radii are exact. When two clips only partly overlap, the result
/// is their rectangular intersection with square corners: rounded corners are lost in that
/// rare case, but nothing is drawn outside either clip's bounds.
fn intersect_clip(current: Clip, rect: Rect, radii: CornerRadii) -> Clip {
    let inter = current.rect.intersect(rect);
    let radii = if current.rect.contains_rect(rect) {
        radii.clamp_to(rect.size())
    } else if rect.contains_rect(current.rect) {
        current.radii
    } else {
        CornerRadii::ZERO
    };
    Clip { rect: inter, radii }
}

fn rect_array(r: Rect) -> [f32; 4] {
    [r.min.x, r.min.y, r.max.x, r.max.y]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::display_list::{Border, BoxShadow};
    use astra_core::{Color, Vec2};

    const TARGET: Size = Size::new(200.0, 100.0);

    fn run(list: &DisplayList, scale: f32) -> (Vec<Instance>, PrepareStats) {
        let mut out = Prepared::default();
        let stats = prepare(list, scale, TARGET, &mut out);
        (out.instances, stats)
    }

    #[test]
    fn shapes_are_scaled_and_snapped_to_physical_pixels() {
        let mut list = DisplayList::new();
        list.fill_rect(Rect::from_xywh(1.0, 1.0, 10.0, 10.0), Color::WHITE);
        let (inst, _) = run(&list, 1.5);
        // 1.5 → 2 and 16.5 → 17 after rounding (round half away from zero).
        assert_eq!(inst[0].shape, [2.0, 2.0, 17.0, 17.0]);
        assert_eq!(inst[0].bounds, [1.0, 1.0, 18.0, 18.0]);
    }

    #[test]
    fn sub_pixel_shapes_survive_snapping() {
        let mut list = DisplayList::new();
        list.fill_rect(Rect::from_xywh(10.2, 10.0, 0.2, 5.0), Color::WHITE);
        let (inst, stats) = run(&list, 1.0);
        assert_eq!(stats.instances, 1);
        assert!((inst[0].shape[2] - inst[0].shape[0] - 0.2).abs() < 1e-5);
    }

    #[test]
    fn hairline_borders_are_at_least_one_physical_pixel() {
        let mut list = DisplayList::new();
        let rect = Rect::from_xywh(0.0, 0.0, 20.0, 20.0);
        list.stroke_rounded_rect(rect, 0.0, Border::new(0.3, Color::WHITE));
        list.stroke_rounded_rect(rect, 0.0, Border::new(1.5, Color::WHITE));
        let (inst, _) = run(&list, 2.0);
        assert_eq!(inst[0].params[0], 1.0);
        assert_eq!(inst[1].params[0], 3.0);
    }

    #[test]
    fn invisible_and_offscreen_shapes_are_culled() {
        let mut list = DisplayList::new();
        list.fill_rect(Rect::from_xywh(0.0, 0.0, 10.0, 10.0), Color::TRANSPARENT);
        list.fill_rect(Rect::from_xywh(500.0, 0.0, 10.0, 10.0), Color::WHITE);
        list.fill_rect(Rect::from_xywh(5.0, 5.0, 0.0, 10.0), Color::WHITE);
        list.fill_rect(Rect::from_xywh(5.0, 5.0, 10.0, 10.0), Color::WHITE);
        let (inst, stats) = run(&list, 1.0);
        assert_eq!(
            stats,
            PrepareStats {
                instances: 1,
                culled: 3
            }
        );
        assert_eq!(inst[0].shape, [5.0, 5.0, 15.0, 15.0]);
    }

    #[test]
    fn bounds_are_limited_to_the_clip_and_restored_after_pop() {
        let mut list = DisplayList::new();
        list.push_clip(Rect::from_xywh(0.0, 0.0, 50.0, 50.0));
        list.fill_rect(Rect::from_xywh(40.0, 40.0, 30.0, 30.0), Color::WHITE);
        list.fill_rect(Rect::from_xywh(60.0, 0.0, 10.0, 10.0), Color::WHITE);
        list.pop_clip();
        list.fill_rect(Rect::from_xywh(60.0, 0.0, 10.0, 10.0), Color::WHITE);
        let (inst, stats) = run(&list, 1.0);
        assert_eq!(stats.culled, 1, "second rect lies outside the clip");
        assert_eq!(inst[0].bounds, [39.0, 39.0, 50.0, 50.0]);
        assert_eq!(inst[0].clip, [0.0, 0.0, 50.0, 50.0]);
        assert_eq!(inst[1].clip, [0.0, 0.0, 200.0, 100.0]);
    }

    #[test]
    fn nested_clips_keep_the_radii_of_the_inner_clip() {
        let mut list = DisplayList::new();
        list.push_rounded_clip(Rect::from_xywh(0.0, 0.0, 100.0, 100.0), 10.0);
        list.push_rounded_clip(Rect::from_xywh(10.0, 10.0, 20.0, 20.0), 4.0);
        list.fill_rect(Rect::from_xywh(0.0, 0.0, 50.0, 50.0), Color::WHITE);
        let (inst, _) = run(&list, 1.0);
        assert_eq!(inst[0].clip, [10.0, 10.0, 30.0, 30.0]);
        assert_eq!(inst[0].clip_radii, [4.0; 4]);
    }

    #[test]
    fn partly_overlapping_clips_fall_back_to_square_corners() {
        let mut list = DisplayList::new();
        list.push_rounded_clip(Rect::from_xywh(0.0, 0.0, 50.0, 50.0), 10.0);
        list.push_rounded_clip(Rect::from_xywh(25.0, 25.0, 50.0, 50.0), 10.0);
        list.fill_rect(Rect::from_xywh(0.0, 0.0, 100.0, 100.0), Color::WHITE);
        let (inst, _) = run(&list, 1.0);
        assert_eq!(inst[0].clip, [25.0, 25.0, 50.0, 50.0]);
        assert_eq!(inst[0].clip_radii, [0.0; 4]);
    }

    #[test]
    fn unbalanced_pop_is_ignored() {
        let mut list = DisplayList::new();
        list.pop_clip();
        list.fill_rect(Rect::from_xywh(0.0, 0.0, 10.0, 10.0), Color::WHITE);
        let (_, stats) = run(&list, 1.0);
        assert_eq!(stats.instances, 1);
    }

    #[test]
    fn shadow_quad_covers_three_sigmas_and_spread() {
        let mut list = DisplayList::new();
        let shadow = BoxShadow {
            offset: Vec2::new(0.0, 2.0),
            blur: 8.0,
            spread: 1.0,
            color: Color::BLACK.with_alpha(0.5),
        };
        list.box_shadow(Rect::from_xywh(50.0, 30.0, 20.0, 20.0), 4.0, shadow);
        let (inst, _) = run(&list, 1.0);
        let i = inst[0];
        assert_eq!(i.shape, [49.0, 31.0, 71.0, 53.0]);
        assert_eq!(i.params[1], 4.0, "sigma is half the CSS blur radius");
        assert_eq!(i.params[2], KIND_SHADOW);
        assert_eq!(i.radii, [5.0; 4], "radii grow with the spread");
        assert_eq!(i.bounds, [36.0, 18.0, 84.0, 66.0]);
        assert_eq!(i.fill, [0.0, 0.0, 0.0, 0.5]);
    }

    #[test]
    fn steady_state_preparation_does_not_reallocate() {
        let mut list = DisplayList::new();
        for i in 0..64 {
            list.fill_rect(Rect::from_xywh(i as f32, 0.0, 1.0, 1.0), Color::WHITE);
        }
        let mut out = Prepared::default();
        prepare(&list, 1.0, TARGET, &mut out);
        let capacity = out.instances.capacity();
        let ptr = out.instances.as_ptr();
        prepare(&list, 1.0, TARGET, &mut out);
        assert_eq!(out.instances.capacity(), capacity);
        assert_eq!(out.instances.as_ptr(), ptr);
    }
}
