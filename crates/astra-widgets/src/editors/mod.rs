//! Interactive inspector editors for colours and normalised functions.
mod array;
mod spatial;
pub use array::ArrayEditor;
pub use spatial::{PointEditor, VectorEditor, XYPad};
mod color;
mod color_popup;
mod curve;
mod gradient;
pub use color::ColorPicker;
pub use color_popup::ColorPopup;
pub use curve::{Curve, CurveEditor};
pub use gradient::{GRADIENT_PRESETS, Gradient, GradientEditor, GradientPreset};

use crate::{Prop, TextCache, common::text_origin};
use astra_core::{Color, Point, Rect};
use astra_render::{Border, DisplayList};
use astra_style::EditorStyle;
use astra_ui::PaintCx;

#[derive(Debug)]
struct Heading {
    label: Prop<String>,
    caption: TextCache,
    value: TextCache,
}
impl Heading {
    fn new(label: impl Into<Prop<String>>) -> Self {
        Self {
            label: label.into(),
            caption: Default::default(),
            value: Default::default(),
        }
    }
    fn draw(&mut self, cx: &mut PaintCx<'_>, s: &EditorStyle, text: &str, swatch: Option<Color>) {
        let r = cx.rect();
        let row = Rect::from_xywh(r.x(), r.y(), r.width(), s.header);
        let value = self
            .value
            .get_elided(cx.fonts(), text, &s.text, row.width());
        let x = row.max.x - value.size().width;
        cx.list().text(text_origin(row, &value, x), &value, s.value);
        let mut end = x - s.gap;
        if let Some(color) = swatch
            && end - r.x() >= s.strip
        {
            let chip = Rect::from_xywh(
                end - s.strip,
                row.center().y - s.strip / 2.,
                s.strip,
                s.strip,
            );
            let list = cx.list();
            list.push_rounded_clip(chip, s.strip / 2.);
            checker(list, chip, s);
            list.fill_rect(chip, color);
            list.pop_clip();
            end = chip.x() - s.gap;
        }
        let caption = self.caption.get_elided(
            cx.fonts(),
            &self.label.get(),
            &s.text,
            (end - r.x()).max(0.),
        );
        cx.list()
            .text(text_origin(row, &caption, row.x()), &caption, s.label);
    }
}

fn checker(list: &mut DisplayList, r: Rect, s: &EditorStyle) {
    list.fill_rect(r, s.checker[0]);
    for j in 0..(r.height() / s.tile).ceil() as usize {
        for i in (j % 2..(r.width() / s.tile).ceil() as usize).step_by(2) {
            list.fill_rect(
                Rect::from_xywh(
                    r.x() + i as f32 * s.tile,
                    r.y() + j as f32 * s.tile,
                    s.tile,
                    s.tile,
                )
                .intersect(r),
                s.checker[1],
            );
        }
    }
}
fn dot(list: &mut DisplayList, p: Point, radius: f32, color: Color, active: bool, s: &EditorStyle) {
    let circle = |r| Rect::from_xywh(p.x - r, p.y - r, r * 2., r * 2.);
    let outer = radius + s.stroke;
    list.fill_rounded_rect(circle(outer), outer, s.contrast[0]);
    list.rounded_rect(
        circle(radius),
        radius,
        color,
        Some(Border::new(
            s.strong,
            if active { s.accent } else { s.contrast[1] },
        )),
    );
}
fn fraction(x: f32, start: f32, length: f32) -> f32 {
    ((x - start) / length.max(f32::EPSILON)).clamp(0., 1.)
}
fn unit(x: f32) -> bool {
    (0.0..=1.).contains(&x)
}
fn bounded(x: f32, left: f32, right: f32, original: f32) -> f32 {
    // Keep neighbours distinct even when a caller supplied tightly spaced knots.
    let gap = ((right - left) * 0.25).min(0.001);
    let v = x.clamp(left + gap, right - gap);
    if left < v && v < right { v } else { original }
}
fn increment(k: &astra_ui::KeyEvent) -> f32 {
    if k.modifiers.shift {
        0.1
    } else if k.modifiers.alt {
        0.001
    } else {
        0.01
    }
}
fn finish(list: &mut DisplayList, r: Rect, s: &EditorStyle, disabled: bool, focused: bool) {
    if disabled {
        list.fill_rounded_rect(r, s.radius, s.dim);
    }
    list.pop_clip();
    if focused {
        list.stroke_rounded_rect(
            r.inflate(s.strong, s.strong),
            s.radius,
            Border::new(s.strong, s.accent),
        );
    }
}

fn cancel(e: &astra_ui::Event) -> bool {
    use astra_ui::Event;
    matches!(e, Event::FocusOut | Event::WindowFocusLost)
        || matches!(e,Event::Key(k) if k.pressed&&k.key.is(astra_core::NamedKey::Escape))
}
