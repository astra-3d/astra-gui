//! Shared metrics for dropdowns, context menus and menu bar popups.
use crate::{PopupStyle, Styles};
use astra_core::{Color, TextStyle};
use std::time::Duration;

/// Geometry and colours of a command menu and its child panels.
#[derive(Clone, Debug, PartialEq)]
pub struct DropdownStyle {
    /// Panel, outline, row highlight and primary text.
    pub popup: PopupStyle,
    /// Group headings and descriptions.
    pub caption: TextStyle,
    /// Secondary text and search icon.
    pub muted: Color,
    /// Unavailable commands.
    pub disabled: Color,
    /// Group separator.
    pub separator: Color,
    /// Behind the letters that a search has found.
    pub found: Color,
    /// Default width when the caller has no preference.
    pub width: f32,
    /// Preferred child panel width.
    pub submenu_width: f32,
    /// Distance to the edge of the window.
    pub margin: f32,
    /// Height of a two-line item.
    pub detail_height: f32,
    /// Height of the search editor.
    pub search_height: f32,
    /// Distance between the centres of a title and detail.
    pub line_step: f32,
    /// Side of a leading icon.
    pub icon: f32,
    /// Side of a checkmark or submenu arrow.
    pub indicator: f32,
    /// Space following an icon.
    pub icon_gap: f32,
    /// Delay when crossing another item on the way to an open submenu.
    pub grace: Duration,
}
impl DropdownStyle {
    /// Resolve a compact menu from this theme's control and text metrics.
    #[must_use]
    pub fn resolve(styles: &Styles) -> Self {
        let t = &styles.theme;
        let m = t.metrics;
        let a = t.anchors;
        let mut popup = PopupStyle::resolve(styles);
        popup.text = t.typography.small.clone();
        popup.item_height = (popup.text.size * 2. + m.border_width).round();
        popup.padding = m.spacing * 0.5;
        popup.gap = (m.row_spacing - 2. * m.border_width).max(0.);
        popup.item_inset = (m.spacing - 2. * m.border_width).max(0.);
        popup.background = a.surface;
        popup.text_color = a.text.mix(a.text_muted, 0.54);
        popup.highlight_text = a.text;
        popup.selected_text = a.text;
        popup.check = a.text;
        popup.radius = m.card_radius;
        popup.item_radius = m.control_radius;
        popup.item_highlight = a.text.with_alpha(0.075);
        popup.shadow = Color::BLACK.with_alpha(0.25);
        popup.shadow_offset = m.spacing;
        popup.shadow_blur = m.spacing * 3.;
        if let Some(t) = styles.editor() {
            popup = t.popup(styles);
            popup.max_rows = usize::MAX;
        }
        // Six between an icon and its name, like on the buttons.
        let icon_gap = match styles.editor() {
            Some(_) => 2. * m.control_radius,
            None => m.control_radius,
        };
        let line_step = (popup.text.size + t.typography.caption.size) * 0.74;
        Self {
            detail_height: (popup.item_height + line_step + 2. * m.border_width)
                .ceil()
                .max(popup.item_height),
            line_step,
            width: popup.text.size * 18.,
            submenu_width: popup.text.size * 13. + 2. * m.border_width,
            margin: m.row_spacing,
            search_height: m.control_height,
            icon: popup.text.size + m.border_width,
            indicator: popup.text.size,
            icon_gap,
            caption: t.typography.caption.clone(),
            muted: a.text_muted,
            disabled: styles.palette.text_disabled,
            separator: styles.palette.separator,
            found: a.accent.with_alpha(0.45),
            grace: Duration::from_millis(180),
            popup,
        }
    }
}
