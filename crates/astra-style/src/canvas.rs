//! Scene and graph styles in logical pixels at unit zoom.
use crate::{Look, Styles, ThemeKind};
use astra_core::{Color, Size, TextStyle};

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
        // Measured: the reference's canvas is a plain surface without dots or an outline.
        let plain = styles.theme.look == Look::Reference;
        Self {
            background: a.canvas,
            outline: if plain { a.canvas } else { p.separator },
            accent: a.accent,
            dot: if plain {
                Color::TRANSPARENT
            } else {
                a.border.mix(a.canvas, 0.35)
            },
            spacing: 22.,
            diameter: 2.,
            radius: if plain {
                0.
            } else {
                styles.theme.metrics.card_radius
            },
            stroke: styles.theme.metrics.border_width,
            margin: 15.,
            overscan: 32.,
            dim: a.background.with_alpha(0.55),
        }
    }
}

/// Cards that list every port on a row of its own, with its name, and show the title
/// above the card: inputs first, then outputs, then a square picture.
#[derive(Clone, Debug)]
pub struct PortRows {
    /// Card width.
    pub width: f32,
    /// From the header to the centre of the first port.
    pub first: f32,
    /// Between the centres of two ports.
    pub pitch: f32,
    /// From the last port's centre to the picture.
    pub gap: f32,
    /// From the picture to the card's sides.
    pub side: f32,
    /// From the picture to the card's bottom.
    pub footer: f32,
    /// From a port's centre to its name.
    pub label_inset: f32,
    /// Between the card's top and the title above it.
    pub title_gap: f32,
    /// Port names.
    pub label: TextStyle,
    /// Card outline at rest, selected and pinned.
    pub outlines: [Color; 3],
    /// Titles at rest; they lie on the canvas.
    pub title: Color,
    /// Around each port.
    pub port_outline: Color,
    /// A port or link whose type has no colour of its own.
    pub port: Color,
    /// Length of a dash and of a gap in the outline of a pinned card.
    pub dash: [f32; 2],
}
impl PortRows {
    /// The size of a card with this many ports below a header, with or without a picture.
    #[must_use]
    pub fn size(&self, header: f32, ports: usize, picture: bool) -> Size {
        let rows = ports.saturating_sub(1) as f32 * self.pitch;
        let end = if picture {
            self.gap + self.width - 2. * self.side + self.footer
        } else {
            self.first
        };
        Size::new(self.width, header + self.first + rows + end)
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
    /// Set for cards that name their ports; `None` for compact cards.
    pub rows: Option<PortRows>,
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
        if styles.theme.look == Look::Reference {
            return Self::reference(styles);
        }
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
            rows: None,
        }
    }
    /// The reference's cards look the same in both themes. Measured from a capture at a
    /// zoom of 1.17 and converted to unit zoom.
    fn reference(styles: &Styles) -> Self {
        let body = &styles.theme.typography.body;
        let light = Color::from_hex(0xF8F8F2);
        let selected = Color::from_hex(0x50FA7B);
        Self {
            title: body.clone(),
            surface: Color::from_hex(0x666666),
            hover: Color::from_hex(0x6C6C6C),
            text: light,
            preview: Color::BLACK,
            border: Color::BLACK,
            accent: selected,
            shadow: Color::BLACK.with_alpha(0.25),
            header: 20.5,
            inset: 4.,
            radius: 7.,
            port: 6.,
            hit: 9.,
            strokes: [1.7, 2.],
            reach: 24.,
            link_hit: 5.,
            link_emphasis: [1., 5.],
            toolbar_margin: 4.,
            min_title: 0.,
            shadow_zoom: 0.35,
            detail_zoom: 0.32,
            rows: Some(PortRows {
                width: 128.4,
                first: 12.7,
                pitch: 17.1,
                gap: 16.3,
                side: 4.2,
                footer: 9.2,
                label_inset: 11.8,
                title_gap: 2.,
                label: body.clone(),
                outlines: [Color::BLACK, selected, Color::from_hex(0x8BE9FD)],
                title: styles.palette.anchors.text,
                port_outline: Color::BLACK,
                port: light,
                dash: [15., 4.],
            }),
        }
    }
}
