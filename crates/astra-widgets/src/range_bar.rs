//! Two handles over a single ordered interval.
use crate::{
    Prop, TextCache,
    common::{StateTweens, interaction, text_origin},
    number::Numeric,
};
use astra_core::{CursorIcon, NamedKey, PointerButton, Rect};
use astra_layout::{Extent, SizeHint};
use astra_reactive::Signal;
use astra_render::Border;
use astra_style::RangeBarStyle;
use astra_ui::{AccessState, Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget};
use std::ops::RangeInclusive;

type Interval = (f64, f64);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Part {
    Low,
    High,
    Band,
}
#[derive(Debug)]
struct Drag {
    initial: Interval,
    anchor: f32,
    grabbed: Option<f64>,
    part: Part,
}

/// An ordered pair of values. Drag a handle, click outside the interval
/// to move the nearest end, or drag the interior to move both ends together.
/// Space switches the active end for keyboard adjustment. Escape cancels a drag.
#[derive(Debug)]
pub struct RangeBar {
    label: Prop<String>,
    value: Signal<Interval>,
    spec: Numeric,
    disabled: Prop<bool>,
    active: Part,
    hover: Option<Part>,
    drag: Option<Drag>,
    title: TextCache,
    numbers: TextCache,
    tweens: StateTweens,
}
impl RangeBar {
    /// Bind the two ends atomically to a single signal.
    pub fn new(
        label: impl Into<Prop<String>>,
        value: Signal<Interval>,
        range: RangeInclusive<f64>,
    ) -> Self {
        Self {
            label: label.into(),
            value,
            spec: Numeric::new(range),
            disabled: false.into(),
            active: Part::Low,
            hover: None,
            drag: None,
            title: TextCache::default(),
            numbers: TextCache::default(),
            tweens: StateTweens::default(),
        }
    }
    /// Snap each handle to a multiple from the lower bound.
    #[must_use]
    pub fn step(mut self, step: f64) -> Self {
        self.spec.set_step(step);
        self
    }
    /// Decimal places in the displayed interval.
    #[must_use]
    pub fn precision(mut self, decimals: usize) -> Self {
        self.spec.precision = decimals;
        self
    }
    /// Block pointer and keyboard input.
    #[must_use]
    pub fn disabled(mut self, disabled: impl Into<Prop<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }
    fn ordered(&self, (a, b): Interval) -> Interval {
        let (a, b) = (self.spec.clamp(a), self.spec.clamp(b));
        (a.min(b), a.max(b))
    }
    fn text(&self, (a, b): Interval) -> String {
        format!("{} – {}", self.spec.format(a), self.spec.format(b))
    }
    fn track(r: Rect, s: &RangeBarStyle) -> Rect {
        let inset = s.row.label_inset.max(s.halo_radius).min(r.width() * 0.5);
        Rect::from_xywh(
            r.x() + inset,
            r.max.y - s.baseline - s.stroke * 0.5,
            (r.width() - 2. * inset).max(0.),
            s.stroke,
        )
    }
    fn hit(&self, t: Rect, x: f32, s: &RangeBarStyle) -> Part {
        let (a, b) = self.ordered(self.value.get_untracked());
        let left = t.x() + self.spec.fraction(a) * t.width();
        let right = t.x() + self.spec.fraction(b) * t.width();
        if x > left + s.hit && x < right - s.hit {
            Part::Band
        } else if x < (left + right) * 0.5 || (left == right && x == left && b == self.spec.max) {
            Part::Low
        } else {
            Part::High
        }
    }
    fn adjust(&self, part: Part, v: f64) {
        let (a, b) = self.ordered(self.value.get_untracked());
        let pair = if part == Part::Low {
            (v.min(b), b)
        } else {
            (a, v.max(a))
        };
        self.value.set_if_changed(pair);
    }
    fn move_to(&mut self, t: Rect, x: f32) {
        let Some(drag) = &mut self.drag else { return };
        if t.width() <= 0. {
            return;
        }
        let delta = f64::from((x - drag.anchor) / t.width()) * (self.spec.max - self.spec.min);
        if let Some(v) = drag.grabbed {
            // Resolve coincident handles by the first direction of travel.
            if drag.initial.0 == drag.initial.1
                && self.value.get_untracked() == drag.initial
                && delta != 0.
            {
                drag.part = if delta < 0. { Part::Low } else { Part::High };
                self.active = drag.part;
            }
            let part = drag.part;
            self.adjust(
                part,
                if delta == 0. {
                    v
                } else {
                    self.spec.snap(v + delta)
                },
            );
        } else if drag.part == Part::Band {
            let initial = drag.initial;
            let (a, b) = self.ordered(initial);
            let step = self.spec.step;
            let delta = if step > 0. {
                (delta / step).round() * step
            } else {
                delta
            };
            let delta = delta.clamp(self.spec.min - a, self.spec.max - b);
            self.value
                .set_if_changed((self.spec.clamp(a + delta), self.spec.clamp(b + delta)));
        } else {
            let part = drag.part;
            self.adjust(part, self.spec.at((x - t.x()) / t.width()));
        }
    }
    fn cancel(&mut self, cx: &mut EventCx<'_>) {
        if let Some(d) = self.drag.take() {
            self.value.set_if_changed(d.initial);
            cx.request_paint();
        }
    }
}
impl Widget for RangeBar {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let s = RangeBarStyle::resolve(&cx.styles(), Default::default());
        SizeHint::new(
            Extent::expanding(s.halo_radius * 2., s.width),
            Extent::fixed(s.height),
        )
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let disabled = self.disabled.get();
        if disabled {
            self.drag = None;
            self.hover = None;
        }
        let state = interaction(cx, disabled, false);
        let styles = cx.styles();
        let s = RangeBarStyle::resolve(&styles, state);
        let (hover, press) = self.tweens.update(cx, &styles, state);
        let r = cx.rect();
        let t = Self::track(r, &s);
        let pair = self.ordered(self.value.get());
        let a = t.x() + t.width() * self.spec.fraction(pair.0);
        let b = t.x() + t.width() * self.spec.fraction(pair.1);
        let top = Rect::new(r.x(), r.y(), r.max.x, t.center().y - s.halo_radius);
        let label = self.label.get();
        let value = self
            .numbers
            .get_elided(cx.fonts(), &self.text(pair), &s.row.text, t.width());
        let x = t.max.x - value.size().width;
        let title = self.title.get_elided(
            cx.fonts(),
            &label,
            &s.row.text,
            (x - t.x() - s.row.label_inset).max(0.),
        );
        let list = cx.list();
        list.push_clip(r);
        list.text(text_origin(top, &title, t.x()), &title, s.row.label_color);
        list.text(text_origin(top, &value, x), &value, s.row.value_color);
        list.fill_rounded_rect(t, s.stroke * 0.5, s.track);
        list.fill_rounded_rect(
            Rect::from_xywh(a, t.y(), b - a, t.height()),
            s.stroke * 0.5,
            s.accent,
        );
        let hovered = self.drag.as_ref().map(|d| d.part).or(self.hover);
        for (part, x) in [(Part::Low, a), (Part::High, b)] {
            let circle = |radius: f32| {
                Rect::from_xywh(x - radius, t.center().y - radius, 2. * radius, 2. * radius)
            };
            let focused = state.focused && self.active == part;
            if !disabled && (focused || hovered == Some(part) || hovered == Some(Part::Band)) {
                let amount = if focused { 1. } else { hover.max(press) };
                let radius = s.radius + (s.halo_radius - s.radius) * amount;
                list.fill_rounded_rect(circle(radius), radius, s.halo);
            }
            list.rounded_rect(
                circle(s.radius),
                s.radius,
                if focused { s.accent } else { s.knob },
                Some(Border::new(s.stroke, s.accent)),
            );
        }
        list.pop_clip();
    }
    fn event(&mut self, cx: &mut EventCx<'_>, e: &Event) -> Propagation {
        if !self.accepts_focus() {
            self.drag = None;
            self.hover = None;
            return Propagation::Continue;
        }
        let s = RangeBarStyle::resolve(&cx.styles(), Default::default());
        let t = Self::track(cx.rect(), &s);
        match e {
            Event::PointerMove { position } => {
                let part = self
                    .drag
                    .as_ref()
                    .map(|d| d.part)
                    .unwrap_or_else(|| self.hit(t, position.x, &s));
                cx.set_cursor(if part == Part::Band {
                    CursorIcon::Move
                } else {
                    CursorIcon::ResizeHorizontal
                });
                if self.hover != Some(part) {
                    self.hover = Some(part);
                    cx.request_paint();
                }
                self.move_to(t, position.x);
            }
            Event::PointerDown {
                position,
                button: PointerButton::Primary,
                ..
            } => {
                let part = self.hit(t, position.x, &s);
                if part != Part::Band {
                    self.active = part;
                }
                let initial = self.value.get_untracked();
                let (a, b) = self.ordered(initial);
                let v = if part == Part::Low { a } else { b };
                let handle = t.x() + self.spec.fraction(v) * t.width();
                self.drag = Some(Drag {
                    initial,
                    grabbed: (part != Part::Band && (position.x - handle).abs() <= s.radius)
                        .then_some(v),
                    anchor: position.x,
                    part,
                });
                self.move_to(t, position.x);
                cx.request_paint();
            }
            Event::PointerUp {
                button: PointerButton::Primary,
                ..
            } => {
                self.drag = None;
                cx.request_paint();
            }
            Event::PointerLeave => {
                self.hover = None;
                cx.request_paint();
            }
            Event::FocusOut | Event::WindowFocusLost => {
                self.cancel(cx);
                return Propagation::Continue;
            }
            Event::Key(k) if k.pressed => {
                if k.key.is(NamedKey::Escape) && self.drag.is_some() {
                    self.cancel(cx);
                } else if k.key.is(NamedKey::Space) {
                    if !k.repeat {
                        self.active = if self.active == Part::Low {
                            Part::High
                        } else {
                            Part::Low
                        };
                        cx.request_paint();
                    }
                } else {
                    let (a, b) = self.ordered(self.value.get_untracked());
                    let v = if self.active == Part::Low { a } else { b };
                    let Some(next) = self.spec.key(k, v) else {
                        return Propagation::Continue;
                    };
                    self.adjust(self.active, next);
                }
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }
    fn accepts_focus(&self) -> bool {
        !self.disabled.get_untracked()
    }
    fn access_state(&self) -> AccessState {
        AccessState {
            disabled: self.disabled.get_untracked(),
            ..AccessState::default()
        }
    }

    fn role(&self) -> Role {
        Role::Slider
    }
    fn label(&self) -> Option<String> {
        Some(self.label.get_untracked())
    }
    fn value(&self) -> Option<String> {
        Some(self.text(self.ordered(self.value.get_untracked())))
    }
}
