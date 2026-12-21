//! A bank of inspector sliders with a shared lock.
use crate::{Flex, Prop, Slider, Toggle, number::Numeric};
use astra_layout::SizeHint;
use astra_reactive::{Signal, batch, effect};
use astra_ui::{ArrangeCx, Element, EventCx, MeasureCx, Role, Widget};
use std::ops::RangeInclusive;

/// Sliders sharing one domain. Locking copies the first value to the others.
/// While locked, changing any value updates the whole bank. Simultaneous writes
/// use the first changed row in display order.
pub struct LinkedSliders {
    linked: Signal<bool>,
    label: Prop<String>,
    spec: Numeric,
    disabled: Prop<bool>,
}
impl LinkedSliders {
    /// Bind the lock and specify the common bounds.
    pub fn new(linked: Signal<bool>, range: RangeInclusive<f64>) -> Self {
        Self {
            linked,
            label: "Link values".into(),
            spec: Numeric::new(range),
            disabled: false.into(),
        }
    }
    /// Set the lock caption.
    #[must_use]
    pub fn label(mut self, label: impl Into<Prop<String>>) -> Self {
        self.label = label.into();
        self
    }
    /// Set a common snap increment.
    #[must_use]
    pub fn step(mut self, step: f64) -> Self {
        self.spec.set_step(step);
        self
    }
    /// Set the number of displayed decimals.
    #[must_use]
    pub fn precision(mut self, decimals: usize) -> Self {
        self.spec.precision = decimals;
        self
    }
    /// Disable the lock and every slider.
    #[must_use]
    pub fn disabled(mut self, disabled: impl Into<Prop<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }
    /// Build the group from labelled numeric signals.
    pub fn with<T: Into<Prop<String>>>(
        self,
        rows: impl IntoIterator<Item = (T, Signal<f64>)>,
    ) -> Element {
        let mut values = Vec::new();
        let mut items = Vec::new();
        for (label, value) in rows {
            values.push(value);
            let slider = Slider::new(label, value, self.spec.min..=self.spec.max)
                .precision(self.spec.precision)
                .step(self.spec.step)
                .disabled(self.disabled.clone());
            items.push(slider.into());
        }
        items.push(
            Toggle::new(self.linked)
                .label(self.label)
                .disabled(self.disabled)
                .into(),
        );
        Element::new(Bank {
            values,
            linked: self.linked,
            spec: self.spec,
        })
        .children(items)
    }
}
struct Bank {
    values: Vec<Signal<f64>>,
    linked: Signal<bool>,
    spec: Numeric,
}
impl Widget for Bank {
    fn mounted(&mut self, _: &mut EventCx<'_>) {
        let values = std::mem::take(&mut self.values);
        let linked = self.linked;
        let spec = self.spec;
        let mut previous = None;
        // Hold notifications until the initial synchronisation has finished.
        batch(|| {
            effect(move || {
                if !linked.get() {
                    previous = None;
                    return;
                }
                let mut changed = None;
                for value in &values {
                    let v = value.get();
                    if Some(v) != previous && changed.is_none() {
                        changed = Some(v);
                    }
                }
                if let Some(v) = changed {
                    let common = spec.snap(v);
                    previous = Some(common);
                    for value in &values {
                        value.set_if_changed(common);
                    }
                }
            })
        });
    }
    fn role(&self) -> Role {
        Role::Group
    }
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        Flex::column()
            .spacing(cx.styles().theme.metrics.row_spacing)
            .measure(cx)
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        Flex::column()
            .spacing(cx.styles().theme.metrics.row_spacing)
            .arrange(cx);
    }
}
