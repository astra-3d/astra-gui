//! Theme-derived settings sheet, sidebar and grouped controls.
use crate::Styles;
use astra_core::{Color, TextStyle};

/// Dimensions are in logical pixels. Content and navigation scroll independently.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingsStyle {
    /// Maximum sheet width.
    pub width: f32,
    /// Fraction of window height occupied by the sheet.
    pub height_fraction: f32,
    /// Window margin and gap between sections.
    pub gap: f32,
    /// Preferred navigation width.
    pub sidebar: f32,
    /// Maximum readable column width.
    pub column: f32,
    /// Minimum side padding for the content column.
    pub inset: f32,
    /// Radius around the entire sheet.
    pub radius: f32,
    /// Radius of a group of rows.
    pub group_radius: f32,
    /// Minimum height of one labelled setting.
    pub row_height: f32,
    /// Padding inside a group.
    pub padding: f32,
    /// Gap between related labels.
    pub label_gap: f32,
    /// Heading font.
    pub heading: TextStyle,
    /// Backdrop over the application.
    pub scrim: Color,
    /// Main column and row background.
    pub background: Color,
    /// Navigation background.
    pub rail: Color,
    /// Search field background.
    pub search: Color,
    /// Outline and divider colour.
    pub edge: Color,
    /// Outline thickness.
    pub stroke: f32,
}

impl SettingsStyle {
    /// Derive settings surfaces from the active theme.
    #[must_use]
    pub fn resolve(styles: &Styles) -> Self {
        let t = &styles.theme;
        let a = t.anchors;
        let m = t.metrics;
        Self {
            width: 1024.,
            height_fraction: 0.8,
            gap: 24.,
            sidebar: 200.,
            column: 624.,
            inset: 28.,
            radius: 23.,
            group_radius: m.card_radius + 2.,
            row_height: m.control_height + 26.,
            padding: m.control_padding,
            label_gap: 2.,
            heading: t.typography.title.clone().with_size(20.),
            scrim: Color::BLACK.with_alpha(0.30),
            background: a.canvas,
            rail: a.background,
            search: a.text.with_alpha(0.055),
            edge: a.border,
            stroke: m.border_width,
        }
    }
}
