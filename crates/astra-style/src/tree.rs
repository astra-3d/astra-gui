//! How a tree view looks.
use crate::{Look, Styles};
use astra_core::{Color, TextStyle};

/// Rows of a hierarchical list.
#[derive(Clone, Debug, PartialEq)]
pub struct TreeStyle {
    /// Row font.
    pub text: TextStyle,
    /// Row text.
    pub text_color: Color,
    /// Fold markers.
    pub arrow: Color,
    /// Width and height of a fold marker.
    pub arrow_size: (f32, f32),
    /// Height of one row.
    pub row_height: f32,
    /// Distance each level moves right.
    pub indent: f32,
    /// From a row's fill to its text.
    pub text_inset: f32,
    /// Corner radius of a row's fill.
    pub radius: f32,
    /// Behind the row under the pointer.
    pub hover: Color,
    /// Behind the selected row.
    pub selection: Color,
    /// Outline of the selected row while the tree has focus.
    pub focus: Color,
    /// How strongly a tinted item colours its own row and the rows below it.
    pub tint: (f32, f32),
    /// Diameter of a dot in the item's colour before its text, instead of coloured rows.
    pub dot: Option<f32>,
    /// Fold markers are open chevrons instead of solid triangles.
    pub chevrons: bool,
}
impl TreeStyle {
    /// Resolve for the current theme.
    #[must_use]
    pub fn resolve(styles: &Styles) -> Self {
        let (m, p) = (&styles.theme.metrics, &styles.palette);
        let a = &p.anchors;
        let reference = styles.theme.look == Look::Reference;
        Self {
            text: styles.theme.typography.body.clone(),
            text_color: a.text,
            arrow: a.text.mix(a.surface, 0.37),
            arrow_size: (8., 4.),
            // Measured in the reference: 14 px rows, each level 12 px further right.
            row_height: if reference {
                14.
            } else {
                m.nav_item_height - 6.
            },
            indent: if reference { 12. } else { 16. },
            text_inset: if reference { 3. } else { 6. },
            radius: if reference { 0. } else { m.control_radius },
            hover: a.text.with_alpha(0.08),
            selection: a.accent.with_alpha(if reference { 0.55 } else { 0.22 }),
            focus: a.accent,
            tint: (0.5, 0.15),
            dot: (!reference).then_some(8.),
            chevrons: !reference,
        }
    }
}
