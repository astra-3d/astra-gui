use super::{
    Border, EditorStyle, Heading, Point, Prop, Rect, bounded, cancel, dot, finish, fraction,
    increment, unit,
};
use crate::common::interaction;
use astra_core::{CursorIcon, Key, NamedKey, PointerButton};
use astra_layout::{Extent, SizeHint};
use astra_reactive::Signal;
use astra_ui::{Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget};

/// A function on the unit square. Points have strictly increasing x coordinates.
/// Smooth interpolation limits tangents to avoid overshooting either end of a segment.
#[derive(Debug, Clone, PartialEq)]
pub struct Curve {
    points: Vec<Point>,
    smooth: bool,
}
impl Default for Curve {
    fn default() -> Self {
        Self {
            points: vec![Point::ZERO, Point::new(1., 1.)],
            smooth: false,
        }
    }
}
impl Curve {
    /// Create a linear curve. Both endpoints (x = 0 and x = 1) must be present.
    pub fn new(points: impl Into<Vec<Point>>) -> Option<Self> {
        let points = points.into();
        (points.first()?.x == 0.
            && points.last()?.x == 1.
            && points.iter().all(|p| unit(p.y))
            && points.windows(2).all(|pair| pair[0].x < pair[1].x))
        .then_some(Self {
            points,
            smooth: false,
        })
    }
    /// Switch between shape-preserving cubic and piecewise linear interpolation.
    #[must_use]
    pub fn smooth(mut self, on: bool) -> Self {
        self.smooth = on;
        self
    }
    /// Whether the curve interpolates with cubic segments.
    pub fn is_smooth(&self) -> bool {
        self.smooth
    }
    /// Control points in ascending x order.
    pub fn points(&self) -> &[Point] {
        &self.points
    }
    // Scale by segment width before converting back to f32, even for very close knots.
    fn tangent(&self, i: usize, span: f32) -> f32 {
        let slope = |j: usize| {
            let a = self.points[j];
            let b = self.points[j + 1];
            f64::from(b.y - a.y) / f64::from(b.x - a.x)
        };
        let left = slope(i.saturating_sub(1));
        let right = slope(i.min(self.points.len() - 2));
        if left * right <= 0. {
            return 0.;
        }
        (left.signum() * left.abs().min(right.abs()) * f64::from(span)) as f32
    }
    fn segment(&self, i: usize, t: f32) -> f32 {
        let a = self.points[i];
        let b = self.points[i + 1];
        if !self.smooth {
            return a.y + (b.y - a.y) * t;
        }
        let width = b.x - a.x;
        let u = 1. - t;
        let result = a.y
            + (b.y - a.y) * t * t * (3. - 2. * t)
            + u * t * (u * self.tangent(i, width) - t * self.tangent(i + 1, width));
        result.clamp(a.y.min(b.y), a.y.max(b.y))
    }
    /// Sample the function. Values outside the domain take the nearest endpoint.
    pub fn sample(&self, x: f32) -> f32 {
        let i = self.points.partition_point(|p| p.x < x);
        if i == 0 {
            return self.points[0].y;
        }
        let left = self.points[i - 1];
        let Some(right) = self.points.get(i) else {
            return left.y;
        };
        if x == right.x {
            return right.y;
        }
        self.segment(i - 1, (x - left.x) / (right.x - left.x))
    }
}

/// Click to add a point. Drag or use arrows to adjust, Space to change
/// selection, Delete to remove an interior point and Enter to toggle smoothing.
#[derive(Debug)]
pub struct CurveEditor {
    heading: Heading,
    value: Signal<Curve>,
    selected: usize,
    hover: Option<usize>,
    drag: Option<(Curve, usize, astra_core::Vec2)>,
    pressing: bool,
    disabled: Prop<bool>,
}
impl CurveEditor {
    /// Bind to a normalised transfer function.
    pub fn new(label: impl Into<Prop<String>>, value: Signal<Curve>) -> Self {
        Self {
            heading: Heading::new(label),
            value,
            selected: 0,
            hover: None,
            drag: None,
            pressing: false,
            disabled: false.into(),
        }
    }
    /// Disable editing and omit this graph from focus traversal.
    #[must_use]
    pub fn disabled(mut self, disabled: impl Into<Prop<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }
    fn plot(r: Rect, s: &EditorStyle) -> Rect {
        let pad = s.handle + s.stroke;
        Rect::from_xywh(
            r.x() + pad,
            r.y() + s.header + pad,
            (r.width() - 2. * pad).max(0.),
            s.plot - 2. * pad,
        )
    }
    fn project(r: Rect, p: Point) -> Point {
        Point::new(r.x() + r.width() * p.x, r.max.y - r.height() * p.y)
    }
    fn world(r: Rect, p: Point) -> Point {
        Point::new(
            fraction(p.x, r.x(), r.width()),
            1. - fraction(p.y, r.y(), r.height()),
        )
    }
    fn hit(&self, r: Rect, p: Point, s: &EditorStyle) -> Option<usize> {
        self.value.with(|c| {
            c.points
                .iter()
                .enumerate()
                .map(|(i, &k)| {
                    let delta = Self::project(r, k) - p;
                    (i, delta.x.hypot(delta.y))
                })
                .filter(|(_, d)| *d <= s.hit)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| i)
        })
    }
    fn adjust(&self, p: Point) {
        let mut c = self.value.get_untracked();
        let i = self.selected.min(c.points.len() - 1);
        if i > 0 && i + 1 < c.points.len() {
            c.points[i].x = bounded(p.x, c.points[i - 1].x, c.points[i + 1].x, c.points[i].x);
        }
        c.points[i].y = p.y.clamp(0., 1.);
        self.value.set_if_changed(c);
    }
    fn insert(&mut self, p: Point) {
        let mut c = self.value.get_untracked();
        let i = c.points.partition_point(|k| k.x < p.x);
        if i < c.points.len() && c.points[i].x == p.x {
            self.selected = i;
            self.adjust(p);
        } else if i > 0 && i < c.points.len() {
            c.points.insert(i, p);
            self.selected = i;
            self.value.set(c);
        }
    }
    fn remove(&mut self, i: usize) {
        let mut c = self.value.get_untracked();
        if i > 0 && i + 1 < c.points.len() {
            c.points.remove(i);
            self.selected = i - 1;
            self.hover = None;
            self.value.set(c);
        }
    }
    fn toggle(&self) {
        self.value.update(|c| c.smooth = !c.smooth);
    }
}
impl Widget for CurveEditor {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let s = EditorStyle::resolve(&cx.styles(), Default::default());
        SizeHint::new(
            Extent::expanding(s.hit * 4., s.width),
            Extent::fixed(s.header + s.plot),
        )
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        if r.is_empty() {
            return;
        }
        let disabled = self.disabled.get();
        if disabled {
            self.drag = None;
            self.pressing = false;
            self.hover = None;
        }
        let state = interaction(cx, disabled, false);
        let s = EditorStyle::resolve(&cx.styles(), state);
        let plot = Self::plot(r, &s);
        let frame = Rect::new(r.x(), r.y() + s.header, r.max.x, r.max.y);
        cx.list().push_clip(r);
        self.value.with(|c| {
            self.selected = self.selected.min(c.points.len() - 1);
            let p = c.points[self.selected];
            let mode = if c.smooth { "Smooth" } else { "Linear" };
            let text = format!("{:.2}, {:.2}    ·    {mode}", p.x, p.y);
            self.heading.draw(cx, &s, &text, None);
            let list = cx.list();
            list.rounded_rect(
                frame,
                s.radius,
                s.surface,
                Some(Border::new(s.stroke, s.edge)),
            );
            let at = |p| Self::project(plot, p);
            for i in 1..4 {
                let t = i as f32 / 4.;
                list.line(
                    at(Point::new(t, 0.)),
                    at(Point::new(t, 1.)),
                    s.stroke,
                    s.grid,
                );
                list.line(
                    at(Point::new(0., t)),
                    at(Point::new(1., t)),
                    s.stroke,
                    s.grid,
                );
            }
            for (i, pair) in c.points.windows(2).enumerate() {
                let (a, b) = (pair[0], pair[1]);
                if c.smooth {
                    let span = b.x - a.x;
                    let c1 = Point::new(a.x + span / 3., a.y + c.tangent(i, span) / 3.);
                    let c2 = Point::new(b.x - span / 3., b.y - c.tangent(i + 1, span) / 3.);
                    list.cubic(at(a), at(c1), at(c2), at(b), s.strong, s.accent);
                } else {
                    list.line(at(a), at(b), s.strong, s.accent);
                }
            }
            for (i, &point) in c.points.iter().enumerate() {
                let radius = if self.hover == Some(i) || self.selected == i {
                    s.handle
                } else {
                    s.handle - s.stroke
                };
                dot(list, at(point), radius, s.surface, self.selected == i, &s);
            }
        });
        finish(cx.list(), r, &s, disabled, state.focused);
    }
    fn event(&mut self, cx: &mut EventCx<'_>, e: &Event) -> Propagation {
        if !self.accepts_focus() {
            self.drag = None;
            self.pressing = false;
            return Propagation::Continue;
        }
        let r = cx.rect();
        let s = EditorStyle::resolve(&cx.styles(), Default::default());
        let plot = Self::plot(r, &s);
        let header = |p: Point| r.contains(p) && p.y < r.y() + s.header;
        if cancel(e) {
            if let Some((curve, index, _)) = self.drag.take() {
                self.selected = index;
                self.value.set_if_changed(curve);
            } else if !self.pressing {
                return Propagation::Continue;
            }
            self.pressing = false;
            cx.request_paint();
            return Propagation::Stop;
        }
        match e {
            Event::PointerMove { position } => {
                let hover = self.hit(plot, *position, &s);
                cx.set_cursor(if header(*position) {
                    CursorIcon::Pointer
                } else if self.drag.is_some() || hover.is_some() {
                    CursorIcon::Move
                } else {
                    CursorIcon::Crosshair
                });
                if let Some((_, _, offset)) = &self.drag {
                    self.adjust(Self::world(plot, *position + *offset));
                } else if self.hover == hover {
                    return Propagation::Continue;
                }
                self.hover = hover;
            }
            Event::PointerLeave => self.hover = None,
            Event::PointerDown {
                position,
                button: PointerButton::Primary,
                ..
            } => {
                if header(*position) {
                    self.pressing = true;
                } else {
                    let original = self.value.get_untracked();
                    let old = self.selected;
                    let offset = if let Some(i) = self.hit(plot, *position, &s) {
                        self.selected = i;
                        Self::project(plot, original.points[i]) - *position
                    } else {
                        self.insert(Self::world(plot, *position));
                        astra_core::Vec2::ZERO
                    };
                    self.drag = Some((original, old, offset));
                }
            }
            Event::PointerDown {
                position,
                button: PointerButton::Secondary,
                ..
            } => {
                if let Some(i) = self.hit(plot, *position, &s) {
                    self.remove(i);
                }
            }
            Event::PointerUp {
                position,
                button: PointerButton::Primary,
            } => {
                self.drag = None;
                if std::mem::take(&mut self.pressing) && header(*position) {
                    self.toggle();
                }
            }
            Event::Key(k) if k.pressed && self.drag.is_none() => {
                let curve = self.value.get_untracked();
                let n = curve.points.len();
                self.selected = self.selected.min(n - 1);
                let i = self.selected;
                let p = curve.points[i];
                let d = increment(k);
                match k.key {
                    Key::Named(NamedKey::Space) => {
                        self.selected = if k.modifiers.shift {
                            (i + n - 1) % n
                        } else {
                            (i + 1) % n
                        }
                    }
                    Key::Named(NamedKey::Home) => self.selected = 0,
                    Key::Named(NamedKey::End) => self.selected = n - 1,
                    Key::Named(NamedKey::Enter) if !k.repeat => self.toggle(),
                    Key::Named(NamedKey::Insert) => {
                        let j = i.min(n - 2);
                        let x = (curve.points[j].x + curve.points[j + 1].x) * 0.5;
                        self.insert(Point::new(x, curve.sample(x)));
                    }
                    Key::Named(NamedKey::Delete | NamedKey::Backspace) => self.remove(i),
                    Key::Named(NamedKey::ArrowUp) => self.adjust(Point::new(p.x, p.y + d)),
                    Key::Named(NamedKey::ArrowDown) => self.adjust(Point::new(p.x, p.y - d)),
                    Key::Named(NamedKey::ArrowLeft) => self.adjust(Point::new(p.x - d, p.y)),
                    Key::Named(NamedKey::ArrowRight) => self.adjust(Point::new(p.x + d, p.y)),
                    _ => return Propagation::Continue,
                }
            }
            _ => return Propagation::Continue,
        }
        cx.request_paint();
        Propagation::Stop
    }
    fn accepts_focus(&self) -> bool {
        !self.disabled.get_untracked()
    }
    fn role(&self) -> Role {
        Role::Slider
    }
    fn label(&self) -> Option<String> {
        Some(self.heading.label.get_untracked())
    }
    fn value(&self) -> Option<String> {
        Some(self.value.with(|c| {
            let p = c.points[self.selected.min(c.points.len() - 1)];
            format!("{:.3}, {:.3}", p.x, p.y)
        }))
    }
}
