//! Typed styling. Astra has no CSS, no selectors and no stylesheet parser.
//!
//! # Owns
//!
//! - `Theme`: a small set of anchor colours from which every other tone is derived.
//! - The derived palette (hover, pressed, disabled, separator, status tones).
//! - Metrics (spacing, radii, stroke widths) and typography roles.
//! - One plain style struct per widget, resolved from the theme and the widget's
//!   interaction state by ordinary Rust functions.
//! - The user interface scale: [`UiScale`].
//!
//! Only the interface scale exists so far. The theme and widget styles arrive in M4.
//!
//! # Does not own
//!
//! Widget behaviour or painting. A style struct says what a widget looks like, not how
//! it is drawn. Widgets must not hard-code a colour or a metric; they read them from here.

mod scale;

pub use scale::{Sanitized, UiScale};
