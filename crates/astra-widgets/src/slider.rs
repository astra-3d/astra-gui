//! Slider row: the reference's parameter slider, a field-like box whose fill shows the
//! value, with the label at the left and the number at the right.

use std::ops::RangeInclusive;
use std::sync::Arc;

use astra_core::{CursorIcon, NamedKey, Point, PointerButton, Rect};
use astra_layout::{Extent, SizeHint};
use astra_reactive::Signal;
use astra_render::DisplayList;
use astra_style::SliderStyle;
use astra_text::TextLayout;
use astra_ui::{AccessState, Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget};

use crate::common::{Prop, StateTweens, TextCache, interaction, paint_frame, text_origin};
use crate::number::NumberField;

/// A labelled slider over a numeric range. Double-click, press Enter or F2,
/// or start typing a number to edit the value directly.
///
/// - Pressing sets the value under the pointer; dragging follows it, even outside the
///   row. Escape during a drag restores the value from before the press.
/// - With focus: arrows step by [`step`](Self::step), ten times with Shift held and, on
///   a slider without a step, a tenth with Alt; Page Up and Page Down by a tenth of the range; Home and End go to
///   the ends.
/// - In a look that underlines the value instead of filling the row, dragging moves the
///   value from where it is, ten times finer with Shift held, and a click edits it.
/// - Values snap to the step when one is set, and are shown with
///   [`precision`](Self::precision) decimals.
#[derive(Debug)]
pub struct Slider {
    field: NumberField,
    drag_start: Option<f64>,
    last_press: Option<f64>,
    /// Where a drag that moves the value from where it is began, and whether it moved.
    scrub: Option<(f32, bool)>,
    label_cache: TextCache,
    value_cache: TextCache,
    sample_cache: TextCache,
    tweens: StateTweens,
}

impl Slider {
    /// A slider labelled `label` that edits `value` within `range`.
    pub fn new(
        label: impl Into<Prop<String>>,
        value: Signal<f64>,
        range: RangeInclusive<f64>,
    ) -> Self {
        Self {
            field: NumberField::new(label, value, range),
            drag_start: None,
            last_press: None,
            scrub: None,
            label_cache: TextCache::default(),
            value_cache: TextCache::default(),
            sample_cache: TextCache::default(),
            tweens: StateTweens::default(),
        }
    }

    /// Snaps values to multiples of `step` from the minimum. Zero, the default, means
    /// continuous; arrow keys then move by a hundredth of the range.
    #[must_use]
    pub fn step(mut self, step: f64) -> Self {
        self.field.spec.set_step(step);
        self
    }

    /// Shows the value with `decimals` digits after the point. The default is 2.
    #[must_use]
    pub fn precision(mut self, decimals: usize) -> Self {
        self.field.spec.precision = decimals;
        self
    }
    /// Show only the number, at the left, for a label that stands outside the slider. The
    /// label remains the slider's accessible name.
    #[must_use]
    pub fn unlabelled(mut self) -> Self {
        self.field = self.field.unlabelled();
        self
    }
    /// Text after the number, such as `°` or ` km`.
    #[must_use]
    pub fn unit(mut self, unit: &'static str) -> Self {
        self.field.spec.unit = unit;
        self
    }

    /// Disables the slider while `disabled` is true.
    #[must_use]
    pub fn disabled(mut self, disabled: impl Into<Prop<bool>>) -> Self {
        self.field.disabled = disabled.into();
        self
    }

    /// Show a spinner and block adjustment while the value loads.
    #[must_use]
    pub fn loading(mut self, loading: impl Into<Prop<bool>>) -> Self {
        self.field.loading = loading.into();
        self
    }
    /// A drag from the value as it was, over the field's width for the whole range and a
    /// tenth as fast with Shift held.
    fn scrub_to(&mut self, cx: &EventCx<'_>, x: f32) {
        /// Movement below this is an unsteady click.
        const SLACK: f32 = 3.;
        let (Some((from, moved)), Some(start)) = (&mut self.scrub, self.drag_start) else {
            return;
        };
        *moved |= (x - *from).abs() >= SLACK;
        if *moved {
            let spec = &self.field.spec;
            let slow = if cx.modifiers().shift { 0.1 } else { 1. };
            let by = f64::from((x - *from) / cx.rect().width().max(1.)) * slow;
            let to = start + by * (spec.max - spec.min);
            self.field.value.set_if_changed(spec.snap(to));
        }
    }
    /// The value as a line along the bottom, the number at the left.
    fn paint_underlined(
        &mut self,
        cx: &mut PaintCx<'_>,
        style: &SliderStyle,
        line: astra_style::Underline,
    ) {
        let rect = cx.rect();
        let value = self.field.value.get();
        paint_frame(cx.list(), rect, &style.frame);
        let (across, up) = line.inset;
        let length = (rect.width() - 2. * across) * self.field.spec.fraction(value);
        if length > 0. {
            cx.list().fill_rounded_rect(
                Rect::from_xywh(
                    rect.x() + across,
                    rect.max.y - up - line.width,
                    length.round().max(line.width),
                    line.width,
                ),
                style.fill_radius,
                line.color,
            );
        }
        let c = Point::new(rect.max.x - line.arrow * 0.75, rect.center().y);
        let half = line.arrow / 2.;
        let arrow = Rect::new(c.x - half, c.y - half, c.x + half, c.y + half);
        crate::Icon::CHEVRON_RIGHT.paint(cx.list(), arrow, style.label_color);
        let text = self.field.spec.display(value);
        let number = self.value_cache.get(cx.fonts(), &text, &style.text);
        let mut left = rect.x() + style.value_inset;
        cx.list().push_clip(rect);
        if !self.field.unlabelled {
            let label = self.field.label.get();
            let right = arrow.x() - 2. - number.size().width;
            let room = right - left - style.label_inset;
            let label = (self.label_cache).get_elided(cx.fonts(), &label, &style.text, room);
            let origin = text_origin(rect, &label, left);
            cx.list().text(origin, &label, style.label_color);
            left = right;
        }
        let origin = text_origin(rect, &number, left);
        cx.list().text(origin, &number, style.value_color);
        cx.list().pop_clip();
    }
    fn set_from_x(&self, cx: &EventCx<'_>, x: f32) {
        let border = cx.styles().theme.metrics.border_width;
        let track = cx.rect().inflate(-border, -border);
        let t = (x - track.x()) / track.width().max(f32::EPSILON);
        self.field.value.set_if_changed(self.field.spec.at(t));
    }
}

impl Widget for Slider {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let style = SliderStyle::resolve(&cx.styles(), Default::default());
        let label_w = if self.field.unlabelled {
            0.
        } else {
            let label = self.field.label.get();
            let layout = self.label_cache.get(cx.fonts(), &label, &style.text);
            layout.size().width
        };
        let sample = self
            .field
            .spec
            .display(self.field.spec.max.abs().max(self.field.spec.min.abs()));
        let value_w = self
            .sample_cache
            .get(cx.fonts(), &sample, &style.text)
            .size()
            .width;
        let preferred = (style.label_inset + label_w + style.value_inset * 2.0 + value_w).ceil();
        SizeHint::new(
            Extent::expanding(style.label_inset + style.value_inset, preferred),
            Extent::fixed(style.height),
        )
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        if self.field.editing() || self.field.loading.get() {
            self.field.paint(cx);
            return;
        }
        let state = interaction(cx, self.field.disabled.get(), false);
        let styles = cx.styles();
        let mut style = SliderStyle::resolve(&styles, state);
        if let Some(line) = style.underline {
            return self.paint_underlined(cx, &style, line);
        }
        let (hover, press) = self.tweens.update(cx, &styles, state);
        let rest = SliderStyle::resolve(
            &styles,
            astra_style::Interaction {
                hovered: false,
                pressed: false,
                ..state
            },
        );
        let active = SliderStyle::resolve(
            &styles,
            astra_style::Interaction {
                hovered: true,
                ..state
            },
        );
        let handled = hover.max(press);
        style.fill = rest.fill.mix(active.fill, handled);
        style.marker_inset =
            rest.marker_inset + (active.marker_inset - rest.marker_inset) * handled;
        let value = self.field.value.get();
        let rect = cx.rect();
        paint_frame(cx.list(), rect, &style.frame);
        let fraction = self.field.spec.fraction(value);
        let mut fill_rect = None;
        if fraction > 0.0 {
            let b = style.frame.border_width;
            let inner = rect.inflate(-b, -b);
            let width = (inner.width() * fraction)
                .round()
                .max(style.min_fill)
                .min(inner.width());
            let fill = Rect::from_xywh(inner.min.x, inner.min.y, width, inner.height());
            // The fill's end is nearly square; the box's own corners round its start.
            let rounder = style.frame.radius - b > style.fill_radius + 1.0;
            if rounder {
                cx.list().push_rounded_clip(inner, style.frame.radius - b);
            }
            cx.list()
                .fill_rounded_rect(fill, style.fill_radius, style.fill);
            if rounder {
                cx.list().pop_clip();
            }
            fill_rect = Some(fill);
        }
        let text = self.field.spec.display(value);
        let value_layout = self.value_cache.get(cx.fonts(), &text, &style.text);
        let value_x = rect.max.x - style.value_inset - value_layout.size().width;
        let label = self.field.label.get();
        let label_x = rect.min.x + style.label_inset;
        let label = self.label_cache.get_elided(
            cx.fonts(),
            &label,
            &style.text,
            value_x - label_x - style.label_inset / 2.0,
        );
        let label_origin = text_origin(rect, &label, rect.min.x + style.label_inset);
        let value_origin = text_origin(rect, &value_layout, value_x);
        if style.marker.a > 0.0 {
            let texts = [(label_origin, &label), (value_origin, &value_layout)];
            paint_marker(cx.list(), rect, &style, fraction, &texts);
        }
        // Where the text crosses the fill and needs another colour there, each part is
        // drawn once, clipped to its side of the fill's edge.
        let split = fill_rect.filter(|_| {
            style.on_fill_color != style.label_color && style.on_fill_color != style.value_color
        });
        let mut parts = vec![(rect, style.label_color, style.value_color)];
        if let Some(fill) = split {
            let right = Rect::new(fill.max.x, rect.min.y, rect.max.x, rect.max.y);
            let left = Rect::new(rect.min.x, rect.min.y, fill.max.x, rect.max.y);
            parts = vec![
                (left, style.on_fill_color, style.on_fill_color),
                (right, style.label_color, style.value_color),
            ];
        }
        for (clip, label_color, value_color) in parts {
            cx.list().push_clip(clip.intersect(rect));
            cx.list().text(label_origin, &label, label_color);
            cx.list().text(value_origin, &value_layout, value_color);
            cx.list().pop_clip();
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        if !self.accepts_focus() || self.field.editing() {
            self.drag_start = None;
            self.last_press = None;
            return self.field.event(cx, event);
        }
        match event {
            Event::PointerMove { position } => {
                cx.set_cursor(CursorIcon::ResizeHorizontal);
                if self.scrub.is_some() {
                    self.scrub_to(cx, position.x);
                } else if self.drag_start.is_some() {
                    self.set_from_x(cx, position.x);
                }
                Propagation::Stop
            }
            Event::PointerDown {
                button: PointerButton::Primary,
                position,
                clicks,
            } => {
                if *clicks == 2
                    && let Some(original) = self.last_press.take()
                {
                    self.field.value.set_if_changed(original);
                    self.drag_start = None;
                    self.field.begin(cx);
                    return Propagation::Stop;
                }
                self.drag_start = Some(self.field.value.get_untracked());
                self.last_press = self.drag_start;
                let style = SliderStyle::resolve(&cx.styles(), Default::default());
                if style.underline.is_some() {
                    self.scrub = Some((position.x, false));
                    return Propagation::Stop;
                }
                self.set_from_x(cx, position.x);
                Propagation::Stop
            }
            Event::PointerUp {
                button: PointerButton::Primary,
                ..
            } => {
                self.drag_start = None;
                if let Some((_, false)) = self.scrub.take() {
                    self.last_press = None;
                    self.field.begin(cx);
                }
                Propagation::Stop
            }
            Event::FocusOut | Event::WindowFocusLost => {
                if let Some(start) = self.drag_start.take() {
                    self.field.value.set_if_changed(start);
                }
                self.last_press = None;
                self.scrub = None;
                Propagation::Continue
            }
            Event::Key(k) if k.pressed => {
                self.last_press = None;
                if k.key.is(NamedKey::Escape)
                    && let Some(v) = self.drag_start.take()
                {
                    self.field.value.set_if_changed(v);
                    self.scrub = None;
                } else if self.drag_start.is_none()
                    && (k.key.is(NamedKey::Enter)
                        || k.key.is(NamedKey::F2)
                        || NumberField::starts_input(k))
                {
                    return self.field.event(cx, event);
                } else if let Some(v) = self.field.spec.key(k, self.field.value.get_untracked()) {
                    self.field.value.set_if_changed(v);
                } else {
                    return Propagation::Continue;
                }
                Propagation::Stop
            }
            Event::SetValue(_) => self.field.event(cx, event),
            _ => Propagation::Continue,
        }
    }
    fn accepts_focus(&self) -> bool {
        self.field.accepts_focus()
    }
    fn access_state(&self) -> AccessState {
        self.field.access_state()
    }

    fn role(&self) -> Role {
        Role::Slider
    }
    fn label(&self) -> Option<String> {
        self.field.label()
    }
    fn value(&self) -> Option<String> {
        self.field.value()
    }
}

/// The line at the fill's end. Where it would cross the label or the value it parts, so
/// that only its ends show above and below the text.
fn paint_marker(
    list: &mut DisplayList,
    rect: Rect,
    style: &SliderStyle,
    fraction: f32,
    texts: &[(Point, &Arc<TextLayout>)],
) {
    /// Clear space between the marker and the corners or the text.
    const CLEAR: f32 = 3.0;
    let w = style.marker_width;
    let track = rect.inflate(-style.frame.border_width, -style.frame.border_width);
    let end = track.min.x + (track.width() * fraction).round();
    let first = track.min.x + CLEAR;
    let x = (end - w).clamp(first, (track.max.x - CLEAR - w).max(first));
    let (top, bottom) = (
        rect.min.y + style.marker_inset,
        rect.max.y - style.marker_inset,
    );
    let mut bar = |y0: f32, y1: f32| {
        let bar = Rect::new(x, y0, x + w, y1);
        list.fill_rounded_rect(bar, w / 2.0, style.marker);
    };
    let crosses = texts.iter().any(|(origin, layout)| {
        x + w > origin.x - CLEAR && x < origin.x + layout.size().width + CLEAR
    });
    if crosses {
        let tick = (rect.height() * 0.16).round();
        bar(track.min.y, track.min.y + tick);
        bar(track.max.y - tick, track.max.y);
    } else {
        bar(top, bottom);
    }
}
