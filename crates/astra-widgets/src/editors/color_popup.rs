//! A colour chooser that opens beside the control it belongs to.
use super::color::{Hsv, draw_alpha, draw_hue, draw_plane, hex};
use super::{EditorStyle, checker, fraction, increment};
use crate::common::text_origin;
use crate::dropdown::panel;
use crate::{Dynamic, Flex, NumberField, TextCache, TextField};
use astra_core::{Color, CursorIcon, NamedKey, Point, PointerButton, Rect, Vec2};
use astra_layout::{Extent, SizeHint};
use astra_reactive::{Scope, Signal, effect, signal, untrack};
use astra_render::{Border, DisplayList};
use astra_style::{DropdownStyle, Styles, TextRole};
use astra_ui::{
    AccessItem, ArrangeCx, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Tween,
    Widget, WidgetId,
};
use std::rc::Rc;

const WIDTH: f32 = 256.;
const PAD: f32 = 12.;
const PLANE: f32 = 150.;
const STRIP: f32 = 12.;
const FIELD: f32 = 28.;
const SWATCH: f32 = 18.;
const SWATCH_GAP: f32 = 5.;
const COLUMNS: usize = 10;
const CAPTION: f32 = 20.;
/// The most swatches that are shown: two rows.
const SWATCHES: usize = 2 * COLUMNS;

type Tell = Box<dyn Fn(Color)>;

/// A colour chooser in a popup: a field for saturation and brightness, strips for hue and
/// opacity, the colour before and now, typed values, and swatches.
///
/// It has no buttons to confirm. Changes are told at once; Escape brings the first colour back,
/// and Enter or a press outside keeps the new one.
pub struct ColorPopup {
    title: String,
    initial: Color,
    opacity: bool,
    swatches: Option<(String, Vec<Color>)>,
    change: Option<Tell>,
    rest: Option<Tell>,
    done: Option<Tell>,
}
impl ColorPopup {
    /// A chooser that begins with a colour. The title names it for assistive technology.
    pub fn new(title: impl Into<String>, initial: Color) -> Self {
        Self {
            title: title.into(),
            initial,
            opacity: true,
            swatches: None,
            change: None,
            rest: None,
            done: None,
        }
    }
    /// Leave out opacity, for colours that have none.
    #[must_use]
    pub fn opaque(mut self) -> Self {
        self.opacity = false;
        self
    }
    /// Offer colours below a caption, such as those in use elsewhere. Two rows fit.
    #[must_use]
    pub fn swatches(mut self, caption: impl Into<String>, colors: Vec<Color>) -> Self {
        self.swatches = (!colors.is_empty()).then(|| (caption.into(), colors));
        self
    }
    /// Called with every change, also while something is dragged.
    #[must_use]
    pub fn on_change(mut self, tell: impl Fn(Color) + 'static) -> Self {
        self.change = Some(Box::new(tell));
        self
    }
    /// Called when a change is complete, such as at the end of a drag. One step of undo.
    #[must_use]
    pub fn on_rest(mut self, tell: impl Fn(Color) + 'static) -> Self {
        self.rest = Some(Box::new(tell));
        self
    }
    /// Called once when it closes with another colour than it began with.
    #[must_use]
    pub fn on_done(mut self, tell: impl Fn(Color) + 'static) -> Self {
        self.done = Some(Box::new(tell));
        self
    }
    /// Open beside the calling control.
    pub fn open(self, cx: &mut EventCx<'_>) {
        self.open_at(cx, cx.rect());
    }
    /// Open beside a rectangle in window coordinates.
    pub fn open_at(self, cx: &mut EventCx<'_>, anchor: Rect) {
        let scope = Scope::new();
        let mut hsv = Hsv::default();
        hsv.sync(self.initial);
        let alpha = if self.opacity { self.initial.a } else { 1. };
        let state = scope.run(|| State {
            now: signal((hsv, alpha)),
            hex: signal(String::new()),
            rgb: [0; 3].map(|_| signal(0.)),
            hsv: [0; 3].map(|_| signal(0.)),
            alpha: signal(0.),
            by_hue: signal(false),
        });
        let tell = Rc::new(self.change);
        scope.run(|| state.connect(self.opacity, &tell));
        let styles = cx.styles();
        let mut animation = Tween::new(0.);
        animation.set_target(
            1.,
            cx.elapsed(),
            styles.theme.motion.fast,
            styles.theme.motion.easing,
        );
        let typed = Rc::clone(&tell);
        let field = TextField::new(state.hex)
            .text_role(TextRole::Small)
            .named("Hex")
            .on_submit(move |text| match Color::parse_hex(text.trim()) {
                Some(color) => state.put(color, self.opacity, &typed),
                None => state.hex.set(state.text()),
            });
        let opacity = self.opacity;
        let numbers = Dynamic::new(
            move || state.by_hue.get(),
            move |by_hue| {
                let (values, names, ends) = if *by_hue {
                    (state.hsv, ["H", "S", "V"], [360., 100., 100.])
                } else {
                    (state.rgb, ["R", "G", "B"], [255.; 3])
                };
                let field = |name: &'static str, value, end| -> Element {
                    NumberField::new(name, value, 0. ..=end).precision(0).into()
                };
                let mut fields: Vec<_> = (0..3)
                    .map(|i| field(names[i], values[i], ends[i]))
                    .collect();
                if opacity {
                    fields.push(field("A", state.alpha, 100.));
                }
                Flex::row().spacing(6.).with(fields)
            },
        );
        let popup = Popup {
            title: self.title,
            owner: cx.id(),
            scope,
            state,
            initial: self.initial.with_alpha(alpha),
            opacity,
            swatches: self.swatches,
            tell,
            rest: self.rest,
            done: self.done,
            anchor,
            area: Rect::ZERO,
            active: Part::Plane,
            drag: false,
            animation,
            caption: TextCache::default(),
            modes: Default::default(),
        };
        cx.open_layer(Element::new(popup).children([field.into(), Element::new(numbers)]));
    }
}

/// The colour and the texts and numbers that show it.
#[derive(Clone, Copy)]
struct State {
    now: Signal<(Hsv, f32)>,
    hex: Signal<String>,
    rgb: [Signal<f64>; 3],
    hsv: [Signal<f64>; 3],
    alpha: Signal<f64>,
    by_hue: Signal<bool>,
}
impl State {
    fn color(self) -> Color {
        let (hsv, alpha) = self.now.get();
        hsv.rgb(alpha)
    }
    fn text(self) -> String {
        hex(untrack(|| self.color()))
    }
    fn set(self, hsv: Hsv, alpha: f32, tell: &Option<Tell>) {
        if self.now.get_untracked() == (hsv, alpha) {
            return;
        }
        self.now.set((hsv, alpha));
        if let Some(tell) = tell {
            untrack(|| tell(hsv.rgb(alpha)));
        }
    }
    fn put(self, color: Color, opacity: bool, tell: &Option<Tell>) {
        // Hue and saturation stay where a colour has none of its own.
        let (mut hsv, _) = self.now.get_untracked();
        hsv.sync(color);
        self.set(hsv, if opacity { color.a } else { 1. }, tell);
    }
    fn numbers(self) -> ([f64; 3], [f64; 3], f64) {
        let (hsv, alpha) = self.now.get();
        let c = hsv.rgb(alpha);
        let round = |v: f32, end: f64| (f64::from(v) * end).round();
        (
            [c.r, c.g, c.b].map(|v| round(v, 255.)),
            [round(hsv.h, 360.), round(hsv.s, 100.), round(hsv.v, 100.)],
            round(alpha, 100.),
        )
    }
    /// Texts and numbers follow the colour, and the colour follows what is typed into them.
    fn connect(self, opacity: bool, tell: &Rc<Option<Tell>>) {
        effect(move || {
            let (rgb, hsv, alpha) = self.numbers();
            for (signal, value) in
                (self.rgb.into_iter().zip(rgb)).chain(self.hsv.into_iter().zip(hsv))
            {
                signal.set_if_changed(value);
            }
            self.alpha.set_if_changed(alpha);
            let color = self.color();
            // Another way to write the same colour stays as somebody typed it.
            let typed = Color::parse_hex(self.hex.get_untracked().trim());
            if typed.map(Color::to_rgba8) != Some(color.to_rgba8()) {
                self.hex.set(hex(color));
            }
        });
        // Numbers are rounded. Only one that differs from what is shown was changed by hand,
        // and otherwise the colour keeps its own precision.
        let told = Rc::clone(tell);
        effect(move || {
            let typed = self.rgb.map(|n| n.get());
            let (shown, ..) = untrack(|| self.numbers());
            if typed != shown {
                let [r, g, b] = typed.map(|v| (v / 255.) as f32);
                let alpha = self.now.get_untracked().1;
                self.put(Color::rgba(r, g, b, alpha), opacity, &told);
            }
        });
        let told = Rc::clone(tell);
        effect(move || {
            let typed = self.hsv.map(|n| n.get());
            let (_, shown, _) = untrack(|| self.numbers());
            if typed != shown {
                let (now, alpha) = self.now.get_untracked();
                let pick = |i: usize, end: f64, old: f32| {
                    if typed[i] == shown[i] {
                        old
                    } else {
                        (typed[i] / end) as f32
                    }
                };
                let hsv = Hsv {
                    h: pick(0, 360., now.h),
                    s: pick(1, 100., now.s),
                    v: pick(2, 100., now.v),
                };
                self.set(hsv, alpha, &told);
            }
        });
        let told = Rc::clone(tell);
        effect(move || {
            let typed = self.alpha.get();
            let (.., shown) = untrack(|| self.numbers());
            if typed != shown {
                self.set(self.now.get_untracked().0, (typed / 100.) as f32, &told);
            }
        });
        let told = Rc::clone(tell);
        effect(move || {
            let text = self.hex.get();
            // The short forms are the beginning of long ones, so they wait for Enter.
            let digits = text.trim().trim_start_matches('#').len();
            let color = Color::parse_hex(text.trim()).filter(|_| digits == 6 || digits == 8);
            if let Some(color) = color
                && color.to_rgba8() != untrack(|| self.color()).to_rgba8()
            {
                self.put(color, opacity, &told);
            }
        });
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Plane,
    Hue,
    Alpha,
    Before,
    Mode(bool),
    Swatch(usize),
}
struct Popup {
    title: String,
    owner: WidgetId,
    scope: Scope,
    state: State,
    initial: Color,
    opacity: bool,
    swatches: Option<(String, Vec<Color>)>,
    tell: Rc<Option<Tell>>,
    rest: Option<Tell>,
    done: Option<Tell>,
    anchor: Rect,
    area: Rect,
    /// What the arrow keys change.
    active: Part,
    drag: bool,
    animation: Tween,
    caption: TextCache,
    modes: [TextCache; 2],
}
impl Drop for Popup {
    fn drop(&mut self) {
        self.scope.dispose();
    }
}
/// A knob of a strip: a white capsule around the colour that it stands on.
fn knob(list: &mut DisplayList, strip: Rect, t: f32, color: Color, active: Option<Color>) {
    let x = strip.x() + strip.height() / 2. + t * (strip.width() - strip.height());
    let r = strip.height() / 2. + 2.;
    let y = strip.center().y;
    let circle = |r: f32| Rect::from_xywh(x - r, y - r, 2. * r, 2. * r);
    list.fill_rounded_rect(circle(r + 1.), r + 1., Color::BLACK.with_alpha(0.45));
    list.rounded_rect(circle(r), r, color, Some(Border::new(2.5, Color::WHITE)));
    if let Some(ring) = active {
        list.stroke_rounded_rect(circle(r + 3.), r + 3., Border::new(1.5, ring));
    }
}
impl Popup {
    /// How far below the top each row begins: strips, fields, numbers, swatches, and the end.
    fn rows(&self) -> [f32; 5] {
        let strips = PAD + PLANE + 12.;
        let high = if self.opacity { 2. * STRIP + 10. } else { 20. };
        let fields = strips + high + 14.;
        let numbers = fields + FIELD + 8.;
        let swatches = numbers + FIELD + 10.;
        let lines = self
            .swatches
            .as_ref()
            .map_or(0, |(_, all)| all.len().min(SWATCHES).div_ceil(COLUMNS));
        let end = if lines == 0 {
            numbers + FIELD + PAD
        } else {
            swatches + CAPTION + lines as f32 * (SWATCH + SWATCH_GAP) - SWATCH_GAP + PAD
        };
        [strips, fields, numbers, swatches, end]
    }
    fn rect(&self, part: Part) -> Rect {
        let (x, y) = (self.area.x() + PAD, self.area.y());
        let inner = WIDTH - 2. * PAD;
        let [strips, fields, _, swatches, _] = self.rows();
        let high = if self.opacity { 2. * STRIP + 10. } else { 20. };
        let long = inner - 52.;
        match part {
            Part::Plane => Rect::from_xywh(x, y + PAD, inner, PLANE),
            Part::Hue => {
                let down = if self.opacity {
                    0.
                } else {
                    (high - STRIP) / 2.
                };
                Rect::from_xywh(x, y + strips + down, long, STRIP)
            }
            Part::Alpha if self.opacity => {
                Rect::from_xywh(x, y + strips + STRIP + 10., long, STRIP)
            }
            Part::Alpha => Rect::ZERO,
            Part::Before => Rect::from_xywh(x + inner - 40., y + strips, 20., high),
            Part::Mode(by_hue) => {
                let left = if by_hue { 42. } else { 0. };
                Rect::from_xywh(x + left, y + fields, 42., FIELD)
            }
            Part::Swatch(i) => Rect::from_xywh(
                x + (i % COLUMNS) as f32 * (SWATCH + SWATCH_GAP),
                y + swatches + CAPTION + (i / COLUMNS) as f32 * (SWATCH + SWATCH_GAP),
                SWATCH,
                SWATCH,
            ),
        }
    }
    fn swatch_count(&self) -> usize {
        let all = self.swatches.as_ref();
        all.map_or(0, |(_, all)| all.len().min(SWATCHES))
    }
    fn hit(&self, p: Point) -> Option<Part> {
        // Strips are thin, so they can be taken a little beside them too.
        let strips = [Part::Hue, Part::Alpha].into_iter();
        let near = strips.filter(|s| {
            let r = self.rect(*s);
            !r.is_empty() && r.inflate(2., 5.).contains(p)
        });
        let whole = [
            Part::Plane,
            Part::Before,
            Part::Mode(false),
            Part::Mode(true),
        ];
        let whole = whole
            .into_iter()
            .chain((0..self.swatch_count()).map(Part::Swatch));
        near.chain(whole.filter(|w| self.rect(*w).contains(p)))
            .next()
    }
    fn pull(&self, p: Point) {
        let (mut hsv, mut alpha) = self.state.now.get_untracked();
        let r = self.rect(self.active);
        let along = |r: Rect| {
            fraction(
                p.x,
                r.x() + r.height() / 2.,
                (r.width() - r.height()).max(1.),
            )
        };
        match self.active {
            Part::Hue => hsv.h = along(r),
            Part::Alpha => alpha = along(r),
            _ => {
                hsv.s = fraction(p.x, r.x(), r.width());
                hsv.v = 1. - fraction(p.y, r.y(), r.height());
            }
        }
        self.state.set(hsv, alpha, &self.tell);
    }
    fn put(&self, color: Color) {
        self.state.put(color, self.opacity, &self.tell);
        self.rests();
    }
    fn rests(&self) {
        if let Some(rest) = &self.rest {
            rest(untrack(|| self.state.color()));
        }
    }
    fn close(&self, cx: &mut EventCx<'_>, keep: bool) {
        cx.close_own_layer();
        cx.set_focus(Some(self.owner));
        let now = untrack(|| self.state.color());
        let is_other = now.to_rgba8() != self.initial.to_rgba8();
        if !keep {
            if is_other {
                if let Some(tell) = &*self.tell {
                    tell(self.initial);
                }
                if let Some(rest) = &self.rest {
                    rest(self.initial);
                }
            }
            return;
        }
        self.rests();
        if let Some(done) = self.done.as_ref().filter(|_| is_other) {
            done(now);
        }
    }
    fn key(&mut self, cx: &mut EventCx<'_>, k: &astra_ui::KeyEvent) -> Propagation {
        use NamedKey::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Enter, Escape, Space};
        if k.key.is(Escape) {
            self.close(cx, false);
        } else if k.key.is(Enter) {
            self.close(cx, true);
        } else if cx.has_focus() && k.key.is(Space) {
            self.active = match self.active {
                Part::Plane => Part::Hue,
                Part::Hue if self.opacity => Part::Alpha,
                _ => Part::Plane,
            };
        } else if let Some(key) = [ArrowLeft, ArrowRight, ArrowUp, ArrowDown]
            .into_iter()
            .find(|n| cx.has_focus() && k.key.is(*n))
        {
            let step = increment(k);
            let less = matches!(key, ArrowLeft | ArrowDown);
            let step = if less { -step } else { step };
            let (mut hsv, mut alpha) = self.state.now.get_untracked();
            let value = match self.active {
                Part::Hue => &mut hsv.h,
                Part::Alpha => &mut alpha,
                _ if matches!(key, ArrowUp | ArrowDown) => &mut hsv.v,
                _ => &mut hsv.s,
            };
            *value = (*value + step).clamp(0., 1.);
            self.state.set(hsv, alpha, &self.tell);
        } else {
            return Propagation::Continue;
        }
        cx.request_paint();
        Propagation::Stop
    }
}
impl Widget for Popup {
    fn mounted(&mut self, cx: &mut EventCx<'_>) {
        cx.request_focus();
    }
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0., 0.), Extent::expanding(0., 0.))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let window = cx.rect().inflate(-6., -6.);
        let [_, fields, numbers, _, high] = self.rows();
        let gap = 6.;
        let a = self.anchor;
        let below = a.max.y + gap;
        let (x, y) = if below + high <= window.max.y {
            (a.x(), below)
        } else if a.y() - gap - high >= window.y() {
            (a.x(), a.y() - gap - high)
        } else if a.x() - gap - WIDTH >= window.x() {
            // Beside it, so that the control stays in sight.
            (a.x() - gap - WIDTH, a.center().y - high / 2.)
        } else {
            (a.max.x + gap, a.center().y - high / 2.)
        };
        let x = if x + WIDTH > window.max.x {
            a.max.x - WIDTH
        } else {
            x
        };
        self.area = Rect::from_xywh(
            x.min(window.max.x - WIDTH).max(window.x()).round(),
            y.min(window.max.y - high).max(window.y()).round(),
            WIDTH,
            high,
        );
        let (x, y) = (self.area.x() + PAD, self.area.y());
        let inner = WIDTH - 2. * PAD;
        let hex = Rect::from_xywh(x + 94., y + fields, inner - 94., FIELD);
        cx.place_child(0, hex);
        cx.place_child(1, Rect::from_xywh(x, y + numbers, inner, FIELD));
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let now = cx.elapsed();
        if self.animation.is_running(now) {
            cx.animate();
        }
        let shown = self.animation.value(now);
        cx.present(shown, Vec2::new(0., -6. * (1. - shown)));
        let styles = cx.styles();
        let s = EditorStyle::resolve(&styles, Default::default());
        let menu = DropdownStyle::resolve(&styles);
        let (hsv, alpha) = self.state.now.get();
        let color = hsv.rgb(alpha);
        let ring = |part| (cx.shows_focus() && self.active == part).then_some(s.accent);
        let rings = [Part::Plane, Part::Hue, Part::Alpha].map(ring);
        panel(cx.list(), self.area, &menu);

        let plane = self.rect(Part::Plane);
        let list = cx.list();
        draw_plane(list, plane, hsv, 3.);
        let at = Point::new(
            plane.x() + hsv.s * plane.width(),
            plane.max.y - hsv.v * plane.height(),
        );
        let circle = |r: f32| Rect::from_xywh(at.x - r, at.y - r, 2. * r, 2. * r);
        list.fill_rounded_rect(circle(9.), 9., Color::BLACK.with_alpha(0.45));
        let edge = Border::new(2.5, Color::WHITE);
        list.rounded_rect(circle(8.), 8., color.with_alpha(1.), Some(edge));
        if let Some(ring) = rings[0] {
            list.stroke_rounded_rect(circle(11.), 11., Border::new(1.5, ring));
        }
        let hue = self.rect(Part::Hue);
        draw_hue(list, hue, STRIP / 2.);
        knob(list, hue, hsv.h, Hsv::hue(hsv.h), rings[1]);
        if self.opacity {
            let strip = self.rect(Part::Alpha);
            draw_alpha(list, strip, color, STRIP / 2., &s);
            knob(list, strip, alpha, color.with_alpha(1.), rings[2]);
        }

        // Before at the left and now at the right, without a gap, to compare them.
        let before = self.rect(Part::Before);
        let both = Rect::from_xywh(before.x(), before.y(), 40., before.height());
        list.push_rounded_clip(both, 3.);
        checker(list, both, &s);
        list.fill_rect(before, self.initial);
        list.fill_rect(before.translate(Vec2::new(20., 0.)), color);
        list.pop_clip();

        let by_hue = self.state.by_hue.get();
        let modes = self.rect(Part::Mode(false));
        let whole = Rect::from_xywh(modes.x(), modes.y(), 84., FIELD);
        cx.list().fill_rounded_rect(whole, s.radius, s.surface);
        for (i, name) in ["RGB", "HSV"].into_iter().enumerate() {
            let is_on = by_hue == (i == 1);
            let r = self.rect(Part::Mode(i == 1));
            if is_on {
                cx.list().fill_rounded_rect(
                    r.inflate(-2., -2.),
                    s.radius,
                    menu.popup.item_highlight,
                );
            }
            let text = self.modes[i].get(cx.fonts(), name, &menu.caption);
            let x = (r.center().x - text.size().width / 2.).round();
            let ink = if is_on { s.value } else { s.label };
            cx.list().text(text_origin(r, &text, x), &text, ink);
        }

        if let Some((caption, all)) = &self.swatches {
            let first = self.rect(Part::Swatch(0));
            let row = Rect::from_xywh(
                first.x(),
                first.y() - CAPTION,
                WIDTH - 2. * PAD,
                CAPTION - 4.,
            );
            let text = self
                .caption
                .get_elided(cx.fonts(), caption, &menu.caption, row.width());
            cx.list()
                .text(text_origin(row, &text, row.x()), &text, s.label);
            for (i, swatch) in all.iter().take(SWATCHES).enumerate() {
                let r = self.rect(Part::Swatch(i));
                let list = cx.list();
                list.push_rounded_clip(r, 3.);
                if swatch.a < 1. {
                    checker(list, r, &s);
                }
                list.fill_rect(r, *swatch);
                list.pop_clip();
                let is_now = swatch.to_rgba8() == color.to_rgba8();
                let (width, edge) = if is_now {
                    (2., s.value)
                } else {
                    // Dark colours still have an edge on a dark panel.
                    (1., Color::WHITE.with_alpha(0.12))
                };
                list.stroke_rounded_rect(r, 3., Border::new(width, edge));
            }
        }
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        match event {
            Event::PointerDown {
                position, button, ..
            } => {
                if !self.area.contains(*position) {
                    self.close(cx, true);
                    return Propagation::Stop;
                }
                if *button != PointerButton::Primary {
                    return Propagation::Stop;
                }
                cx.request_focus();
                match self.hit(*position) {
                    Some(part @ (Part::Plane | Part::Hue | Part::Alpha)) => {
                        self.active = part;
                        self.drag = true;
                        self.pull(*position);
                    }
                    Some(Part::Before) => self.put(self.initial),
                    Some(Part::Mode(by_hue)) => self.state.by_hue.set_if_changed(by_hue),
                    Some(Part::Swatch(i)) => {
                        if let Some((_, all)) = &self.swatches {
                            self.put(all[i]);
                        }
                    }
                    None => {}
                }
            }
            Event::PointerMove { position } => {
                if self.drag {
                    self.pull(*position);
                }
                cx.set_cursor(match self.hit(*position) {
                    _ if self.drag => CursorIcon::Crosshair,
                    Some(Part::Plane) => CursorIcon::Crosshair,
                    Some(_) => CursorIcon::Pointer,
                    None => CursorIcon::Default,
                });
            }
            Event::PointerUp {
                button: PointerButton::Primary,
                ..
            } => {
                if std::mem::take(&mut self.drag) {
                    self.rests();
                }
            }
            Event::WindowFocusLost => {
                self.drag = false;
                return Propagation::Continue;
            }
            Event::Key(k) if k.pressed => return self.key(cx, k),
            // Nothing behind it scrolls.
            Event::Scroll { .. } => {}
            _ => return Propagation::Continue,
        }
        cx.request_paint();
        Propagation::Stop
    }
    fn accepts_focus(&self) -> bool {
        true
    }
    fn role(&self) -> Role {
        Role::Slider
    }
    fn label(&self) -> Option<String> {
        Some(self.title.clone())
    }
    fn value(&self) -> Option<String> {
        Some(self.state.text())
    }
    fn access_items(&self, _: Rect, _: &Styles) -> Vec<AccessItem> {
        let item = |label: &str, part| AccessItem {
            role: Role::Button,
            label: label.into(),
            rect: self.rect(part),
            ..AccessItem::default()
        };
        let mut items = vec![
            item("The colour before", Part::Before),
            item("RGB", Part::Mode(false)),
            item("HSV", Part::Mode(true)),
        ];
        if let Some((_, all)) = &self.swatches {
            let all = all.iter().take(SWATCHES).enumerate();
            items.extend(all.map(|(i, c)| item(&hex(*c), Part::Swatch(i))));
        }
        items
    }
}
