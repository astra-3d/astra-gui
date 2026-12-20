//! A static mock-up of the Hesiod main window, drawn only with what Astra can render so
//! far: rounded rectangles, borders, shadows, clips and text. No icons, curves or
//! gradients yet.
//!
//! Proportions and colours were measured from a public screenshot of Hesiod at 1918 × 1031
//! (see `docs/hesiod-gui-reference.md`). The layout is responsive the way the original is:
//! the right-hand panel and the node panel keep their size, and the viewer takes the rest.
//!
//! Every value here is application data for this demo. When the theme system exists (M4)
//! these colours move into a theme and the widgets read them from there.

use std::sync::Arc;

use astra::layout::{Extent, SizeHint};
use astra::reactive::signal;
use astra::render::{Border, BoxShadow, DisplayList};
use astra::text::{FontSystem, LayoutOptions, TextLayout};
use astra::ui::Element;
use astra::widgets::{Button, Flex, Painter, Section, Slider};
use astra::{Color, CornerRadii, FontFamily, Insets, Point, Rect, Size, TextStyle, Vec2};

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
    pub const TEXT: Color = Color::from_hex(0xF4F4F5);
}

/// Text sizes in logical pixels, measured from the reference: the interface font is
/// Noto Sans 9 pt (12 px at 96 dpi), the preview list 8 pt, the resolution chips 10 px.
const FONT: &str = "Noto Sans";
const TEXT_SIZE: f32 = 12.0;
const OVERLAY_TEXT_SIZE: f32 = 32.0 / 3.0;
const CHIP_TEXT_SIZE: f32 = 10.0;

/// Menu titles and where their text starts, measured from the reference.
const MENU: [(&str, f32); 4] = [
    ("File", 40.0),
    ("Project", 74.0),
    ("Graph", 129.3),
    ("View", 179.0),
];
/// Baseline of the menu titles.
const MENU_BASELINE: f32 = 17.0;
const PREVIEW_LAYERS: [&str; 6] = [
    "texture",
    "elevation",
    "normal map",
    "path",
    "cloud",
    "water_depth",
];
const RESOLUTIONS: [&str; 4] = ["512", "1k", "2k", "4k"];

const MENU_HEIGHT: f32 = 30.0;
const LEFT_STRIP: f32 = 30.0;
const RIGHT_PANEL: f32 = 363.0;
const NODE_PANEL: f32 = 193.0;
const STATUS_HEIGHT: f32 = 26.0;
const VIEWER_HEADER: f32 = 20.0;

/// The label and value of one property row; either may be absent.
type RowText = (Option<Arc<TextLayout>>, Option<Arc<TextLayout>>);

/// Text laid out once, at startup. Painting only records it.
pub struct Shell {
    menu: Vec<(Point, Arc<TextLayout>, f32)>,
    node_title: Arc<TextLayout>,
    /// Label and value of every property row, in [`SECTIONS`] order.
    rows: Vec<RowText>,
    preview_title: Arc<TextLayout>,
    preview_layers: Vec<Arc<TextLayout>>,
    resolutions: Vec<Arc<TextLayout>>,
}

impl Shell {
    /// Lays out the mock-up's text with `fonts`, which must know Noto Sans.
    pub fn new(fonts: &mut FontSystem) -> Self {
        let mut text = |s: &str, size: f32| {
            Arc::new(fonts.layout(
                s,
                &TextStyle::new(FontFamily::named(FONT), size),
                LayoutOptions::default(),
            ))
        };
        let menu = MENU
            .iter()
            .map(|&(title, x)| {
                let layout = text(title, TEXT_SIZE);
                let origin = Point::new(x, MENU_BASELINE - layout.first_baseline());
                // The mnemonic underline spans the first letter's advance.
                let xs: Vec<f32> = layout
                    .glyph_runs()
                    .flat_map(|r| r.glyphs().map(|g| g.x).collect::<Vec<_>>())
                    .take(2)
                    .collect();
                let underline = match xs[..] {
                    [a, b, ..] => b - a,
                    _ => 6.0,
                };
                (origin, layout, underline)
            })
            .collect();
        let rows = SECTIONS
            .iter()
            .flat_map(|rows| rows.iter())
            .map(|row| {
                let label = (!row.label.is_empty()).then(|| text(row.label, TEXT_SIZE));
                let value = (!row.value.is_empty()).then(|| text(row.value, TEXT_SIZE));
                (label, value)
            })
            .collect();
        Self {
            menu,
            node_title: text("HydraulicStreamLog", TEXT_SIZE),
            rows,
            preview_title: text("Preview", OVERLAY_TEXT_SIZE),
            preview_layers: PREVIEW_LAYERS
                .iter()
                .map(|t| text(t, OVERLAY_TEXT_SIZE))
                .collect(),
            resolutions: RESOLUTIONS
                .iter()
                .map(|t| text(t, CHIP_TEXT_SIZE))
                .collect(),
        }
    }

    /// Paints the mock-up into `list` for a window of `size` logical pixels.
    pub fn paint(&self, list: &mut DisplayList, size: Size) {
        paint(self, list, size);
    }

    /// The whole window as a widget tree: the painted mock-up as a backdrop, with the
    /// property panel's widgets on top of it.
    pub fn into_root(self) -> Element {
        let panel = self.panel();
        let backdrop = Painter::new(SizeHint::default(), move |list, rect| {
            self.paint(list, rect.size());
        });
        Element::new(ShellLayout).child(backdrop).child(panel)
    }
}

/// Places the backdrop over the whole window and the property panel at its rectangle.
struct ShellLayout;

impl astra::ui::Widget for ShellLayout {
    fn arrange(&mut self, cx: &mut astra::ui::ArrangeCx<'_>) {
        let rect = cx.rect();
        cx.place_child(0, rect);
        cx.place_child(1, panel_rect(rect.size()));
    }
}

/// Places `layout` so that its first baseline is at `baseline`.
fn text_at(list: &mut DisplayList, x: f32, baseline: f32, layout: &Arc<TextLayout>, color: Color) {
    list.text(
        Point::new(x, baseline - layout.first_baseline()),
        layout,
        color,
    );
}

fn paint(shell: &Shell, list: &mut DisplayList, size: Size) {
    list.fill_rect(
        Rect::from_xywh(0.0, 0.0, size.width, size.height),
        colour::SURFACE,
    );

    let panel = panel_rect(size);
    let right_x = panel.x();
    let bottom = panel.max.y;
    let node_top = (bottom - NODE_PANEL).max(MENU_HEIGHT + 120.0);
    let viewer = Rect::new(LEFT_STRIP, MENU_HEIGHT, right_x - 2.0, node_top);
    let nodes = Rect::new(LEFT_STRIP, node_top + 1.0, right_x - 2.0, bottom);

    menu_bar(shell, list, size.width);
    side_tab(list);
    viewer_panel(shell, list, viewer);
    node_panel(shell, list, nodes);
    // The node header: pin icon (not drawn yet) and node name. The sections below it
    // are widgets, built by `Shell::panel`.
    text_at(
        list,
        panel.x() + 37.0,
        panel.y() + 36.0,
        &shell.node_title,
        colour::TEXT,
    );
}

/// Where the property panel goes in a window of `size`.
pub fn panel_rect(size: Size) -> Rect {
    let right_x = (size.width - RIGHT_PANEL).max(LEFT_STRIP + 200.0);
    Rect::new(
        right_x,
        MENU_HEIGHT,
        size.width,
        size.height - STATUS_HEIGHT,
    )
}

fn menu_bar(shell: &Shell, list: &mut DisplayList, width: f32) {
    // Two rules under the menu row: the menu bar's own and the top of the panel area.
    list.fill_rect(Rect::from_xywh(1.0, 26.0, width - 5.0, 1.0), colour::BORDER);
    list.fill_rect(
        Rect::from_xywh(5.0, 29.0, width - 11.0, 1.0),
        colour::BORDER,
    );
    for (origin, layout, underline) in &shell.menu {
        list.text(*origin, layout, colour::TEXT);
        list.fill_rect(
            Rect::from_xywh(origin.x + 1.0, MENU_BASELINE + 2.0, underline.round(), 1.0),
            colour::TEXT,
        );
    }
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

fn viewer_panel(shell: &Shell, list: &mut DisplayList, viewer: Rect) {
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
    text_at(
        list,
        panel.x() + 37.0,
        panel.y() + 23.0,
        &shell.preview_title,
        colour::TEXT,
    );
    for (row, layer) in shell.preview_layers.iter().enumerate() {
        let y = panel.y() + 37.0 + row as f32 * 31.0;
        let field = Rect::from_xywh(panel.x() + 58.0, y, 144.0, 22.0);
        list.fill_rounded_rect(field, 3.0, colour::OVERLAY_ROW);
        text_at(list, field.x() + 5.0, y + 15.0, layer, colour::TEXT);
    }
    list.pop_clip();
}

fn node_panel(shell: &Shell, list: &mut DisplayList, panel: Rect) {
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
    for (i, label) in shell.resolutions.iter().enumerate() {
        let chip = Rect::from_xywh(
            panel.max.x - 140.0 + i as f32 * 35.5,
            panel.max.y - 20.0,
            31.0,
            19.0,
        );
        let active = i == 3;
        let border = active.then_some(Border::new(1.0, colour::ACCENT));
        list.rounded_rect(chip, 3.0, colour::CHIP, border);
        let x = chip.center().x - label.size().width / 2.0;
        let color = if active { colour::ACCENT } else { colour::TEXT };
        text_at(list, x, chip.y() + 12.0, label, color);
    }
    list.pop_clip();
}

const SECTION_TITLES: [&str; 4] = [
    "Core Erosion Controls",
    "Slope-Based Controls",
    "Deposition Controls",
    "Post-Processing",
];

/// The property rows, as in the reference. Slider fractions were read off the screenshot.
const SECTIONS: [&[RowSpec]; 4] = [
    &[
        RowSpec::slider("Erosion Strength", "0.040", 0.026),
        RowSpec::slider("Slope Threshold", "0.100", 0.003),
        RowSpec::slider("Water Saturation Threshold", "1.000", 1.0),
    ],
    &[
        RowSpec::slider("Influence Power", "0.581", 0.25),
        RowSpec::slider("Influence Scale", "1.000", 1.0),
        RowSpec::slider("Prefilter Radius", "0.100", 0.5),
    ],
    &[
        RowSpec::slider("Deposition Radius", "0.100", 0.5),
        RowSpec::slider("Sediment Amount Scale", "0.000", 0.0),
    ],
    &[
        RowSpec::new(Row::Combo, "Mix Method", "replace"),
        RowSpec::slider("Mix Factor", "1.000", 1.0),
        RowSpec::new(Row::Button, "Invert Output", ""),
        RowSpec::slider("Gamma", "1.000", 0.1),
        RowSpec::slider("Gain", "1.000", 0.08),
        RowSpec::slider("Smoothing Radius", "0.000", 0.0),
        RowSpec::new(Row::Range, "Remap Range", ""),
        RowSpec::new(Row::Gap, "", ""),
        RowSpec::new(Row::Range, "Saturation Range", ""),
    ],
];

struct RowSpec {
    kind: Row,
    label: &'static str,
    value: &'static str,
}

impl RowSpec {
    const fn new(kind: Row, label: &'static str, value: &'static str) -> Self {
        Self { kind, label, value }
    }

    const fn slider(label: &'static str, value: &'static str, fraction: f32) -> Self {
        Self::new(Row::Slider(fraction), label, value)
    }
}

#[derive(Clone, Copy)]
enum Row {
    Slider(f32),
    Combo,
    Button,
    Range,
    Gap,
}

const ROW_HEIGHT: f32 = 25.0;
/// From a row's top to its text baseline.
const ROW_BASELINE: f32 = 17.0;

impl Shell {
    /// The property panel's sections, as widgets editing signals. Rows Astra has no
    /// widget for yet (combo boxes and range bars) are painted placeholders of the same
    /// size.
    pub fn panel(&self) -> Element {
        let mut texts = self.rows.iter();
        let sections = SECTIONS.iter().zip(SECTION_TITLES).map(|(rows, title)| {
            let rows: Vec<Element> = rows
                .iter()
                .map(|row| {
                    let text = texts.next().expect("a layout per row").clone();
                    row_element(row, text)
                })
                .collect();
            Section::new(title).with(rows)
        });
        // Cards start 11 px in from the panel's left and end 15 px before its right; the
        // first section's title band starts 36 px below the panel's top.
        Flex::column()
            .padding(Insets {
                top: 36.0,
                right: 15.0,
                bottom: 0.0,
                left: 11.0,
            })
            .with(sections)
            .clip(true)
    }
}

fn row_element(row: &RowSpec, (label, value): RowText) -> Element {
    match row.kind {
        Row::Slider(fraction) => {
            // The reference's ranges are unknown; each is chosen so that the fill matches
            // the screenshot for the value shown.
            let value: f64 = row.value.parse().unwrap_or(0.0);
            let max = if fraction > 0.0 && value > 0.0 {
                value / f64::from(fraction)
            } else {
                1.0
            };
            Slider::new(row.label, signal(value), 0.0..=max)
                .precision(3)
                .into()
        }
        // Button rows have 1 px of extra margin above and below.
        Row::Button => Flex::column()
            .padding(Insets {
                top: 1.0,
                right: 0.0,
                bottom: 1.0,
                left: 0.0,
            })
            .with([Button::new(row.label, || {}).into()]),
        // Combo rows take 33 px with 1 px above the box; range rows and the gap take 30.
        Row::Combo | Row::Range | Row::Gap => {
            let (height, top) = match row.kind {
                Row::Combo => (29.0, 1.0),
                _ => (26.0, 0.0),
            };
            let kind = row.kind;
            Painter::new(
                SizeHint::new(Extent::expanding(0.0, 100.0), Extent::fixed(height)),
                move |list, rect| {
                    let rect = Rect::from_xywh(rect.x(), rect.y() + top, rect.width(), ROW_HEIGHT);
                    paint_row(list, rect, kind);
                    paint_row_text(list, rect, kind, label.as_ref(), value.as_ref());
                },
            )
            .into()
        }
    }
}

/// Text positions measured from the reference: labels 10.5 px into the row, values 10 px
/// from its right end, combo labels flush left, button labels centred.
fn paint_row_text(
    list: &mut DisplayList,
    rect: Rect,
    row: Row,
    label: Option<&Arc<TextLayout>>,
    value: Option<&Arc<TextLayout>>,
) {
    let baseline = rect.y() + ROW_BASELINE;
    if let Some(label) = label {
        let x = match row {
            Row::Combo => rect.x(),
            Row::Button => rect.center().x - label.size().width / 2.0,
            _ => rect.x() + 10.5,
        };
        text_at(list, x, baseline, label, colour::TEXT);
    }
    if let Some(value) = value {
        let x = match row {
            Row::Combo => combo_rect(rect).x() + 6.5,
            _ => rect.max.x - 10.0 - value.size().width,
        };
        text_at(list, x, baseline, value, colour::TEXT);
    }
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
                // The value fill sits inside the border, with no minimum width.
                let inner = rect.inflate(-1.0, -1.0);
                let width = (inner.width() * fraction).round().max(1.0);
                let fill = Rect::from_xywh(inner.x(), inner.y(), width, inner.height());
                list.fill_rounded_rect(fill, 1.0, colour::ACCENT);
            }
        }
        Row::Combo => {
            list.rounded_rect(
                combo_rect(rect),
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

/// The drop-down box of a combo row: the right half of the row.
fn combo_rect(row: Rect) -> Rect {
    Rect::new(
        row.x() - 1.0 + (row.width() + 1.0) * 0.5,
        row.y(),
        row.max.x,
        row.max.y,
    )
}
