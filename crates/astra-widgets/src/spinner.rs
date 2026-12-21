//! An indeterminate progress indicator with no timer or background task.
use crate::Prop;
use astra_core::{Color, Point, Rect, Size};
use astra_layout::SizeHint;
use astra_style::SpinnerStyle;
use astra_ui::{AccessState, MeasureCx, PaintCx, Role, Widget};
use std::f32::consts::TAU;

/// A rotating activity indicator. Inactive indicators retain their layout space.
#[derive(Debug)]
pub struct Spinner {
    running: Prop<bool>,
}
impl Default for Spinner {
    fn default() -> Self {
        Self::new()
    }
}
impl Spinner {
    /// A running indicator.
    #[must_use]
    pub fn new() -> Self {
        Self {
            running: true.into(),
        }
    }
    /// Draw and animate only while this property is true.
    #[must_use]
    pub fn running(mut self, running: impl Into<Prop<bool>>) -> Self {
        self.running = running.into();
        self
    }
}
impl Widget for Spinner {
    fn access_state(&self) -> AccessState {
        AccessState {
            busy: true,
            ..AccessState::default()
        }
    }

    fn role(&self) -> Role {
        Role::ProgressBar
    }
    fn label(&self) -> Option<String> {
        self.running.get_untracked().then(|| "Loading".into())
    }
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let d = SpinnerStyle::resolve(&cx.styles()).diameter;
        SizeHint::fixed(Size::new(d, d))
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        if self.running.get() {
            let style = SpinnerStyle::resolve(&cx.styles());
            paint(cx, cx.rect(), style, style.color);
        }
    }
}

pub(crate) fn paint(cx: &mut PaintCx<'_>, area: Rect, style: SpinnerStyle, color: Color) {
    let d = style.diameter.min(area.width()).min(area.height());
    if d <= 0. {
        return;
    }
    let phase = if style.period.is_zero() {
        0.
    } else {
        cx.animate();
        (cx.elapsed().as_secs_f64() / style.period.as_secs_f64()).fract() as f32
    };
    let center = area.center();
    let stroke = style.stroke.min(d / 6.);
    let radius = (d - stroke) * 0.5;
    const SPOKES: usize = 10;
    for i in 0..SPOKES {
        let t = i as f32 / SPOKES as f32;
        let (sin, cos) = ((phase - t) * TAU).sin_cos();
        let point = |r: f32| Point::new(center.x + sin * r, center.y - cos * r);
        cx.list().line(
            point(radius * 0.54),
            point(radius),
            stroke,
            color.with_alpha(color.a * (1. - t)),
        );
    }
}
