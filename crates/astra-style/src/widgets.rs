//! One style struct per widget, and the default resolver for each: a plain function from
//! the theme, its palette and the widget's interaction state to concrete values.
//!
//! Widgets paint only with what their style holds. An application changes a widget's
//! look by setting fields on the resolved struct or by supplying its own resolver; it
//! never needs to know how a default was derived.

use astra_core::{Color, TextStyle};

use crate::palette::Palette;
use crate::theme::Theme;

/// The interaction state a style is resolved for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Interaction {
    /// The pointer is over the widget.
    pub hovered: bool,
    /// The widget is being pressed or dragged.
    pub pressed: bool,
    /// The widget has keyboard focus.
    pub focused: bool,
    /// The widget does not accept input.
    pub disabled: bool,
    /// The widget is on, checked or selected.
    pub selected: bool,
}

/// A theme together with its derived palette: what resolvers read. Built once per theme
/// change with [`Styles::new`].
#[derive(Clone, Debug, PartialEq)]
pub struct Styles {
    /// The theme.
    pub theme: Theme,
    /// Its palette.
    pub palette: Palette,
}

impl Styles {
    /// Derives the palette for `theme`.
    #[must_use]
    pub fn new(theme: Theme) -> Self {
        let palette = theme.palette();
        Self { theme, palette }
    }
}

impl Default for Styles {
    fn default() -> Self {
        Self::new(Theme::default())
    }
}

/// The role of a piece of text, which decides its style and colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextRole {
    /// Ordinary interface text.
    #[default]
    Body,
    /// Titles of sections and panels.
    Title,
    /// Secondary text.
    Muted,
    /// Dense lists.
    Small,
    /// Chips and badges.
    Caption,
}

/// How a label looks.
#[derive(Clone, Debug, PartialEq)]
pub struct LabelStyle {
    /// Font, size and weight.
    pub text: TextStyle,
    /// Colour.
    pub color: Color,
}

impl LabelStyle {
    /// The default look for `role`.
    #[must_use]
    pub fn resolve(styles: &Styles, role: TextRole, state: Interaction) -> Self {
        let (t, p) = (&styles.theme.typography, &styles.palette);
        let (text, color) = match role {
            TextRole::Body => (t.body.clone(), p.anchors.text),
            TextRole::Title => (t.title.clone(), p.text_strong),
            TextRole::Muted => (t.body.clone(), p.anchors.text_muted),
            TextRole::Small => (t.small.clone(), p.anchors.text),
            TextRole::Caption => (t.caption.clone(), p.anchors.text),
        };
        let color = if state.disabled {
            p.text_disabled
        } else {
            color
        };
        Self { text, color }
    }
}

/// The box shared by buttons, fields, slider rows and combo boxes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameStyle {
    /// Interior.
    pub background: Color,
    /// Outline colour.
    pub border: Color,
    /// Outline width; zero for none.
    pub border_width: f32,
    /// Corner radius.
    pub radius: f32,
    /// Keyboard focus ring colour, drawn when focused. Transparent for none.
    pub focus_ring: Color,
    /// Focus ring width.
    pub focus_ring_width: f32,
}

impl FrameStyle {
    /// `t` of the way from `self` to `other`, colours mixed and sizes interpolated; for
    /// transitions between states.
    #[must_use]
    pub fn mix(self, other: FrameStyle, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let lerp = |a: f32, b: f32| a + (b - a) * t;
        Self {
            background: self.background.mix(other.background, t),
            border: self.border.mix(other.border, t),
            border_width: lerp(self.border_width, other.border_width),
            radius: lerp(self.radius, other.radius),
            focus_ring: self.focus_ring.mix(other.focus_ring, t),
            focus_ring_width: lerp(self.focus_ring_width, other.focus_ring_width),
        }
    }

    /// The default control frame.
    #[must_use]
    pub fn control(styles: &Styles, state: Interaction) -> Self {
        let (m, p) = (&styles.theme.metrics, &styles.palette);
        let background = if state.disabled {
            p.field.mix(p.anchors.surface, 0.5)
        } else if state.pressed {
            p.field.mix(p.pressed, 0.5)
        } else if state.hovered {
            p.field_hover
        } else {
            p.field
        };
        Self {
            background,
            border: p.field_border,
            border_width: m.border_width,
            radius: m.control_radius,
            focus_ring: if state.focused {
                p.anchors.accent
            } else {
                Color::TRANSPARENT
            },
            focus_ring_width: m.focus_ring_width,
        }
    }
}

/// How a push button looks.
#[derive(Clone, Debug, PartialEq)]
pub struct ButtonStyle {
    /// The box.
    pub frame: FrameStyle,
    /// Label font.
    pub text: TextStyle,
    /// Label colour.
    pub text_color: Color,
    /// Preferred height.
    pub height: f32,
    /// Horizontal space between the edge and the label.
    pub padding: f32,
}

impl ButtonStyle {
    /// The default button.
    #[must_use]
    pub fn resolve(styles: &Styles, state: Interaction) -> Self {
        let (m, p) = (&styles.theme.metrics, &styles.palette);
        let mut frame = FrameStyle::control(styles, state);
        // Measured: push buttons are outlined in the border colour.
        frame.border = p.anchors.border;
        Self {
            frame,
            text: styles.theme.typography.body.clone(),
            text_color: if state.disabled {
                p.text_disabled
            } else {
                p.anchors.text
            },
            height: m.button_height,
            padding: m.control_padding,
        }
    }
}

/// How a slider row looks: a field-like box with a value fill, a label at the left and
/// the value at the right, as in the reference's attribute panels.
#[derive(Clone, Debug, PartialEq)]
pub struct SliderStyle {
    /// The box.
    pub frame: FrameStyle,
    /// The value fill, drawn inside the outline.
    pub fill: Color,
    /// Corner radius of the fill.
    pub fill_radius: f32,
    /// Label and value font.
    pub text: TextStyle,
    /// Label colour.
    pub label_color: Color,
    /// Value colour.
    pub value_color: Color,
    /// Label and value colour where they lie over the fill.
    pub on_fill_color: Color,
    /// From the left edge to the label.
    pub label_inset: f32,
    /// From the value to the right edge.
    pub value_inset: f32,
    /// Preferred height.
    pub height: f32,
}

impl SliderStyle {
    /// The default slider row.
    #[must_use]
    pub fn resolve(styles: &Styles, state: Interaction) -> Self {
        let (m, p) = (&styles.theme.metrics, &styles.palette);
        let text_color = if state.disabled {
            p.text_disabled
        } else {
            p.anchors.text
        };
        let fill = if state.disabled {
            p.anchors.accent.mix(p.field, 0.6)
        } else if state.pressed || state.hovered {
            p.anchors.accent.mix(Color::WHITE, 0.08)
        } else {
            p.anchors.accent
        };
        Self {
            frame: FrameStyle::control(
                styles,
                Interaction {
                    // The fill shows the interaction; the box keeps its colour.
                    hovered: false,
                    pressed: false,
                    ..state
                },
            ),
            // Text keeps its colour over the fill where that reaches 3:1, the minimum for
            // interface elements, as in the dark preset (3.75:1, the reference's look);
            // otherwise it takes the on-accent colour there (light preset: 2.9:1 becomes
            // 5.8:1).
            on_fill_color: if state.disabled || text_color.contrast(fill) >= 3.0 {
                text_color
            } else {
                p.on_accent
            },
            fill,
            fill_radius: m.fill_radius,
            text: styles.theme.typography.body.clone(),
            label_color: text_color,
            value_color: text_color,
            // Measured: labels start 10.5 px into the row, values end 10 px before it.
            label_inset: m.control_padding + 0.5,
            value_inset: m.control_padding,
            height: m.control_height,
        }
    }
}

/// How a combo box looks.
#[derive(Clone, Debug, PartialEq)]
pub struct ComboStyle {
    /// The box.
    pub frame: FrameStyle,
    /// Value font.
    pub text: TextStyle,
    /// Value colour.
    pub text_color: Color,
    /// From the box's left edge to the value.
    pub text_inset: f32,
    /// The drop-down arrow.
    pub arrow: Color,
    /// Width and height of the arrow, a downward triangle.
    pub arrow_size: (f32, f32),
    /// Width of the drop-down button at the box's right end.
    pub button_width: f32,
    /// The drop-down button's light top and left edge.
    pub button_light: Color,
    /// The drop-down button's inner shadow on its bottom and right.
    pub button_shade: Color,
    /// The drop-down button's outer shadow on its bottom and right.
    pub button_dark: Color,
    /// Preferred height.
    pub height: f32,
}

impl ComboStyle {
    /// The default combo box.
    #[must_use]
    pub fn resolve(styles: &Styles, state: Interaction) -> Self {
        let (m, p) = (&styles.theme.metrics, &styles.palette);
        let text_color = if state.disabled {
            p.text_disabled
        } else {
            p.anchors.text
        };
        let mut frame = FrameStyle::control(styles, state);
        // Measured: combo boxes are outlined in the border colour, not the field outline.
        frame.border = p.anchors.border;
        Self {
            frame,
            text: styles.theme.typography.body.clone(),
            text_color,
            // Measured: the value's origin is 5 px into the box.
            text_inset: 5.0,
            // Fitted: the arrow measures #B5B5B6, text 37% toward the field.
            arrow: text_color.mix(p.field, 0.37),
            // Measured: 8 px wide at a top edge on a half pixel, 4 px to the apex.
            arrow_size: (8.0, 4.0),
            // Measured: a raised 15 px button inside the right end, bevelled light at the
            // top and left (#565656), dark at the bottom and right (#323232, #191919).
            button_width: 15.0,
            button_light: p.field.mix(Color::WHITE, 0.06),
            button_shade: p.field.mix(p.anchors.background, 0.5),
            button_dark: p.anchors.background,
            height: m.combo_height,
        }
    }
}

/// How a single-line text field looks.
#[derive(Clone, Debug, PartialEq)]
pub struct TextFieldStyle {
    /// The box.
    pub frame: FrameStyle,
    /// Text font.
    pub text: TextStyle,
    /// Text colour.
    pub text_color: Color,
    /// Colour of the hint shown while the field is empty.
    pub placeholder_color: Color,
    /// From the box's left and right edges to the text.
    pub text_inset: f32,
    /// Behind selected text.
    pub selection: Color,
    /// Selected text.
    pub selected_text_color: Color,
    /// The caret.
    pub caret: Color,
    /// Caret width.
    pub caret_width: f32,
    /// Underline of text an input method is composing.
    pub composition_underline: Color,
    /// Preferred height.
    pub height: f32,
}

impl TextFieldStyle {
    /// The default text field. A selection shows in a quieter tone while the field is not
    /// focused.
    #[must_use]
    pub fn resolve(styles: &Styles, state: Interaction) -> Self {
        let (m, p) = (&styles.theme.metrics, &styles.palette);
        let text_color = if state.disabled {
            p.text_disabled
        } else {
            p.anchors.text
        };
        // A field takes text, so it does not darken while pressed.
        let frame = FrameStyle::control(
            styles,
            Interaction {
                pressed: false,
                ..state
            },
        );
        let (selection, selected_text_color) = if state.focused {
            (p.anchors.accent, p.on_accent)
        } else {
            // Kept but inactive, as Qt shows a selection in an unfocused field.
            (p.anchors.accent.mix(p.field, 0.6), text_color)
        };
        Self {
            frame,
            text: styles.theme.typography.body.clone(),
            text_color,
            placeholder_color: if state.disabled {
                p.text_disabled
            } else {
                p.anchors.text_muted
            },
            // As the combo box's value, so values line up down a panel.
            text_inset: 5.0,
            selection,
            selected_text_color,
            caret: p.anchors.text,
            caret_width: 1.0,
            composition_underline: text_color,
            height: m.combo_height,
        }
    }
}

/// How a popup list looks: a combo box's options, and later menus.
#[derive(Clone, Debug, PartialEq)]
pub struct PopupStyle {
    /// Interior.
    pub background: Color,
    /// Outline colour.
    pub border: Color,
    /// Outline width.
    pub border_width: f32,
    /// Corner radius.
    pub radius: f32,
    /// Shadow colour; transparent for none.
    pub shadow: Color,
    /// Shadow blur.
    pub shadow_blur: f32,
    /// Shadow offset downward.
    pub shadow_offset: f32,
    /// Between the outline and the first and last item.
    pub padding: f32,
    /// Height of one item.
    pub item_height: f32,
    /// From an item's left edge to its text.
    pub item_inset: f32,
    /// Item text font.
    pub text: TextStyle,
    /// Item text colour.
    pub text_color: Color,
    /// Background of the item under the pointer or keyboard highlight.
    pub item_highlight: Color,
    /// Text colour of the highlighted item.
    pub highlight_text: Color,
    /// Text colour of the item currently chosen.
    pub selected_text: Color,
    /// Gap between the control and its popup.
    pub gap: f32,
}

impl PopupStyle {
    /// The default popup.
    #[must_use]
    pub fn resolve(styles: &Styles) -> Self {
        let (m, p) = (&styles.theme.metrics, &styles.palette);
        Self {
            background: p.anchors.surface,
            border: p.anchors.border,
            border_width: m.border_width,
            radius: m.card_radius,
            shadow: Color::BLACK.with_alpha(0.35),
            shadow_blur: 12.0,
            shadow_offset: 4.0,
            padding: 3.0,
            item_height: m.control_height - 3.0,
            item_inset: 6.5,
            text: styles.theme.typography.body.clone(),
            text_color: p.anchors.text,
            item_highlight: p.anchors.accent,
            highlight_text: p.on_accent,
            selected_text: p.text_strong,
            gap: 2.0,
        }
    }
}

/// How a check box looks.
#[derive(Clone, Debug, PartialEq)]
pub struct CheckStyle {
    /// The indicator box.
    pub frame: FrameStyle,
    /// The indicator's interior when checked.
    pub checked_background: Color,
    /// The check mark.
    pub mark: Color,
    /// Side of the indicator.
    pub size: f32,
    /// Label font.
    pub text: TextStyle,
    /// Label colour.
    pub text_color: Color,
    /// Between the indicator and the label.
    pub gap: f32,
}

impl CheckStyle {
    /// The default check box.
    #[must_use]
    pub fn resolve(styles: &Styles, state: Interaction) -> Self {
        let (m, p) = (&styles.theme.metrics, &styles.palette);
        Self {
            frame: FrameStyle::control(styles, state),
            checked_background: if state.disabled {
                p.anchors.accent.mix(p.field, 0.6)
            } else {
                p.anchors.accent
            },
            mark: p.on_accent,
            size: m.check_size,
            text: styles.theme.typography.body.clone(),
            text_color: if state.disabled {
                p.text_disabled
            } else {
                p.anchors.text
            },
            gap: m.spacing,
        }
    }
}

/// How a toggle switch looks: a pill-shaped track with a round thumb that slides to the
/// right when on.
#[derive(Clone, Debug, PartialEq)]
pub struct ToggleStyle {
    /// Track interior when off.
    pub track: Color,
    /// Track interior when on.
    pub track_on: Color,
    /// Track outline when off; when on, the outline takes the on colour.
    pub track_border: Color,
    /// Outline width.
    pub border_width: f32,
    /// The thumb when off.
    pub thumb: Color,
    /// The thumb when on.
    pub thumb_on: Color,
    /// Track width.
    pub width: f32,
    /// Track height.
    pub height: f32,
    /// Between the track's edge and the thumb.
    pub thumb_inset: f32,
    /// Focus ring colour.
    pub focus_ring: Color,
    /// Focus ring width.
    pub focus_ring_width: f32,
    /// Label font.
    pub text: TextStyle,
    /// Label colour.
    pub text_color: Color,
    /// Between the track and the label.
    pub gap: f32,
}

impl ToggleStyle {
    /// The default toggle switch.
    #[must_use]
    pub fn resolve(styles: &Styles, state: Interaction) -> Self {
        let (m, p) = (&styles.theme.metrics, &styles.palette);
        let frame = FrameStyle::control(styles, state);
        let (track_on, thumb, thumb_on, text_color) = if state.disabled {
            (
                p.anchors.accent.mix(p.field, 0.6),
                p.text_disabled,
                p.text_disabled,
                p.text_disabled,
            )
        } else {
            (
                p.anchors.accent,
                p.anchors.text_muted,
                p.on_accent,
                p.anchors.text,
            )
        };
        Self {
            track: frame.background,
            track_on,
            track_border: frame.border,
            border_width: m.border_width,
            thumb,
            thumb_on,
            width: m.toggle_width,
            height: m.toggle_height,
            thumb_inset: 2.0,
            focus_ring: frame.focus_ring,
            focus_ring_width: m.focus_ring_width,
            text: styles.theme.typography.body.clone(),
            text_color,
            gap: m.spacing,
        }
    }
}

/// How a scroll area's scroll bar looks: a thin rounded thumb over the content, at the
/// right edge, shown only when the content overflows.
#[derive(Clone, Debug, PartialEq)]
pub struct ScrollBarStyle {
    /// Thickness of the thumb.
    pub width: f32,
    /// Between the bar and the area's edges.
    pub inset: f32,
    /// The track behind the thumb; transparent for none.
    pub track: Color,
    /// The thumb.
    pub thumb: Color,
    /// Shortest thumb, however long the content.
    pub min_thumb: f32,
    /// Distance one wheel notch scrolls.
    pub wheel_step: f32,
    /// Distance an arrow key scrolls.
    pub line_step: f32,
}

impl ScrollBarStyle {
    /// The default scroll bar. `state.hovered` and `state.pressed` are the thumb's.
    #[must_use]
    pub fn resolve(styles: &Styles, state: Interaction) -> Self {
        let p = &styles.palette;
        // Reasoned, not measured: the border tone at rest, brightening toward muted text
        // under the pointer and reaching it while dragged.
        let thumb = if state.pressed {
            p.anchors.text_muted
        } else if state.hovered {
            p.anchors.border.mix(p.anchors.text_muted, 0.5)
        } else {
            p.anchors.border
        };
        Self {
            width: 6.0,
            inset: 2.0,
            track: Color::TRANSPARENT,
            thumb,
            min_thumb: 20.0,
            wheel_step: 3.0 * (styles.theme.metrics.control_height - 5.0),
            line_step: styles.theme.metrics.control_height - 5.0,
        }
    }
}

/// How a tooltip looks: a small card of text near the pointer.
#[derive(Clone, Debug, PartialEq)]
pub struct TooltipStyle {
    /// Interior.
    pub background: Color,
    /// Outline colour.
    pub border: Color,
    /// Outline width.
    pub border_width: f32,
    /// Corner radius.
    pub radius: f32,
    /// Between the outline and the text, horizontally and vertically.
    pub padding: (f32, f32),
    /// Text font.
    pub text: TextStyle,
    /// Text colour.
    pub text_color: Color,
    /// Shadow colour; transparent for none.
    pub shadow: Color,
    /// Shadow blur.
    pub shadow_blur: f32,
    /// How far below the pointer the tooltip's top sits, clearing the cursor.
    pub pointer_gap: f32,
    /// Nearest the tooltip comes to the window's edges.
    pub edge_margin: f32,
}

impl TooltipStyle {
    /// The default tooltip.
    #[must_use]
    pub fn resolve(styles: &Styles) -> Self {
        let (m, p) = (&styles.theme.metrics, &styles.palette);
        // Reasoned, not measured: the raised surface tone, outlined like cards, in the
        // small text size.
        Self {
            background: p.surface_alt,
            border: p.anchors.border,
            border_width: m.border_width,
            radius: m.card_radius,
            padding: (8.0, 4.0),
            text: styles.theme.typography.small.clone(),
            text_color: p.anchors.text,
            shadow: Color::BLACK.with_alpha(0.3),
            shadow_blur: 8.0,
            pointer_gap: 20.0,
            edge_margin: 4.0,
        }
    }
}

/// How a titled section card looks: a title above an outlined card.
#[derive(Clone, Debug, PartialEq)]
pub struct CardStyle {
    /// Interior; transparent to show the surface beneath.
    pub background: Color,
    /// Outline colour.
    pub border: Color,
    /// Outline width.
    pub border_width: f32,
    /// Corner radius.
    pub radius: f32,
    /// Between the outer edge and the content.
    pub padding: astra_core::Insets,
    /// Space between consecutive children.
    pub spacing: f32,
    /// Title font.
    pub title: TextStyle,
    /// Title colour.
    pub title_color: Color,
    /// Vertical space the title takes above the card.
    pub title_height: f32,
    /// From the title's baseline to the card's top edge.
    pub title_baseline_gap: f32,
    /// From the card's left edge to the title.
    pub title_inset: f32,
}

impl CardStyle {
    /// The default section card.
    #[must_use]
    pub fn resolve(styles: &Styles) -> Self {
        let (m, p) = (&styles.theme.metrics, &styles.palette);
        Self {
            background: Color::TRANSPARENT,
            border: p.anchors.border,
            border_width: m.border_width,
            radius: m.card_radius,
            padding: m.card_padding,
            spacing: m.row_spacing,
            title: styles.theme.typography.title.clone(),
            title_color: p.text_strong,
            title_height: m.section_title_height,
            // Measured: the title's baseline is 13 px above the card's top edge, 2 px in.
            title_baseline_gap: 13.0,
            title_inset: 2.0,
        }
    }
}

/// How a panel background looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelStyle {
    /// Interior.
    pub background: Color,
}

impl PanelStyle {
    /// A panel on the surface colour.
    #[must_use]
    pub fn surface(styles: &Styles) -> Self {
        Self {
            background: styles.palette.anchors.surface,
        }
    }

    /// The workspace base beneath panels.
    #[must_use]
    pub fn base(styles: &Styles) -> Self {
        Self {
            background: styles.palette.anchors.background,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_change_the_look_in_both_presets() {
        for theme in [Theme::dark(), Theme::light()] {
            let styles = Styles::new(theme);
            let rest = ButtonStyle::resolve(&styles, Interaction::default());
            let hover = ButtonStyle::resolve(
                &styles,
                Interaction {
                    hovered: true,
                    ..Default::default()
                },
            );
            let pressed = ButtonStyle::resolve(
                &styles,
                Interaction {
                    pressed: true,
                    ..Default::default()
                },
            );
            let disabled = ButtonStyle::resolve(
                &styles,
                Interaction {
                    disabled: true,
                    ..Default::default()
                },
            );
            let focused = ButtonStyle::resolve(
                &styles,
                Interaction {
                    focused: true,
                    ..Default::default()
                },
            );
            assert_ne!(rest.frame.background, hover.frame.background);
            assert_ne!(hover.frame.background, pressed.frame.background);
            assert_ne!(rest.text_color, disabled.text_color);
            assert_eq!(rest.frame.focus_ring.a, 0.0);
            assert!(focused.frame.focus_ring.a > 0.0);
        }
    }

    #[test]
    fn slider_rows_match_the_reference() {
        let styles = Styles::default();
        let s = SliderStyle::resolve(&styles, Interaction::default());
        assert_eq!(s.frame.background.to_rgba8()[..3], [0x4B, 0x4B, 0x4B]);
        assert_eq!(s.frame.border.to_rgba8()[..3], [0x53, 0x53, 0x53]);
        assert_eq!(s.fill, styles.palette.anchors.accent);
        assert_eq!((s.height, s.label_inset, s.value_inset), (25.0, 10.5, 10.0));
    }

    #[test]
    fn metrics_are_logical_and_do_not_depend_on_preset() {
        assert_eq!(Theme::dark().metrics, Theme::light().metrics);
    }
}
