//! The editor look: dense, square-cut and neutral, for professional tools whose content
//! should be the only colourful thing on screen.
//!
//! The values come from the design in `docs/astra-terrain/`. An application that draws its
//! own surfaces in this look takes their colours from [`EditorTones`].

use astra_core::{Color, FontFamily, FontWeight, Insets, LineHeight, TextStyle};
use std::time::Duration;

use crate::palette::Palette;
use crate::theme::{Anchors, Look, Metrics, Motion, Theme, ThemeKind, Typography};
use crate::widgets::{
    ComboStyle, DropIndicator, FrameStyle, Interaction, PopupStyle, SliderStyle, Styles, Underline,
};

const ACCENT: Color = Color::from_hex(0x086BCC);

/// Tones of the editor look beyond the [`Palette`]. The neutral ones belong to the look;
/// the accents move with the theme's accent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EditorTones {
    /// Gaps between docked panels, and the splitters in them.
    pub split: Color,
    /// Hairlines and outlines against a darker neighbour.
    pub edge: Color,
    /// Title bars, dock headers and lists set into a panel.
    pub recess: Color,
    /// The main toolbar.
    pub toolbar: Color,
    /// Section headers and open groups.
    pub header: Color,
    /// Hairlines within a panel.
    pub rule: Color,
    /// Short lines between controls in a row.
    pub divider: Color,
    /// A plain button.
    pub button: Color,
    /// A control under the pointer.
    pub hover: Color,
    /// Outline of a control under the pointer.
    pub hover_border: Color,
    /// The main action, and tools that are on.
    pub primary: Color,
    /// Value underlines, progress and the line over an open tab.
    pub line: Color,
    /// Outline of what has keyboard focus.
    pub focus: Color,
    /// A selected row.
    pub select: Color,
    /// An option that is on, over content.
    pub toggled: Color,
    /// A control being pressed.
    pub pressed: Color,
    /// Text and icons in the accent colour.
    pub accent_text: Color,
    /// Panels floating over content.
    pub overlay: Color,
    /// The hard shadow of floating panels and cards.
    pub shadow: Color,
    /// Selected cards on a canvas.
    pub selection: Color,
    /// Something finished or valid.
    pub positive: Color,
    /// Something that needs attention.
    pub warning: Color,
    /// Something failed or invalid.
    pub error: Color,
}

impl EditorTones {
    /// The tones for `styles`. They are meant for [`Look::Editor`], and the neutral ones
    /// for its dark kind; other looks get the nearest tone of their palette.
    #[must_use]
    pub fn resolve(styles: &Styles) -> Self {
        let p = &styles.palette;
        let a = &p.anchors;
        let grey = Color::from_hex;
        // The accent's variants keep their distance to it when a theme changes it.
        let near = |hex: u32| {
            let tone = Color::from_hex(hex);
            let move_by = |tone: f32, from: f32, to: f32| (tone + (to - from)).clamp(0., 1.);
            Color {
                r: move_by(tone.r, ACCENT.r, a.accent.r),
                g: move_by(tone.g, ACCENT.g, a.accent.g),
                b: move_by(tone.b, ACCENT.b, a.accent.b),
                a: 1.,
            }
        };
        let tones = Self {
            split: grey(0x101010),
            edge: grey(0x0D0D0D),
            recess: grey(0x191919),
            toolbar: grey(0x282828),
            header: p.surface_alt,
            rule: grey(0x363636),
            divider: p.separator,
            button: p.raised,
            hover: p.hover,
            hover_border: grey(0x626262),
            primary: a.accent,
            line: near(0x238AF0),
            focus: near(0x48A5FF),
            select: near(0x144B80),
            toggled: near(0x174875),
            pressed: near(0x0C5599),
            accent_text: near(0x90CAFF),
            overlay: grey(0x1B1B1B).with_alpha(250. / 255.),
            shadow: Color::BLACK.with_alpha(85. / 255.),
            selection: grey(0xFFA22B),
            positive: grey(0x75D5A5),
            warning: grey(0xFFC875),
            error: p.warning,
        };
        if styles.theme.look == Look::Editor && styles.theme.kind == ThemeKind::Dark {
            return tones;
        }
        Self {
            split: a.background,
            edge: a.border,
            recess: a.surface.mix(a.background, 0.6),
            toolbar: a.surface,
            rule: p.separator,
            hover_border: a.text_muted,
            line: a.accent,
            focus: a.accent,
            select: a.surface.mix(a.accent, 0.35),
            toggled: a.surface.mix(a.accent, 0.35),
            pressed: p.pressed,
            accent_text: a.accent,
            overlay: a.surface.with_alpha(0.98),
            ..tones
        }
    }
}

impl Styles {
    /// The look's own tones, if the theme is drawn in the editor look.
    pub(crate) fn editor(&self) -> Option<EditorTones> {
        (self.theme.look == Look::Editor).then(|| EditorTones::resolve(self))
    }
}

pub(crate) fn button_text(styles: &Styles) -> TextStyle {
    let body = styles.theme.typography.body.clone();
    body.with_weight(FontWeight::new(520.))
}

/// The controls of the look.
impl EditorTones {
    fn frame(self, styles: &Styles, state: Interaction, fill: Color, edge: Color) -> FrameStyle {
        let m = &styles.theme.metrics;
        let focused = state.focused && !state.disabled;
        FrameStyle {
            background: fill,
            border: if focused { self.focus } else { edge },
            border_width: m.border_width,
            radius: m.control_radius,
            focus_ring: if focused {
                self.focus
            } else {
                Color::TRANSPARENT
            },
            focus_ring_width: m.focus_ring_width,
            highlight: Color::TRANSPARENT,
            shadow: Color::TRANSPARENT,
        }
    }
    pub(crate) fn raised(self, styles: &Styles, state: Interaction) -> FrameStyle {
        let fill = if state.disabled {
            self.button.mix(styles.palette.anchors.surface, 0.5)
        } else if state.pressed {
            self.pressed
        } else if state.hovered {
            self.hover
        } else {
            self.button
        };
        self.frame(styles, state, fill, fill)
    }
    /// A button that is on, and the main one.
    pub(crate) fn lit(self, styles: &Styles, state: Interaction) -> FrameStyle {
        let fill = if state.pressed {
            self.pressed
        } else if state.hovered {
            self.primary.mix(self.line, 0.5)
        } else {
            self.primary
        };
        self.frame(styles, state, fill, fill)
    }
    pub(crate) fn field(self, styles: &Styles, state: Interaction) -> FrameStyle {
        let p = &styles.palette;
        let edge = if state.disabled {
            p.field_border.mix(p.anchors.surface, 0.5)
        } else if state.pressed {
            self.line
        } else if state.hovered {
            self.hover_border
        } else {
            p.field_border
        };
        let fill = if state.disabled {
            p.field.mix(p.anchors.surface, 0.5)
        } else {
            p.field
        };
        self.frame(styles, state, fill, edge)
    }
    pub(crate) fn slider(self, styles: &Styles, state: Interaction) -> SliderStyle {
        let (m, p) = (&styles.theme.metrics, &styles.palette);
        let ink = |color| {
            if state.disabled {
                p.text_disabled
            } else {
                color
            }
        };
        SliderStyle {
            frame: self.field(styles, state),
            fill: Color::TRANSPARENT,
            fill_radius: m.fill_radius,
            min_fill: 0.,
            marker: Color::TRANSPARENT,
            marker_width: 0.,
            marker_inset: 0.,
            text: styles
                .theme
                .typography
                .body
                .clone()
                .with_weight(FontWeight::MEDIUM),
            label_color: ink(p.anchors.text_muted),
            value_color: ink(p.text_strong),
            on_fill_color: ink(p.text_strong),
            label_inset: m.control_padding,
            value_inset: m.control_padding,
            height: m.control_height,
            underline: Some(Underline {
                color: ink(self.line),
                width: 2.,
                inset: (2., 1.),
                arrow: 12.,
            }),
        }
    }
    pub(crate) fn combo(self, styles: &Styles, state: Interaction) -> ComboStyle {
        let (m, p) = (&styles.theme.metrics, &styles.palette);
        let ink = |color| {
            if state.disabled {
                p.text_disabled
            } else {
                color
            }
        };
        ComboStyle {
            frame: self.field(styles, state),
            text: styles.theme.typography.body.clone(),
            text_color: ink(p.text_strong),
            placeholder_color: ink(p.anchors.text_muted),
            label_color: ink(p.anchors.text),
            text_inset: m.control_padding,
            indicator: DropIndicator::Chevron,
            arrow: ink(p.anchors.text),
            arrow_size: (6., 3.),
            arrow_stroke: 1.,
            button_width: 24.,
            button_light: Color::TRANSPARENT,
            button_shade: Color::TRANSPARENT,
            button_dark: Color::TRANSPARENT,
            height: m.combo_height,
        }
    }
    pub(crate) fn popup(self, styles: &Styles) -> PopupStyle {
        let (m, p) = (&styles.theme.metrics, &styles.palette);
        PopupStyle {
            background: self.recess,
            border: p.anchors.border,
            border_width: m.border_width,
            radius: m.card_radius,
            shadow: self.shadow,
            shadow_blur: 0.,
            shadow_offset: 3.,
            padding: 4.,
            max_rows: 12,
            item_height: 24.,
            item_inset: m.control_padding,
            text: styles.theme.typography.body.clone(),
            text_color: p.anchors.text,
            item_highlight: self.hover,
            highlight_text: p.text_strong,
            selected_text: p.text_strong,
            check: self.accent_text,
            item_radius: m.control_radius - 1.,
            gap: 1.,
        }
    }
}

pub(crate) fn palette(a: &Anchors) -> Palette {
    Palette {
        anchors: *a,
        surface_alt: a.surface.mix(Color::WHITE, 0.0548),
        hover: Color::from_hex(0x414141),
        pressed: Color::from_hex(0x505050),
        text_disabled: Color::from_hex(0x787878),
        text_strong: Color::WHITE,
        separator: Color::from_hex(0x494949),
        on_accent: Color::WHITE,
        field: Color::from_hex(0x101010),
        field_hover: Color::from_hex(0x131313),
        field_border: a.border,
        raised: Color::from_hex(0x353535),
        raised_hover: Color::from_hex(0x414141),
        busy: Color::from_hex(0x90CAFF),
        warning: Color::from_hex(0xFF8484),
        close: Color::from_hex(0xC93A34),
    }
}

impl Metrics {
    /// Sizes of the editor look: 22 px fields, 28 px buttons and 26 px rows.
    #[must_use]
    pub fn editor() -> Self {
        Self {
            border_width: 1.,
            control_radius: 3.,
            fill_radius: 1.,
            card_radius: 4.,
            control_height: 22.,
            button_height: 28.,
            combo_height: 22.,
            control_padding: 8.,
            row_spacing: 8.,
            card_padding: Insets::symmetric(2., 12.),
            section_title_height: 28.,
            spacing: 8.,
            focus_ring_width: 1.,
            menu_height: 30.,
            status_bar_height: 24.,
            check_size: 14.,
            toggle_width: 28.,
            toggle_height: 14.,
            title_bar_height: 30.,
            nav_item_height: 26.,
            icon_button_size: 26.,
            icon_size: 16.,
        }
    }
}

impl Typography {
    /// Text styles of the editor look: 12 px for controls, 11 px for everything else.
    #[must_use]
    pub fn editor(family: FontFamily) -> Self {
        let style = |size, weight| TextStyle {
            line_height: LineHeight::Absolute(16.),
            tabular: true,
            ..TextStyle::new(family.clone(), size).with_weight(FontWeight::new(weight))
        };
        Self {
            body: style(12., 450.),
            small: style(11., 450.),
            caption: style(11., 550.),
            title: style(12., 600.),
        }
    }
}

impl Theme {
    /// The editor look: neutral greys, small square-cut controls and one blue accent, for
    /// tools that show a lot at once.
    #[must_use]
    pub fn editor_dark() -> Self {
        Self {
            kind: ThemeKind::Dark,
            look: Look::Editor,
            anchors: Anchors {
                background: Color::from_hex(0x151515),
                surface: Color::from_hex(0x242424),
                text: Color::from_hex(0xD3D3D3),
                text_muted: Color::from_hex(0xB3B3B3),
                accent: ACCENT,
                border: Color::from_hex(0x424242),
                canvas: Color::from_hex(0x191919),
            },
            metrics: Metrics::editor(),
            typography: Typography::editor(FontFamily::SystemUi),
            motion: Motion {
                fast: Duration::from_millis(80),
                normal: Duration::from_millis(120),
                tooltip_delay: Duration::from_millis(450),
                ..Motion::default()
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accents_move_with_the_theme() {
        let blue = EditorTones::resolve(&Styles::new(Theme::editor_dark()));
        assert_eq!(blue.focus, Color::from_hex(0x48A5FF));
        assert_eq!(blue.pressed, Color::from_hex(0x0C5599));
        let mut theme = Theme::editor_dark();
        theme.anchors.accent = Color::from_hex(0x8A4BD0);
        let violet = EditorTones::resolve(&Styles::new(theme));
        assert!(violet.focus.r > blue.focus.r && violet.focus.g < blue.focus.g);
        assert_eq!(violet.header, blue.header);
    }

    #[test]
    fn text_reads_on_every_surface() {
        let styles = Styles::new(Theme::editor_dark());
        let t = EditorTones::resolve(&styles);
        for surface in [t.recess, t.toolbar, t.header, t.button, t.hover, t.overlay] {
            assert!(styles.palette.anchors.text.contrast(surface) >= 4.5);
        }
        for surface in [t.primary, t.select, t.toggled, t.pressed] {
            assert!(Color::WHITE.contrast(surface) >= 4.5);
        }
        assert!(t.accent_text.contrast(styles.palette.anchors.surface) >= 4.5);
    }
}
