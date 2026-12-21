//! Point sets, absolute positions and signed directions share the same gestures.
use super::{Border, EditorStyle, Heading, Point, Prop, Rect, cancel, dot, finish, increment};
use crate::common::{StateTweens, interaction};
use astra_core::{CursorIcon, Key, NamedKey, PointerButton, Vec2};
use astra_layout::{Extent, SizeHint};
use astra_reactive::Signal;
use astra_ui::{Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget};

/// Edit a set of independent points in the unit square, with Y increasing upwards.
/// Click to add, drag to move, right-click to remove. Space cycles selection.
pub type PointEditor = SpatialEditor<Vec<Point>>;
/// Edit a single position in the unit square, with (0, 0) at bottom left.
pub type XYPad = SpatialEditor<Point>;
/// Edit a 2D vector with length at most one. Positive Y points up.
/// The heading shows the vector components. Home resets the vector to zero.
pub type VectorEditor = SpatialEditor<Vec2>;

#[derive(PartialEq, Eq)]
enum Mode {
    Set,
    Position,
    Direction,
}

const CENTER: Point = Point::new(0.5, 0.5);

fn finite(v: f32) -> f32 {
    if v.is_finite() { v } else { 0. }
}
fn clamp(p: Point) -> Point {
    Point::new(finite(p.x).clamp(0., 1.), finite(p.y).clamp(0., 1.))
}
fn direction(p: Point) -> Vec2 {
    let v = p - CENTER;
    v * (1. / v.x.hypot(v.y).max(0.5))
}

// Use unit coordinates for hit testing, drawing and keyboard movement.
trait Coordinates: Clone + PartialEq + 'static {
    const MODE: Mode;
    fn len(&self) -> usize {
        1
    }
    fn point(&self, index: usize) -> Point;
    fn put(&mut self, index: usize, p: Point);
    fn remove(&mut self, _index: usize) {}
}
impl Coordinates for Point {
    const MODE: Mode = Mode::Position;
    fn point(&self, _: usize) -> Point {
        clamp(*self)
    }
    fn put(&mut self, _: usize, p: Point) {
        *self = clamp(p);
    }
}
impl Coordinates for Vec2 {
    const MODE: Mode = Mode::Direction;
    fn point(&self, _: usize) -> Point {
        let v = Vec2::new(finite(self.x), finite(self.y));
        CENTER + v * (0.5 / v.x.hypot(v.y).max(1.))
    }
    fn put(&mut self, _: usize, p: Point) {
        *self = direction(p);
    }
}
impl Coordinates for Vec<Point> {
    const MODE: Mode = Mode::Set;
    fn len(&self) -> usize {
        Vec::len(self)
    }
    fn point(&self, i: usize) -> Point {
        clamp(self[i])
    }
    fn put(&mut self, i: usize, p: Point) {
        if i == self.len() {
            self.push(clamp(p));
        } else {
            self[i] = clamp(p);
        }
    }
    fn remove(&mut self, i: usize) {
        Vec::remove(self, i);
    }
}

#[derive(Debug)]
struct Drag<T> {
    before: T,
    latest: T,
    selected: usize,
    offset: Vec2,
    last: Point,
}

/// A spatial control. Use the PointEditor, XYPad and VectorEditor aliases.
#[derive(Debug)]
pub struct SpatialEditor<T> {
    heading: Heading,
    value: Signal<T>,
    disabled: Prop<bool>,
    selected: usize,
    hover: Option<usize>,
    drag: Option<Drag<T>>,
    tweens: StateTweens,
}
impl<T> SpatialEditor<T> {
    /// Bind the editor to the application's value.
    pub fn new(label: impl Into<Prop<String>>, value: Signal<T>) -> Self {
        Self {
            heading: Heading::new(label),
            value,
            disabled: false.into(),
            selected: 0,
            hover: None,
            drag: None,
            tweens: StateTweens::default(),
        }
    }
    /// Block input and omit the control from keyboard traversal.
    #[must_use]
    pub fn disabled(mut self, value: impl Into<Prop<bool>>) -> Self {
        self.disabled = value.into();
        self
    }
}

fn plot(frame: Rect, s: &EditorStyle, mode: Mode) -> Rect {
    let inset = s.handle + s.strong;
    let w = (frame.width() - 2. * inset).max(0.);
    let h = (frame.height() - 2. * inset).max(0.);
    let (w, h) = if mode == Mode::Direction {
        (w.min(h), w.min(h))
    } else {
        (w, h)
    };
    Rect::from_xywh(frame.center().x - w / 2., frame.center().y - h / 2., w, h)
}
fn screen(r: Rect, p: Point) -> Point {
    Point::new(r.x() + r.width() * p.x, r.max.y - r.height() * p.y)
}
fn world(r: Rect, p: Point) -> Point {
    Point::new((p.x - r.x()) / r.width(), (r.max.y - p.y) / r.height())
}
fn describe<T: Coordinates>(v: &T, index: usize) -> String {
    let n = v.len();
    if n == 0 {
        return "0".into();
    }
    let i = index.min(n - 1);
    let p = v.point(i);
    match T::MODE {
        Mode::Set => format!("{} / {n}    ·    {:.2}, {:.2}", i + 1, p.x, p.y),
        Mode::Position => format!("{:.2}, {:.2}", p.x, p.y),
        Mode::Direction => {
            let d = direction(p);
            format!("{:.2}, {:.2}", d.x, d.y)
        }
    }
}
fn hit<T: Coordinates>(v: &T, r: Rect, p: Point, radius: f32) -> Option<usize> {
    (0..v.len())
        .rev()
        .map(|i| {
            let d = screen(r, v.point(i)) - p;
            (i, d.x.hypot(d.y))
        })
        .filter(|(_, d)| *d <= radius)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}
fn frame(r: Rect, s: &EditorStyle) -> Rect {
    Rect::new(r.x(), r.y() + s.header, r.max.x, r.max.y)
}

impl<T: Coordinates> Widget for SpatialEditor<T> {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let s = EditorStyle::resolve(&cx.styles(), Default::default());
        SizeHint::new(
            Extent::expanding(s.hit * 4., s.width),
            Extent::fixed(s.header + s.pad),
        )
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        let disabled = self.disabled.get();
        if disabled {
            self.drag = None;
            self.hover = None;
        }
        let styles = cx.styles();
        let state = interaction(cx, disabled, false);
        let s = EditorStyle::resolve(&styles, state);
        let (hover, press) = self.tweens.update(cx, &styles, state);
        let frame = frame(r, &s);
        let plot = plot(frame, &s, T::MODE);
        if r.is_empty() {
            return;
        }
        cx.list().push_clip(r);
        self.value.with(|v| {
            self.selected = self.selected.min(v.len().saturating_sub(1));
            self.heading.draw(cx, &s, &describe(v, self.selected), None);
            if plot.is_empty() {
                return;
            }
            let list = cx.list();
            list.rounded_rect(
                frame,
                s.radius,
                s.surface,
                Some(Border::new(s.stroke, s.edge)),
            );
            let at = |p| screen(plot, p);
            let center = plot.center();
            let axes = |list: &mut astra_render::DisplayList, p: Point, color| {
                list.line(
                    Point::new(plot.x(), p.y),
                    Point::new(plot.max.x, p.y),
                    s.stroke,
                    color,
                );
                list.line(
                    Point::new(p.x, plot.y()),
                    Point::new(p.x, plot.max.y),
                    s.stroke,
                    color,
                );
            };
            if T::MODE == Mode::Direction {
                axes(list, center, s.grid);
                for k in [0.5, 1.] {
                    let radius = plot.width() * 0.5 * k;
                    list.stroke_rounded_rect(
                        Rect::from_xywh(
                            center.x - radius,
                            center.y - radius,
                            2. * radius,
                            2. * radius,
                        ),
                        radius,
                        Border::new(s.stroke, s.grid),
                    );
                }
                let tip = at(v.point(0));
                let dir = tip - center;
                let length = dir.x.hypot(dir.y);
                if length > s.handle {
                    let back = dir * (-s.hit.min(length * 0.6) / length);
                    let wing = Vec2::new(-back.y, back.x) * 0.5;
                    list.line(center, tip, s.strong, s.accent);
                    for side in [wing, -wing] {
                        list.line(tip, tip + back + side, s.strong, s.accent);
                    }
                }
                list.fill_rounded_rect(
                    Rect::from_xywh(
                        center.x - s.strong,
                        center.y - s.strong,
                        2. * s.strong,
                        2. * s.strong,
                    ),
                    s.strong,
                    s.guide,
                );
            } else {
                for i in 1..4 {
                    let t = i as f32 / 4.;
                    axes(list, at(Point::new(t, t)), s.grid);
                }
                if T::MODE == Mode::Position {
                    axes(list, at(v.point(0)), s.guide);
                }
            }
            for i in (0..v.len())
                .filter(|&i| i != self.selected)
                .chain((v.len() > 0).then_some(self.selected))
            {
                let p = at(v.point(i));
                let active = i == self.selected;
                if self.hover == Some(i)
                    || (active && T::MODE != Mode::Set)
                    || (active && self.drag.is_some())
                {
                    let radius = s.handle + s.gap * hover + s.strong * press;
                    list.fill_rounded_rect(
                        Rect::from_xywh(p.x - radius, p.y - radius, 2. * radius, 2. * radius),
                        radius,
                        s.halo,
                    );
                }
                dot(
                    list,
                    p,
                    if T::MODE == Mode::Direction {
                        s.handle * 0.5
                    } else {
                        s.handle
                    },
                    if active { s.accent } else { s.surface },
                    false,
                    &s,
                );
            }
        });
        finish(cx.list(), r, &s, disabled, state.focused);
    }

    fn event(&mut self, cx: &mut EventCx<'_>, e: &Event) -> Propagation {
        if !self.accepts_focus() {
            self.drag = None;
            return Propagation::Continue;
        }
        // An application reset takes precedence over an unfinished gesture.
        if self
            .drag
            .as_ref()
            .is_some_and(|d| self.value.with(|v| v != &d.latest))
        {
            self.drag = None;
        }
        if cancel(e) {
            if let Some(d) = self.drag.take() {
                self.value.set_if_changed(d.before);
                self.selected = d.selected;
                self.hover = None;
                cx.request_paint();
                return Propagation::Stop;
            }
            return Propagation::Continue;
        }
        let s = EditorStyle::resolve(&cx.styles(), Default::default());
        let frame = frame(cx.rect(), &s);
        let area = plot(frame, &s, T::MODE);
        if area.is_empty() {
            return Propagation::Continue;
        }
        let value = self.value;
        let nearest = |p| value.with(|v| hit(v, area, p, s.hit));
        let n = value.with(T::len);
        self.selected = self.selected.min(n.saturating_sub(1));
        match e {
            Event::PointerMove { position } => {
                let hover = nearest(*position);
                cx.set_cursor(if self.drag.is_some() || hover.is_some() {
                    CursorIcon::Move
                } else if frame.contains(*position) {
                    CursorIcon::Crosshair
                } else {
                    CursorIcon::Default
                });
                if let Some(d) = &mut self.drag {
                    if d.last != *position && self.selected < n {
                        let p = world(area, *position + d.offset);
                        d.latest.put(self.selected, p);
                        if value.with(|v| *v != d.latest) {
                            value.update(|v| v.clone_from(&d.latest));
                        }
                        d.last = *position;
                    }
                } else if hover == self.hover {
                    return Propagation::Continue;
                }
                self.hover = hover;
            }
            Event::PointerLeave => self.hover = None,
            Event::PointerDown {
                position,
                button: PointerButton::Primary,
                ..
            } if frame.contains(*position) && self.drag.is_none() => {
                let before = value.get_untracked();
                let selected = self.selected;
                let offset = if let Some(i) = nearest(*position) {
                    self.selected = i;
                    screen(area, before.point(i)) - *position
                } else {
                    self.selected = if T::MODE == Mode::Set { n } else { 0 };
                    value.update(|v| v.put(self.selected, world(area, *position)));
                    Vec2::ZERO
                };
                self.drag = Some(Drag {
                    before,
                    latest: value.get_untracked(),
                    selected,
                    offset,
                    last: *position,
                });
            }
            Event::PointerDown {
                position,
                button: PointerButton::Secondary,
                ..
            } if T::MODE == Mode::Set && self.drag.is_none() => {
                let Some(i) = nearest(*position) else {
                    return Propagation::Continue;
                };
                value.update(|v| v.remove(i));
                self.selected = i.saturating_sub(1);
                self.hover = None;
            }
            Event::PointerUp {
                button: PointerButton::Primary,
                ..
            } => self.drag = None,
            Event::Key(k) if k.pressed && self.drag.is_none() => {
                let i = self.selected;
                match k.key {
                    Key::Named(NamedKey::Space) if T::MODE == Mode::Set && n > 0 => {
                        self.selected = if k.modifiers.shift {
                            (i + n - 1) % n
                        } else {
                            (i + 1) % n
                        };
                    }
                    Key::Named(NamedKey::Insert) if T::MODE == Mode::Set && !k.repeat => {
                        value.update(|v| v.put(n, CENTER));
                        self.selected = n;
                    }
                    Key::Named(NamedKey::Delete | NamedKey::Backspace)
                        if T::MODE == Mode::Set && n > 0 =>
                    {
                        value.update(|v| v.remove(i));
                        self.selected = i.saturating_sub(1);
                    }
                    Key::Named(key) if n > 0 => {
                        let mut p = value.with(|v| v.point(i));
                        let d = increment(k);
                        match key {
                            NamedKey::ArrowUp => p.y += d,
                            NamedKey::ArrowDown => p.y -= d,
                            NamedKey::ArrowLeft => p.x -= d,
                            NamedKey::ArrowRight => p.x += d,
                            NamedKey::Home => p = CENTER,
                            _ => return Propagation::Continue,
                        }
                        value.update(|v| v.put(i, p));
                    }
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
        Role::Canvas
    }
    fn label(&self) -> Option<String> {
        Some(self.heading.label.get_untracked())
    }
    fn value(&self) -> Option<String> {
        Some(self.value.with(|v| describe(v, self.selected)))
    }
}
