//! Foundation types shared by every Astra crate.
//!
//! # Owns
//!
//! - Geometry in logical units: points, sizes, rects, insets, corner radii, affine transforms.
//! - Colour: storage, conversion, and the mixing operations the theme derives tones with.
//! - Stable identifiers for widgets, windows and resources.
//! - Scalar helpers and easing curves.
//!
//! # Does not own
//!
//! Anything that needs a window, a GPU, a font, or mutable global state. This crate has no
//! dependencies and must stay that way: every other crate depends on it.

/// Linearly interpolates from `a` to `b`.
///
/// Returns exactly `a` at `t = 0.0` and exactly `b` at `t = 1.0`. `t` is not clamped, so
/// values outside `0.0..=1.0` extrapolate.
#[must_use]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a * (1.0 - t) + b * t
}

#[cfg(test)]
mod tests {
    use super::lerp;

    #[test]
    fn lerp_is_exact_at_the_endpoints() {
        assert_eq!(lerp(0.1, 0.7, 0.0), 0.1);
        assert_eq!(lerp(0.1, 0.7, 1.0), 0.7);
    }

    #[test]
    fn lerp_interpolates_and_extrapolates() {
        assert_eq!(lerp(2.0, 4.0, 0.5), 3.0);
        assert_eq!(lerp(2.0, 4.0, 2.0), 6.0);
    }
}
