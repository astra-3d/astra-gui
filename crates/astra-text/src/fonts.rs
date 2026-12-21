//! The font collection and the shaping contexts that use it.

use astra_core::{FontFamily, FontStyle, LineHeight, TextAlign, TextStyle};
use parley::fontique::{Blob, Collection, CollectionOptions, GenericFamily, SourceCache};
use parley::{
    Alignment, AlignmentOptions, FontContext, FontFamilyName, LayoutContext, StyleProperty,
};

use crate::TextLayout;

/// Style overrides for a UTF-8 byte range in a paragraph.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct TextSpan {
    /// Invalid ranges are ignored.
    pub range: std::ops::Range<usize>,
    /// Use a bold face.
    pub bold: bool,
    /// Use an italic face.
    pub italic: bool,
    /// Use a fixed-width family.
    pub monospace: bool,
    /// Override the foreground passed to the renderer.
    pub color: Option<astra_core::Color>,
}

/// How a paragraph is fitted into the space it is given.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LayoutOptions {
    /// Wrap lines longer than this many logical pixels. `None` never wraps.
    pub max_width: Option<f32>,
    /// Alignment of each line within `max_width`, or within the widest line if there is
    /// no maximum.
    pub align: TextAlign,
}

/// Fonts and the scratch state for shaping and laying out text.
///
/// Create one per application and keep it: building it may scan the system's fonts, and
/// its caches make later layouts fast. It is not thread-safe to share; lay text out on
/// the thread that owns it.
pub struct FontSystem {
    fonts: FontContext,
    layouts: LayoutContext<Option<astra_core::Color>>,
    /// Families registered by the application, in registration order.
    registered: Vec<String>,
    system_fonts: bool,
}

impl FontSystem {
    /// A font system with the platform's installed fonts, plus any registered later.
    ///
    /// Scanning the installed fonts takes time (about 0.2 s on a Mac with the default
    /// set; see `docs/architecture.md`). Do it once, early, off the critical path.
    #[must_use]
    pub fn new() -> Self {
        Self::build(true)
    }

    /// A font system that knows only the fonts registered with
    /// [`register_font`](Self::register_font). The first registered family also serves
    /// every generic family. Rendering does not depend on what is installed, so this is
    /// the one to use in tests and reference renders.
    #[must_use]
    pub fn without_system_fonts() -> Self {
        Self::build(false)
    }

    fn build(system_fonts: bool) -> Self {
        let fonts = FontContext {
            collection: Collection::new(CollectionOptions {
                shared: false,
                system_fonts,
            }),
            source_cache: SourceCache::default(),
        };
        Self {
            fonts,
            layouts: LayoutContext::new(),
            registered: Vec::new(),
            system_fonts,
        }
    }

    /// Adds the fonts in a TrueType, OpenType or collection file and returns the names of
    /// the families it contains. An unreadable file adds nothing and returns no names.
    pub fn register_font(&mut self, data: Vec<u8>) -> Vec<String> {
        let added = self
            .fonts
            .collection
            .register_fonts(Blob::new(std::sync::Arc::new(data)), None);
        let mut names = Vec::new();
        for (id, _) in &added {
            if let Some(name) = self.fonts.collection.family_name(*id) {
                let name = name.to_owned();
                if !self.registered.contains(&name) {
                    self.registered.push(name.clone());
                }
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
        if !self.system_fonts {
            // With no system fonts, generic families would resolve to nothing. Point them
            // all at the first registered family.
            if let Some(&(first, _)) = added.first()
                && self.registered.len() == names.len()
            {
                for generic in [
                    GenericFamily::SansSerif,
                    GenericFamily::Serif,
                    GenericFamily::Monospace,
                    GenericFamily::SystemUi,
                    GenericFamily::UiSansSerif,
                    GenericFamily::Emoji,
                ] {
                    self.fonts
                        .collection
                        .set_generic_families(generic, std::iter::once(first));
                }
            }
        }
        names
    }

    /// Families registered with [`register_font`](Self::register_font), in order.
    #[must_use]
    pub fn registered_families(&self) -> &[String] {
        &self.registered
    }

    /// Shapes and lays out `text` in one style.
    ///
    /// Positions are in logical pixels, relative to the top-left corner of the layout.
    /// Line heights and baselines are rounded to whole logical pixels, as Qt's font
    /// metrics are. The result does not depend on the display scale; the renderer
    /// rasterises glyphs at the physical size when drawing.
    pub fn layout(&mut self, text: &str, style: &TextStyle, options: LayoutOptions) -> TextLayout {
        self.layout_spans(text, style, options, &[])
    }

    /// Shapes all runs together so wrapping, selection and bidirectional text share
    /// one set of positions, even across style changes.
    pub fn layout_spans(
        &mut self,
        text: &str,
        style: &TextStyle,
        options: LayoutOptions,
        spans: &[TextSpan],
    ) -> TextLayout {
        let mut builder = self
            .layouts
            .ranged_builder(&mut self.fonts, text, 1.0, true);
        let family = match &style.family {
            FontFamily::Named(name) => FontFamilyName::named(name),
            FontFamily::SystemUi => FontFamilyName::Generic(GenericFamily::SystemUi),
            FontFamily::SansSerif => FontFamilyName::Generic(GenericFamily::SansSerif),
            FontFamily::Serif => FontFamilyName::Generic(GenericFamily::Serif),
            FontFamily::Monospace => FontFamilyName::Generic(GenericFamily::Monospace),
        };
        // A named family that is missing falls back to sans-serif.
        builder.push_default(StyleProperty::FontFamily(parley::FontFamily::List(
            vec![family, FontFamilyName::Generic(GenericFamily::SansSerif)].into(),
        )));
        builder.push_default(StyleProperty::FontSize(style.size.max(0.0)));
        builder.push_default(StyleProperty::FontWeight(parley::FontWeight::new(
            style.weight.get(),
        )));
        builder.push_default(StyleProperty::FontStyle(match style.style {
            FontStyle::Normal => parley::FontStyle::Normal,
            FontStyle::Italic => parley::FontStyle::Italic,
        }));
        builder.push_default(StyleProperty::LineHeight(match style.line_height {
            LineHeight::Normal => parley::LineHeight::MetricsRelative(1.0),
            LineHeight::Relative(f) => parley::LineHeight::FontSizeRelative(f),
            LineHeight::Absolute(px) => parley::LineHeight::Absolute(px),
        }));
        if style.letter_spacing != 0.0 {
            builder.push_default(StyleProperty::LetterSpacing(style.letter_spacing));
        }
        if style.tabular {
            builder.push_default(StyleProperty::FontFeatures(parley::FontFeatures::Source(
                "\"tnum\"".into(),
            )));
        }
        if options.max_width.is_some() {
            builder.push_default(StyleProperty::OverflowWrap(parley::OverflowWrap::Anywhere));
        }
        for span in spans {
            let r = &span.range;
            if r.is_empty() || text.get(r.clone()).is_none() {
                continue;
            }
            if span.bold {
                builder.push(
                    StyleProperty::FontWeight(parley::FontWeight::BOLD),
                    r.clone(),
                );
            }
            if span.italic {
                builder.push(
                    StyleProperty::FontStyle(parley::FontStyle::Italic),
                    r.clone(),
                );
            }
            if span.monospace {
                builder.push(
                    StyleProperty::FontFamily(
                        FontFamilyName::Generic(GenericFamily::Monospace).into(),
                    ),
                    r.clone(),
                );
            }
            if span.color.is_some() {
                builder.push(StyleProperty::Brush(span.color), r.clone());
            }
        }
        let mut layout = builder.build(text);
        // Alignment is applied while breaking lines, so it must be set first.
        let alignment = match options.align {
            TextAlign::Start => Alignment::Start,
            TextAlign::Center => Alignment::Center,
            TextAlign::End => Alignment::End,
        };
        layout.set_alignment(alignment, AlignmentOptions::default());
        layout.break_all_lines(options.max_width);
        TextLayout::new(layout, options)
    }

    /// Lays out `text` on one line of at most `max_width`, cutting its end and adding an
    /// ellipsis if it does not fit.
    ///
    /// The cut falls between characters as people see them, never inside one. If not even
    /// the ellipsis fits, the result is the ellipsis alone.
    pub fn layout_elided(&mut self, text: &str, style: &TextStyle, max_width: f32) -> TextLayout {
        let options = LayoutOptions::default();
        let full = self.layout(text, style, options);
        if full.size().width <= max_width {
            return full;
        }
        let ellipsis = self.layout(ELLIPSIS, style, options);
        let mut room = max_width - ellipsis.size().width;
        let clusters = full.clusters();
        loop {
            let mut used = 0.0;
            let end = clusters
                .iter()
                .take_while(|(_, advance)| {
                    used += advance;
                    used <= room
                })
                .last()
                .map_or(0, |(range, _)| range.end);
            let kept = text[..end].trim_end();
            if kept.is_empty() {
                return ellipsis;
            }
            let cut = self.layout(&format!("{kept}{ELLIPSIS}"), style, options);
            // Kerning before the ellipsis can add a fraction of a pixel; give it up.
            if cut.size().width <= max_width {
                return cut;
            }
            room -= (cut.size().width - max_width).max(0.5);
        }
    }
}

const ELLIPSIS: &str = "\u{2026}";

impl Default for FontSystem {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for FontSystem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FontSystem")
            .field("system_fonts", &self.system_fonts)
            .field("registered", &self.registered)
            .finish_non_exhaustive()
    }
}
