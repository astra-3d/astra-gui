use super::{
    Border, Color, DisplayList, EditorStyle, Heading, Point, Prop, Rect, bounded, checker, dot,
    finish, fraction, increment, unit,
};
use crate::{Dialog, common::interaction};
use astra_core::{CursorIcon, Key, NamedKey, PointerButton};
use astra_layout::{Extent, SizeHint};
use astra_reactive::{Signal, batch};
use astra_ui::{Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget};

/// Ordered stops spanning 0 to 1. Colours interpolate in straight sRGB.
#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    stops: Vec<(f32, Color)>,
}
impl Gradient {
    /// Positions must increase strictly from 0 to 1 and all components must be in range.
    pub fn new(stops: impl Into<Vec<(f32, Color)>>) -> Option<Self> {
        let stops = stops.into();
        (stops.first()?.0 == 0.
            && stops.last()?.0 == 1.
            && stops.windows(2).all(|pair| pair[0].0 < pair[1].0)
            && stops
                .iter()
                .all(|(_, c)| [c.r, c.g, c.b, c.a].into_iter().all(unit)))
        .then_some(Self { stops })
    }
    /// Stops in display order.
    pub fn stops(&self) -> &[(f32, Color)] {
        &self.stops
    }
    /// Read the interpolated colour, extending the endpoint colours outside the domain.
    pub fn sample(&self, t: f32) -> Color {
        let i = self.stops.partition_point(|s| s.0 < t);
        if i == 0 {
            return self.stops[0].1;
        }
        let (a, left) = self.stops[i - 1];
        let Some(&(b, right)) = self.stops.get(i) else {
            return left;
        };
        if t == b {
            right
        } else {
            left.mix(right, (t - a) / (b - a))
        }
    }
    pub(super) fn recolor(&mut self, i: usize, c: Color) {
        if let Some(stop) = self.stops.get_mut(i)
            && [c.r, c.g, c.b, c.a].into_iter().all(unit)
        {
            stop.1 = c;
        }
    }
}
impl Default for Gradient {
    fn default() -> Self {
        GRADIENT_PRESETS[0].gradient()
    }
}
/// A named three-stop ramp in the built-in gradient library.
#[derive(Clone, Copy, Debug)]
pub struct GradientPreset {
    /// Library caption.
    pub name: &'static str,
    /// Left, middle and right colours.
    pub colors: [Color; 3],
}
impl GradientPreset {
    const fn new(name: &'static str, a: u32, b: u32, c: u32) -> Self {
        Self {
            name,
            colors: [Color::from_hex(a), Color::from_hex(b), Color::from_hex(c)],
        }
    }
    /// Make a new editable copy.
    pub fn gradient(self) -> Gradient {
        let [a, b, c] = self.colors;
        Gradient {
            stops: vec![(0., a), (0.5, b), (1., c)],
        }
    }
}
/// Preset ramps, also accessible with the number keys in the gradient editor.
pub const GRADIENT_PRESETS: [GradientPreset; 6] = [
    GradientPreset::new("Dusk", 0xffbe63, 0xf77e9a, 0x73dafc),
    GradientPreset::new("Lagoon", 0x3453db, 0x18c5c5, 0xbaffab),
    GradientPreset::new("Flame", 0xb52751, 0xff713c, 0xffde6b),
    GradientPreset::new("Iris", 0x454cce, 0xb279ff, 0xffa3de),
    GradientPreset::new("Forest", 0x116361, 0x66b65d, 0xf5df85),
    GradientPreset::new("Silver", 0x404756, 0x93a2b5, 0xf6f8fb),
];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Hit {
    Stop(usize),
    Bar,
    Preset(usize),
}
#[derive(Debug)]
struct Drag {
    before: Gradient,
    old: usize,
    index: usize,
    offset: f32,
}

/// Click the ramp to add a stop, drag to reposition, double-click to edit colour.
/// Left and right move a stop, up and down change selection. Delete removes
/// interior stops. Escape cancels a drag, including insertion.
#[derive(Debug)]
pub struct GradientEditor {
    heading: Heading,
    value: Signal<Gradient>,
    selection: Option<Signal<usize>>,
    local: usize,
    disabled: Prop<bool>,
    drag: Option<Drag>,
    hover: Option<Hit>,
    pressed: Option<usize>,
}
impl GradientEditor {
    /// Bind an editable gradient.
    pub fn new(label: impl Into<Prop<String>>, value: Signal<Gradient>) -> Self {
        Self {
            heading: Heading::new(label),
            value,
            selection: None,
            local: 0,
            disabled: false.into(),
            drag: None,
            hover: None,
            pressed: None,
        }
    }
    /// Share the active index with a colour picker or another inspector.
    #[must_use]
    pub fn selection(mut self, index: Signal<usize>) -> Self {
        self.selection = Some(index);
        self
    }
    /// Block editing and skip focus traversal.
    #[must_use]
    pub fn disabled(mut self, value: impl Into<Prop<bool>>) -> Self {
        self.disabled = value.into();
        self
    }
    fn index(&self, g: &Gradient) -> usize {
        self.selection
            .map_or(self.local, |i| i.get())
            .min(g.stops.len() - 1)
    }
    fn select(&mut self, index: usize) {
        self.local = index;
        if let Some(i) = self.selection {
            i.set_if_changed(index);
        }
    }
    fn replace(&mut self, g: Gradient, i: usize) {
        batch(|| {
            self.value.set_if_changed(g);
            self.select(i);
        });
    }
    fn bar(r: Rect, s: &EditorStyle) -> Rect {
        Rect::from_xywh(
            r.x() + s.handle + s.stroke,
            r.y() + s.header,
            (r.width() - 2. * (s.handle + s.stroke)).max(0.),
            s.ramp,
        )
    }
    fn preset(r: Rect, s: &EditorStyle, i: usize) -> Rect {
        let n = GRADIENT_PRESETS.len() as f32;
        let w = ((r.width() - (n - 1.) * s.gap) / n).max(0.);
        Rect::from_xywh(
            r.x() + i as f32 * (w + s.gap),
            r.max.y - s.preset,
            w,
            s.preset,
        )
    }
    fn hit(&self, r: Rect, p: Point, s: &EditorStyle) -> Option<Hit> {
        let bar = Self::bar(r, s);
        if bar.inflate(s.hit, s.hit).contains(p) {
            let nearest = self.value.with(|g| {
                g.stops
                    .iter()
                    .enumerate()
                    .map(|(i, (x, _))| (i, (bar.x() + bar.width() * x - p.x).abs()))
                    .min_by(|a, b| a.1.total_cmp(&b.1))
            });
            if let Some((i, d)) = nearest
                && d <= s.hit
            {
                return Some(Hit::Stop(i));
            }
            if bar.contains(p) {
                return Some(Hit::Bar);
            }
        }
        (0..GRADIENT_PRESETS.len())
            .find(|&i| Self::preset(r, s, i).contains(p))
            .map(Hit::Preset)
    }
    fn remove(&mut self, i: usize) {
        let mut g = self.value.get_untracked();
        if i > 0 && i + 1 < g.stops.len() {
            g.stops.remove(i);
            self.replace(g, i - 1);
        }
    }
    fn move_stop(&self, i: usize, x: f32) {
        let mut g = self.value.get_untracked();
        if i > 0 && i + 1 < g.stops.len() {
            g.stops[i].0 = bounded(x, g.stops[i - 1].0, g.stops[i + 1].0, g.stops[i].0);
            self.value.set_if_changed(g);
        }
    }
    fn choose_color(&self, cx: &mut EventCx<'_>, i: usize) {
        let value = self.value;
        let initial = value.get_untracked();
        let disabled = self.disabled.clone();
        Dialog::color(cx, "Stop color", initial.stops[i].1, move |c| {
            if !disabled.get_untracked() && value.with(|g| *g == initial) {
                value.update(|g| g.recolor(i, c));
            }
        });
    }
    fn apply_preset(&mut self, i: usize) {
        self.replace(GRADIENT_PRESETS[i].gradient(), 1);
    }
}
impl Widget for GradientEditor {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let s = EditorStyle::resolve(&cx.styles(), Default::default());
        SizeHint::new(
            Extent::expanding(s.hit * 4., s.width),
            Extent::fixed(s.header + s.ramp + 2. * s.gap + s.handle + s.preset),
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
            self.pressed = None;
            self.hover = None;
        }
        let state = interaction(cx, disabled, false);
        let s = EditorStyle::resolve(&cx.styles(), state);
        let bar = Self::bar(r, &s);
        cx.list().push_clip(r);
        let value = self.value;
        value.with(|g| {
            let i = self.index(g);
            let (x, c) = g.stops[i];
            let info = match self.hover {
                Some(Hit::Preset(j)) => GRADIENT_PRESETS[j].name.to_owned(),
                _ => format!("{} / {}    ·    {:.0}%", i + 1, g.stops.len(), x * 100.),
            };
            self.heading.draw(cx, &s, &info, None);
            let list = cx.list();
            list.push_rounded_clip(bar, s.radius);
            if g.stops.iter().any(|(_, c)| c.a < 1.) {
                checker(list, bar, &s);
            }
            let at = |x: f32| bar.x() + bar.width() * x;
            for pair in g.stops.windows(2) {
                let [(a, left), (b, right)] = [pair[0], pair[1]];
                list.horizontal_gradient(Rect::new(at(a), bar.y(), at(b), bar.max.y), left, right);
            }
            list.pop_clip();
            let handle = |list: &mut DisplayList, x, c: Color, active: bool, hover: bool| {
                let p = Point::new(at(x), bar.max.y);
                dot(
                    list,
                    p,
                    s.handle + if hover { s.stroke } else { 0. },
                    c,
                    active,
                    &s,
                );
            };
            for (j, &(x, c)) in g.stops.iter().enumerate() {
                if j != i {
                    handle(list, x, c, false, self.hover == Some(Hit::Stop(j)));
                }
            }
            handle(list, x, c, true, self.hover == Some(Hit::Stop(i)));
            for (j, preset) in GRADIENT_PRESETS.iter().enumerate() {
                let rect = Self::preset(r, &s, j);
                let [a, b, c] = preset.colors;
                list.push_rounded_clip(rect, s.radius);
                list.horizontal_gradient(
                    Rect::new(rect.x(), rect.y(), rect.center().x, rect.max.y),
                    a,
                    b,
                );
                list.horizontal_gradient(
                    Rect::new(rect.center().x, rect.y(), rect.max.x, rect.max.y),
                    b,
                    c,
                );
                list.pop_clip();
                if self.hover == Some(Hit::Preset(j)) || self.pressed == Some(j) {
                    list.stroke_rounded_rect(rect, s.radius, Border::new(s.strong, s.contrast[1]));
                }
            }
        });
        finish(cx.list(), r, &s, disabled, state.focused);
    }
    fn event(&mut self, cx: &mut EventCx<'_>, e: &Event) -> Propagation {
        if !self.accepts_focus() {
            self.drag = None;
            self.pressed = None;
            return Propagation::Continue;
        }
        let r = cx.rect();
        let s = EditorStyle::resolve(&cx.styles(), Default::default());
        let bar = Self::bar(r, &s);
        let pos = |p: Point| fraction(p.x, bar.x(), bar.width());
        match e {
            Event::PointerMove { position } => {
                let previous = self.hover;
                self.hover = self.hit(r, *position, &s);
                if let Some(d) = &self.drag {
                    self.move_stop(d.index, pos(*position) - d.offset);
                }
                cx.set_cursor(match self.hover {
                    Some(Hit::Stop(_)) => CursorIcon::ResizeHorizontal,
                    Some(Hit::Bar) => CursorIcon::Crosshair,
                    Some(Hit::Preset(_)) => CursorIcon::Pointer,
                    _ => CursorIcon::Default,
                });
                if previous == self.hover && self.drag.is_none() {
                    return Propagation::Continue;
                }
            }
            Event::PointerLeave => self.hover = None,
            Event::PointerDown {
                position,
                button: PointerButton::Primary,
                clicks,
            } => match self.hit(r, *position, &s) {
                Some(Hit::Preset(i)) => self.pressed = Some(i),
                Some(hit) => {
                    let before = self.value.get_untracked();
                    let old = self.index(&before);
                    let x = pos(*position);
                    let (index, offset) = if let Hit::Stop(i) = hit {
                        self.select(i);
                        if *clicks == 2 {
                            self.choose_color(cx, i);
                            cx.request_paint();
                            return Propagation::Stop;
                        }
                        (i, x - before.stops[i].0)
                    } else {
                        let mut g = before.clone();
                        let i = g.stops.partition_point(|s| s.0 < x);
                        g.stops.insert(i, (x, g.sample(x)));
                        self.replace(g, i);
                        (i, 0.)
                    };
                    self.drag = Some(Drag {
                        before,
                        old,
                        index,
                        offset,
                    });
                }
                None => return Propagation::Continue,
            },
            Event::PointerDown {
                position,
                button: PointerButton::Secondary,
                ..
            } => {
                if let Some(Hit::Stop(i)) = self.hit(r, *position, &s) {
                    self.remove(i);
                }
            }
            Event::PointerUp {
                position,
                button: PointerButton::Primary,
            } => {
                self.drag = None;
                if let Some(i) = self.pressed.take()
                    && self.hit(r, *position, &s) == Some(Hit::Preset(i))
                {
                    self.apply_preset(i);
                }
            }
            _ if super::cancel(e) => {
                if let Some(d) = self.drag.take() {
                    self.replace(d.before, d.old);
                } else if self.pressed.is_none() {
                    return Propagation::Continue;
                }
                self.pressed = None;
            }
            Event::Key(k) if k.pressed && self.drag.is_none() => {
                let (i, x, last) = self.value.with(|g| {
                    let i = self.index(g);
                    (i, g.stops[i].0, g.stops.len() - 1)
                });
                match &k.key {
                    Key::Named(NamedKey::ArrowUp) => self.select(i.saturating_sub(1)),
                    Key::Named(NamedKey::ArrowDown) => self.select((i + 1).min(last)),
                    Key::Named(NamedKey::Home) => self.select(0),
                    Key::Named(NamedKey::End) => self.select(last),
                    Key::Named(NamedKey::ArrowLeft) => self.move_stop(i, x - increment(k)),
                    Key::Named(NamedKey::ArrowRight) => self.move_stop(i, x + increment(k)),
                    Key::Named(NamedKey::Insert) if !k.repeat => {
                        let mut g = self.value.get_untracked();
                        let j = i.min(last - 1);
                        let a = g.stops[j].0;
                        let b = g.stops[j + 1].0;
                        let t = (a + b) * 0.5;
                        if a < t && t < b {
                            g.stops.insert(j + 1, (t, g.sample(t)));
                            self.replace(g, j + 1);
                        }
                    }
                    Key::Named(NamedKey::Enter) => self.choose_color(cx, i),
                    Key::Named(NamedKey::Delete | NamedKey::Backspace) => self.remove(i),
                    Key::Character(c)
                        if !k.modifiers.command()
                            && matches!(c.as_str(), "1" | "2" | "3" | "4" | "5" | "6") =>
                    {
                        self.apply_preset((c.as_bytes()[0] - b'1') as usize)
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
        Some(self.value.with(|g| {
            format!(
                "Stop {} of {}, {:.1}%",
                self.index(g) + 1,
                g.stops.len(),
                g.stops[self.index(g)].0 * 100.
            )
        }))
    }
}
