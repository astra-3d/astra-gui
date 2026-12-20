//! The user interface scale.
//!
//! Astra code works in logical pixels. The renderer converts to physical pixels with one
//! number, the effective scale:
//!
//! ```text
//! effective scale = monitor scale factor × user interface scale
//! ```
//!
//! The monitor factor comes from the operating system and changes when a window moves to
//! another display. The user interface scale is the user's preference, a single global
//! value. Because it is applied at the renderer, no widget metric is ever rewritten, and two
//! changes in a row give the same result as jumping straight to the second.

/// The user's interface scale preference: a factor in [`UiScale::MIN`]`..=`[`UiScale::MAX`].
///
/// Construct it with [`UiScale::new`] for values that must already be valid, or with
/// [`UiScale::sanitize`] for values read from a settings file or typed by a user.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct UiScale(f32);

/// The outcome of [`UiScale::sanitize`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sanitized {
    /// The usable scale.
    pub scale: UiScale,
    /// True if the input had to be replaced or clamped. Report this to the user or log it,
    /// so that a corrected setting is not silently different from what they chose.
    pub corrected: bool,
}

impl UiScale {
    /// The smallest supported factor.
    pub const MIN: f32 = 0.5;
    /// The largest supported factor.
    pub const MAX: f32 = 3.0;
    /// The increment a settings control should offer.
    pub const STEP: f32 = 0.05;
    /// No scaling.
    pub const DEFAULT: Self = Self(1.0);

    /// Returns the scale if `value` is finite and within range.
    #[must_use]
    pub fn new(value: f32) -> Option<Self> {
        (value.is_finite() && (Self::MIN..=Self::MAX).contains(&value)).then_some(Self(value))
    }

    /// Turns any value into a usable scale. NaN and infinities become [`UiScale::DEFAULT`];
    /// finite values outside the range are clamped into it.
    #[must_use]
    pub fn sanitize(value: f32) -> Sanitized {
        if let Some(scale) = Self::new(value) {
            return Sanitized {
                scale,
                corrected: false,
            };
        }
        let scale = if value.is_finite() {
            Self(value.clamp(Self::MIN, Self::MAX))
        } else {
            Self::DEFAULT
        };
        Sanitized {
            scale,
            corrected: true,
        }
    }

    /// The factor.
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }

    /// The effective scale for a window on a monitor with scale factor `monitor`.
    /// A non-finite or non-positive monitor factor is treated as 1.
    #[must_use]
    pub fn effective(self, monitor: f64) -> f32 {
        let monitor = if monitor.is_finite() && monitor > 0.0 {
            monitor as f32
        } else {
            1.0
        };
        monitor * self.0
    }
}

impl Default for UiScale {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::UiScale;

    #[test]
    fn valid_values_pass_unchanged() {
        for v in [0.5, 1.0, 1.25, 3.0] {
            let s = UiScale::sanitize(v);
            assert_eq!(s.scale.get(), v);
            assert!(!s.corrected);
        }
    }

    #[test]
    fn out_of_range_values_are_clamped_and_reported() {
        let s = UiScale::sanitize(10.0);
        assert_eq!(s.scale.get(), UiScale::MAX);
        assert!(s.corrected);
        let s = UiScale::sanitize(0.0);
        assert_eq!(s.scale.get(), UiScale::MIN);
        assert!(s.corrected);
    }

    #[test]
    fn non_finite_values_fall_back_to_default() {
        for v in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let s = UiScale::sanitize(v);
            assert_eq!(s.scale, UiScale::DEFAULT);
            assert!(s.corrected);
        }
    }

    #[test]
    fn effective_scale_multiplies_monitor_and_user_factors() {
        let s = UiScale::new(1.25).unwrap();
        assert_eq!(s.effective(1.5), 1.875);
        assert_eq!(s.effective(f64::NAN), 1.25);
        assert_eq!(s.effective(0.0), 1.25);
    }
}
