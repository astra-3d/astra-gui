//! The 2D renderer.
//!
//! # Owns
//!
//! - The display list: a backend-independent description of what to draw. This is the
//!   only part of the crate that `astra-ui` and the widget crates use.
//! - The GPU backend: batching, instanced signed-distance primitives (rounded rectangles,
//!   borders, soft shadows), strokes and curves, tessellated paths, images and the glyph
//!   atlas, clipping and opacity layers.
//! - Surfaces and the shared GPU device, which `astra-viewport` reuses for application
//!   rendering.
//!
//! # Does not own
//!
//! Widgets, layout or the decision of what is dirty. It draws the display lists it is given.
