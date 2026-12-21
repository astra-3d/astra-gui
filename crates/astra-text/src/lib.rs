//! Text shaping, layout and glyph rasterisation.
//!
//! # Owns
//!
//! - Fonts: the system's installed fonts, fonts the application registers, and fallback
//!   for characters a font lacks.
//! - Shaping and paragraph layout: line breaking, alignment, bidirectional text.
//! - Glyph rasterisation into coverage masks and premultiplied colour images.
//! - Rich spans, ellipsis, caret geometry and single-line or multiline editing.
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
pub use fonts::{FontSystem, LayoutOptions, TextSpan};
pub use layout::{GlyphRun, PositionedGlyph, RunFont, TextLayout};
pub use raster::{GlyphFormat, GlyphKey, GlyphPlacement, GlyphRasterizer, SUBPIXEL_STEPS};
