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
use astra_ui::{Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget};

use crate::common::{Prop, StateTweens, TextCache, interaction, paint_frame, text_origin};

/// A labelled slider over a numeric range.
///
/// - Pressing sets the value under the pointer; dragging follows it, even outside the
///   row. Escape during a drag restores the value from before the press.
/// - With focus: arrows step by [`step`](Self::step), ten times with Shift held and, on
///   a slider without a step, a tenth with Alt; Page Up and Page Down by a tenth of the range; Home and End go to
///   the ends.
/// - Values snap to the step when one is set, and are shown with
///   [`precision`](Self::precision) decimals.
#[derive(Debug)]
pub struct Slider {
    label: Prop<String>,
    value: Signal<f64>,
    min: f64,
    max: f64,
    step: f64,
    precision: usize,
    disabled: Prop<bool>,
    drag_start: Option<f64>,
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
        let (min, max) = (*range.start(), *range.end());
        let (min, max) = if min <= max { (min, max) } else { (max, min) };
        Self {
            label: label.into(),
            value,
            min,
            max,
            step: 0.0,
            precision: 2,
            disabled: Prop::Fixed(false),
            drag_start: None,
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
        self.step = if step.is_finite() { step.abs() } else { 0.0 };
        self
    }

    /// Shows the value with `decimals` digits after the point. The default is 2.
    #[must_use]
    pub fn precision(mut self, decimals: usize) -> Self {
        self.precision = decimals;
        self
    }

    /// Disables the slider while `disabled` is true.
    #[must_use]
    pub fn disabled(mut self, disabled: impl Into<Prop<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    fn fraction(&self, value: f64) -> f32 {
        if self.max > self.min {
            (((value - self.min) / (self.max - self.min)).clamp(0.0, 1.0)) as f32
        } else {
            0.0
        }
    }

    fn snap(&self, value: f64) -> f64 {
        let v = if value.is_nan() { self.min } else { value };
        let v = if self.step > 0.0 {
            self.min + ((v - self.min) / self.step).round() * self.step
        } else {
            v
        };
        v.clamp(self.min, self.max)
    }

    fn key_step(&self) -> f64 {
        if self.step > 0.0 {
            self.step
        } else {
            (self.max - self.min) / 100.0
        }
    }

    fn set(&self, value: f64) {
        self.value.set_if_changed(self.snap(value));
    }

    fn set_from_x(&self, cx: &EventCx<'_>, x: f32) {
        let rect = cx.rect();
        let width = (rect.width() - 2.0).max(1.0);
        let t = f64::from(((x - rect.min.x - 1.0) / width).clamp(0.0, 1.0));
        self.set(self.min + t * (self.max - self.min));
    }

    fn format(&self, value: f64) -> String {
        format!("{value:.*}", self.precision)
    }
}

impl Widget for Slider {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let style = SliderStyle::resolve(&cx.styles(), Default::default());
        let label = self.label.get();
        let label_w = self
            .label_cache
            .get(cx.fonts(), &label, &style.text)
            .size()
            .width;
        let sample = self.format(self.max.abs().max(self.min.abs()));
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
        let state = interaction(cx, self.disabled.get(), false);
        let styles = cx.styles();
        let mut style = SliderStyle::resolve(&styles, state);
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
        let value = self.value.get();
        let rect = cx.rect();
        paint_frame(cx.list(), rect, &style.frame);
        let fraction = self.fraction(value);
        let mut fill_rect = None;
        if fraction > 0.0 {
            // Inside the outline, with no minimum width beyond one pixel.
            let b = style.frame.border_width;
            let inner = rect.inflate(-b, -b);
            let width = (inner.width() * fraction).round().max(1.0);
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
        let text = self.format(value);
        let value_layout = self.value_cache.get(cx.fonts(), &text, &style.text);
        let value_x = rect.max.x - style.value_inset - value_layout.size().width;
        let label = self.label.get();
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
        if self.disabled.get_untracked() {
            self.drag_start = None;
            return Propagation::Continue;
        }
        match event {
            Event::PointerMove { position } => {
                cx.set_cursor(CursorIcon::ResizeHorizontal);
                if self.drag_start.is_some() {
                    self.set_from_x(cx, position.x);
                }
                Propagation::Stop
            }
            Event::PointerDown {
                button: PointerButton::Primary,
                position,
                ..
            } => {
                self.drag_start = Some(self.value.get_untracked());
                self.set_from_x(cx, position.x);
                Propagation::Stop
            }
            Event::PointerUp {
                button: PointerButton::Primary,
                ..
            } => {
                self.drag_start = None;
                Propagation::Stop
            }
            Event::Key(k) if k.pressed => {
                let value = self.value.get_untracked();
                let mut step = self.key_step();
                if k.modifiers.shift {
                    step *= 10.0;
                } else if k.modifiers.alt {
                    step /= 10.0;
                }
                let page = (self.max - self.min) / 10.0;
                let target = match &k.key {
                    key if key.is(NamedKey::ArrowRight) || key.is(NamedKey::ArrowUp) => {
                        value + step
                    }
                    key if key.is(NamedKey::ArrowLeft) || key.is(NamedKey::ArrowDown) => {
                        value - step
                    }
                    key if key.is(NamedKey::PageUp) => value + page,
                    key if key.is(NamedKey::PageDown) => value - page,
                    key if key.is(NamedKey::Home) => self.min,
                    key if key.is(NamedKey::End) => self.max,
                    key if key.is(NamedKey::Escape) => match self.drag_start.take() {
                        Some(start) => start,
                        None => return Propagation::Continue,
                    },
                    _ => return Propagation::Continue,
                };
                self.set(target);
                Propagation::Stop
            }
            _ => Propagation::Continue,
        }
    }

    fn accepts_focus(&self) -> bool {
        !self.disabled.get_untracked()
    }

    fn role(&self) -> Role {
        Role::Slider
    }

    fn label(&self) -> Option<String> {
        Some(self.label.get_untracked())
    }

    fn value(&self) -> Option<String> {
        Some(self.format(self.value.get_untracked()))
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
