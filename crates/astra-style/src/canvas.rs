//! Scene and graph styles in logical pixels at unit zoom.
use crate::{Styles, ThemeKind};
use astra_core::{Color, TextStyle};

/// Theme-derived scene appearance.
#[derive(Clone, Copy, Debug)]
pub struct CanvasStyle {
    /// Canvas fill.
    pub background: Color,
    /// Outer stroke.
    pub outline: Color,
    /// Keyboard focus and selection.
    pub accent: Color,
    /// Grid dot colour.
    pub dot: Color,
    /// Grid step.
    pub spacing: f32,
    /// Grid dot diameter.
    pub diameter: f32,
    /// Outer radius.
    pub radius: f32,
    /// Stroke thickness.
    pub stroke: f32,
    /// Clearance around fitted content.
    pub margin: f32,
    /// Overscan for shadows and handles.
    pub overscan: f32,
    /// Overlay when interaction is disabled.
    pub dim: Color,
}
impl CanvasStyle {
    /// Resolve from the application's active palette.
    pub fn resolve(styles: &Styles) -> Self {
        let p = &styles.palette;
        let a = &p.anchors;
        Self {
            background: a.canvas,
            outline: p.separator,
            accent: a.accent,
            dot: a.border.mix(a.canvas, 0.35),
            spacing: 22.,
            diameter: 2.,
            radius: styles.theme.metrics.card_radius,
            stroke: styles.theme.metrics.border_width,
            margin: 15.,
            overscan: 32.,
            dim: a.background.with_alpha(0.55),
        }
    }
}

/// Graph metrics and paints.
#[derive(Clone, Debug)]
pub struct GraphStyle {
    /// Card title.
    pub title: TextStyle,
    /// Node body.
    pub surface: Color,
    /// Hovered body.
    pub hover: Color,
    /// Title colour.
    pub text: Color,
    /// Preview fill.
    pub preview: Color,
    /// Resting outline.
    pub border: Color,
    /// Focus and selection.
    pub accent: Color,
    /// Shadow colour.
    pub shadow: Color,
    /// Header height.
    pub header: f32,
    /// Inner spacing.
    pub inset: f32,
    /// Card radius.
    pub radius: f32,
    /// Port radius.
    pub port: f32,
    /// Minimum hit radius in screen pixels.
    pub hit: f32,
    /// Rest and selected stroke widths.
    pub strokes: [f32; 2],
    /// Minimum reach of a link control point.
    pub reach: f32,
    /// Extra screen-space pick radius for link strokes.
    pub link_hit: f32,
    /// Additional widths of the active link and its halo.
    pub link_emphasis: [f32; 2],
    /// Offset of the floating toolbar.
    pub toolbar_margin: f32,
    /// Minimum font size for compact node titles.
    pub min_title: f32,
    /// Zoom ratio below which shadows disappear.
    pub shadow_zoom: f32,
    /// Minimum zoom for labels and previews.
    pub detail_zoom: f32,
}
impl GraphStyle {
    /// Frame around members, with room for a draggable caption above them.
    pub fn group_frame(bounds: astra_core::Rect) -> astra_core::Rect {
        let mut frame = bounds.inflate(14., 14.);
        frame.min.y -= 24.;
        frame
    }
    /// Shared graph metrics for dark and light themes.
    pub fn resolve(styles: &Styles) -> Self {
        let p = &styles.palette;
        let a = &p.anchors;
        Self {
            title: styles.theme.typography.title.clone(),
            surface: a.surface,
            hover: p.raised_hover,
            text: a.text,
            preview: a.canvas,
            border: a.border,
            accent: a.accent,
            shadow: Color::BLACK.with_alpha(if styles.theme.kind == ThemeKind::Dark {
                0.32
            } else {
                0.13
            }),
            header: 30.,
            inset: 8.,
            radius: 8.,
            port: 6.,
            hit: 9.,
            strokes: [1.5, 2.],
            reach: 24.,
            link_hit: 5.,
            link_emphasis: [1.5, 7.],
            toolbar_margin: 9.,
            min_title: 9.,
            shadow_zoom: 0.35,
            detail_zoom: 0.32,
        }
    }
}
