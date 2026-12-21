//! Tones derived from a theme's anchors.

use astra_core::Color;

use crate::theme::{Anchors, Look, ThemeKind};

/// Every colour widgets use, derived from a theme's [`Anchors`] by mixing two colours by
/// a fraction (see [`Color::mix`]). Computed once per theme change.
///
/// For [`Look::Reference`], where the reference application documents a derivation, it is used as documented.
/// Tones it does not document (`field`, `field_border`, `field_hover`, `text_strong`) are
/// mixes whose fractions were fitted to measurements of its dark preset, then given a
/// matching rule for the light preset; each says so.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// The anchors the palette was derived from.
    pub anchors: Anchors,
    /// Raised areas on a surface: headers, tabs, alternate rows.
    pub surface_alt: Color,
    /// A control under the pointer.
    pub hover: Color,
    /// A control being pressed.
    pub pressed: Color,
    /// Text of disabled controls.
    pub text_disabled: Color,
    /// The strongest text: titles.
    pub text_strong: Color,
    /// Thin lines between items.
    pub separator: Color,
    /// Text and icons drawn on the accent colour.
    pub on_accent: Color,
    /// Interior of fields, slider rows and combo boxes.
    pub field: Color,
    /// Interior of a field under the pointer.
    pub field_hover: Color,
    /// Outline of fields, slider rows and combo boxes.
    pub field_border: Color,
    /// Interior of controls that stand up from the surface: buttons, combo boxes, popups.
    pub raised: Color,
    /// A raised control under the pointer.
    pub raised_hover: Color,
    /// Something in progress.
    pub busy: Color,
    /// Errors and destructive actions.
    pub warning: Color,
    /// A window's close button under the pointer.
    pub close: Color,
}

impl Palette {
    /// Derives the palette for `look` and `kind` from `anchors`.
    #[must_use]
    pub fn derive(look: Look, kind: ThemeKind, anchors: &Anchors) -> Self {
        match look {
            Look::Astra => Self::astra(kind, anchors),
            Look::Reference => Self::reference(kind, anchors),
            Look::Editor => match kind {
                ThemeKind::Dark => crate::editor::palette(anchors),
                // The design has no light variant; its controls take Astra's light tones.
                ThemeKind::Light => Self::astra(kind, anchors),
            },
        }
    }

    fn astra(kind: ThemeKind, a: &Anchors) -> Self {
        // Text on the accent is the accent's own darkest shade, or white on a dark accent.
        let on_accent = if a.accent.contrast(Color::WHITE) >= 3.0 {
            Color::WHITE
        } else {
            a.accent.mix(Color::BLACK, 0.88)
        };
        match kind {
            ThemeKind::Dark => Self {
                anchors: *a,
                surface_alt: a.surface.mix(Color::WHITE, 0.05),
                hover: a.surface.mix(a.text_muted, 0.14),
                pressed: a.surface.mix(a.text_muted, 0.24),
                text_disabled: a.text_muted.mix(a.surface, 0.58),
                text_strong: a.text.mix(Color::WHITE, 0.6),
                separator: a.border.mix(a.surface, 0.4),
                on_accent,
                // Fields are cut into the surface, down to the base beneath it.
                field: a.background,
                field_hover: a.background.mix(a.surface, 0.45),
                field_border: a.border.mix(a.background, 0.25),
                raised: a.surface.mix(a.text_muted, 0.14),
                raised_hover: a.surface.mix(a.text_muted, 0.24),
                busy: Color::from_hex(0x6CB6E8),
                warning: Color::from_hex(0xF0736A),
                close: Color::from_hex(0xC93A34),
            },
            ThemeKind::Light => Self {
                anchors: *a,
                surface_alt: a.surface.mix(a.border, 0.25),
                hover: a.surface.mix(a.border, 0.40),
                pressed: a.surface.mix(a.border, 0.75),
                text_disabled: a.text_muted.mix(a.surface, 0.55),
                text_strong: a.text.mix(Color::BLACK, 0.6),
                separator: a.border.mix(a.surface, 0.4),
                on_accent,
                field: a.surface.mix(a.background, 0.55),
                field_hover: a.surface.mix(a.background, 0.25),
                field_border: a.border,
                raised: Color::WHITE,
                raised_hover: a.surface.mix(a.background, 0.45),
                busy: Color::from_hex(0x1F6FA8),
                warning: Color::from_hex(0xC0392F),
                close: Color::from_hex(0xC93A34),
            },
        }
    }

    fn reference(kind: ThemeKind, a: &Anchors) -> Self {
        match kind {
            ThemeKind::Dark => Self {
                anchors: *a,
                surface_alt: a.surface.mix(Color::WHITE, 0.12),
                hover: a.surface.mix(Color::WHITE, 0.35),
                pressed: a.surface.mix(Color::WHITE, 0.50),
                text_disabled: a.text_muted.mix(a.background, 0.65),
                // Fitted: section titles are pure white in the reference.
                text_strong: a.text.mix(Color::WHITE, 1.0),
                separator: a.border.mix(a.text_muted, 0.30),
                on_accent: Color::WHITE,
                // Fitted: slider rows measure #4B4B4B inside a #535353 outline.
                field: a.surface.mix(Color::WHITE, 0.151),
                field_hover: a.surface.mix(Color::WHITE, 0.20),
                field_border: a.surface.mix(a.border, 0.833),
                raised: a.surface.mix(Color::WHITE, 0.151),
                raised_hover: a.surface.mix(Color::WHITE, 0.20),
                busy: Color::from_hex(0xFFB86C),
                warning: Color::from_hex(0xFF5555),
                close: Color::from_hex(0xC93A34),
            },
            ThemeKind::Light => Self {
                anchors: *a,
                surface_alt: a.surface.mix(Color::WHITE, 0.70),
                hover: a.surface.mix(a.border, 0.40),
                pressed: a.surface.mix(a.border, 0.75),
                text_disabled: a.text_muted.mix(a.surface, 0.55),
                text_strong: a.text.mix(Color::BLACK, 1.0),
                separator: a.border,
                on_accent: Color::WHITE,
                // Light fields sit slightly above the surface, outlined by the border.
                field: a.surface.mix(Color::WHITE, 0.60),
                field_hover: a.surface.mix(Color::WHITE, 0.85),
                field_border: a.border,
                raised: a.surface.mix(Color::WHITE, 0.60),
                raised_hover: a.surface.mix(Color::WHITE, 0.85),
                busy: Color::from_hex(0xD9822B),
                warning: Color::from_hex(0xD9383A),
                close: Color::from_hex(0xC93A34),
            },
        }
    }
}

/// A stable, distinct colour for a name, such as a node category or a group: the name is
/// hashed to a hue, at fixed saturation and lightness. Unknown names still get a colour,
/// and a name always gets the same one.
#[must_use]
pub fn name_color(name: &str) -> Color {
    // FNV-1a: stable across runs, platforms and Rust versions, unlike `DefaultHasher`.
    let mut hash: u32 = 0x811C_9DC5;
    for byte in name.bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    Color::from_hsl((hash % 360) as f32, 0.45, 0.55)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Theme;

    fn presets() -> [Theme; 5] {
        [
            Theme::dark(),
            Theme::light(),
            Theme::reference_dark(),
            Theme::reference_light(),
            Theme::editor_dark(),
        ]
    }

    fn hex(c: Color) -> u32 {
        let [r, g, b, _] = c.to_rgba8();
        u32::from_be_bytes([0, r, g, b])
    }

    #[test]
    fn dark_tones_match_the_reference_measurements() {
        let p = Theme::reference_dark().palette();
        assert_eq!(hex(p.field), 0x4B4B4B);
        assert_eq!(hex(p.field_border), 0x535353);
        assert_eq!(hex(p.text_strong), 0xFFFFFF);
        assert_eq!(hex(p.surface_alt), 0x444444);
    }

    #[test]
    fn text_stays_readable_in_both_presets() {
        for theme in presets() {
            let p = theme.palette();
            let a = p.anchors;
            for surface in [a.background, a.surface, p.surface_alt, p.field, p.raised] {
                assert!(
                    a.text.contrast(surface) >= 4.5,
                    "{:?} text on {surface:?}",
                    theme.kind
                );
                assert!(p.text_strong.contrast(surface) >= 4.5);
            }
            // The reference's dark hover tone gives body text 4.19:1, short of the 4.5
            // WCAG asks of body text. It is kept for parity, since hover is transient;
            // this guards it from getting any worse.
            assert!(a.text.contrast(p.hover) >= 4.0, "{:?} on hover", theme.kind);
            // Muted text appears on the base and on panels (the status bar, hints), not
            // inside fields.
            for surface in [a.background, a.surface] {
                assert!(
                    a.text_muted.contrast(surface) >= 4.5,
                    "{:?} muted",
                    theme.kind
                );
            }
            assert!(
                p.on_accent.contrast(a.accent) >= 3.0,
                "{:?} on accent",
                theme.kind
            );
            // Disabled text is meant to recede, but must still be visible.
            assert!(p.text_disabled.contrast(a.surface) > 1.3);
            assert!(p.text_disabled.contrast(a.surface) < a.text_muted.contrast(a.surface));
        }
    }

    #[test]
    fn interaction_tones_are_ordered() {
        for theme in presets() {
            let p = theme.palette();
            let s = p.anchors.surface;
            let dist = |c: Color| s.contrast(c);
            assert!(dist(p.hover) < dist(p.pressed), "{:?}", theme.kind);
            assert!(p.field_hover != p.field);
            assert!(p.raised_hover != p.raised);
        }
    }

    #[test]
    fn name_colours_are_stable_and_distinct() {
        assert_eq!(name_color("Erosion"), name_color("Erosion"));
        assert_ne!(name_color("Erosion"), name_color("Filter"));
        let c = name_color("");
        assert_eq!(c.a, 1.0);
    }
}
