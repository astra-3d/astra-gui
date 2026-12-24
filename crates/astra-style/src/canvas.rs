//! Scene and graph styles in logical pixels at unit zoom.
use crate::{Look, Styles, ThemeKind};
use astra_core::{Color, FontWeight, Size, TextStyle};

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
    /// Lines instead of dots.
    pub lines: Option<GridLines>,
}
/// A grid of lines, with a stronger one at a fixed interval.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridLines {
    /// Between lines, in scene units.
    pub spacing: f32,
    /// Every how many lines one is strong.
    pub every: i32,
    /// Colours of the thin and the strong lines.
    pub colors: [Color; 2],
}
impl CanvasStyle {
    /// Resolve from the application's active palette.
    pub fn resolve(styles: &Styles) -> Self {
        let p = &styles.palette;
        let a = &p.anchors;
        // Measured: the reference's canvas is a plain surface without dots or an outline.
        let plain = styles.theme.look == Look::Reference;
        if let Some(t) = styles.editor() {
            let dark = styles.theme.kind == ThemeKind::Dark;
            let line = |hex, mix| {
                if dark {
                    Color::from_hex(hex)
                } else {
                    a.canvas.mix(a.border, mix)
                }
            };
            return Self {
                background: a.canvas,
                outline: a.canvas,
                accent: t.focus,
                dot: Color::TRANSPARENT,
                spacing: 16.,
                diameter: 0.,
                radius: 0.,
                stroke: styles.theme.metrics.border_width,
                margin: 8.,
                overscan: 32.,
                dim: a.background.with_alpha(0.55),
                lines: Some(GridLines {
                    spacing: 16.,
                    every: 8,
                    colors: [line(0x242424, 0.4), line(0x353535, 0.9)],
                }),
            };
        }
        Self {
            lines: None,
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
    /// Radius of a point that a link passes, and the width of the ring around it.
    pub bend: (f32, f32),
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
    /// Set for cards with inputs at the left, outputs at the right and the picture between
    /// them. Takes the place of `rows`.
    pub split: Option<SplitCards>,
}

/// Cards with a coloured title bar, inputs down the left edge, outputs down the right edge
/// and the picture between them. Everything is in scene units.
#[derive(Clone, Debug)]
pub struct SplitCards {
    /// From the top of the card to the first port, and between ports.
    pub ports: [f32; 2],
    /// From a port to its name.
    pub label_inset: f32,
    /// Names of ports.
    pub label: TextStyle,
    /// Colour of the names of connected ports; others take the style's text colour.
    pub connected: Color,
    /// Colour of the title, its icon and its arrow.
    pub ink: Color,
    /// Width of the block with the icon at the start of the title bar, and its tint.
    pub block: (f32, Color),
    /// Size of the icon and of the arrow at the end. Without a size, cards have no arrow and
    /// groups no menu.
    pub icons: [f32; 2],
    /// Side of the picture, its distance to the title bar, and its frame's thickness.
    pub picture: [f32; 3],
    /// Fill and outline of the picture's frame.
    pub frame: [Color; 2],
    /// Heights of a card with a picture and without one.
    pub height: f32,
    /// Usual width of a card, and the narrower one for short titles and for cards without a
    /// picture.
    pub widths: [f32; 3],
    /// Cards take whole steps of this size.
    pub snap: f32,
    /// The lines beside links and around cards and ports.
    pub edge: Color,
    /// Outline of a card under the pointer and of one that is pinned.
    pub outlines: [Color; 2],
    /// Offset and spread of the hard shadow.
    pub shadow: [f32; 2],
    /// Below this zoom only the title is left, and below the second nothing but shapes.
    pub detail: [f32; 2],
    /// Size of titles between the two.
    pub small_title: f32,
    /// Failed cards, and progress.
    pub states: [Color; 2],
    /// Room around the members of a group: sides, top and bottom.
    pub group: [f32; 3],
    /// Height of a group's title bar.
    pub group_header: f32,
}
impl SplitCards {
    /// Fill, outline and title bar of a group whose first member has this title bar.
    #[must_use]
    pub fn group_tones(&self, bar: Color) -> [Color; 3] {
        [
            bar.mix(Color::WHITE, 0.35).with_alpha(18. / 255.),
            bar.mix(Color::from_hex(0x646F78), 0.7),
            bar.mix(Color::from_hex(0x2F2525), 0.7),
        ]
    }
    /// Centre of the arrow that folds a card shown at `r` and zoom `z`.
    #[must_use]
    pub fn arrow(&self, r: astra_core::Rect, header: f32, z: f32) -> astra_core::Point {
        astra_core::Point::new(
            r.max.x - self.icons[1] * z,
            r.y() + (header * z).round() / 2.,
        )
    }
    /// Centre of the dots in the bar of a group shown at `r` and zoom `z`.
    #[must_use]
    pub fn dots(&self, r: astra_core::Rect, z: f32) -> astra_core::Point {
        astra_core::Point::new(
            r.max.x - 14. * z,
            r.y() + 1. + (self.group_header * z).round() / 2.,
        )
    }
    /// Size of a card with a title of this many characters and these port names.
    #[must_use]
    pub fn size(&self, title: usize, inputs: &[&str], outputs: &[&str], picture: bool) -> Size {
        // Mean advance of the label font, enough to choose a whole step.
        let letter = self.label.size * 0.56;
        let longest = |names: &[&str]| {
            let count = names.iter().map(|n| n.chars().count()).max().unwrap_or(0);
            if count == 0 {
                0.
            } else {
                self.label_inset + count as f32 * letter
            }
        };
        let (a, b) = (longest(inputs), longest(outputs));
        let title_width = self.block.0 + 6. + title as f32 * letter * 1.06 + 2. * self.icons[1];
        let step = |v: f32| (v / self.snap).ceil() * self.snap;
        let rows = inputs.len().max(outputs.len()).saturating_sub(1) as f32;
        let ports = step(self.ports[0] + rows * self.ports[1] + self.snap * 0.5);
        if !picture {
            let width = title_width.max(a + b + self.label_inset);
            return Size::new(step(width).max(self.widths[2]), ports.max(4.5 * self.snap));
        }
        let least = if inputs.is_empty() || outputs.is_empty() {
            self.widths[2]
        } else if title <= 12 {
            self.widths[1]
        } else {
            self.widths[0]
        };
        // The picture moves away from the longer names.
        let sides = a + b + self.picture[0] + 2. * (self.picture[2] + 6.);
        Size::new(
            step(title_width.max(sides)).max(least),
            ports.max(self.height),
        )
    }
}
impl GraphStyle {
    /// Frame around members, with room for a draggable caption above them.
    pub fn group_frame(bounds: astra_core::Rect) -> astra_core::Rect {
        let mut frame = bounds.inflate(14., 14.);
        frame.min.y -= 24.;
        frame
    }
    /// The frame of a group around its members' bounds, in this style.
    #[must_use]
    pub fn frame(&self, bounds: astra_core::Rect) -> astra_core::Rect {
        let Some(c) = &self.split else {
            return Self::group_frame(bounds);
        };
        let [side, top, bottom] = c.group;
        let mut frame = bounds.inflate(side, 0.);
        frame.min.y -= top;
        frame.max.y += bottom;
        frame
    }
    /// Shared graph metrics for dark and light themes.
    pub fn resolve(styles: &Styles) -> Self {
        let p = &styles.palette;
        let a = &p.anchors;
        if styles.theme.look == Look::Reference {
            return Self::reference(styles);
        }
        if let Some(t) = styles.editor() {
            return Self::editor(styles, t);
        }
        Self {
            split: None,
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
            bend: (5., 2.),
            toolbar_margin: 9.,
            min_title: 9.,
            shadow_zoom: 0.35,
            detail_zoom: 0.32,
            rows: None,
        }
    }
    fn editor(styles: &Styles, t: crate::EditorTones) -> Self {
        let (p, a) = (&styles.palette, &styles.palette.anchors);
        let small = &styles.theme.typography.small;
        let dark = styles.theme.kind == ThemeKind::Dark;
        let body = if dark {
            Color::from_hex(0x202123).with_alpha(247. / 255.)
        } else {
            a.surface.with_alpha(0.97)
        };
        Self {
            title: small.clone().with_weight(FontWeight::SEMI_BOLD),
            surface: body,
            hover: body,
            text: a.text,
            preview: p.field,
            border: t.edge,
            accent: t.selection,
            shadow: t.shadow,
            header: 24.,
            inset: 8.,
            radius: 4.,
            port: 4.,
            hit: 9.,
            strokes: [1., 2.],
            reach: 16.,
            link_hit: 5.,
            link_emphasis: [0., 2.],
            bend: (5., 2.),
            toolbar_margin: 8.,
            min_title: 0.,
            shadow_zoom: 0.35,
            detail_zoom: 0.35,
            rows: None,
            split: Some(SplitCards {
                ports: [38., 18.],
                label_inset: 10.,
                label: small.clone(),
                connected: p.text_strong,
                ink: Color::WHITE,
                block: (26., Color::BLACK.with_alpha(48. / 255.)),
                icons: [16., 12.],
                picture: [56., 16., 2.],
                frame: [p.field, a.border],
                height: 120.,
                widths: [208., 192., 112.],
                snap: 16.,
                edge: t.edge,
                outlines: [a.text_muted, t.focus],
                shadow: [3., 2.],
                detail: [0.75, 0.2],
                small_title: 9.,
                states: [t.error, t.line],
                group: [12., 40., 24.],
                group_header: 22.,
            }),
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
            bend: (5., 2.),
            toolbar_margin: 4.,
            min_title: 0.,
            shadow_zoom: 0.35,
            detail_zoom: 0.32,
            split: None,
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
