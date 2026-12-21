//! Shared numeric domain, keyboard increments and inline editing for the inspector.
use crate::{
    Prop, TextField,
    common::{StateTweens, TextCache, blended_frame, interaction, paint_frame, text_origin},
};
use astra_core::{CursorIcon, Key, NamedKey, Point, PointerButton, Rect};
use astra_layout::{Extent, SizeHint};
use astra_reactive::{Scope, Signal, signal};
use astra_render::Border;
use astra_style::{NumberFieldStyle, SpinnerStyle};
use astra_ui::{
    AccessRange, AccessState, Event, EventCx, KeyEvent, MeasureCx, PaintCx, Propagation, Role,
    Widget,
};
use std::ops::RangeInclusive;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Numeric {
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub precision: usize,
    /// Shown after the number, but not part of what the user types.
    pub unit: &'static str,
}
impl Numeric {
    pub fn new(range: RangeInclusive<f64>) -> Self {
        let (a, b) = range.into_inner();
        let (min, max) = if a.is_finite() && b.is_finite() && (a - b).is_finite() {
            (a.min(b), a.max(b))
        } else {
            (0., 0.)
        };
        Self {
            min,
            max,
            step: 0.,
            precision: 2,
            unit: "",
        }
    }
    pub fn set_step(&mut self, step: f64) {
        self.step = if step.is_finite() { step.abs() } else { 0. };
    }
    pub fn format(self, v: f64) -> String {
        format!("{v:.*}", self.precision.min(15))
    }
    pub fn display(self, v: f64) -> String {
        self.format(v) + self.unit
    }
    pub fn clamp(self, v: f64) -> f64 {
        if v.is_nan() {
            self.min
        } else {
            v.clamp(self.min, self.max)
        }
    }
    pub fn snap(self, v: f64) -> f64 {
        let v = self.clamp(v);
        if self.step == 0. || v == self.min || v == self.max {
            return v;
        }
        let steps = (v - self.min) / self.step;
        if !steps.is_finite() {
            return v;
        }
        self.clamp(steps.round().mul_add(self.step, self.min))
    }
    pub fn fraction(self, value: f64) -> f32 {
        if self.max == self.min {
            0.
        } else {
            ((self.clamp(value) - self.min) / (self.max - self.min)) as f32
        }
    }
    pub fn at(self, t: f32) -> f64 {
        self.snap(self.min + f64::from(t.clamp(0., 1.)) * (self.max - self.min))
    }
    pub fn key(self, k: &KeyEvent, value: f64) -> Option<f64> {
        let span = self.max - self.min;
        let mut step = if self.step > 0. {
            self.step
        } else {
            span / 100.
        };
        if k.modifiers.shift {
            step *= 10.;
        } else if k.modifiers.alt && self.step == 0. {
            step /= 10.;
        }
        let page = (span / 10.).max(self.step);
        let v = self.clamp(value);
        let target = match k.key {
            Key::Named(NamedKey::ArrowUp | NamedKey::ArrowRight) => v + step,
            Key::Named(NamedKey::ArrowDown | NamedKey::ArrowLeft) => v - step,
            Key::Named(NamedKey::PageUp) => v + page,
            Key::Named(NamedKey::PageDown) => v - page,
            Key::Named(NamedKey::Home) => self.min,
            Key::Named(NamedKey::End) => self.max,
            _ => return None,
        };
        Some(self.snap(target))
    }
}

/// The finite number `text` stands for, with a point or a comma before its decimals.
fn parse(text: &str) -> Option<f64> {
    text.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
}

#[derive(Debug)]
struct Draft {
    scope: Scope,
    field: TextField,
    text: Signal<String>,
    original: f64,
    initial: String,
    invalid: bool,
}
impl Drop for Draft {
    fn drop(&mut self) {
        self.scope.dispose();
    }
}
impl Draft {
    fn parse(&self) -> Option<f64> {
        self.text.with(|text| {
            if text == &self.initial {
                return Some(self.original);
            }
            parse(text)
        })
    }
}

/// A bounded numeric input. Focus selects the displayed value. Enter or leaving
/// the field commits a finite number, Escape restores the previous value.
/// Both a decimal point and a decimal comma are accepted.
#[derive(Debug)]
pub struct NumberField {
    pub(crate) value: Signal<f64>,
    pub(crate) label: Prop<String>,
    pub(crate) spec: Numeric,
    pub(crate) disabled: Prop<bool>,
    pub(crate) loading: Prop<bool>,
    steppers: bool,
    pub(crate) unlabelled: bool,
    draft: Option<Box<Draft>>,
    cache: TextCache,
    caption: TextCache,
    tweens: StateTweens,
}
impl NumberField {
    /// A named field editing an application-owned value within the given bounds.
    pub fn new(
        label: impl Into<Prop<String>>,
        value: Signal<f64>,
        range: RangeInclusive<f64>,
    ) -> Self {
        Self {
            label: label.into(),
            value,
            spec: Numeric::new(range),
            disabled: false.into(),
            loading: false.into(),
            steppers: false,
            unlabelled: false,
            draft: None,
            cache: TextCache::default(),
            caption: TextCache::default(),
            tweens: StateTweens::default(),
        }
    }
    /// Snap to multiples from the lower bound. Zero enables continuous values.
    #[must_use]
    pub fn step(mut self, step: f64) -> Self {
        self.spec.set_step(step);
        self
    }
    /// Decimal places to display, up to fifteen. This does not round the stored value.
    #[must_use]
    pub fn precision(mut self, decimals: usize) -> Self {
        self.spec.precision = decimals;
        self
    }
    /// Text after the number, such as `°` or ` km`.
    #[must_use]
    pub fn unit(mut self, unit: &'static str) -> Self {
        self.spec.unit = unit;
        self
    }
    /// Show only the number, at the left, for a label that stands outside the field. The
    /// label remains the field's accessible name.
    #[must_use]
    pub fn unlabelled(mut self) -> Self {
        self.unlabelled = true;
        self
    }
    /// Add a button at each end that moves the value one step down or up.
    #[must_use]
    pub fn steppers(mut self) -> Self {
        self.steppers = true;
        self
    }
    /// The buttons at the ends, if there is room for them.
    fn step_buttons(&self, r: Rect, height: f32) -> Option<[Rect; 2]> {
        let side = (height * 0.8).round();
        (self.steppers && r.width() > 4. * side).then(|| {
            [
                Rect::new(r.x(), r.y(), r.x() + side, r.max.y),
                Rect::new(r.max.x - side, r.y(), r.max.x, r.max.y),
            ]
        })
    }
    /// Omit this field from focus traversal and ignore input.
    #[must_use]
    pub fn disabled(mut self, disabled: impl Into<Prop<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }
    /// Show a spinner and block input while busy.
    #[must_use]
    pub fn loading(mut self, loading: impl Into<Prop<bool>>) -> Self {
        self.loading = loading.into();
        self
    }
    /// Which way the step button at `position` goes.
    fn button_at(&self, cx: &EventCx<'_>, position: Point) -> Option<f64> {
        let height = NumberFieldStyle::resolve(&cx.styles(), Default::default())
            .row
            .height;
        let [down, up] = self.step_buttons(cx.rect(), height)?;
        if down.contains(position) {
            Some(-1.)
        } else {
            up.contains(position).then_some(1.)
        }
    }
    pub(crate) fn editing(&self) -> bool {
        self.draft.is_some()
    }
    pub(crate) fn begin(&mut self, cx: &mut EventCx<'_>) {
        let original = self.value.get_untracked();
        let initial = self.spec.format(original);
        let scope = Scope::new();
        let text = scope.run(|| signal(initial.clone()));
        let field = TextField::new(text);
        let mut field = if self.unlabelled {
            field.named(self.label.clone())
        } else {
            field.numeric(self.label.clone())
        };
        field.event(cx, &Event::FocusIn);
        self.draft = Some(Box::new(Draft {
            scope,
            field,
            text,
            initial,
            original,
            invalid: false,
        }));
        cx.request_paint();
    }
    fn finish(&mut self, cx: &mut EventCx<'_>, commit: bool) {
        if let Some(mut draft) = self.draft.take() {
            draft.field.event(cx, &Event::FocusOut);
            cx.set_text_input(None);
            if commit
                && self.value.get_untracked().to_bits() == draft.original.to_bits()
                && let Some(v) = draft.parse()
                && draft.text.with(|s| s != &draft.initial)
            {
                self.value.set_if_changed(self.spec.snap(v));
            }
            cx.request_paint();
        }
    }
    pub(crate) fn starts_input(k: &KeyEvent) -> bool {
        !k.modifiers.command()
            && k.text.as_deref().is_some_and(|s| {
                !s.is_empty()
                    && s.chars()
                        .all(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | ','))
            })
    }
}
impl Widget for NumberField {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let s = NumberFieldStyle::resolve(&cx.styles(), Default::default());
        let label = if self.unlabelled {
            0.
        } else {
            let label = self.label.get();
            let layout = self.caption.get(cx.fonts(), &label, &s.row.text);
            layout.size().width
        };
        let width = s.row.label_inset + label + s.row.value_inset + s.number_width;
        SizeHint::new(
            Extent::expanding(s.row.value_inset * 2., width.ceil()),
            Extent::fixed(s.row.height),
        )
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let disabled = self.disabled.get();
        let loading = self.loading.get() && !disabled;
        let styles = cx.styles();
        let value = self.value.get();
        let rect = cx.rect();
        let state = interaction(cx, disabled || loading, false);
        let s = NumberFieldStyle::resolve(&styles, state);
        if let Some(draft) = &mut self.draft {
            if !disabled && !loading && value.to_bits() == draft.original.to_bits() {
                draft.field.paint(cx);
                if draft.invalid {
                    cx.list().stroke_rounded_rect(
                        rect,
                        s.row.frame.radius,
                        Border::new(s.row.frame.border_width, s.invalid),
                    );
                }
                return;
            }
            cx.request_animation();
        }
        let amounts = self.tweens.update(cx, &styles, state);
        let frame = blended_frame(
            |state| NumberFieldStyle::resolve(&styles, state).row.frame,
            state,
            amounts,
        );
        paint_frame(cx.list(), rect, &frame);
        let row = s.row;
        let buttons = self.step_buttons(rect, row.height);
        let mut inner = rect;
        if let Some([down, up]) = buttons {
            inner = Rect::new(down.max.x, rect.y(), up.x(), rect.max.y);
            let line = row.frame.border_width;
            for (button, side, edge) in [(down, -1., down.max.x - line), (up, 1., up.x())] {
                cx.list().fill_rect(
                    Rect::new(edge, rect.y() + line, edge + line, rect.max.y - line),
                    frame.border,
                );
                let c = button.center();
                if let Some(size) = s.chevrons {
                    let icon = if side < 0. {
                        crate::Icon::CHEVRON_LEFT
                    } else {
                        crate::Icon::CHEVRON_RIGHT
                    };
                    let area = Rect::from_xywh(c.x - size / 2., c.y - size / 2., size, size);
                    icon.paint(cx.list(), area, row.label_color);
                    continue;
                }
                let (w, h) = (row.text.size * 0.36, row.text.size * 0.33);
                let points = [
                    Point::new(c.x + side * w, c.y),
                    Point::new(c.x - side * w, c.y - h),
                    Point::new(c.x - side * w, c.y + h),
                    Point::new(c.x + side * w, c.y),
                ];
                cx.list()
                    .polyline(&points, line, row.label_color.with_alpha(0.8));
            }
        }
        let mut right = inner.max.x - row.value_inset;
        if loading {
            let spin = SpinnerStyle::resolve(&styles);
            let area = Rect::from_xywh(
                right - spin.diameter,
                rect.y(),
                spin.diameter,
                rect.height(),
            );
            crate::spinner::paint(cx, area.intersect(rect), spin, spin.color);
            right -= spin.diameter + spin.gap;
        }
        let x = inner.x() + row.label_inset;
        let number = self.cache.get_elided(
            cx.fonts(),
            &self.spec.display(value),
            &row.text,
            (right - x).max(0.),
        );
        if self.unlabelled {
            let origin = text_origin(rect, &number, x);
            cx.list().push_clip(rect);
            cx.list().text(origin, &number, row.value_color);
            cx.list().pop_clip();
            return;
        }
        let start = right - number.size().width;
        let label = self.caption.get_elided(
            cx.fonts(),
            &self.label.get(),
            &row.text,
            (start - x - row.label_inset).max(0.),
        );
        cx.list().push_clip(rect);
        cx.list()
            .text(text_origin(rect, &label, x), &label, row.label_color);
        cx.list()
            .text(text_origin(rect, &number, start), &number, row.value_color);
        cx.list().pop_clip();
    }
    fn event(&mut self, cx: &mut EventCx<'_>, e: &Event) -> Propagation {
        if !self.accepts_focus() {
            self.finish(cx, false);
            if cx.has_focus() {
                cx.release_focus();
            }
            return Propagation::Continue;
        }
        if self
            .draft
            .as_ref()
            .is_some_and(|d| d.original.to_bits() != self.value.get_untracked().to_bits())
        {
            self.finish(cx, false);
        }
        if self.draft.is_some() && matches!(e, Event::SetValue(_)) {
            self.finish(cx, false);
        }
        if let Some(d) = &mut self.draft {
            match e {
                Event::FocusOut if !d.field.menu_open() => {
                    self.finish(cx, true);
                    return Propagation::Continue;
                }
                Event::Key(k) if k.pressed && !d.field.composing() => {
                    if k.key.is(NamedKey::Escape) {
                        self.finish(cx, false);
                        return Propagation::Stop;
                    }
                    if k.key.is(NamedKey::Enter) {
                        if d.parse().is_some() {
                            self.finish(cx, true);
                        } else {
                            d.invalid = true;
                            d.field.event(cx, &Event::FocusIn);
                        }
                        return Propagation::Stop;
                    }
                    if matches!(
                        k.key,
                        Key::Named(
                            NamedKey::ArrowUp
                                | NamedKey::ArrowDown
                                | NamedKey::PageUp
                                | NamedKey::PageDown
                        )
                    ) {
                        let v = d.parse().unwrap_or(d.original);
                        if let Some(target) = self.spec.key(k, v) {
                            self.finish(cx, false);
                            self.value.set_if_changed(target);
                            self.begin(cx);
                        }
                        return Propagation::Stop;
                    }
                    d.invalid = false;
                }
                _ => {}
            }
            return d.field.event(cx, e);
        }
        match e {
            Event::SetValue(text) => {
                if let Some(v) = parse(text) {
                    self.value.set_if_changed(self.spec.snap(v));
                }
            }
            // A press focuses the field too; on a step button it only steps.
            Event::FocusIn if cx.is_pressed() && self.steppers => {}
            Event::FocusIn => self.begin(cx),
            Event::PointerMove { position } => {
                let over = self.button_at(cx, *position).is_some();
                cx.set_cursor(if over {
                    CursorIcon::Pointer
                } else {
                    CursorIcon::Text
                });
            }
            Event::PointerDown {
                button: PointerButton::Primary,
                position,
                ..
            } => match self.button_at(cx, *position) {
                Some(step) => {
                    let value = self.value.get_untracked() + step * self.spec.step.max(1e-9);
                    self.value.set_if_changed(self.spec.snap(value));
                }
                None => self.begin(cx),
            },
            Event::Key(k) if k.pressed && (k.key.is(NamedKey::Enter) || k.key.is(NamedKey::F2)) => {
                self.begin(cx)
            }
            Event::Key(k) if k.pressed && Self::starts_input(k) => {
                self.begin(cx);
                return self.draft.as_mut().unwrap().field.event(cx, e);
            }
            Event::Key(k) if k.pressed => {
                if let Some(v) = self.spec.key(k, self.value.get_untracked()) {
                    self.value.set_if_changed(v);
                } else {
                    return Propagation::Continue;
                }
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }
    fn accepts_focus(&self) -> bool {
        !self.disabled.get_untracked() && !self.loading.get_untracked()
    }
    fn label(&self) -> Option<String> {
        Some(self.label.get_untracked())
    }
    fn access_state(&self) -> AccessState {
        AccessState {
            disabled: self.disabled.get_untracked(),
            busy: self.loading.get_untracked(),
            range: Some(AccessRange {
                value: self.value.get_untracked(),
                min: self.spec.min,
                max: self.spec.max,
                step: self.spec.step,
            }),
            ..AccessState::default()
        }
    }

    fn role(&self) -> Role {
        Role::SpinBox
    }
    fn value(&self) -> Option<String> {
        Some(
            self.draft
                .as_ref()
                .map(|d| d.text.get_untracked())
                .unwrap_or_else(|| self.spec.format(self.value.get_untracked())),
        )
    }
}
