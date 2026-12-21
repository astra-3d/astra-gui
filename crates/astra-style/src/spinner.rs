//! Activity indicator shared by controls and inline progress displays.
use crate::Styles;
use astra_core::Color;
use std::time::Duration;

/// Dimensions, colour and speed of an indeterminate progress indicator.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpinnerStyle {
    /// Preferred diameter in logical pixels.
    pub diameter: f32,
    /// Diameter of a stroke.
    pub stroke: f32,
    /// Space between a field's text and its indicator.
    pub gap: f32,
    /// Standalone foreground.
    pub color: Color,
    /// Time for one revolution. Zero keeps the indicator still.
    pub period: Duration,
}
impl SpinnerStyle {
    /// Follow icon size and the theme's motion preference.
    #[must_use]
    pub fn resolve(styles: &Styles) -> Self {
        let m = styles.theme.metrics;
        Self {
            diameter: m.icon_size,
            stroke: m.icon_size / 9.,
            gap: m.row_spacing,
            color: styles.palette.busy,
            period: styles.theme.motion.normal.saturating_mul(4),
        }
    }
}
