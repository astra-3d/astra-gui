//! Transitions: a value that moves toward a target over time.

use std::time::Duration;

use astra_core::Easing;

/// A number that eases toward a target, for transitions such as a hover highlight
/// fading in. Time is the UI's elapsed time ([`PaintCx::elapsed`](crate::PaintCx::elapsed)).
///
/// Typical use in a widget's paint: set the target from the widget's state, read the
/// value, and call [`PaintCx::animate`](crate::PaintCx::animate) while
/// [`is_running`](Self::is_running) so the next frame repaints. Once it settles the
/// widget stops asking and costs nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tween {
    from: f32,
    to: f32,
    start: Duration,
    duration: Duration,
    easing: Easing,
}

impl Tween {
    /// A tween resting at `value`.
    #[must_use]
    pub fn new(value: f32) -> Self {
        Self {
            from: value,
            to: value,
            start: Duration::ZERO,
            duration: Duration::ZERO,
            easing: Easing::Linear,
        }
    }

    /// Starts moving toward `target` at time `now`, from wherever the value is then. Does
    /// nothing if `target` already is the target. A zero `duration` jumps there at once.
    pub fn set_target(&mut self, target: f32, now: Duration, duration: Duration, easing: Easing) {
        if target == self.to {
            return;
        }
        self.from = self.value(now);
        self.to = target;
        self.start = now;
        self.duration = duration;
        self.easing = easing;
    }

    /// The value at time `now`.
    #[must_use]
    pub fn value(&self, now: Duration) -> f32 {
        if self.duration.is_zero() {
            return self.to;
        }
        let t = now.saturating_sub(self.start).as_secs_f32() / self.duration.as_secs_f32();
        self.from + (self.to - self.from) * self.easing.apply(t)
    }

    /// Whether the value is still moving at time `now`.
    #[must_use]
    pub fn is_running(&self, now: Duration) -> bool {
        !self.duration.is_zero() && now.saturating_sub(self.start) < self.duration
    }

    /// The value it is moving toward.
    #[must_use]
    pub fn target(&self) -> f32 {
        self.to
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: fn(u64) -> Duration = Duration::from_millis;

    #[test]
    fn eases_and_settles() {
        let mut t = Tween::new(0.0);
        t.set_target(1.0, MS(100), MS(100), Easing::Linear);
        assert_eq!(t.value(MS(100)), 0.0);
        assert!((t.value(MS(150)) - 0.5).abs() < 1e-6);
        assert!(t.is_running(MS(150)));
        assert_eq!(t.value(MS(250)), 1.0);
        assert!(!t.is_running(MS(200)));
    }

    #[test]
    fn retargeting_starts_from_the_current_value() {
        let mut t = Tween::new(0.0);
        t.set_target(1.0, MS(0), MS(100), Easing::Linear);
        t.set_target(0.0, MS(50), MS(100), Easing::Linear);
        assert!((t.value(MS(50)) - 0.5).abs() < 1e-6);
        assert!((t.value(MS(100)) - 0.25).abs() < 1e-6);
        // Same target again changes nothing.
        t.set_target(0.0, MS(120), MS(100), Easing::Linear);
        assert!(t.is_running(MS(140)));
    }

    #[test]
    fn zero_duration_jumps() {
        let mut t = Tween::new(0.0);
        t.set_target(1.0, MS(10), Duration::ZERO, Easing::EaseOut);
        assert_eq!(t.value(MS(10)), 1.0);
        assert!(!t.is_running(MS(10)));
    }
}
