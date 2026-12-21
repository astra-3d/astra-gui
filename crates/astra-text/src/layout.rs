//! A shaped, laid-out paragraph.

use astra_core::{Size, TextAlign};
use parley::PositionedLayoutItem;

use crate::LayoutOptions;

/// A paragraph that has been shaped, broken into lines and aligned.
///
/// Immutable once built. Widgets keep the layout of their text and rebuild it only when
/// the text, style or width changes; the display list shares it by `Arc`, so drawing it
/// again costs nothing to set up.
pub struct TextLayout {
    pub(crate) inner: parley::Layout<Option<astra_core::Color>>,
    size: Size,
    first_baseline: f32,
}

/// The font a glyph run is set in, as the rasteriser needs it.
#[derive(Clone, Copy, Debug)]
pub struct RunFont<'a> {
    /// The font file's bytes.
    pub data: &'a [u8],
    /// The face index within a collection file.
    pub index: u32,
    /// Identifies the font file for caching; equal for runs that share a file.
    pub id: u64,
}

/// A run of glyphs that share a font and size.
#[derive(Clone)]
pub struct GlyphRun<'a> {
    run: parley::GlyphRun<'a, Option<astra_core::Color>>,
}

/// One glyph, positioned at its baseline origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PositionedGlyph {
    /// The glyph's index in its font.
    pub id: u16,
    /// Baseline origin, in logical pixels from the layout's left edge.
    pub x: f32,
    /// Baseline origin, in logical pixels from the layout's top edge.
    pub y: f32,
}

impl TextLayout {
    pub(crate) fn new(
        inner: parley::Layout<Option<astra_core::Color>>,
        options: LayoutOptions,
    ) -> Self {
        // An aligned layout occupies its whole alignment box; otherwise its widest line.
        let width = match options.max_width {
            Some(w) if w.is_finite() && options.align != TextAlign::Start => w.max(inner.width()),
            _ => inner.width(),
        };
        let first_baseline = inner
            .lines()
            .next()
            .map_or(0.0, |line| line.metrics().baseline);
        Self {
            size: Size::new(width, inner.height()),
            inner,
            first_baseline,
        }
    }

    /// The size of the laid-out text in logical pixels: the widest line by the total line
    /// height.
    #[must_use]
    pub fn size(&self) -> Size {
        self.size
    }

    /// Distance from the top of the layout to the first line's baseline. Use it to align
    /// text with other text or with icons.
    #[must_use]
    pub fn first_baseline(&self) -> f32 {
        self.first_baseline
    }

    /// The number of lines.
    #[must_use]
    pub fn line_count(&self) -> usize {
        self.inner.len()
    }

    /// The glyph runs, in visual order.
    pub fn glyph_runs(&self) -> impl Iterator<Item = GlyphRun<'_>> + '_ {
        self.inner.lines().flat_map(|line| {
            line.items().filter_map(|item| match item {
                PositionedLayoutItem::GlyphRun(run) => Some(GlyphRun { run }),
                PositionedLayoutItem::InlineBox(_) => None,
            })
        })
    }

    /// Each character as people see it, as its byte range in the text and its advance, in
    /// the order of the text.
    pub(crate) fn clusters(&self) -> Vec<(std::ops::Range<usize>, f32)> {
        let mut clusters: Vec<_> = self
            .inner
            .lines()
            .flat_map(|line| line.runs().collect::<Vec<_>>())
            .flat_map(|run| {
                run.clusters()
                    .map(|c| (c.text_range(), c.advance()))
                    .collect::<Vec<_>>()
            })
            .collect();
        clusters.sort_by_key(|(range, _)| range.start);
        clusters
    }

    /// The number of glyphs in the layout.
    #[must_use]
    pub fn glyph_count(&self) -> usize {
        self.glyph_runs().map(|r| r.glyphs().count()).sum()
    }
}

impl std::fmt::Debug for TextLayout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextLayout")
            .field("size", &self.size)
            .field("lines", &self.line_count())
            .finish_non_exhaustive()
    }
}

impl<'a> GlyphRun<'a> {
    /// Span foreground, or the display list's default when absent.
    #[must_use]
    pub fn color(&self) -> Option<astra_core::Color> {
        self.run.style().brush
    }

    /// The font the run is set in.
    #[must_use]
    pub fn font(&self) -> RunFont<'a> {
        let font = self.run.run().font();
        RunFont {
            data: font.data.data(),
            index: font.index,
            id: font.data.id(),
        }
    }

    /// The font size in logical pixels.
    #[must_use]
    pub fn font_size(&self) -> f32 {
        self.run.run().font_size()
    }

    /// Normalised variation coordinates (F2Dot14 bits), for variable fonts. Empty for
    /// static fonts.
    pub fn normalized_coords(&self) -> impl ExactSizeIterator<Item = i16> + Clone + 'a {
        self.run
            .run()
            .normalized_coords()
            .iter()
            .map(|c| c.to_bits())
    }

    /// Whether the font must be emboldened because the family lacks the requested weight.
    #[must_use]
    pub fn synthetic_bold(&self) -> bool {
        self.run.run().synthesis().embolden()
    }

    /// The slant to apply, in degrees, when the family lacks an italic.
    #[must_use]
    pub fn synthetic_skew(&self) -> Option<f32> {
        self.run.run().synthesis().skew()
    }

    /// The glyphs, positioned at their baseline origins.
    pub fn glyphs(&self) -> impl Iterator<Item = PositionedGlyph> + 'a {
        self.run.positioned_glyphs().map(|g| PositionedGlyph {
            // Fonts address at most 65,536 glyphs; parley's wider type never exceeds that.
            id: g.id as u16,
            x: g.x,
            y: g.y,
        })
    }
}
