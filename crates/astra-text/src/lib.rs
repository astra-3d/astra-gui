//! Text shaping, layout and glyph rasterisation.
//!
//! # Owns
//!
//! - Fonts: the system's installed fonts, fonts the application registers, and fallback
//!   for characters a font lacks.
//! - Shaping and paragraph layout: line breaking, alignment, bidirectional text.
//! - Glyph rasterisation into coverage masks that the renderer packs into its atlas.
//!
//! Still to come: ellipsis, rich text spans, and the editing model (cursor, selection,
//! hit-testing, IME composition), each in the milestone that first needs it.
//!
//! # Does not own
//!
//! GPU resources or text widgets. `astra-render` draws the glyphs this crate positions;
//! `astra-widgets` builds labels and text fields on top of it.
//!
//! # Engine
//!
//! Shaping and layout use [parley](https://crates.io/crates/parley) (with HarfRust for
//! shaping and fontique for font discovery); rasterisation uses
//! [swash](https://crates.io/crates/swash). Neither appears in this crate's public API.
//!
//! ```
//! use astra_core::{FontFamily, TextStyle};
//! use astra_text::{FontSystem, LayoutOptions};
//!
//! let mut fonts = FontSystem::without_system_fonts();
//! # let font = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/fonts/NotoSans-Regular.ttf")).unwrap();
//! fonts.register_font(font);
//! let style = TextStyle::new(FontFamily::named("Noto Sans"), 13.0);
//! let label = fonts.layout("Erosion Strength", &style, LayoutOptions::default());
//! assert!(label.size().width > 0.0);
//! ```

mod editing;
mod fonts;
mod layout;
mod raster;

pub use editing::{Movement, TextEditor};
pub use fonts::{FontSystem, LayoutOptions};
pub use layout::{GlyphRun, PositionedGlyph, RunFont, TextLayout};
pub use raster::{GlyphKey, GlyphPlacement, GlyphRasterizer, SUBPIXEL_STEPS};
