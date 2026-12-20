//! A static mock-up of the Hesiod main window, drawn only with what Astra can render so
//! far: rounded rectangles, borders, shadows and clips. No text, icons, curves or
//! gradients yet, so it shows layout, proportions and colour, not content.
//!
//! Proportions and colours were measured from a public screenshot of Hesiod at 1918 × 1031
//! (see `docs/hesiod-gui-reference.md`). The layout is responsive the way the original is:
//! the right-hand panel and the node panel keep their size, and the viewer takes the rest.
//!
//! Every value here is application data for this demo. When the theme system exists (M4)
//! these colours move into a theme and the widgets read them from there.

use astra::render::{Border, BoxShadow, DisplayList};
use astra::{Color, CornerRadii, Rect, Size, Vec2};

/// Colours measured from the reference screenshot.
mod colour {
    use astra::Color;

    pub const SURFACE: Color = Color::from_hex(0x2B2B2B);
    pub const BORDER: Color = Color::from_hex(0x5B5B5B);
    pub const ACCENT: Color = Color::from_hex(0x5E81AC);
    pub const ROW: Color = Color::from_hex(0x4B4B4B);
    pub const ROW_EDGE: Color = Color::from_hex(0x535353);
    pub const VIEWER_HEADER: Color = Color::from_hex(0x575757);
    pub const VIEWER: Color = Color::from_hex(0x737373);
    pub const OVERLAY: Color = Color::from_hex(0x6E6E6E);
    pub const OVERLAY_ROW: Color = Color::from_hex(0x575757);
    pub const IMGUI_BAR: Color = Color::from_hex(0x161616);
    pub const IMGUI_EDGE: Color = Color::from_hex(0x3A3A3A);
    pub const TAB: Color = Color::from_hex(0x383838);
    pub const RAIL: Color = Color::from_hex(0x111111);
    pub const RAIL_BUTTON: Color = Color::from_hex(0x1E1E1E);
    pub const CHIP: Color = Color::from_hex(0x1E1E1E);
    pub const NODE: Color = Color::from_hex(0x666666);
    pub const NODE_BODY: Color = Color::from_hex(0x3A3A3A);
    pub const TERRAIN: Color = Color::from_hex(0x8A8F6A);
    pub const WATER: Color = Color::from_hex(0x2F7DB5);
}

const MENU_HEIGHT: f32 = 30.0;
const LEFT_STRIP: f32 = 30.0;
const RIGHT_PANEL: f32 = 363.0;
const NODE_PANEL: f32 = 193.0;
const STATUS_HEIGHT: f32 = 26.0;
const VIEWER_HEADER: f32 = 20.0;

/// Paints the mock-up into `list` for a window of `size` logical pixels.
pub fn paint(list: &mut DisplayList, size: Size) {
    list.fill_rect(
        Rect::from_xywh(0.0, 0.0, size.width, size.height),
        colour::SURFACE,
    );

    let right_x = (size.width - RIGHT_PANEL).max(LEFT_STRIP + 200.0);
    let bottom = size.height - STATUS_HEIGHT;
    let node_top = (bottom - NODE_PANEL).max(MENU_HEIGHT + 120.0);
    let viewer = Rect::new(LEFT_STRIP, MENU_HEIGHT, right_x - 2.0, node_top);
    let nodes = Rect::new(LEFT_STRIP, node_top + 1.0, right_x - 2.0, bottom);

    side_tab(list);
    viewer_panel(list, viewer);
    node_panel(list, nodes);
    properties_panel(list, Rect::new(right_x, MENU_HEIGHT, size.width, bottom));
}

fn side_tab(list: &mut DisplayList) {
    let tab = Rect::from_xywh(0.0, MENU_HEIGHT, LEFT_STRIP - 3.0, 112.0);
    list.fill_rounded_rect(
        tab,
        CornerRadii {
            top_right: 4.0,
            bottom_right: 4.0,
            ..CornerRadii::ZERO
        },
        colour::TAB,
    );
}

fn viewer_panel(list: &mut DisplayList, viewer: Rect) {
    list.push_clip(viewer);
    list.fill_rect(viewer, colour::VIEWER);
    let header = Rect::from_xywh(viewer.x(), viewer.y(), viewer.width(), VIEWER_HEADER);
    list.fill_rect(header, colour::VIEWER_HEADER);

    // The terrain itself is 3D content from the application. Until the embedded viewport
    // exists (M7), a flat stand-in marks where it goes.
    let c = viewer.center();
    let terrain = Rect::from_xywh(c.x - 560.0, c.y - 250.0, 1120.0, 520.0);
    list.box_shadow(
        terrain,
        40.0,
        BoxShadow {
            offset: Vec2::new(-30.0, 60.0),
            blur: 60.0,
            spread: 0.0,
            color: Color::BLACK.with_alpha(0.35),
        },
    );
    list.fill_rounded_rect(terrain, 40.0, colour::TERRAIN);
    list.fill_rounded_rect(
        Rect::from_xywh(c.x - 90.0, c.y - 70.0, 140.0, 46.0),
        23.0,
        colour::WATER,
    );

    // "Render settings" overlay bar.
    let bar = Rect::from_xywh(viewer.x() + 32.0, viewer.y() + 52.0, 335.0, 19.0);
    list.rounded_rect(
        bar,
        2.0,
        colour::IMGUI_BAR,
        Some(Border::new(1.0, colour::IMGUI_EDGE)),
    );

    // Preview layer panel, anchored to the bottom-right of the viewer.
    let panel = Rect::from_xywh(viewer.max.x - 218.0, viewer.max.y - 233.0, 210.0, 225.0);
    list.fill_rounded_rect(panel, 4.0, colour::OVERLAY);
    for row in 0..6 {
        let y = panel.y() + 37.0 + row as f32 * 31.0;
        list.fill_rounded_rect(
            Rect::from_xywh(panel.x() + 58.0, y, 144.0, 22.0),
            3.0,
            colour::OVERLAY_ROW,
        );
    }
    list.pop_clip();
}

fn node_panel(list: &mut DisplayList, panel: Rect) {
    list.push_clip(panel);

    // Tool rail.
    let rail = Rect::from_xywh(panel.x() + 4.0, panel.y() + 39.0, 42.0, 131.0);
    list.fill_rounded_rect(rail, 3.0, colour::RAIL);
    // The rail is shorter than its buttons; the last one is cut off, as in the original.
    list.push_rounded_clip(rail, 3.0);
    for i in 0..4 {
        let button = Rect::from_xywh(rail.x() + 5.0, rail.y() + 5.0 + i as f32 * 38.0, 32.0, 32.0);
        list.fill_rounded_rect(button, 4.0, colour::RAIL_BUTTON);
    }
    list.pop_clip();

    // A small graph, zoomed out the way it is in the screenshot.
    let origin = Vec2::new(panel.x() + 480.0, panel.y() + 10.0);
    let categories = [0x48A9C3, 0x8E7CC3, 0xD9822B, 0x6BAA5A, 0xC94F4F];
    let nodes: [(f32, f32, usize); 24] = [
        (0.0, 50.0, 0),
        (30.0, 55.0, 0),
        (72.0, 60.0, 2),
        (86.0, 30.0, 1),
        (106.0, 40.0, 1),
        (100.0, 90.0, 0),
        (126.0, 95.0, 3),
        (150.0, 55.0, 1),
        (175.0, 80.0, 0),
        (200.0, 75.0, 2),
        (222.0, 70.0, 1),
        (245.0, 72.0, 0),
        (268.0, 60.0, 3),
        (290.0, 15.0, 0),
        (310.0, 35.0, 1),
        (322.0, 80.0, 4),
        (345.0, 25.0, 0),
        (350.0, 60.0, 2),
        (372.0, 50.0, 1),
        (395.0, 60.0, 3),
        (420.0, 65.0, 4),
        (440.0, 30.0, 0),
        (175.0, 115.0, 2),
        (330.0, 120.0, 1),
    ];
    for (x, y, category) in nodes {
        let node = Rect::from_xywh(origin.x + x, origin.y + y, 16.0, 30.0);
        list.box_shadow(
            node,
            2.0,
            BoxShadow {
                offset: Vec2::new(0.0, 1.0),
                blur: 3.0,
                spread: 0.0,
                color: Color::BLACK.with_alpha(0.4),
            },
        );
        list.rounded_rect(
            node,
            2.0,
            colour::NODE_BODY,
            Some(Border::new(1.0, colour::NODE)),
        );
        list.push_rounded_clip(node, CornerRadii::top(2.0));
        list.fill_rect(
            Rect::from_xywh(node.x(), node.y(), node.width(), 5.0),
            Color::from_hex(categories[category]),
        );
        list.pop_clip();
    }

    // Resolution chips, bottom-right; the last one is the active choice.
    for i in 0..4 {
        let chip = Rect::from_xywh(
            panel.max.x - 140.0 + i as f32 * 35.5,
            panel.max.y - 20.0,
            31.0,
            19.0,
        );
        let border = (i == 3).then_some(Border::new(1.0, colour::ACCENT));
        list.rounded_rect(chip, 3.0, colour::CHIP, border);
    }
    list.pop_clip();
}

/// Fraction of each slider row that is filled, read off the screenshot.
const SECTIONS: [&[Row]; 4] = [
    &[Row::Slider(0.02), Row::Slider(0.0), Row::Slider(1.0)],
    &[Row::Slider(0.25), Row::Slider(1.0), Row::Slider(0.5)],
    &[Row::Slider(0.5), Row::Slider(0.0)],
    &[
        Row::Combo,
        Row::Slider(1.0),
        Row::Button,
        Row::Slider(0.1),
        Row::Slider(0.08),
        Row::Slider(0.0),
        Row::Range,
        Row::Gap,
        Row::Range,
    ],
];

#[derive(Clone, Copy)]
enum Row {
    Slider(f32),
    Combo,
    Button,
    Range,
    Gap,
}

const ROW_HEIGHT: f32 = 24.0;
/// Space a section title takes above its card.
const SECTION_TITLE: f32 = 38.0;
/// Padding between a card's border and its first row.
const CARD_PADDING: f32 = 6.0;

impl Row {
    /// Space above the row and the distance to the next row, measured from the reference:
    /// slider rows repeat every 29 px, a combo row takes 32, and combo and button rows have
    /// 1 px of extra margin above them.
    fn spacing(self) -> (f32, f32) {
        match self {
            Row::Slider(_) => (0.0, 29.0),
            Row::Combo => (1.0, 32.0),
            Row::Button => (1.0, 30.0),
            Row::Range | Row::Gap => (0.0, 30.0),
        }
    }
}

fn properties_panel(list: &mut DisplayList, panel: Rect) {
    list.push_clip(panel);
    let card_x = panel.x() + 11.0;
    let card_w = panel.width() - 26.0;
    // Below the node header (pin icon and node name).
    let mut y = panel.y() + 36.0;
    for rows in SECTIONS {
        y += SECTION_TITLE;
        let content: f32 = rows.iter().map(|r| r.spacing().0 + r.spacing().1).sum();
        let card = Rect::from_xywh(card_x, y, card_w, content + CARD_PADDING);
        list.stroke_rounded_rect(card, 3.0, Border::new(1.0, colour::BORDER));
        let mut row_y = y + CARD_PADDING;
        for row in rows.iter().copied() {
            let (margin, pitch) = row.spacing();
            row_y += margin;
            let rect = Rect::from_xywh(card_x + 12.0, row_y, card_w - 24.0, ROW_HEIGHT);
            paint_row(list, rect, row);
            row_y += pitch;
        }
        y = card.max.y;
    }
    list.pop_clip();
}

fn paint_row(list: &mut DisplayList, rect: Rect, row: Row) {
    match row {
        Row::Slider(fraction) => {
            list.rounded_rect(
                rect,
                2.0,
                colour::ROW,
                Some(Border::new(1.0, colour::ROW_EDGE)),
            );
            if fraction > 0.0 {
                let fill = Rect::from_xywh(
                    rect.x(),
                    rect.y(),
                    (rect.width() * fraction).max(3.0),
                    rect.height(),
                );
                list.push_rounded_clip(rect, 2.0);
                list.fill_rect(fill, colour::ACCENT);
                list.pop_clip();
            }
        }
        Row::Combo => {
            let combo = Rect::new(
                rect.x() + rect.width() * 0.5,
                rect.y(),
                rect.max.x,
                rect.max.y,
            );
            list.rounded_rect(
                combo,
                2.0,
                colour::ROW,
                Some(Border::new(1.0, colour::ROW_EDGE)),
            );
        }
        Row::Button | Row::Range => {
            list.rounded_rect(
                rect,
                2.0,
                colour::ROW,
                Some(Border::new(1.0, colour::ROW_EDGE)),
            );
        }
        Row::Gap => {}
    }
}
