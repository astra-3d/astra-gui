//! The studio: a small terrain tool in Astra's own look. The inspector is made of Astra
//! widgets editing signals; the map and the graph are drawn by the application and read
//! the same signals, so both follow every change.
//!
//! The graph shows how the terrain is made. It is drawn, not a node editor: that comes
//! with `astra-nodegraph`.

use std::sync::Arc;

use astra::layout::{Extent, SizeHint};
use astra::reactive::{Signal, memo, signal};
use astra::render::{Border, BoxShadow, DisplayList};
use astra::style::{Palette, TextRole, Theme, ThemeKind};
use astra::text::{FontSystem, LayoutOptions, TextLayout};
use astra::ui::{ArrangeCx, Element, Widget};
use astra::widgets::{
    Button, ComboBox, Drawer, Flex, Icon, IconButton, Label, NavItem, Painter, Panel, PanelKind,
    ScrollArea, Section, Side, Slider, TextField, TitleBar, Toggle, Tooltip,
};
use astra::{Color, Insets, Point, Rect, Size, Vec2};

use crate::terrain::{Grid, SUMMIT, Shape};

const MARGIN: f32 = 14.0;
const SIDEBAR: f32 = 248.0;
/// The graph with the margin above it, and the inspector with the margins at its sides.
const GRAPH: f32 = 290.0;
const INSPECTOR: f32 = 348.0;

/// The settings of one map.
#[derive(Clone, Copy)]
struct Settings {
    extent: f64,
    relief: f64,
    ridges: f64,
    roughness: f64,
    seed: f64,
    interval: f64,
    water: f64,
}

const fn settings(
    extent: f64,
    [relief, ridges, roughness]: [f64; 3],
    seed: f64,
    interval: f64,
    water: f64,
) -> Settings {
    Settings {
        extent,
        relief,
        ridges,
        roughness,
        seed,
        interval,
        water,
    }
}

/// The maps in the sidebar.
const LIBRARY: [(&str, Settings); 7] = [
    (
        "Alpine basin",
        settings(14.0, [0.86, 0.42, 0.34], 18.0, 50.0, 780.0),
    ),
    (
        "Fjord coast",
        settings(24.0, [1.0, 0.62, 0.22], 41.0, 70.0, 1160.0),
    ),
    (
        "Lake district",
        settings(20.0, [0.58, 0.12, 0.20], 7.0, 40.0, 1060.0),
    ),
    (
        "Island chain, northern approach",
        settings(28.0, [0.90, 0.20, 0.30], 63.0, 60.0, 1340.0),
    ),
    (
        "High plateau",
        settings(9.0, [0.44, 0.30, 0.55], 29.0, 30.0, 0.0),
    ),
    (
        "Ridge and valley",
        settings(18.0, [0.95, 1.0, 0.12], 85.0, 70.0, 700.0),
    ),
    (
        "Rolling lowlands",
        settings(6.0, [0.30, 0.0, 0.08], 52.0, 20.0, 1000.0),
    ),
];

/// The document: everything the inspector edits.
#[derive(Clone, Copy)]
struct Document {
    name: Signal<String>,
    extent: Signal<f64>,
    relief: Signal<f64>,
    ridges: Signal<f64>,
    roughness: Signal<f64>,
    seed: Signal<f64>,
    interval: Signal<f64>,
    water: Signal<f64>,
    colors: Signal<usize>,
    index_lines: Signal<bool>,
    show_water: Signal<bool>,
}

impl Document {
    fn new((name, s): (&str, Settings)) -> Self {
        Self {
            name: signal(name.to_owned()),
            extent: signal(s.extent),
            relief: signal(s.relief),
            ridges: signal(s.ridges),
            roughness: signal(s.roughness),
            seed: signal(s.seed),
            interval: signal(s.interval),
            water: signal(s.water),
            colors: signal(0),
            index_lines: signal(true),
            show_water: signal(true),
        }
    }

    fn settings(self) -> Settings {
        Settings {
            extent: self.extent.get_untracked(),
            relief: self.relief.get_untracked(),
            ridges: self.ridges.get_untracked(),
            roughness: self.roughness.get_untracked(),
            seed: self.seed.get_untracked(),
            interval: self.interval.get_untracked(),
            water: self.water.get_untracked(),
        }
    }

    fn load(self, s: Settings) {
        for (to, value) in [
            (self.extent, s.extent),
            (self.relief, s.relief),
            (self.ridges, s.ridges),
            (self.roughness, s.roughness),
            (self.seed, s.seed),
            (self.interval, s.interval),
            (self.water, s.water),
        ] {
            to.set_if_changed(value);
        }
    }

    fn shape(self) -> Shape {
        Shape {
            extent: self.extent.get() as f32,
            relief: self.relief.get() as f32,
            ridges: self.ridges.get() as f32,
            roughness: self.roughness.get() as f32,
            seed: self.seed.get() as u32,
        }
    }
}

/// Every map, and which one the document shows. The others keep what was last done to
/// them.
#[derive(Clone, Copy)]
struct Library {
    maps: Signal<Vec<(String, Settings)>>,
    open: Signal<usize>,
}

impl Library {
    fn new() -> Self {
        Self {
            maps: signal(
                LIBRARY
                    .iter()
                    .map(|&(name, s)| (name.to_owned(), s))
                    .collect(),
            ),
            open: signal(0),
        }
    }

    fn show(self, d: Document, index: usize) {
        let from = self.open.get_untracked();
        if from == index {
            return;
        }
        let kept = (d.name.get_untracked(), d.settings());
        self.maps.update(|maps| maps[from] = kept);
        let (name, settings) = self.maps.with(|maps| maps[index].clone());
        self.open.set(index);
        d.name.set(name);
        d.load(settings);
    }
}

/// Which panels are open.
#[derive(Clone, Copy)]
struct Panels {
    sidebar: Signal<bool>,
    graph: Signal<bool>,
    inspector: Signal<bool>,
}

/// The studio window. `fonts` lays out the graph's text in the theme's font.
pub fn root(fonts: &mut FontSystem, theme: &Theme) -> Element {
    let document = Document::new(LIBRARY[0]);
    let library = Library::new();
    let panels = Panels {
        sidebar: signal(true),
        graph: signal(true),
        inspector: signal(true),
    };
    let ink = Ink::new(theme);
    Element::new(Panel::new(PanelKind::Base)).child(Element::new(Workspace).children([
        title_bar(document, library, panels),
        Drawer::new(Side::Left, SIDEBAR, panels.sidebar).with(sidebar(document, library)),
        map(document, ink),
        Drawer::new(Side::Bottom, GRAPH, panels.graph).with(graph(document, ink, fonts, theme)),
        Drawer::new(Side::Right, INSPECTOR, panels.inspector).with(inspector(document)),
    ]))
}

/// Places the title bar across the top and, below it, the sidebar, the map over the
/// graph, and the inspector.
struct Workspace;

impl Widget for Workspace {
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        let hints = cx.child_hints();
        let top = r.min.y + hints[0].height.preferred;
        let bottom = r.max.y - MARGIN;
        let sidebar = r.min.x + hints[1].width.preferred;
        let inspector = r.max.x - hints[4].width.preferred;
        let graph = bottom - hints[3].height.preferred;
        // A shut panel leaves the margin the window's edge needs.
        let left = sidebar.max(r.min.x + MARGIN);
        let right = inspector.min(r.max.x - MARGIN);
        cx.place_child(0, Rect::new(r.min.x, r.min.y, r.max.x, top));
        cx.place_child(1, Rect::new(r.min.x, top, sidebar, r.max.y));
        cx.place_child(2, Rect::new(left, top, right, graph));
        cx.place_child(3, Rect::new(left, graph, right, bottom));
        cx.place_child(4, Rect::new(inspector, top, r.max.x, r.max.y));
    }
}

fn title_bar(d: Document, library: Library, panels: Panels) -> Element {
    let spacer = Painter::new(
        SizeHint::new(
            Extent::expanding(0.0, 0.0).with_stretch(1.0),
            Extent::fixed(1.0),
        ),
        |_, _| {},
    );
    let panel = |icon, name, open: Signal<bool>| {
        Tooltip::new(name)
            .with(IconButton::new(icon, name, move || open.update(|o| *o = !*o)).selected(open))
    };
    TitleBar::new().with([
        panel(Icon::PANEL_LEFT, "Sidebar", panels.sidebar),
        Label::new(d.name).role(TextRole::Title).into(),
        spacer.into(),
        Tooltip::new("Undo every change to this map").with(Button::new("Reset", move || {
            d.load(LIBRARY[library.open.get_untracked()].1);
            d.colors.set_if_changed(0);
            d.index_lines.set_if_changed(true);
            d.show_water.set_if_changed(true);
        })),
        Tooltip::new("Try another seed with the same settings").with(
            Button::new("New terrain", move || {
                // Steps through all hundred seeds before one repeats.
                d.seed.update(|s| *s = (*s + 37.0) % 100.0);
            })
            .primary(),
        ),
        panel(Icon::PANEL_BOTTOM, "Graph", panels.graph),
        panel(Icon::PANEL_RIGHT, "Inspector", panels.inspector),
    ])
}

fn sidebar(d: Document, library: Library) -> Element {
    let maps = (0..LIBRARY.len()).map(|i| {
        // The open map's entry follows the document as it is edited.
        let name = memo(move || {
            if library.open.get() == i {
                d.name.get()
            } else {
                library.maps.with(|maps| maps[i].0.clone())
            }
        });
        let extent = memo(move || {
            let km = if library.open.get() == i {
                d.extent.get()
            } else {
                library.maps.with(|maps| maps[i].1.extent)
            };
            format!("{km:.0} km")
        });
        NavItem::new(name, move || library.show(d, i))
            .icon(Icon::PEAKS)
            .note(extent)
            .selected(memo(move || library.open.get() == i))
            .into()
    });
    let heading = Flex::row()
        .padding(Insets {
            top: 6.0,
            right: 10.0,
            bottom: 8.0,
            left: 10.0,
        })
        .with([Label::new("Maps").role(TextRole::Muted).into()]);
    ScrollArea::new().with(
        Flex::column()
            .spacing(2.0)
            .padding(Insets {
                top: 2.0,
                right: 10.0,
                bottom: MARGIN,
                left: 10.0,
            })
            .with(std::iter::once(heading).chain(maps)),
    )
}

fn inspector(d: Document) -> Element {
    let terrain = Section::new("Terrain").with([
        Slider::new("Extent (km)", d.extent, 4.0..=30.0)
            .precision(1)
            .into(),
        Slider::new("Relief", d.relief, 0.0..=1.0)
            .precision(2)
            .into(),
        Slider::new("Ridges", d.ridges, 0.0..=1.0)
            .precision(2)
            .into(),
        Slider::new("Roughness", d.roughness, 0.0..=1.0)
            .precision(2)
            .into(),
        Slider::new("Seed", d.seed, 0.0..=99.0)
            .step(1.0)
            .precision(0)
            .into(),
    ]);
    let contours = Section::new("Contours").with([
        Slider::new("Interval (m)", d.interval, 20.0..=200.0)
            .step(10.0)
            .precision(0)
            .into(),
        ComboBox::new(["Elevation", "Single color"], d.colors)
            .label("Coloring")
            .into(),
        Toggle::new(d.index_lines)
            .label("Emphasize every fifth line")
            .into(),
    ]);
    let water = Section::new("Water").with([
        Slider::new("Level (m)", d.water, 0.0..=1800.0)
            .step(20.0)
            .precision(0)
            .into(),
        Toggle::new(d.show_water).label("Show depth lines").into(),
    ]);
    let map =
        Section::new("Map name").with([TextField::new(d.name).placeholder("Name this map").into()]);
    ScrollArea::new().with(
        Flex::column()
            .spacing(12.0)
            .padding(Insets {
                top: 0.0,
                right: MARGIN,
                bottom: MARGIN,
                left: MARGIN,
            })
            .with([terrain, contours, water, map]),
    )
}

/// The colours the application draws its own content with, from the theme's palette and
/// a hypsometric ramp of its own.
#[derive(Clone, Copy)]
struct Ink {
    p: Palette,
    dark: bool,
}

impl Ink {
    fn new(theme: &Theme) -> Self {
        Self {
            p: theme.palette(),
            dark: theme.kind == ThemeKind::Dark,
        }
    }

    /// Valley to summit.
    fn elevation(&self, t: f32) -> Color {
        let ramp: [u32; 4] = if self.dark {
            [0x3F6B62, 0x7D9A6C, 0xD3A862, 0xF6E7CB]
        } else {
            [0x3C7A6B, 0x6F8A3F, 0xA8670B, 0x6B3410]
        };
        let x = t.clamp(0.0, 1.0) * 3.0;
        let i = (x as usize).min(2);
        Color::from_hex(ramp[i]).mix(Color::from_hex(ramp[i + 1]), x - i as f32)
    }

    /// Shore to deep water.
    fn water(&self, depth: f32) -> Color {
        let (shore, deep) = if self.dark {
            (0x6FC3DF, 0x2C5570)
        } else {
            (0x1F7FA6, 0x9CC4D6)
        };
        Color::from_hex(shore).mix(Color::from_hex(deep), depth.clamp(0.0, 1.0).sqrt())
    }
}

fn card(list: &mut DisplayList, rect: Rect, ink: &Ink) {
    list.rounded_rect(
        rect,
        12.0,
        ink.p.anchors.canvas,
        Some(Border::new(1.0, ink.p.separator)),
    );
}

fn map(d: Document, ink: Ink) -> Element {
    Painter::new(SizeHint::default(), move |list, rect| {
        card(list, rect, &ink);
        let inner = rect.inflate(-1.0, -1.0);
        list.push_rounded_clip(inner, 11.0);
        let water = if d.show_water.get() {
            d.water.get() as f32
        } else {
            0.0
        };
        let settings = Contours {
            interval: d.interval.get() as f32,
            water,
            ramp: d.colors.get() == 0,
            index: d.index_lines.get(),
            step: 4.0,
            width: 1.0,
        };
        draw_contours(list, inner, &d.shape(), &settings, &ink);
        list.pop_clip();
    })
    .into()
}

struct Contours {
    interval: f32,
    water: f32,
    ramp: bool,
    index: bool,
    step: f32,
    width: f32,
}

fn draw_contours(list: &mut DisplayList, area: Rect, shape: &Shape, c: &Contours, ink: &Ink) {
    let grid = Grid::sample(shape, area.width(), area.height(), c.step);
    let canvas = ink.p.anchors.canvas;
    let at = |p: Point| Point::new(area.min.x + p.x, area.min.y + p.y);
    grid.contours(c.interval, |line, a, b| {
        let height = line as f32 * c.interval;
        let index = c.index && line.is_multiple_of(5);
        let color = if height < c.water {
            ink.water((c.water - height) / 700.0)
        } else if c.ramp {
            ink.elevation((height - 600.0) / (SUMMIT - 1000.0))
        } else {
            ink.p.anchors.text_muted
        };
        // Ordinary lines sit back so the index lines carry the form.
        let color = if index || !c.index {
            color
        } else {
            color.mix(canvas, 0.42)
        };
        let width = if index { c.width * 1.7 } else { c.width };
        list.line(at(a), at(b), width, color);
    });
    if c.water > 0.0 {
        // The shoreline itself, wherever the water level falls between two lines.
        grid.contours(c.water, |line, a, b| {
            if line == 1 {
                list.line(at(a), at(b), c.width * 2.0, ink.water(0.0));
            }
        });
    }
}

/// One node of the drawn graph.
struct Node {
    title: Arc<TextLayout>,
    /// Position as fractions of the free width and height.
    at: (f32, f32),
    color: Color,
    inputs: usize,
    /// The terrain as it stands after this step.
    preview: fn(Shape) -> Shape,
}

const NODE: Size = Size::new(148.0, 112.0);
const HEADER: f32 = 30.0;

impl Node {
    fn rect(&self, area: Rect) -> Rect {
        let free = Size::new(area.width() - NODE.width, area.height() - NODE.height);
        Rect::from_xywh(
            (area.min.x + free.width * self.at.0).round(),
            (area.min.y + free.height * self.at.1).round(),
            NODE.width,
            NODE.height,
        )
    }

    fn input(&self, area: Rect, index: usize) -> Point {
        let r = self.rect(area);
        let gap = 24.0;
        let first = HEADER + (NODE.height - HEADER - gap * (self.inputs as f32 - 1.0)) / 2.0;
        Point::new(r.min.x, r.min.y + first + gap * index as f32)
    }

    fn output(&self, area: Rect) -> Point {
        let r = self.rect(area);
        Point::new(r.max.x, r.min.y + HEADER + (NODE.height - HEADER) / 2.0)
    }
}

/// Which node feeds which input of which node.
const LINKS: [(usize, usize, usize); 4] = [(0, 2, 0), (1, 2, 1), (2, 3, 0), (3, 4, 0)];

fn graph(d: Document, ink: Ink, fonts: &mut FontSystem, theme: &Theme) -> Element {
    let mut node = |title: &str, at, color: u32, inputs, preview: fn(Shape) -> Shape| Node {
        title: Arc::new(fonts.layout(title, &theme.typography.title, LayoutOptions::default())),
        at,
        color: Color::from_hex(color),
        inputs,
        preview,
    };
    let nodes = [
        node("Hills", (0.0, 0.0), 0x6FB7D6, 0, |s| Shape {
            ridges: 0.0,
            roughness: 0.0,
            ..s
        }),
        node("Ridges", (0.0, 1.0), 0x6FB7D6, 0, |s| Shape {
            ridges: 1.0,
            roughness: 0.0,
            ..s
        }),
        node("Blend", (0.333, 0.42), 0xB99AE0, 2, |s| Shape {
            roughness: 0.0,
            ..s
        }),
        node("Roughen", (0.667, 0.42), 0x8CC084, 1, |s| s),
        node("Contour map", (1.0, 0.42), 0xEBB04B, 1, |s| s),
    ];
    Painter::new(SizeHint::default(), move |list, rect| {
        // The margin to the map above slides with the drawer.
        let rect = Rect::new(rect.min.x, rect.min.y + MARGIN, rect.max.x, rect.max.y);
        card(list, rect, &ink);
        list.push_rounded_clip(rect.inflate(-1.0, -1.0), 11.0);
        dots(list, rect, &ink);
        let area = rect.inflate(-28.0, -22.0);
        let wire = ink.p.anchors.text_muted.mix(ink.p.anchors.canvas, 0.3);
        for (from, to, input) in LINKS {
            let (a, b) = (nodes[from].output(area), nodes[to].input(area, input));
            let reach = ((b.x - a.x) * 0.5).max(24.0);
            let (c1, c2) = (Point::new(a.x + reach, a.y), Point::new(b.x - reach, b.y));
            list.cubic(a, c1, c2, b, 2.0, wire);
        }
        let shape = d.shape();
        for (i, node) in nodes.iter().enumerate() {
            draw_node(list, node, area, &shape, i == nodes.len() - 1, &ink);
        }
        list.pop_clip();
    })
    .into()
}

/// The grid that shows the graph is a canvas.
fn dots(list: &mut DisplayList, rect: Rect, ink: &Ink) {
    let color = ink.p.anchors.border.mix(ink.p.anchors.canvas, 0.35);
    let spacing = 22.0;
    let mut y = rect.min.y + spacing;
    while y < rect.max.y {
        let mut x = rect.min.x + spacing;
        while x < rect.max.x {
            list.fill_rounded_rect(Rect::from_xywh(x, y, 2.0, 2.0), 1.0, color);
            x += spacing;
        }
        y += spacing;
    }
}

fn draw_node(
    list: &mut DisplayList,
    node: &Node,
    area: Rect,
    shape: &Shape,
    selected: bool,
    ink: &Ink,
) {
    let r = node.rect(area);
    let a = &ink.p.anchors;
    for (offset, blur, alpha) in [(1.0, 3.0, 0.30), (8.0, 22.0, 0.32)] {
        list.box_shadow(
            r,
            10.0,
            BoxShadow {
                offset: Vec2::new(0.0, offset),
                blur,
                spread: 0.0,
                color: Color::BLACK.with_alpha(if ink.dark { alpha } else { alpha * 0.4 }),
            },
        );
    }
    if selected {
        list.stroke_rounded_rect(
            r.inflate(3.0, 3.0),
            13.0,
            Border::new(3.0, a.accent.with_alpha(0.28)),
        );
    }
    let outline = if selected { a.accent } else { a.border };
    list.rounded_rect(r, 10.0, a.surface, Some(Border::new(1.0, outline)));
    list.fill_rounded_rect(
        Rect::from_xywh(r.min.x + 12.0, r.min.y + 11.0, 8.0, 8.0),
        4.0,
        node.color,
    );
    let title_y = r.min.y + ((HEADER - node.title.size().height) / 2.0).floor();
    list.text(Point::new(r.min.x + 28.0, title_y), &node.title, a.text);

    let preview = Rect::new(
        r.min.x + 8.0,
        r.min.y + HEADER,
        r.max.x - 8.0,
        r.max.y - 8.0,
    );
    list.fill_rounded_rect(preview, 5.0, a.canvas);
    list.push_rounded_clip(preview, 5.0);
    let settings = Contours {
        interval: 240.0,
        water: 0.0,
        ramp: true,
        index: false,
        step: 3.0,
        width: 1.0,
    };
    draw_contours(list, preview, &(node.preview)(*shape), &settings, ink);
    list.pop_clip();

    let mut port = |p: Point| {
        let dot = Rect::from_xywh(p.x - 5.0, p.y - 5.0, 10.0, 10.0);
        list.rounded_rect(dot, 5.0, node.color, Some(Border::new(2.0, a.surface)));
    };
    for i in 0..node.inputs {
        port(node.input(area, i));
    }
    if !selected {
        port(node.output(area));
    }
}
