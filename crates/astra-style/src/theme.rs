//! The theme: anchor colours, metrics, typography and motion.

use std::time::Duration;

use astra_core::{Color, Easing, FontFamily, FontWeight, Insets, TextStyle};

use crate::palette::Palette;

/// Whether a theme is light text on dark surfaces or the reverse. Tones are derived by
/// different rules for each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ThemeKind {
    /// Light text on dark surfaces.
    #[default]
    Dark,
    /// Dark text on light surfaces.
    Light,
}

/// The design a theme's controls are drawn in. Colours and sizes are the theme's own;
/// this decides the parts that are not a colour or a size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Look {
    /// Astra's own: filled cards, raised buttons, recessed fields, and sliders whose
    /// value is a quiet fill ending in a bright line.
    #[default]
    Astra,
    /// The reference application's: outlined cards, flat boxes, solid value fills and a
    /// bevelled drop-down button. Used to compare Astra with it pixel by pixel.
    Reference,
    /// For dense professional tools: flat, square-cut and neutral, with values underlined
    /// instead of filled and 1 px outlines instead of shadows.
    Editor,
}

/// The colours a theme author chooses. Every other tone is derived from these.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchors {
    /// The deepest layer: the workspace base under panels, and the status bar.
    pub background: Color,
    /// Panels, cards, menus and the window itself.
    pub surface: Color,
    /// Text and icons.
    pub text: Color,
    /// Secondary text: hints, units, the status bar.
    pub text_muted: Color,
    /// Selection, value fills, focus and links.
    pub accent: Color,
    /// Outlines of cards and controls.
    pub border: Color,
    /// The background of an infinite canvas, such as a node editor.
    pub canvas: Color,
}

/// Sizes and distances, in logical pixels. Never multiplied by the scale factor: the
/// renderer applies the scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    /// Width of outlines and separators.
    pub border_width: f32,
    /// Corner radius of controls such as buttons, fields and slider rows.
    pub control_radius: f32,
    /// Corner radius of value fills inside controls.
    pub fill_radius: f32,
    /// Corner radius of cards and popups.
    pub card_radius: f32,
    /// Height of a one-line field or slider row.
    pub control_height: f32,
    /// Height of a push button.
    pub button_height: f32,
    /// Height of a combo box.
    pub combo_height: f32,
    /// Horizontal space between a control's edge and its text.
    pub control_padding: f32,
    /// Vertical space between consecutive rows in a panel.
    pub row_spacing: f32,
    /// Space between a card's outer edge (its outline included) and its content.
    pub card_padding: Insets,
    /// Vertical space taken by a section title above its card.
    pub section_title_height: f32,
    /// Space between unrelated groups.
    pub spacing: f32,
    /// Width of the keyboard focus ring.
    pub focus_ring_width: f32,
    /// Height of the window's menu row.
    pub menu_height: f32,
    /// Height of the status bar.
    pub status_bar_height: f32,
    /// Size of the square indicator of a check box.
    pub check_size: f32,
    /// Width of a toggle switch's track.
    pub toggle_width: f32,
    /// Height of a toggle switch's track.
    pub toggle_height: f32,
    /// Height of a title bar the application draws, where the platform does not decide.
    pub title_bar_height: f32,
    /// Height of a row in a sidebar.
    pub nav_item_height: f32,
    /// Side of a button showing only an icon.
    pub icon_button_size: f32,
    /// Side of the square an icon is drawn in.
    pub icon_size: f32,
}

impl Default for Metrics {
    /// The metrics of Astra's own dark and light presets.
    fn default() -> Self {
        Self {
            border_width: 1.0,
            control_radius: 7.0,
            fill_radius: 2.0,
            card_radius: 12.0,
            control_height: 32.0,
            button_height: 32.0,
            combo_height: 32.0,
            control_padding: 12.0,
            row_spacing: 6.0,
            card_padding: Insets::uniform(14.0),
            section_title_height: 40.0,
            spacing: 10.0,
            focus_ring_width: 3.0,
            menu_height: 40.0,
            status_bar_height: 28.0,
            check_size: 18.0,
            toggle_width: 34.0,
            toggle_height: 20.0,
            title_bar_height: 48.0,
            nav_item_height: 32.0,
            icon_button_size: 30.0,
            icon_size: 16.0,
        }
    }
}

impl Metrics {
    /// The metrics of the reference application, measured from its captures.
    #[must_use]
    pub fn reference() -> Self {
        Self {
            border_width: 1.0,
            control_radius: 2.0,
            fill_radius: 1.0,
            card_radius: 3.0,
            // Measured: slider rows 22, push buttons 24, combo boxes 26.
            control_height: 22.0,
            button_height: 24.0,
            combo_height: 26.0,
            control_padding: 10.0,
            row_spacing: 4.0,
            // Measured: rows start 13 px in from the left edge and end 12 px before the
            // right; the outline and a 4 px gap separate them from the top and bottom.
            card_padding: Insets {
                top: 5.0,
                right: 12.0,
                bottom: 5.0,
                left: 13.0,
            },
            section_title_height: 38.0,
            spacing: 8.0,
            focus_ring_width: 1.0,
            menu_height: 30.0,
            status_bar_height: 26.0,
            check_size: 14.0,
            // Inferred: the reference has a toggle switch but no measured one; a pill
            // twice as wide as it is tall, as tall as the check box.
            toggle_width: 28.0,
            toggle_height: 14.0,
            // The reference's title bar holds its menu row. The others are inferred from
            // its field height.
            title_bar_height: 30.0,
            nav_item_height: 25.0,
            icon_button_size: 25.0,
            icon_size: 14.0,
        }
    }
}

/// Text styles by role.
#[derive(Clone, Debug, PartialEq)]
pub struct Typography {
    /// Labels, values, menus and buttons.
    pub body: TextStyle,
    /// Dense lists and secondary information.
    pub small: TextStyle,
    /// Chips and badges.
    pub caption: TextStyle,
    /// Section and panel titles.
    pub title: TextStyle,
}

impl Typography {
    /// Astra's sizes in `family`: 13 px text, with titles in a heavier weight.
    #[must_use]
    pub fn new(family: FontFamily) -> Self {
        let style = |size| TextStyle::new(family.clone(), size);
        Self {
            body: style(13.0),
            small: style(12.0),
            caption: style(11.0),
            title: style(13.0).with_weight(FontWeight::SEMI_BOLD),
        }
    }

    /// The reference application's sizes (12, 10.67 and 10 px) in `family`.
    #[must_use]
    pub fn reference(family: FontFamily) -> Self {
        let style = |size| TextStyle::new(family.clone(), size);
        Self {
            body: style(12.0),
            small: style(32.0 / 3.0),
            caption: style(10.0),
            title: style(12.0),
        }
    }
}

impl Default for Typography {
    fn default() -> Self {
        Self::new(FontFamily::SystemUi)
    }
}

/// Durations and easing of interface transitions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    /// Hover and press feedback.
    pub fast: Duration,
    /// Opening and closing sections, popups and panels.
    pub normal: Duration,
    /// The curve for both.
    pub easing: Easing,
    /// How long the pointer rests on a widget before its tooltip shows. A wait, not an
    /// animation, so [`Motion::NONE`] keeps it.
    pub tooltip_delay: Duration,
    /// Time after leaving a visible tooltip during which another appears immediately.
    pub tooltip_grace: Duration,
    /// How long a text caret stays shown, then hidden, while it blinks. Zero keeps it
    /// shown, as [`Motion::NONE`] does.
    pub caret_blink: Duration,
    /// How long after the last keystroke or click a caret keeps blinking before it stays
    /// shown, so an idle text field wakes nothing.
    pub caret_blink_timeout: Duration,
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            fast: Duration::from_millis(100),
            normal: Duration::from_millis(200),
            easing: Easing::EaseOut,
            // Qt's default wake-up delay for tooltips.
            tooltip_delay: Duration::from_millis(700),
            tooltip_grace: Duration::from_millis(400),
            // Half of Qt's default cursor flash time, 1000 ms per cycle.
            caret_blink: Duration::from_millis(500),
            // GTK's default.
            caret_blink_timeout: Duration::from_secs(10),
        }
    }
}

impl Motion {
    /// No animation: every transition completes at once. For tests, screenshots and
    /// users who ask for reduced motion.
    pub const NONE: Self = Self {
        fast: Duration::ZERO,
        normal: Duration::ZERO,
        easing: Easing::Linear,
        tooltip_delay: Duration::from_millis(700),
        tooltip_grace: Duration::from_millis(400),
        caret_blink: Duration::ZERO,
        caret_blink_timeout: Duration::ZERO,
    };
}

/// Everything that decides how the interface looks. Small and plain, so it can be edited
/// and saved; [`Theme::palette`] derives the full set of tones from it.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    /// Dark or light.
    pub kind: ThemeKind,
    /// The design controls are drawn in.
    pub look: Look,
    /// The chosen colours.
    pub anchors: Anchors,
    /// Sizes and distances.
    pub metrics: Metrics,
    /// Text styles.
    pub typography: Typography,
    /// Transitions.
    pub motion: Motion,
}

impl Theme {
    /// The dark preset: near-black surfaces, content darkest and panels a step above it,
    /// with an amber accent, the colour of contour lines on a map.
    #[must_use]
    pub fn dark() -> Self {
        Self {
            kind: ThemeKind::Dark,
            look: Look::Astra,
            anchors: Anchors {
                background: Color::from_hex(0x0C0D10),
                surface: Color::from_hex(0x15171B),
                text: Color::from_hex(0xECEEF1),
                text_muted: Color::from_hex(0x949BA5),
                accent: Color::from_hex(0xEBB04B),
                border: Color::from_hex(0x2A2D33),
                canvas: Color::from_hex(0x060708),
            },
            metrics: Metrics::default(),
            typography: Typography::default(),
            motion: Motion::default(),
        }
    }

    /// The light preset: pale slate surfaces with a deeper amber.
    #[must_use]
    pub fn light() -> Self {
        Self {
            kind: ThemeKind::Light,
            look: Look::Astra,
            anchors: Anchors {
                background: Color::from_hex(0xE4E8EC),
                surface: Color::from_hex(0xF7F9FA),
                text: Color::from_hex(0x1D242B),
                text_muted: Color::from_hex(0x55616D),
                accent: Color::from_hex(0xA8670B),
                border: Color::from_hex(0xC9D1D9),
                canvas: Color::from_hex(0xEDF0F3),
            },
            metrics: Metrics::default(),
            typography: Typography::default(),
            motion: Motion::default(),
        }
    }

    /// The reference application's dark theme, as measured.
    #[must_use]
    pub fn reference_dark() -> Self {
        Self {
            kind: ThemeKind::Dark,
            look: Look::Reference,
            anchors: Anchors {
                background: Color::from_hex(0x191919),
                surface: Color::from_hex(0x2B2B2B),
                text: Color::from_hex(0xF4F4F5),
                text_muted: Color::from_hex(0x949495),
                accent: Color::from_hex(0x5E81AC),
                border: Color::from_hex(0x5B5B5B),
                canvas: Color::from_hex(0x2B2B2B),
            },
            metrics: Metrics::reference(),
            typography: Typography::reference(FontFamily::SansSerif),
            motion: Motion::default(),
        }
    }

    /// The reference application's light theme.
    #[must_use]
    pub fn reference_light() -> Self {
        Self {
            kind: ThemeKind::Light,
            look: Look::Reference,
            anchors: Anchors {
                background: Color::from_hex(0xE1E2E4),
                surface: Color::from_hex(0xEDEDED),
                text: Color::from_hex(0x1C1E21),
                text_muted: Color::from_hex(0x5E636A),
                accent: Color::from_hex(0x3B679B),
                border: Color::from_hex(0xC3C7CE),
                canvas: Color::from_hex(0xE1E2E4),
            },
            metrics: Metrics::reference(),
            typography: Typography::reference(FontFamily::SansSerif),
            motion: Motion::default(),
        }
    }

    /// The same theme with every text style in `family`.
    #[must_use]
    pub fn with_font_family(mut self, family: FontFamily) -> Self {
        for style in [
            &mut self.typography.body,
            &mut self.typography.small,
            &mut self.typography.caption,
            &mut self.typography.title,
        ] {
            style.family = family.clone();
        }
        self
    }

    /// Every tone, derived from the anchors.
    #[must_use]
    pub fn palette(&self) -> Palette {
        Palette::derive(self.look, self.kind, &self.anchors)
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::dark()
    }
}
