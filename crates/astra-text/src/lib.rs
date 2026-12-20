//! Text shaping, layout and editing.
//!
//! # Owns
//!
//! - Font discovery and fallback.
//! - Shaping and paragraph layout: line breaking, alignment, ellipsis, bidirectional text.
//! - Glyph rasterisation into a CPU-side cache that the renderer uploads to its atlas.
//! - The editing model: cursor, selection, hit-testing, composition (IME) ranges.
//!
//! # Does not own
//!
//! GPU resources or text widgets. `astra-render` draws the glyphs this crate positions;
//! `astra-widgets` builds text fields on top of the editing model.
