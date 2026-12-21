//! Styles of the application's frame: title bar, sidebar rows and icon buttons.
//!
//! These sit directly on the window's base or on a panel, so their hover and selected
//! tones are the text colour at a low opacity, which works on either.

use astra_core::{Color, TextStyle};

use crate::theme::ThemeKind;
use crate::widgets::{Interaction, Styles};

/// The tone laid over a surface under a quiet control in `state`.
fn wash(styles: &Styles, state: Interaction) -> Color {
    let dark = styles.theme.kind == ThemeKind::Dark;
    let amount = match (state.disabled, state.pressed, state.selected, state.hovered) {
        (true, ..) => 0.0,
        (_, true, ..) => 0.13,
        (_, _, true, _) => 0.09,
        (_, _, _, true) => 0.06,
        _ => 0.0,
    };
    // Dark text on a light surface shows more at the same opacity.
    let amount = if dark { amount } else { amount * 0.85 };
    styles.palette.anchors.text.with_alpha(amount)
}

/// How a title bar looks.
#[derive(Clone, Debug, PartialEq)]
pub struct TitleBarStyle {
    /// Height, where the platform does not decide it.
    pub height: f32,
    /// From the window's sides, or the window buttons, to the content.
    pub padding: f32,
    /// Between items.
    pub spacing: f32,
    /// Width of each window button the bar draws.
    pub button_width: f32,
}

impl TitleBarStyle {
    /// The default title bar.
    #[must_use]
    pub fn resolve(styles: &Styles) -> Self {
        let m = &styles.theme.metrics;
        Self {
            height: m.title_bar_height,
            padding: m.spacing,
            spacing: m.spacing,
            button_width: match styles.theme.look {
                crate::Look::Editor => 44.0,
                _ => m.title_bar_height.min(46.0),
            },
        }
    }
}

/// How a window button drawn by the title bar looks: minimise, maximise, close.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowButtonStyle {
    /// Interior; transparent at rest.
    pub background: Color,
    /// The glyph.
    pub glyph: Color,
    /// Side of the square the glyph is drawn in.
    pub glyph_size: f32,
}

impl WindowButtonStyle {
    /// The default window button. `closes` for the close button, which turns red.
    #[must_use]
    pub fn resolve(styles: &Styles, state: Interaction, closes: bool) -> Self {
        let p = &styles.palette;
        let mut style = Self {
            background: wash(styles, state),
            glyph: p.anchors.text,
            glyph_size: styles.theme.metrics.icon_size,
        };
        if closes && (state.hovered || state.pressed) {
            style.background = if state.pressed {
                p.close.mix(Color::BLACK, 0.18)
            } else {
                p.close
            };
            style.glyph = Color::WHITE;
        }
        style
    }
}

/// How a button showing only an icon looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IconButtonStyle {
    /// Interior; transparent at rest.
    pub background: Color,
    /// Corner radius.
    pub radius: f32,
    /// The icon.
    pub icon: Color,
    /// Side of the square the icon is drawn in.
    pub icon_size: f32,
    /// Side of the button.
    pub size: f32,
    /// Focus ring colour; transparent for none.
    pub focus_ring: Color,
    /// Focus ring width.
    pub focus_ring_width: f32,
}

impl IconButtonStyle {
    /// The default icon button. Selected shows that what it toggles is on.
    #[must_use]
    pub fn resolve(styles: &Styles, state: Interaction) -> Self {
        let (m, p) = (&styles.theme.metrics, &styles.palette);
        if let Some(t) = styles.editor() {
            let on = state.selected && !state.disabled;
            let frame = if on {
                t.lit(styles, state)
            } else {
                t.raised(styles, state)
            };
            let quiet = !on && !state.hovered && !state.pressed;
            return Self {
                background: if quiet || state.disabled {
                    Color::TRANSPARENT
                } else {
                    frame.background
                },
                radius: frame.radius,
                icon: if state.disabled {
                    p.text_disabled
                } else if on || state.pressed {
                    p.on_accent
                } else {
                    p.anchors.text
                },
                icon_size: m.icon_size,
                size: m.icon_button_size,
                focus_ring: frame.focus_ring,
                focus_ring_width: 2.,
            };
        }
        Self {
            // Being on shows in the icon alone, so that a row of toggles stays quiet.
            background: wash(
                styles,
                Interaction {
                    selected: false,
                    ..state
                },
            ),
            radius: m.control_radius,
            icon: if state.disabled {
                p.text_disabled
            } else if state.selected || state.hovered {
                p.anchors.text
            } else {
                p.anchors.text_muted
            },
            icon_size: m.icon_size,
            size: m.icon_button_size,
            focus_ring: if state.focused {
                p.anchors.accent
            } else {
                Color::TRANSPARENT
            },
            focus_ring_width: m.border_width * 1.5,
        }
    }
}

/// How a row of a sidebar looks: an optional icon, a name, and a short note at the right.
#[derive(Clone, Debug, PartialEq)]
pub struct NavItemStyle {
    /// Interior; transparent at rest.
    pub background: Color,
    /// Corner radius.
    pub radius: f32,
    /// Height of the row.
    pub height: f32,
    /// From the row's sides to its content.
    pub padding: f32,
    /// Between the icon, the name and the note.
    pub gap: f32,
    /// Name font.
    pub text: TextStyle,
    /// Name colour.
    pub text_color: Color,
    /// Note font.
    pub note: TextStyle,
    /// Note colour.
    pub note_color: Color,
    /// Icon colour.
    pub icon: Color,
    /// Side of the square the icon is drawn in.
    pub icon_size: f32,
    /// Focus ring colour; transparent for none.
    pub focus_ring: Color,
    /// Focus ring width.
    pub focus_ring_width: f32,
}

impl NavItemStyle {
    /// The default sidebar row.
    #[must_use]
    pub fn resolve(styles: &Styles, state: Interaction) -> Self {
        let (m, p) = (&styles.theme.metrics, &styles.palette);
        let quiet = p.anchors.text_muted;
        let button = IconButtonStyle::resolve(styles, state);
        let on = state.selected || state.hovered;
        let (text_color, note_color, icon) = if state.disabled {
            (p.text_disabled, p.text_disabled, p.text_disabled)
        } else {
            (
                if on {
                    p.anchors.text
                } else {
                    p.anchors.text.mix(quiet, 0.4)
                },
                quiet,
                if state.selected {
                    p.anchors.accent
                } else {
                    quiet
                },
            )
        };
        Self {
            background: wash(styles, state),
            radius: m.control_radius,
            height: m.nav_item_height,
            padding: m.spacing,
            gap: m.spacing,
            text: styles.theme.typography.body.clone(),
            text_color,
            note: styles.theme.typography.small.clone(),
            note_color,
            icon,
            icon_size: m.icon_size,
            focus_ring: button.focus_ring,
            focus_ring_width: button.focus_ring_width,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Theme;

    #[test]
    fn rows_stay_readable_in_every_state_and_preset() {
        for theme in [
            Theme::dark(),
            Theme::light(),
            Theme::reference_dark(),
            Theme::reference_light(),
            Theme::editor_dark(),
        ] {
            let styles = Styles::new(theme);
            for bits in 0..8 {
                let state = Interaction {
                    hovered: bits & 1 != 0,
                    pressed: bits & 2 != 0,
                    selected: bits & 4 != 0,
                    ..Interaction::default()
                };
                let row = NavItemStyle::resolve(&styles, state);
                for base in [
                    styles.palette.anchors.background,
                    styles.palette.anchors.surface,
                ] {
                    let shown = base.mix(row.background.with_alpha(1.0), row.background.a);
                    let contrast = row.text_color.contrast(shown);
                    assert!(contrast >= 4.5, "{contrast} in {state:?}");
                }
            }
        }
    }

    #[test]
    fn only_the_close_button_turns_red() {
        let styles = Styles::new(Theme::dark());
        let hovered = Interaction {
            hovered: true,
            ..Interaction::default()
        };
        let close = WindowButtonStyle::resolve(&styles, hovered, true);
        assert_eq!(close.background, styles.palette.close);
        let other = WindowButtonStyle::resolve(&styles, hovered, false);
        assert!(other.background.a < 0.2);
    }
}

/// Strips and gaps between the parts of a window: tool rails, status bars, tabs over their
/// pages, and splitters.
#[derive(Clone, Debug, PartialEq)]
pub struct ShellStyle {
    /// Behind a tool rail or a status bar.
    pub background: Color,
    /// Outline of a strip; transparent for none.
    pub border: Color,
    /// Outline width.
    pub border_width: f32,
    /// Corner radius of a strip.
    pub radius: f32,
    /// From the ends of a tool rail to its first and last tool.
    pub rail_inset: f32,
    /// Between a row of tabs and the page below.
    pub tab_gap: f32,
    /// Between the panes of a splitter.
    pub splitter_gap: f32,
    /// Length and thickness of the handle in the middle of a splitter. `None` draws a line
    /// along the whole gap.
    pub handle: Option<(f32, f32)>,
}

impl ShellStyle {
    /// Resolve for the current theme.
    #[must_use]
    pub fn resolve(styles: &Styles) -> Self {
        let (m, p) = (&styles.theme.metrics, &styles.palette);
        let base = Self {
            background: p.anchors.surface,
            border: Color::TRANSPARENT,
            border_width: m.border_width,
            radius: 0.,
            rail_inset: 0.,
            tab_gap: 0.,
            splitter_gap: m.row_spacing,
            handle: None,
        };
        if !styles.is_modern() {
            return base;
        }
        if let Some(t) = styles.editor() {
            return Self {
                background: t.split,
                splitter_gap: 4.,
                ..base
            };
        }
        // Everything between cards is a card or an even gap.
        Self {
            border: p.separator,
            radius: m.control_radius + 2.,
            rail_inset: m.row_spacing,
            tab_gap: m.row_spacing + 2.,
            splitter_gap: m.row_spacing * 2.,
            handle: Some((m.control_height, m.focus_ring_width)),
            ..base
        }
    }
}
