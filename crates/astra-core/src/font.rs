//! Font and paragraph descriptions: plain data, shared by the style and text layers.
//!
//! These types say what text should look like. They do not load fonts or shape anything;
//! `astra-text` does that. They live here so that `astra-style` can define typography
//! without depending on the text engine.

use std::sync::Arc;

/// Which font family to use. Fallback for missing characters is automatic.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum FontFamily {
    /// A family by name, such as `"Noto Sans"`. If no font of that name is available, the
    /// platform's sans-serif family is used.
    Named(Arc<str>),
    /// The platform's interface font.
    SystemUi,
    /// The platform's default sans-serif family.
    #[default]
    SansSerif,
    /// The platform's default serif family.
    Serif,
    /// The platform's default monospace family.
    Monospace,
}

impl FontFamily {
    /// A family by name.
    #[must_use]
    pub fn named(name: &str) -> Self {
        Self::Named(name.into())
    }
}

/// Font weight on the usual 1–1000 scale, where 400 is regular and 700 is bold.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct FontWeight(f32);

impl FontWeight {
    /// 100.
    pub const THIN: Self = Self(100.0);
    /// 300.
    pub const LIGHT: Self = Self(300.0);
    /// 400.
    pub const NORMAL: Self = Self(400.0);
    /// 500.
    pub const MEDIUM: Self = Self(500.0);
    /// 600.
    pub const SEMI_BOLD: Self = Self(600.0);
    /// 700.
    pub const BOLD: Self = Self(700.0);
    /// 900.
    pub const BLACK: Self = Self(900.0);

    /// A weight, clamped to 1–1000. NaN becomes [`FontWeight::NORMAL`].
    #[must_use]
    pub fn new(weight: f32) -> Self {
        if weight.is_nan() {
            Self::NORMAL
        } else {
            Self(weight.clamp(1.0, 1000.0))
        }
    }

    /// The numeric weight.
    #[must_use]
    pub fn get(self) -> f32 {
        self.0
    }
}

impl Default for FontWeight {
    fn default() -> Self {
        Self::NORMAL
    }
}

/// Upright or italic.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FontStyle {
    /// Upright.
    #[default]
    Normal,
    /// Italic, or a synthesised oblique if the family has no italic.
    Italic,
}

/// Horizontal alignment of lines within the layout width.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextAlign {
    /// The start edge: left for left-to-right text.
    #[default]
    Start,
    /// Centred.
    Center,
    /// The end edge: right for left-to-right text.
    End,
}

/// Distance between consecutive baselines.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum LineHeight {
    /// The font's own ascent, descent and line gap.
    #[default]
    Normal,
    /// A multiple of the font size.
    Relative(f32),
    /// A fixed height in logical pixels.
    Absolute(f32),
}

/// How a run of text looks: family, size, weight, slant and line height.
///
/// Colour is not part of the style: it is given when the text is drawn, so a hover or
/// disabled state does not lay the text out again.
#[derive(Clone, Debug, PartialEq)]
pub struct TextStyle {
    /// The font family.
    pub family: FontFamily,
    /// Font size in logical pixels (the em size, not the cap height).
    pub size: f32,
    /// Weight.
    pub weight: FontWeight,
    /// Slant.
    pub style: FontStyle,
    /// Line height.
    pub line_height: LineHeight,
    /// Extra space between letters, in logical pixels.
    pub letter_spacing: f32,
    /// Give all figures the same width, so that numbers line up and do not jump while they
    /// change. Fonts without such figures ignore it.
    pub tabular: bool,
}

impl TextStyle {
    /// A regular-weight style of the given family and size.
    #[must_use]
    pub fn new(family: FontFamily, size: f32) -> Self {
        Self {
            family,
            size,
            ..Self::default()
        }
    }

    /// The same style with another weight.
    #[must_use]
    pub fn with_weight(mut self, weight: FontWeight) -> Self {
        self.weight = weight;
        self
    }

    /// The same style with another size.
    #[must_use]
    pub fn with_size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            family: FontFamily::default(),
            size: 13.0,
            weight: FontWeight::NORMAL,
            style: FontStyle::Normal,
            line_height: LineHeight::Normal,
            letter_spacing: 0.0,
            tabular: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weight_is_clamped_and_nan_is_normal() {
        assert_eq!(FontWeight::new(0.0).get(), 1.0);
        assert_eq!(FontWeight::new(5000.0).get(), 1000.0);
        assert_eq!(FontWeight::new(f32::NAN), FontWeight::NORMAL);
    }

    #[test]
    fn builders_change_only_their_field() {
        let s = TextStyle::new(FontFamily::named("Noto Sans"), 12.0).with_weight(FontWeight::BOLD);
        assert_eq!(s.family, FontFamily::named("Noto Sans"));
        assert_eq!(s.size, 12.0);
        assert_eq!(s.weight, FontWeight::BOLD);
        assert_eq!(s.line_height, LineHeight::Normal);
    }
}
