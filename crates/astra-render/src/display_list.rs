//! The display list: what to draw, in logical pixels, independent of any GPU API.

use std::sync::Arc;

use astra_core::{Color, CornerRadii, Point, Rect, Vec2};
use astra_text::TextLayout;

/// A border drawn along the inside edge of a shape, so it never makes the shape larger.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Border {
    /// Thickness in logical pixels. Any positive width is drawn at least one physical
    /// pixel wide, so hairlines never disappear.
    pub width: f32,
    /// Colour of the border.
    pub color: Color,
}

impl Border {
    /// Creates a border.
    #[must_use]
    pub const fn new(width: f32, color: Color) -> Self {
        Self { width, color }
    }
}

/// A soft drop shadow cast by a rounded rectangle.
///
/// The parameters follow CSS `box-shadow`, so values can be carried over from a design
/// tool: `blur` is the blur radius (twice the Gaussian standard deviation) and `spread`
/// grows the shape before blurring. A layered shadow is several `BoxShadow`s.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxShadow {
    /// Displacement of the shadow from the shape.
    pub offset: Vec2,
    /// Blur radius in logical pixels. Zero gives a hard-edged shadow.
    pub blur: f32,
    /// Amount the shape is grown (positive) or shrunk (negative) before blurring.
    pub spread: f32,
    /// Shadow colour, usually black with low opacity.
    pub color: Color,
}

/// One drawing command. Commands paint in order: later commands cover earlier ones.
#[derive(Clone, Debug)]
pub enum Command {
    /// An image produced on the UI device, composited in paint order.
    Layer {
        /// Full destination before clipping.
        rect: Rect,
        /// The retained source of the image.
        layer: crate::GpuLayer,
    },
    /// A rounded rectangle with a fill and an optional inside border.
    RoundedRect {
        /// Outer edge of the shape.
        rect: Rect,
        /// Corner radii. Radii larger than half the shorter side are reduced.
        radii: CornerRadii,
        /// Interior colour. Use [`Color::TRANSPARENT`] for an outline only.
        fill: Color,
        /// Optional border along the inside edge.
        border: Option<Border>,
    },
    /// Linear interpolation of two straight sRGB colours across a rectangle.
    Gradient {
        /// Original extent before clipping.
        rect: Rect,
        /// Left or top colour.
        start: Color,
        /// Right or bottom colour.
        end: Color,
        /// Interpolate along y instead of x.
        vertical: bool,
    },
    /// A soft shadow of a rounded rectangle. The shape itself is not drawn.
    Shadow {
        /// The shape casting the shadow, before offset and spread.
        rect: Rect,
        /// Corner radii of the shape.
        radii: CornerRadii,
        /// Shadow parameters.
        shadow: BoxShadow,
    },
    /// Restricts later commands to the inside of a rounded rectangle, intersected with any
    /// clip already in effect, until the matching [`Command::PopClip`].
    PushClip {
        /// The clip region.
        rect: Rect,
        /// Corner radii of the clip region; zero for a plain rectangle.
        radii: CornerRadii,
    },
    /// Ends the most recent [`Command::PushClip`].
    PopClip,
    /// A straight line with round ends.
    Line {
        /// Centre of one end.
        from: Point,
        /// Centre of the other end.
        to: Point,
        /// Thickness in logical pixels; at least one physical pixel is drawn.
        width: f32,
        /// Line colour.
        color: Color,
    },
    /// A laid-out paragraph in one colour.
    Text {
        /// Where the layout's top-left corner goes.
        origin: Point,
        /// The paragraph. Shared, so recording it again each frame costs a reference count.
        layout: Arc<TextLayout>,
        /// Text colour.
        color: Color,
        /// Turned a quarter left, to read from bottom to top. `origin` is then where the
        /// layout's top-left corner lands: the bottom-left of the turned box.
        upward: bool,
    },
}

impl PartialEq for Command {
    /// Text commands are equal when they share the same layout object.
    fn eq(&self, other: &Self) -> bool {
        use Command::*;
        match (self, other) {
            (Layer { rect, layer }, Layer { rect: b, layer: l }) => rect == b && layer == l,
            (
                Gradient {
                    rect,
                    start,
                    end,
                    vertical,
                },
                Gradient {
                    rect: r2,
                    start: s2,
                    end: e2,
                    vertical: v2,
                },
            ) => rect == r2 && start == s2 && end == e2 && vertical == v2,
            (
                RoundedRect {
                    rect,
                    radii,
                    fill,
                    border,
                },
                RoundedRect {
                    rect: r2,
                    radii: ra2,
                    fill: f2,
                    border: b2,
                },
            ) => rect == r2 && radii == ra2 && fill == f2 && border == b2,
            (
                Shadow {
                    rect,
                    radii,
                    shadow,
                },
                Shadow {
                    rect: r2,
                    radii: ra2,
                    shadow: s2,
                },
            ) => rect == r2 && radii == ra2 && shadow == s2,
            (
                PushClip { rect, radii },
                PushClip {
                    rect: r2,
                    radii: ra2,
                },
            ) => rect == r2 && radii == ra2,
            (PopClip, PopClip) => true,
            (
                Line {
                    from,
                    to,
                    width,
                    color,
                },
                Line {
                    from: f2,
                    to: t2,
                    width: w2,
                    color: c2,
                },
            ) => from == f2 && to == t2 && width == w2 && color == c2,
            (
                Text {
                    origin,
                    layout,
                    color,
                    upward,
                },
                Text {
                    origin: o2,
                    layout: l2,
                    color: c2,
                    upward: u2,
                },
            ) => origin == o2 && Arc::ptr_eq(layout, l2) && color == c2 && upward == u2,
            _ => false,
        }
    }
}

/// An ordered list of drawing commands in logical pixels.
///
/// Building a display list is cheap and allocation-free once its buffer has grown: call
/// [`DisplayList::clear`] and reuse it each frame.
#[derive(Clone, Debug, Default)]
pub struct DisplayList {
    commands: Vec<Command>,
}

impl DisplayList {
    /// Creates an empty display list.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an empty display list with room for `capacity` commands.
    #[must_use]
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            commands: Vec::with_capacity(capacity),
        }
    }

    /// Removes every command, keeping the allocated buffer.
    pub fn clear(&mut self) {
        self.commands.clear();
    }

    /// The number of commands.
    #[must_use]
    pub fn len(&self) -> usize {
        self.commands.len()
    }

    /// Returns true if there are no commands.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    /// The commands, in paint order.
    #[must_use]
    pub fn commands(&self) -> &[Command] {
        &self.commands
    }

    /// Appends a command.
    pub fn push(&mut self, command: Command) {
        self.commands.push(command);
    }

    /// Moves the commands from index `from` on by `offset`, and multiplies the opacity of
    /// their colours. Embedded GPU layers move but keep their opacity.
    pub fn present(&mut self, from: usize, opacity: f32, offset: Vec2) {
        let fade = |c: &mut Color| *c = c.fade(opacity);
        for command in self.commands.iter_mut().skip(from) {
            match command {
                Command::Layer { rect, .. } | Command::PushClip { rect, .. } => {
                    *rect = rect.translate(offset);
                }
                Command::RoundedRect {
                    rect, fill, border, ..
                } => {
                    *rect = rect.translate(offset);
                    fade(fill);
                    if let Some(border) = border {
                        fade(&mut border.color);
                    }
                }
                Command::Gradient {
                    rect, start, end, ..
                } => {
                    *rect = rect.translate(offset);
                    fade(start);
                    fade(end);
                }
                Command::Shadow { rect, shadow, .. } => {
                    *rect = rect.translate(offset);
                    fade(&mut shadow.color);
                }
                Command::PopClip => {}
                Command::Line {
                    from, to, color, ..
                } => {
                    *from = *from + offset;
                    *to = *to + offset;
                    fade(color);
                }
                Command::Text { origin, color, .. } => {
                    *origin = *origin + offset;
                    fade(color);
                }
            }
        }
    }

    /// Appends every command of `other`.
    pub fn extend_from(&mut self, other: &DisplayList) {
        self.commands.extend_from_slice(&other.commands);
    }

    /// Composite a GPU layer at its full size under the current clip.
    pub fn layer(&mut self, rect: Rect, layer: crate::GpuLayer) {
        self.push(Command::Layer { rect, layer });
    }

    /// Fill left to right, linearly interpolating all four sRGB components.
    pub fn horizontal_gradient(&mut self, rect: Rect, start: Color, end: Color) {
        self.push(Command::Gradient {
            rect,
            start,
            end,
            vertical: false,
        });
    }
    /// Fill top to bottom, linearly interpolating all four sRGB components.
    pub fn vertical_gradient(&mut self, rect: Rect, start: Color, end: Color) {
        self.push(Command::Gradient {
            rect,
            start,
            end,
            vertical: true,
        });
    }

    /// Fills a rectangle with square corners.
    pub fn fill_rect(&mut self, rect: Rect, color: Color) {
        self.rounded_rect(rect, CornerRadii::ZERO, color, None);
    }

    /// Fills a rounded rectangle.
    pub fn fill_rounded_rect(&mut self, rect: Rect, radii: impl Into<CornerRadii>, color: Color) {
        self.rounded_rect(rect, radii, color, None);
    }

    /// Draws a rounded rectangle's border without filling it.
    pub fn stroke_rounded_rect(
        &mut self,
        rect: Rect,
        radii: impl Into<CornerRadii>,
        border: Border,
    ) {
        self.rounded_rect(rect, radii, Color::TRANSPARENT, Some(border));
    }

    /// Draws a rounded rectangle with a fill and an optional inside border.
    pub fn rounded_rect(
        &mut self,
        rect: Rect,
        radii: impl Into<CornerRadii>,
        fill: Color,
        border: Option<Border>,
    ) {
        self.commands.push(Command::RoundedRect {
            rect,
            radii: radii.into(),
            fill,
            border,
        });
    }

    /// Draws the soft shadow of a rounded rectangle. Draw the shape itself afterwards.
    pub fn box_shadow(&mut self, rect: Rect, radii: impl Into<CornerRadii>, shadow: BoxShadow) {
        self.commands.push(Command::Shadow {
            rect,
            radii: radii.into(),
            shadow,
        });
    }

    /// Draws a straight line with round ends.
    pub fn line(&mut self, from: Point, to: Point, width: f32, color: Color) {
        self.push(Command::Line {
            from,
            to,
            width,
            color,
        });
    }

    /// Draws connected lines through `points`, with round joins. The segments overlap at
    /// the joins, so use an opaque colour.
    pub fn polyline(&mut self, points: &[Point], width: f32, color: Color) {
        for pair in points.windows(2) {
            self.line(pair[0], pair[1], width, color);
        }
    }

    /// Draws a cubic Bézier curve from `from` to `to` with control points `c1` and `c2`,
    /// as short straight lines. Use an opaque colour, as for [`DisplayList::polyline`].
    pub fn cubic(
        &mut self,
        from: Point,
        c1: Point,
        c2: Point,
        to: Point,
        width: f32,
        color: Color,
    ) {
        for (a, b) in Self::cubic_segments(from, c1, c2, to) {
            self.line(a, b, width, color);
        }
    }

    /// Line segments used by cubic drawing, also suitable for exact hit testing.
    pub fn cubic_segments(
        from: Point,
        c1: Point,
        c2: Point,
        to: Point,
    ) -> impl Iterator<Item = (Point, Point)> {
        let distance = |a: Point, b: Point| (b.x - a.x).hypot(b.y - a.y);
        let length = distance(from, c1) + distance(c1, c2) + distance(c2, to);
        // About five pixels per segment reads as a smooth curve.
        let segments = (length / 5.0).ceil().clamp(1.0, 128.0) as usize;
        let mut previous = from;
        (1..=segments).map(move |i| {
            let t = i as f32 / segments as f32;
            let u = 1.0 - t;
            let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            let next = Point::new(
                a * from.x + b * c1.x + c * c2.x + d * to.x,
                a * from.y + b * c1.y + c * c2.y + d * to.y,
            );
            let start = previous;
            previous = next;
            (start, next)
        })
    }

    /// Clips later commands to `rect` until [`DisplayList::pop_clip`].
    pub fn push_clip(&mut self, rect: Rect) {
        self.push_rounded_clip(rect, CornerRadii::ZERO);
    }

    /// Clips later commands to a rounded rectangle until [`DisplayList::pop_clip`].
    pub fn push_rounded_clip(&mut self, rect: Rect, radii: impl Into<CornerRadii>) {
        self.commands.push(Command::PushClip {
            rect,
            radii: radii.into(),
        });
    }

    /// Draws `layout` with its top-left corner at `origin`, in `color`.
    pub fn text(&mut self, origin: Point, layout: &Arc<TextLayout>, color: Color) {
        self.commands.push(Command::Text {
            origin,
            layout: Arc::clone(layout),
            color,
            upward: false,
        });
    }

    /// Records text that reads from bottom to top, as on a vertical tab. `origin` is the
    /// bottom-left corner of the turned box, which is `size().height` wide and
    /// `size().width` tall.
    pub fn text_upward(&mut self, origin: Point, layout: &Arc<TextLayout>, color: Color) {
        self.commands.push(Command::Text {
            origin,
            layout: Arc::clone(layout),
            color,
            upward: true,
        });
    }

    /// Ends the most recent clip. A pop without a matching push is ignored.
    pub fn pop_clip(&mut self) {
        self.commands.push(Command::PopClip);
    }
}
