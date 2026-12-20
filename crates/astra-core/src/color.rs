//! Colour.
//!
//! Colours are stored as sRGB-encoded components in `0.0..=1.0` with straight
//! (non-premultiplied) alpha: the same numbers a designer reads from a colour picker or a
//! `#RRGGBB` code.
//!
//! Astra also mixes and blends in sRGB-encoded space, not in linear light. That is how Qt,
//! browsers and design tools behave, so a translucent fill, a shadow or a tone derived by
//! [`Color::mix`] comes out the way it was specified elsewhere. The decision is recorded in
//! `PROJECT.md`.

/// An sRGB colour with straight alpha.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Color {
    /// Red, sRGB-encoded, `0.0..=1.0`.
    pub r: f32,
    /// Green, sRGB-encoded, `0.0..=1.0`.
    pub g: f32,
    /// Blue, sRGB-encoded, `0.0..=1.0`.
    pub b: f32,
    /// Opacity, `0.0` transparent to `1.0` opaque.
    pub a: f32,
}

impl Color {
    /// Fully transparent black.
    pub const TRANSPARENT: Self = Self::rgba(0.0, 0.0, 0.0, 0.0);
    /// Opaque black.
    pub const BLACK: Self = Self::rgba(0.0, 0.0, 0.0, 1.0);
    /// Opaque white.
    pub const WHITE: Self = Self::rgba(1.0, 1.0, 1.0, 1.0);

    /// Creates a colour from sRGB-encoded components and straight alpha, all `0.0..=1.0`.
    #[must_use]
    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    /// Creates an opaque colour from 8-bit sRGB components.
    #[must_use]
    pub const fn from_rgb8(r: u8, g: u8, b: u8) -> Self {
        Self::from_rgba8(r, g, b, 255)
    }

    /// Creates a colour from 8-bit sRGB components and 8-bit alpha.
    #[must_use]
    pub const fn from_rgba8(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self::rgba(
            r as f32 / 255.0,
            g as f32 / 255.0,
            b as f32 / 255.0,
            a as f32 / 255.0,
        )
    }

    /// Creates an opaque colour from a `0xRRGGBB` value. `Color::from_hex(0x5E81AC)` is the
    /// same colour as the CSS code `#5E81AC`.
    #[must_use]
    pub const fn from_hex(rgb: u32) -> Self {
        Self::from_rgb8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
    }

    /// Parses `#RGB`, `#RRGGBB` or `#RRGGBBAA`, with or without the `#`.
    /// Returns `None` for anything else.
    #[must_use]
    pub fn parse_hex(s: &str) -> Option<Self> {
        let s = s.strip_prefix('#').unwrap_or(s);
        if !s.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let byte = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).ok();
        match s.len() {
            3 => {
                let nibble = |i: usize| u8::from_str_radix(&s[i..=i], 16).ok().map(|n| n * 17);
                Some(Self::from_rgb8(nibble(0)?, nibble(1)?, nibble(2)?))
            }
            6 => Some(Self::from_rgb8(byte(0)?, byte(2)?, byte(4)?)),
            8 => Some(Self::from_rgba8(byte(0)?, byte(2)?, byte(4)?, byte(6)?)),
            _ => None,
        }
    }

    /// The same colour with opacity `a`.
    #[must_use]
    pub const fn with_alpha(self, a: f32) -> Self {
        Self::rgba(self.r, self.g, self.b, a)
    }

    /// The same colour with its opacity multiplied by `factor`.
    #[must_use]
    pub fn fade(self, factor: f32) -> Self {
        self.with_alpha(self.a * factor)
    }

    /// A colour from hue (degrees, any value, wrapped), saturation and lightness (both
    /// 0 to 1, clamped), opaque. HSL is defined on sRGB-encoded values, as in CSS and
    /// design tools.
    #[must_use]
    pub fn from_hsl(hue: f32, saturation: f32, lightness: f32) -> Self {
        let h = hue.rem_euclid(360.0) / 60.0;
        let s = saturation.clamp(0.0, 1.0);
        let l = lightness.clamp(0.0, 1.0);
        let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
        let x = c * (1.0 - (h % 2.0 - 1.0).abs());
        let (r, g, b) = match h as u32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        let m = l - c / 2.0;
        Self::rgba(r + m, g + m, b + m, 1.0)
    }

    /// Relative luminance as WCAG defines it, from 0 (black) to 1 (white).
    #[must_use]
    pub fn luminance(self) -> f32 {
        let lin = |c: f32| {
            if c <= 0.040_45 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(self.r) + 0.7152 * lin(self.g) + 0.0722 * lin(self.b)
    }

    /// WCAG contrast ratio between two opaque colours, from 1 to 21. Body text needs 4.5.
    #[must_use]
    pub fn contrast(self, other: Color) -> f32 {
        let (a, b) = (self.luminance(), other.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// Moves `t` of the way from `self` to `other`, on every channel including alpha, in
    /// sRGB-encoded space. `t` is clamped to `0.0..=1.0`.
    ///
    /// `surface.mix(Color::WHITE, 0.12)` is "the surface, 12% toward white".
    #[must_use]
    pub fn mix(self, other: Color, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let f = |a: f32, b: f32| a + (b - a) * t;
        Self::rgba(
            f(self.r, other.r),
            f(self.g, other.g),
            f(self.b, other.b),
            f(self.a, other.a),
        )
    }

    /// The components multiplied by alpha, as `[r, g, b, a]`. This is the form the
    /// renderer blends with.
    #[must_use]
    pub fn premultiplied(self) -> [f32; 4] {
        let a = self.a.clamp(0.0, 1.0);
        [
            self.r.clamp(0.0, 1.0) * a,
            self.g.clamp(0.0, 1.0) * a,
            self.b.clamp(0.0, 1.0) * a,
            a,
        ]
    }

    /// The colour as 8-bit components `[r, g, b, a]`, rounded to nearest.
    #[must_use]
    pub fn to_rgba8(self) -> [u8; 4] {
        let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        [q(self.r), q(self.g), q(self.b), q(self.a)]
    }
}

#[cfg(test)]
mod tests {
    use super::Color;

    #[test]
    fn hex_round_trips() {
        let c = Color::from_hex(0x5E81AC);
        assert_eq!(c.to_rgba8(), [0x5E, 0x81, 0xAC, 0xFF]);
        assert_eq!(Color::parse_hex("#5E81AC"), Some(c));
        assert_eq!(Color::parse_hex("5e81ac"), Some(c));
    }

    #[test]
    fn short_and_alpha_hex_forms() {
        assert_eq!(Color::parse_hex("#fff"), Some(Color::WHITE));
        assert_eq!(
            Color::parse_hex("#00000080").map(Color::to_rgba8),
            Some([0, 0, 0, 0x80])
        );
    }

    #[test]
    fn malformed_hex_is_rejected() {
        for s in ["", "#", "#12", "#12345", "#gggggg", "#1234567", "+12345"] {
            assert_eq!(Color::parse_hex(s), None, "{s:?}");
        }
    }

    #[test]
    fn mix_is_linear_in_srgb_space_and_clamped() {
        let surface = Color::from_hex(0x2B2B2B);
        // 12% toward white, the way a secondary surface tone is derived.
        let mixed = surface.mix(Color::WHITE, 0.12);
        let expected = 43.0 + (255.0 - 43.0) * 0.12;
        assert!((mixed.r * 255.0 - expected).abs() < 1e-3);
        assert_eq!(surface.mix(Color::WHITE, 2.0), Color::WHITE);
        assert_eq!(surface.mix(Color::WHITE, -1.0), surface);
    }

    #[test]
    fn premultiplication() {
        let c = Color::rgba(1.0, 0.5, 0.0, 0.5).premultiplied();
        assert_eq!(c, [0.5, 0.25, 0.0, 0.5]);
    }

    #[test]
    fn hsl_primaries_and_contrast() {
        assert_eq!(Color::from_hsl(0.0, 1.0, 0.5).to_rgba8(), [255, 0, 0, 255]);
        assert_eq!(
            Color::from_hsl(120.0, 1.0, 0.5).to_rgba8(),
            [0, 255, 0, 255]
        );
        assert_eq!(
            Color::from_hsl(-120.0, 1.0, 0.5).to_rgba8(),
            [0, 0, 255, 255]
        );
        assert_eq!(
            Color::from_hsl(77.0, 0.0, 0.5).to_rgba8(),
            [128, 128, 128, 255]
        );
        assert!((Color::BLACK.contrast(Color::WHITE) - 21.0).abs() < 0.01);
        assert!((Color::WHITE.contrast(Color::WHITE) - 1.0).abs() < 1e-6);
    }
}
