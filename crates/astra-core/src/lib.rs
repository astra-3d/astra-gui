//! Foundation types shared by every Astra crate.
//!
//! # Owns
//!
//! - Geometry in logical units: points, sizes, rects, insets, corner radii.
//! - Colour: storage, conversion, and the mixing operations the theme derives tones with.
//! - Font and paragraph descriptions (family, size, weight, alignment): data only.
//! - The vocabulary of user input: pointer buttons, scrolling, keys, modifiers, cursors.
//! - Scalar helpers.
//!
//! Still to come: stable identifiers, affine transforms and easing curves, each added in
//! the milestone that first needs it.
//!
//! # Does not own
//!
//! Anything that needs a window, a GPU, a font, or mutable global state. This crate has no
//! dependencies and must stay that way: every other crate depends on it.

mod access;
mod color;
mod easing;
mod file_dialog;
mod font;
mod geometry;
mod input;
mod window;

pub use access::{
    AccessAction, AccessItem, AccessNode, AccessRange, AccessRequest, AccessState, AccessTree, Role,
};
pub use color::Color;
pub use easing::Easing;
pub use file_dialog::{FileDialogMode, FileDialogRequest};
pub use font::{FontFamily, FontStyle, FontWeight, LineHeight, TextAlign, TextStyle};
pub use geometry::{CornerRadii, Insets, Point, Rect, Size, Vec2};
pub use input::{CursorIcon, ImeEvent, Key, Modifiers, NamedKey, PointerButton, ScrollDelta};
pub use window::{ResizeEdge, WindowAction, WindowChrome, WindowPlace};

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
