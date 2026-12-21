//! Shared inspector surfaces, colour tracks and control points.
use crate::{Interaction, Styles};
use astra_core::{Color, TextStyle};

/// Common geometry and paints for the colour, gradient and curve editors.
#[derive(Clone, Debug)]
pub struct EditorStyle {
    /// Caption and readout font.
    pub text: TextStyle,
    /// Caption colour.
    pub label: Color,
    /// Current value.
    pub value: Color,
    /// Graph surface.
    pub surface: Color,
    /// Guide lines.
    pub grid: Color,
    /// Track edge.
    pub edge: Color,
    /// Focused or selected element.
    pub accent: Color,
    /// Outline and inner ring for handles against arbitrary colours.
    pub contrast: [Color; 2],
    /// Checkerboard tones behind translucent colours.
    pub checker: [Color; 2],
    /// Overlay when disabled.
    pub dim: Color,
    /// Suggested width.
    pub width: f32,
    /// Caption row height.
    pub header: f32,
    /// Spacing between tracks.
    pub gap: f32,
    /// Radius of a rounded track.
    pub radius: f32,
    /// Thin outlines.
    pub stroke: f32,
    /// Curve and selected outlines.
    pub strong: f32,
    /// Handle radius.
    pub handle: f32,
    /// Pointer tolerance.
    pub hit: f32,
    /// Side length of a transparency tile.
    pub tile: f32,
    /// Colour field height.
    pub plane: f32,
    /// Hue and opacity strip height.
    pub strip: f32,
    /// Main gradient height.
    pub ramp: f32,
    /// Preset button height.
    pub preset: f32,
    /// Halo around a hot control point.
    pub halo: Color,
    /// Crosshair and vector magnitude guides.
    pub guide: Color,
    /// Unpainted array cell.
    pub cell: Color,
    /// Space between adjacent brush cells.
    pub gutter: f32,
    /// Height of a position or direction pad.
    pub pad: f32,
    /// Curve graph height.
    pub plot: f32,
}
impl EditorStyle {
    /// Resolve from the active theme.
    pub fn resolve(styles: &Styles, state: Interaction) -> Self {
        let p = &styles.palette;
        let m = &styles.theme.metrics;
        let a = &p.anchors;
        Self {
            text: styles.theme.typography.small.clone(),
            label: if state.disabled {
                p.text_disabled
            } else {
                a.text_muted
            },
            value: if state.disabled {
                p.text_disabled
            } else {
                a.text
            },
            surface: p.field,
            grid: p.field.mix(a.text_muted, 0.17),
            edge: if state.hovered {
                a.text_muted
            } else {
                p.field_border
            },
            accent: if state.disabled {
                p.text_disabled
            } else {
                a.accent
            },
            contrast: [Color::BLACK.with_alpha(0.72), Color::WHITE],
            checker: [
                p.field.mix(a.text_muted, 0.18),
                p.field.mix(a.text_muted, 0.5),
            ],
            dim: a.surface.with_alpha(0.64),
            width: m.control_height * 8.,
            header: m.control_height * 0.85,
            gap: m.row_spacing.max(6.),
            radius: m.control_radius,
            stroke: m.border_width,
            strong: m.border_width * 2.,
            handle: 6.,
            hit: 10.,
            tile: 5.,
            plane: 110.,
            strip: 12.,
            ramp: 28.,
            preset: 20.,
            halo: a.accent.with_alpha(0.24),
            guide: p.field.mix(a.accent, 0.64),
            cell: p.field.mix(a.text_muted, 0.15),
            gutter: m.border_width * 2.,
            pad: 112.,
            plot: 128.,
        }
    }
}
