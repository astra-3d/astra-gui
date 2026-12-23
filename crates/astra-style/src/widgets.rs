//! One style struct per widget, and the default resolver for each: a plain function from
//! the theme, its palette and the widget's interaction state to concrete values.
//!
//! Widgets paint only with what their style holds. An application changes a widget's
//! look by setting fields on the resolved struct or by supplying its own resolver; it
//! never needs to know how a default was derived.

use astra_core::{Color, TextStyle};

use crate::palette::Palette;
use crate::theme::{Look, Theme, ThemeKind};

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
    /// Whether controls are drawn in Astra's own design.
    pub(crate) fn is_modern(&self) -> bool {
        self.theme.look != Look::Reference
    }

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
    /// A thin light line inside the top edge of a raised box; transparent for none.
    pub highlight: Color,
    /// A tight shadow under a raised box; transparent for none.
    pub shadow: Color,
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
            highlight: self.highlight.mix(other.highlight, t),
            shadow: self.shadow.mix(other.shadow, t),
        }
    }

    /// The frame of a control that stands up from the surface, such as a button. In the
    /// reference look it is the same flat box as a field's.
    #[must_use]
    pub fn raised(styles: &Styles, state: Interaction) -> Self {
        if let Some(t) = styles.editor() {
            return t.raised(styles, state);
        }
        let p = &styles.palette;
        let mut frame = Self::control(styles, state);
        if !styles.is_modern() {
            // Measured: push buttons and combo boxes are outlined in the border colour.
            frame.border = p.anchors.border;
            return frame;
        }
        let dark = styles.theme.kind == ThemeKind::Dark;
        frame.background = if state.disabled {
            p.raised.mix(p.anchors.surface, 0.6)
        } else if state.pressed {
            p.raised.mix(p.anchors.background, 0.45)
        } else if state.hovered {
            p.raised_hover
        } else {
            p.raised
        };
        if !state.focused {
            frame.border = if dark {
                frame.background.mix(p.anchors.text_muted, 0.12)
            } else {
                p.anchors.border
            };
        }
        if !state.disabled && !state.pressed {
            frame.highlight = Color::WHITE.with_alpha(if dark { 0.07 } else { 0.0 });
            frame.shadow = Color::BLACK.with_alpha(if dark { 0.28 } else { 0.10 });
        }
        frame
    }

    /// The frame of a button, filled with the accent colour while it is on.
    #[must_use]
    pub fn toggled(styles: &Styles, state: Interaction) -> Self {
        let mut frame = Self::raised(styles, state);
        if state.selected
            && !state.disabled
            && let Some(t) = styles.editor()
        {
            return t.lit(styles, state);
        }
        if state.selected && !state.disabled {
            let accent = styles.palette.anchors.accent;
            frame.background = if state.pressed {
                accent.mix(Color::BLACK, 0.14)
            } else if state.hovered {
                accent.mix(Color::WHITE, 0.10)
            } else {
                accent
            };
        }
        frame
    }

    /// The default control frame.
    #[must_use]
    pub fn control(styles: &Styles, state: Interaction) -> Self {
        if let Some(t) = styles.editor() {
            return t.field(styles, state);
        }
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
        let astra = styles.is_modern();
        Self {
            background,
            // Astra marks focus with an accent outline inside a soft halo.
            border: if astra && state.focused {
                p.anchors.accent
            } else {
                p.field_border
            },
            border_width: m.border_width,
            radius: m.control_radius,
            focus_ring: match (state.focused, astra) {
                (false, _) => Color::TRANSPARENT,
                (true, true) => p.anchors.accent.with_alpha(0.28),
                (true, false) => p.anchors.accent,
            },
            focus_ring_width: m.focus_ring_width,
            highlight: Color::TRANSPARENT,
            shadow: Color::TRANSPARENT,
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
    /// Preferred minimum width for short action labels.
    pub min_width: f32,
    /// Horizontal space between the edge and the label.
    pub padding: f32,
}

impl ButtonStyle {
    /// The default button.
    #[must_use]
    pub fn resolve(styles: &Styles, state: Interaction) -> Self {
        let (m, p) = (&styles.theme.metrics, &styles.palette);
        Self {
            frame: FrameStyle::toggled(styles, state),
            text: match styles.theme.look {
                Look::Editor => crate::editor::button_text(styles),
                _ => styles.theme.typography.body.clone(),
            },
            text_color: if state.disabled {
                p.text_disabled
            } else if state.selected {
                p.on_accent
            } else {
                p.anchors.text
            },
            height: m.button_height,
            min_width: 0.,
            padding: m.control_padding,
        }
    }

    /// Keep short dialog actions balanced, including pairs such as Cancel and OK.
    #[must_use]
    pub fn dialog(mut self, styles: &Styles) -> Self {
        let m = styles.theme.metrics;
        self.text = styles
            .theme
            .typography
            .small
            .clone()
            .with_size(styles.theme.typography.small.size + 1.)
            .with_weight(astra_core::FontWeight::MEDIUM);
        self.height = m.button_height.min(30.);
        self.min_width = 80.;
        self.frame.radius = m.card_radius.min(9.);
        self.frame.highlight = Color::TRANSPARENT;
        self.frame.shadow = Color::TRANSPARENT;
        self
    }

    /// The same button without a light edge or a shadow.
    #[must_use]
    pub fn flat(mut self) -> Self {
        self.frame.highlight = Color::TRANSPARENT;
        self.frame.shadow = Color::TRANSPARENT;
        self
    }

    /// Compact rounded action for title bars and dense toolbars.
    #[must_use]
    pub fn pill(mut self, styles: &Styles) -> Self {
        self.text = styles.theme.typography.small.clone();
        self.height = styles.theme.metrics.button_height.min(self.text.size * 2.);
        self.frame.radius = self.height / 2.;
        self.frame.highlight = Color::TRANSPARENT;
        self.frame.shadow = Color::TRANSPARENT;
        self
    }

    /// The button for a view's main action, filled with the accent. Use one per view.
    #[must_use]
    pub fn primary(styles: &Styles, state: Interaction) -> Self {
        let p = &styles.palette;
        let mut style = Self::resolve(styles, state);
        if state.disabled {
            return style;
        }
        if let Some(t) = styles.editor() {
            style.frame = t.lit(styles, state);
            style.text_color = p.on_accent;
            return style;
        }
        let accent = p.anchors.accent;
        style.frame.background = if state.pressed {
            accent.mix(Color::BLACK, 0.14)
        } else if state.hovered {
            accent.mix(Color::WHITE, 0.14)
        } else {
            accent
        };
        style.frame.border = style.frame.background;
        if style.frame.highlight.a > 0.0 {
            // The accent is bright in the dark theme and needs a stronger one.
            style.frame.highlight = Color::WHITE.with_alpha(0.28);
        }
        style.text = styles.theme.typography.title.clone();
        style.text_color = p.on_accent;
        style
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
    /// Width of the fill of any value above the minimum, at least.
    pub min_fill: f32,
    /// A line at the fill's end, marking the value; transparent for none.
    pub marker: Color,
    /// Thickness of the marker.
    pub marker_width: f32,
    /// From the box's top and bottom edges to the marker.
    pub marker_inset: f32,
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
    /// Shows the value as a line along the bottom instead of a fill. The value then stands
    /// at the left, and dragging moves it from where it is instead of to the pointer; a
    /// click edits it as text.
    pub underline: Option<Underline>,
}

/// A value shown as a line along the bottom of a field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Underline {
    /// Colour of the line.
    pub color: Color,
    /// Thickness.
    pub width: f32,
    /// From the ends and from the bottom edge.
    pub inset: (f32, f32),
    /// Size of the arrow at the right end that tells a value can be dragged.
    pub arrow: f32,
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
        if let Some(t) = styles.editor() {
            return t.slider(styles, state);
        }
        let active = state.pressed || state.hovered;
        if styles.is_modern() {
            let a = &p.anchors;
            let tone = match (state.disabled, active) {
                (true, _) => 0.10,
                (false, false) => 0.24,
                (false, true) => 0.32,
            };
            // The same step looks heavier on a light field.
            let tone = match styles.theme.kind {
                ThemeKind::Dark => tone,
                ThemeKind::Light => tone * 0.65,
            };
            return Self {
                frame: FrameStyle::control(
                    styles,
                    Interaction {
                        hovered: false,
                        pressed: false,
                        ..state
                    },
                ),
                fill: p.field.mix(a.text_muted, tone),
                fill_radius: m.fill_radius,
                min_fill: 1.,
                marker: if state.disabled {
                    p.text_disabled
                } else {
                    a.accent
                },
                marker_width: 2.0,
                // The marker reaches the box's full height while the value is handled.
                marker_inset: if active { 1.0 } else { 7.0 },
                text: styles.theme.typography.body.clone(),
                label_color: if state.disabled {
                    p.text_disabled
                } else {
                    a.text.mix(a.text_muted, 0.45)
                },
                value_color: text_color,
                on_fill_color: text_color,
                label_inset: m.control_padding,
                value_inset: m.control_padding,
                height: m.control_height,
                underline: None,
            };
        }
        let fill = if state.disabled {
            p.anchors.accent.mix(p.field, 0.6)
        } else if active {
            p.anchors.accent.mix(Color::WHITE, 0.08)
        } else {
            p.anchors.accent
        };
        Self {
            marker: Color::TRANSPARENT,
            marker_width: 0.0,
            marker_inset: 0.0,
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
            // Measured: 0.001 of a wide range still fills 13 px.
            min_fill: 13.,
            text: styles.theme.typography.body.clone(),
            label_color: text_color,
            value_color: text_color,
            // Measured: labels start 10.5 px into the row, values end 10 px before it.
            label_inset: m.control_padding + 0.5,
            value_inset: m.control_padding,
            height: m.control_height,
            underline: None,
        }
    }
}

/// What a combo box shows at its right end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropIndicator {
    /// A chevron, on the box itself.
    Chevron,
    /// A bevelled button with a solid triangle.
    Button,
    /// A solid triangle on a slightly darker cell.
    Cell,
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
    /// Colour of what is shown while nothing is chosen.
    pub placeholder_color: Color,
    /// Colour of the label at the left.
    pub label_color: Color,
    /// From the box's left edge to the value.
    pub text_inset: f32,
    /// What marks the box as a drop-down.
    pub indicator: DropIndicator,
    /// The drop-down arrow.
    pub arrow: Color,
    /// Width and height of the arrow, a downward triangle.
    pub arrow_size: (f32, f32),
    /// Thickness of the lines of a chevron.
    pub arrow_stroke: f32,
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
        let frame = FrameStyle::raised(styles, state);
        if let Some(t) = styles.editor() {
            return t.combo(styles, state);
        }
        if styles.is_modern() {
            let a = &p.anchors;
            return Self {
                frame,
                text: styles.theme.typography.body.clone(),
                text_color,
                placeholder_color: a.text_muted,
                label_color: if state.disabled {
                    p.text_disabled
                } else {
                    a.text.mix(a.text_muted, 0.45)
                },
                text_inset: m.control_padding,
                indicator: DropIndicator::Chevron,
                arrow: if state.disabled {
                    p.text_disabled
                } else {
                    a.text_muted
                },
                arrow_size: (8.0, 4.0),
                arrow_stroke: 1.5,
                button_width: 28.0,
                button_light: Color::TRANSPARENT,
                button_shade: Color::TRANSPARENT,
                button_dark: Color::TRANSPARENT,
                height: m.combo_height,
            };
        }
        Self {
            frame,
            text: styles.theme.typography.body.clone(),
            text_color,
            placeholder_color: p.anchors.text_muted,
            label_color: text_color,
            indicator: DropIndicator::Button,
            // Measured: the value's origin is 5 px into the box.
            text_inset: 5.0,
            // Fitted: the arrow measures #B5B5B6, text 37% toward the field.
            arrow: text_color.mix(p.field, 0.37),
            // Measured: 8 px wide at a top edge on a half pixel, 4 px to the apex.
            arrow_size: (8.0, 4.0),
            arrow_stroke: 1.5,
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

impl ComboStyle {
    /// For a box on top of a picture: it darkens what is behind it instead of covering
    /// it, and is a little smaller.
    #[must_use]
    pub fn overlay(mut self, styles: &Styles) -> Self {
        if styles.theme.look == Look::Editor {
            self.text = styles.theme.typography.small.clone();
            return self;
        }
        let base = styles.palette.anchors.text;
        self.frame.background = Color::BLACK.with_alpha(0.14);
        // Measured: the outline stays that of other boxes, and an empty box is still legible.
        self.frame.border = styles.palette.anchors.border;
        if self.text_color != base {
            self.text_color = self.placeholder_color;
            self.arrow = self.placeholder_color;
        }
        self.frame.highlight = Color::TRANSPARENT;
        self.frame.shadow = Color::TRANSPARENT;
        self.frame.radius = styles.theme.metrics.card_radius;
        self.text = styles.theme.typography.small.clone();
        self.height = styles.theme.metrics.combo_height;
        self.indicator = DropIndicator::Cell;
        self.button_width = 16.;
        self.button_dark = Color::BLACK.with_alpha(0.12);
        self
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
        let astra = styles.is_modern();
        let (selection, selected_text_color) = if astra {
            // A tint keeps the text's own colour readable over it.
            let tint = if state.focused { 0.38 } else { 0.16 };
            (p.field.mix(p.anchors.accent, tint), text_color)
        } else if state.focused {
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
            text_inset: if astra { m.control_padding } else { 5.0 },
            selection,
            selected_text_color,
            caret: if styles.theme.look == Look::Editor {
                p.text_strong
            } else if astra {
                p.anchors.accent
            } else {
                p.anchors.text
            },
            caret_width: if astra { 1.5 } else { 1.0 },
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
    /// Limit long combo box popups to this many whole rows.
    pub max_rows: usize,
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
    /// Check mark at the right of the chosen item; transparent for none.
    pub check: Color,
    /// Corner radius of the highlight.
    pub item_radius: f32,
    /// Gap between the control and its popup.
    pub gap: f32,
}

impl PopupStyle {
    /// The default popup.
    #[must_use]
    pub fn resolve(styles: &Styles) -> Self {
        let (m, p) = (&styles.theme.metrics, &styles.palette);
        if let Some(t) = styles.editor() {
            return t.popup(styles);
        }
        if styles.is_modern() {
            let dark = styles.theme.kind == ThemeKind::Dark;
            return Self {
                background: if dark { p.raised } else { Color::WHITE },
                border: p.anchors.border,
                border_width: m.border_width,
                radius: m.control_radius + 3.0,
                shadow: Color::BLACK.with_alpha(if dark { 0.5 } else { 0.18 }),
                shadow_blur: 28.0,
                shadow_offset: 10.0,
                padding: 4.0,
                max_rows: 8,
                item_height: m.control_height - 2.0,
                item_inset: m.control_padding,
                text: styles.theme.typography.body.clone(),
                text_color: p.anchors.text,
                item_highlight: if dark {
                    p.raised.mix(p.anchors.text_muted, 0.2)
                } else {
                    p.hover
                },
                highlight_text: p.text_strong,
                selected_text: p.text_strong,
                check: p.anchors.accent,
                item_radius: m.control_radius - 1.0,
                gap: 6.0,
            };
        }
        Self {
            check: Color::TRANSPARENT,
            item_radius: m.card_radius - 1.0,
            background: p.anchors.surface,
            border: p.anchors.border,
            border_width: m.border_width,
            radius: m.card_radius,
            shadow: Color::BLACK.with_alpha(0.35),
            shadow_blur: 12.0,
            shadow_offset: 4.0,
            padding: 3.0,
            max_rows: 8,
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
        let mut frame = FrameStyle::control(styles, state);
        if styles.theme.look == Look::Editor {
            frame.radius = m.control_radius - 1.;
        }
        Self {
            frame,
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
                if styles.is_modern() && styles.theme.kind == ThemeKind::Dark {
                    p.anchors.text
                } else {
                    p.anchors.text_muted
                },
                p.on_accent,
                p.anchors.text,
            )
        };
        Self {
            track: if styles.is_modern() && !state.disabled {
                p.raised_hover.mix(p.anchors.text_muted, 0.16)
            } else {
                frame.background
            },
            track_on,
            track_border: frame.border,
            border_width: m.border_width,
            thumb,
            thumb_on,
            width: m.toggle_width,
            height: m.toggle_height,
            thumb_inset: if styles.is_modern() { 3.0 } else { 2.0 },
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
    /// Draws the thumb as a raised frame instead of a filled pill: its light top and
    /// left edge, then the inner and outer shade of its bottom and right edge.
    pub frame: Option<[Color; 3]>,
    /// Show buttons at both ends and keep the content clear of the bar.
    pub buttons: bool,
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
        } else if let Some(t) = styles.editor() {
            t.hover_border
        } else if state.hovered {
            p.anchors.border.mix(p.anchors.text_muted, 0.5)
        } else {
            p.anchors.border
        };
        let reference = !styles.is_modern();
        // Measured: the reference's 13 px bar has frames where other bars have fills.
        let light = if state.pressed {
            p.anchors.accent
        } else if styles.theme.kind == ThemeKind::Dark {
            Color::WHITE
        } else {
            p.anchors.text_muted
        };
        Self {
            width: match styles.theme.look {
                Look::Reference => 13.0,
                Look::Editor => 4.0,
                Look::Astra => 6.0,
            },
            inset: if reference { 0.0 } else { 2.0 },
            frame: reference.then_some([
                light,
                p.anchors.surface.mix(light, 0.55),
                p.anchors.surface.mix(light, 0.354),
            ]),
            buttons: reference,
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
    /// Maximum line width of the tooltip text in logical pixels.
    pub max_width: f32,
}

impl TooltipStyle {
    /// The default tooltip.
    #[must_use]
    pub fn resolve(styles: &Styles) -> Self {
        let (m, p) = (&styles.theme.metrics, &styles.palette);
        let astra = styles.is_modern();
        // Reasoned, not measured: the raised surface tone, outlined like cards, in the
        // small text size.
        Self {
            background: match styles.theme.look {
                Look::Astra => p.raised,
                Look::Reference => p.surface_alt,
                Look::Editor => p.field,
            },
            border: p.anchors.border,
            border_width: m.border_width,
            radius: if astra {
                m.control_radius
            } else {
                m.card_radius
            },
            padding: match styles.theme.look {
                Look::Astra => (10.0, 7.0),
                Look::Reference => (8.0, 4.0),
                Look::Editor => (9.0, 5.0),
            },
            text: styles.theme.typography.small.clone(),
            text_color: p.anchors.text,
            shadow: Color::BLACK.with_alpha(0.3),
            shadow_blur: 8.0,
            pointer_gap: 20.0,
            edge_margin: 4.0,
            max_width: 320.0,
        }
    }
}

/// How a titled section card looks: a title and a column of rows, with the title above
/// the card or inside it.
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
    /// Whether the title is inside the card.
    pub title_inside: bool,
    /// Vertical space the title takes above the rows.
    pub title_height: f32,
    /// From the title's baseline to the end of its space.
    pub title_baseline_gap: f32,
    /// From the card's left edge to the title.
    pub title_inset: f32,
}

impl CardStyle {
    /// A self-contained modal with a title and space around its actions.
    #[must_use]
    pub fn dialog(styles: &Styles) -> Self {
        let mut card = Self::resolve(styles);
        let pad = styles.theme.metrics.spacing * 2.;
        card.background = styles.palette.anchors.surface;
        card.title_inside = true;
        card.title_inset = pad;
        card.title_height = pad + card.title.size + styles.theme.metrics.spacing;
        card.title_baseline_gap = styles.theme.metrics.spacing;
        card.padding = astra_core::Insets {
            top: 0.,
            ..astra_core::Insets::uniform(pad)
        };
        card.spacing = styles.theme.metrics.spacing;
        card
    }

    /// The default section card.
    #[must_use]
    pub fn resolve(styles: &Styles) -> Self {
        let (m, p) = (&styles.theme.metrics, &styles.palette);
        if styles.is_modern() {
            return Self {
                background: p.anchors.surface,
                border: p.separator,
                border_width: m.border_width,
                radius: m.card_radius,
                // The title's space separates it from the rows.
                padding: astra_core::Insets {
                    top: 0.0,
                    ..m.card_padding
                },
                spacing: m.row_spacing,
                title: styles.theme.typography.title.clone(),
                title_color: p.anchors.text,
                title_inside: true,
                title_height: m.section_title_height,
                title_baseline_gap: 14.0,
                title_inset: m.card_padding.left + 1.0,
            };
        }
        Self {
            title_inside: false,
            background: Color::TRANSPARENT,
            border: p.anchors.border,
            border_width: m.border_width,
            radius: m.card_radius,
            padding: m.card_padding,
            spacing: m.row_spacing,
            title: styles.theme.typography.title.clone(),
            title_color: p.text_strong,
            title_height: m.section_title_height,
            // Measured: the title's baseline is 15 px above the card's top edge, 2 px in.
            title_baseline_gap: 15.0,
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

/// Numeric inputs share the inspector row typography and the text field's frame.
pub struct NumberFieldStyle {
    /// Caption, value and background.
    pub row: SliderStyle,
    /// Preferred space for the editable part of the row.
    pub number_width: f32,
    /// Step buttons show open chevrons of this size instead of outlined triangles.
    pub chevrons: Option<f32>,
    /// Outline for a rejected draft.
    pub invalid: Color,
}
impl NumberFieldStyle {
    /// Resolve for the current theme and interaction.
    pub fn resolve(styles: &Styles, state: Interaction) -> Self {
        let mut row = SliderStyle::resolve(styles, state);
        row.frame = TextFieldStyle::resolve(styles, state).frame;
        Self {
            number_width: row.height * 3.,
            chevrons: styles.is_modern().then_some(styles.theme.metrics.icon_size),
            row,
            invalid: styles.palette.warning,
        }
    }
}

/// An interval slider with a caption above its track.
pub struct RangeBarStyle {
    /// Typography and caption padding.
    pub row: SliderStyle,
    /// Whole control height.
    pub height: f32,
    /// Suggested width.
    pub width: f32,
    /// Distance from the bottom edge to the track centre.
    pub baseline: f32,
    /// Track and interval thickness.
    pub stroke: f32,
    /// Handle radius.
    pub radius: f32,
    /// Extra reach for handle hit testing.
    pub hit: f32,
    /// Inactive track.
    pub track: Color,
    /// Active interval and handles.
    pub accent: Color,
    /// Centre of a handle.
    pub knob: Color,
    /// Keyboard focus and hover halo.
    pub halo: Color,
    /// Radius of the halo.
    pub halo_radius: f32,
}
impl RangeBarStyle {
    /// Resolve both ends of an interval against the same palette.
    pub fn resolve(styles: &Styles, state: Interaction) -> Self {
        let row = SliderStyle::resolve(styles, state);
        let p = &styles.palette;
        let accent = if state.disabled {
            p.text_disabled
        } else {
            p.anchors.accent
        };
        Self {
            height: row.height * 1.75,
            width: row.height * 7.,
            baseline: row.height * 0.43,
            stroke: 3.,
            radius: 6.,
            hit: 9.,
            halo_radius: 10.,
            track: p.field_border.mix(p.anchors.text_muted, 0.3),
            accent,
            knob: p.anchors.surface,
            halo: accent.with_alpha(0.25),
            row,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_change_the_look_in_both_presets() {
        for theme in [
            Theme::dark(),
            Theme::light(),
            Theme::reference_dark(),
            Theme::reference_light(),
        ] {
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
        let styles = Styles::new(Theme::reference_dark());
        let s = SliderStyle::resolve(&styles, Interaction::default());
        assert_eq!(s.frame.background.to_rgba8()[..3], [0x4B, 0x4B, 0x4B]);
        assert_eq!(s.frame.border.to_rgba8()[..3], [0x53, 0x53, 0x53]);
        assert_eq!(s.fill, styles.palette.anchors.accent);
        assert_eq!((s.height, s.label_inset, s.value_inset), (22.0, 10.5, 10.0));
    }

    #[test]
    fn metrics_are_logical_and_do_not_depend_on_preset() {
        assert_eq!(Theme::dark().metrics, Theme::light().metrics);
    }
}
