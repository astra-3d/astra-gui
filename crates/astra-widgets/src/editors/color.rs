use super::{
    Color, EditorStyle, Gradient, Heading, Point, Prop, Rect, checker, dot, finish, fraction,
    increment,
};
use crate::{Dialog, common::interaction};
use astra_core::{CursorIcon, Key, NamedKey, PointerButton};
use astra_layout::{Extent, SizeHint};
use astra_reactive::Signal;
use astra_render::DisplayList;
use astra_ui::{Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget};

#[derive(Clone, Copy, Debug)]
enum Target {
    Solid(Signal<Color>),
    Stop(Signal<Gradient>, Signal<usize>),
}
impl Target {
    fn get(self) -> Color {
        match self {
            Self::Solid(c) => c.get(),
            Self::Stop(g, i) => g.with(|v| v.stops()[i.get().min(v.stops().len() - 1)].1),
        }
    }
    fn set(self, color: Color) {
        if color == self.get() {
            return;
        }
        match self {
            Self::Solid(c) => c.set(color),
            Self::Stop(g, i) => {
                g.update(|v| v.recolor(i.get_untracked().min(v.stops().len() - 1), color))
            }
        }
    }
}
pub(super) fn hex(color: Color) -> String {
    let [r, g, b, a] = color.to_rgba8();
    if a == 255 {
        format!("#{r:02X}{g:02X}{b:02X}")
    } else {
        format!("#{r:02X}{g:02X}{b:02X}{a:02X}")
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Hsv {
    pub h: f32,
    pub s: f32,
    pub v: f32,
}
impl Hsv {
    pub fn sync(&mut self, c: Color) {
        let (r, g, b) = (c.r.clamp(0., 1.), c.g.clamp(0., 1.), c.b.clamp(0., 1.));
        let max = r.max(g).max(b);
        let d = max - r.min(g).min(b);
        self.v = max;
        // Hue is undefined on the grey axis, and saturation is undefined at black.
        if max > 0. {
            self.s = d / max;
        }
        if d > 0. {
            let h = if r == max {
                (g - b) / d
            } else if g == max {
                2. + (b - r) / d
            } else {
                4. + (r - g) / d
            };
            self.h = h.rem_euclid(6.) / 6.;
        }
    }
    pub fn hue(h: f32) -> Color {
        Color::from_hsl(h * 360., 1., 0.5)
    }
    pub fn rgb(self, alpha: f32) -> Color {
        Color::BLACK
            .mix(Color::WHITE.mix(Self::hue(self.h), self.s), self.v)
            .with_alpha(alpha)
    }
}
/// Saturation to the right and brightness upwards.
pub(super) fn draw_plane(list: &mut DisplayList, r: Rect, hsv: Hsv, radius: f32) {
    list.push_rounded_clip(r, radius);
    list.horizontal_gradient(r, Color::WHITE, Hsv::hue(hsv.h));
    list.vertical_gradient(r, Color::TRANSPARENT, Color::BLACK);
    list.pop_clip();
}
pub(super) fn draw_hue(list: &mut DisplayList, r: Rect, radius: f32) {
    list.push_rounded_clip(r, radius);
    for i in 0..6 {
        let [a, b] = [i, i + 1].map(|i| i as f32 / 6.);
        let [left, right] = [a, b].map(|t| r.x() + r.width() * t);
        let span = Rect::new(left, r.y(), right, r.max.y);
        list.horizontal_gradient(span, Hsv::hue(a), Hsv::hue(b));
    }
    list.pop_clip();
}
pub(super) fn draw_alpha(
    list: &mut DisplayList,
    r: Rect,
    color: Color,
    radius: f32,
    s: &EditorStyle,
) {
    list.push_rounded_clip(r, radius);
    checker(list, r, s);
    list.horizontal_gradient(r, color.with_alpha(0.), color.with_alpha(1.));
    list.pop_clip();
}
#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum Channel {
    #[default]
    Plane,
    Hue,
    Alpha,
}
struct Areas {
    plane: Rect,
    hue: Rect,
    alpha: Rect,
}
impl Areas {
    fn new(r: Rect, s: &EditorStyle) -> Self {
        let inset = s.handle + s.stroke;
        let w = (r.width() - inset * 2.).max(0.);
        let plane = Rect::from_xywh(r.x() + inset, r.y() + s.header, w, s.plane);
        let hue = Rect::from_xywh(plane.x(), plane.max.y + s.gap, w, s.strip);
        let alpha = Rect::from_xywh(plane.x(), hue.max.y + s.gap, w, s.strip);
        Self { plane, hue, alpha }
    }
    fn hit(&self, p: Point) -> Option<Channel> {
        [Channel::Plane, Channel::Hue, Channel::Alpha]
            .into_iter()
            .find(|&ch| self.area(ch).contains(p))
    }
    fn area(&self, ch: Channel) -> Rect {
        match ch {
            Channel::Plane => self.plane,
            Channel::Hue => self.hue,
            Channel::Alpha => self.alpha,
        }
    }
}

/// Saturation/value plane, hue strip and opacity strip. Click the hex value
/// for typed entry. Space cycles channels and arrows adjust the active channel.
/// Copy and paste use hexadecimal sRGB with optional alpha.
#[derive(Debug)]
pub struct ColorPicker {
    heading: Heading,
    target: Target,
    disabled: Prop<bool>,
    hsv: Hsv,
    last: Option<Color>,
    active: Channel,
    drag: Option<(Color, Hsv)>,
    hover: Option<Channel>,
    pressed: bool,
}
impl ColorPicker {
    /// Bind to a single sRGB colour.
    pub fn new(label: impl Into<Prop<String>>, value: Signal<Color>) -> Self {
        Self::bind(label, Target::Solid(value))
    }
    /// Edit a stop directly using the same index as GradientEditor::selection.
    pub fn for_stop(
        label: impl Into<Prop<String>>,
        gradient: Signal<Gradient>,
        index: Signal<usize>,
    ) -> Self {
        Self::bind(label, Target::Stop(gradient, index))
    }
    fn bind(label: impl Into<Prop<String>>, target: Target) -> Self {
        Self {
            heading: Heading::new(label),
            target,
            disabled: false.into(),
            hsv: Default::default(),
            last: None,
            active: Channel::Plane,
            drag: None,
            hover: None,
            pressed: false,
        }
    }
    /// Block editing and skip focus traversal.
    #[must_use]
    pub fn disabled(mut self, disabled: impl Into<Prop<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }
    fn sync(&mut self) -> Color {
        let c = self.target.get();
        if self.last != Some(c) {
            self.hsv.sync(c);
            self.last = Some(c);
        }
        c
    }
    fn apply(&mut self, alpha: f32) {
        let color = if self.active == Channel::Alpha {
            self.target.get().with_alpha(alpha)
        } else {
            self.hsv.rgb(alpha)
        };
        self.target.set(color);
        self.last = Some(color);
    }
    fn update(&mut self, p: Point, areas: &Areas) {
        let area = areas.area(self.active);
        let t = fraction(p.x, area.x(), area.width());
        let mut alpha = self.target.get().a;
        match self.active {
            Channel::Plane => {
                self.hsv.s = t;
                self.hsv.v = 1. - fraction(p.y, area.y(), area.height());
            }
            Channel::Hue => self.hsv.h = t,
            Channel::Alpha => alpha = t,
        }
        self.apply(alpha);
    }
    fn prompt(&self, cx: &mut EventCx<'_>) {
        let target = self.target;
        let disabled = self.disabled.clone();
        let initial = target.get();
        Dialog::hex(cx, hex(initial), move |color| {
            if !disabled.get_untracked() && target.get() == initial {
                target.set(color);
            }
        });
    }
}
impl Widget for ColorPicker {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let s = EditorStyle::resolve(&cx.styles(), Default::default());
        SizeHint::new(
            Extent::expanding(s.hit * 4., s.width),
            Extent::fixed(s.header + s.plane + 2. * (s.gap + s.strip) + s.stroke),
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
            self.pressed = false;
            self.hover = None;
        }
        let state = interaction(cx, disabled, false);
        let s = EditorStyle::resolve(&cx.styles(), state);
        let areas = Areas::new(r, &s);
        let c = self.sync();
        cx.list().push_clip(r);
        self.heading.draw(cx, &s, &hex(c), Some(c));
        let hsv = self.hsv;
        let list = cx.list();
        let plane = areas.plane;
        draw_plane(list, plane, hsv, s.radius);
        draw_hue(list, areas.hue, s.radius);
        draw_alpha(list, areas.alpha, c, s.radius, &s);
        for (ch, x, y, color) in [
            (Channel::Plane, hsv.s, 1. - hsv.v, c.with_alpha(1.)),
            (Channel::Hue, hsv.h, 0.5, Hsv::hue(hsv.h)),
            (Channel::Alpha, c.a, 0.5, c),
        ] {
            let area = areas.area(ch);
            let p = Point::new(area.x() + area.width() * x, area.y() + area.height() * y);
            let radius = s.handle + if self.hover == Some(ch) { s.stroke } else { 0. };
            dot(
                list,
                p,
                radius,
                color,
                (state.focused || self.drag.is_some()) && ch == self.active,
                &s,
            );
        }
        finish(list, r, &s, disabled, state.focused);
    }
    fn event(&mut self, cx: &mut EventCx<'_>, e: &Event) -> Propagation {
        if !self.accepts_focus() {
            self.drag = None;
            self.pressed = false;
            return Propagation::Continue;
        }
        let r = cx.rect();
        let s = EditorStyle::resolve(&cx.styles(), Default::default());
        let areas = Areas::new(r, &s);
        let header = |p: Point| r.contains(p) && p.y < areas.plane.y();
        let c = self.sync();
        if super::cancel(e) {
            if let Some((before, hsv)) = self.drag.take() {
                self.target.set(before);
                self.last = Some(before);
                self.hsv = hsv;
            } else if !self.pressed {
                return Propagation::Continue;
            }
            self.pressed = false;
            cx.request_paint();
            return Propagation::Stop;
        }
        match e {
            Event::PointerDown {
                position,
                button: PointerButton::Primary,
                ..
            } => {
                if header(*position) {
                    self.pressed = true;
                } else if let Some(ch) = areas.hit(*position) {
                    self.active = ch;
                    self.drag = Some((c, self.hsv));
                    self.update(*position, &areas);
                } else {
                    return Propagation::Continue;
                }
            }
            Event::PointerMove { position } => {
                let hover = areas.hit(*position);
                cx.set_cursor(if header(*position) {
                    CursorIcon::Pointer
                } else if hover.is_some() {
                    CursorIcon::Crosshair
                } else {
                    CursorIcon::Default
                });
                if self.drag.is_some() {
                    self.update(*position, &areas);
                } else if self.hover == hover {
                    return Propagation::Continue;
                }
                self.hover = hover;
            }
            Event::PointerLeave => self.hover = None,
            Event::PointerUp {
                position,
                button: PointerButton::Primary,
            } => {
                self.drag = None;
                if std::mem::take(&mut self.pressed) && header(*position) {
                    self.prompt(cx);
                }
            }
            Event::Key(k) if k.pressed && self.drag.is_none() => {
                let step = increment(k);
                match &k.key {
                    Key::Named(NamedKey::Space) if !k.repeat => {
                        self.active = match self.active {
                            Channel::Plane => Channel::Hue,
                            Channel::Hue => Channel::Alpha,
                            Channel::Alpha => Channel::Plane,
                        }
                    }
                    Key::Named(NamedKey::Enter) => self.prompt(cx),
                    Key::Character(key)
                        if k.modifiers.command() && key.eq_ignore_ascii_case("c") =>
                    {
                        cx.set_clipboard_text(&hex(c))
                    }
                    Key::Character(key)
                        if k.modifiers.command() && key.eq_ignore_ascii_case("v") =>
                    {
                        if let Some(text) = cx.clipboard_text()
                            && let Some(value) = Color::parse_hex(text.trim())
                        {
                            self.target.set(value);
                        }
                    }
                    Key::Named(
                        key @ (NamedKey::ArrowLeft
                        | NamedKey::ArrowRight
                        | NamedKey::ArrowUp
                        | NamedKey::ArrowDown),
                    ) => {
                        let delta = if matches!(key, NamedKey::ArrowLeft | NamedKey::ArrowDown) {
                            -step
                        } else {
                            step
                        };
                        let mut alpha = c.a;
                        match self.active {
                            Channel::Plane
                                if matches!(key, NamedKey::ArrowUp | NamedKey::ArrowDown) =>
                            {
                                self.hsv.v = (self.hsv.v + delta).clamp(0., 1.)
                            }
                            Channel::Plane => self.hsv.s = (self.hsv.s + delta).clamp(0., 1.),
                            Channel::Hue => self.hsv.h = (self.hsv.h + delta).rem_euclid(1.),
                            Channel::Alpha => alpha = (alpha + delta).clamp(0., 1.),
                        }
                        self.apply(alpha);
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
        Role::Slider
    }
    fn label(&self) -> Option<String> {
        Some(self.heading.label.get_untracked())
    }
    fn value(&self) -> Option<String> {
        Some(hex(self.target.get()))
    }
}
