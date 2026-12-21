//! The studio: a small terrain tool in Astra's own look. The inspector is made of Astra
//! widgets editing signals; the map and the graph are drawn by the application and read
//! the same signals, so both follow every change.
//!
//! The graph shows how the terrain is made. It is drawn, not a node editor: that comes
//! with `astra-nodegraph`.

use std::sync::Arc;

use astra::layout::{Align, Extent, SizeHint};
use astra::reactive::{Signal, signal};
use astra::render::{Border, BoxShadow, DisplayList};
use astra::style::{Palette, TextRole, Theme, ThemeKind};
use astra::text::{FontSystem, LayoutOptions, TextLayout};
use astra::ui::{ArrangeCx, Element, Widget};
use astra::widgets::{
    Button, ComboBox, Flex, Label, Painter, Panel, PanelKind, ScrollArea, Section, Slider,
    TextField, Toggle, Tooltip,
};
use astra::{Color, Insets, Point, Rect, Size, Vec2};

use crate::terrain::{Grid, SUMMIT, Shape};

const MARGIN: f32 = 14.0;
const TOP_BAR: f32 = 56.0;
const INSPECTOR: f32 = 340.0;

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
    fn new() -> Self {
        Self {
            name: signal("Alpine basin".to_owned()),
            extent: signal(14.0),
            relief: signal(0.86),
            ridges: signal(0.42),
            roughness: signal(0.34),
            seed: signal(18.0),
            interval: signal(50.0),
            water: signal(780.0),
            colors: signal(0),
            index_lines: signal(true),
            show_water: signal(true),
        }
    }

    fn reset(self) {
        let d = Self::new();
        for (to, from) in [
            (self.extent, d.extent),
            (self.relief, d.relief),
            (self.ridges, d.ridges),
            (self.roughness, d.roughness),
            (self.seed, d.seed),
            (self.interval, d.interval),
            (self.water, d.water),
        ] {
            to.set_if_changed(from.get_untracked());
        }
        self.colors.set_if_changed(0);
        self.index_lines.set_if_changed(true);
        self.show_water.set_if_changed(true);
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

/// The studio window. `fonts` lays out the graph's text in the theme's font.
pub fn root(fonts: &mut FontSystem, theme: &Theme) -> Element {
    let document = Document::new();
    let ink = Ink::new(theme);
    Element::new(Panel::new(PanelKind::Base)).child(Element::new(Workspace).children([
        top_bar(document),
        map(document, ink),
        graph(document, ink, fonts, theme),
        inspector(document),
    ]))
}

/// Places the top bar, the map over the graph, and the inspector at the right.
struct Workspace;

impl Widget for Workspace {
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        let split = r.max.x - INSPECTOR - MARGIN;
        let (top, bottom) = (r.min.y + TOP_BAR, r.max.y - MARGIN);
        let left = r.min.x + MARGIN;
        let graph_height = ((bottom - top) * 0.36).clamp(210.0, 290.0);
        let middle = bottom - graph_height;
        cx.place_child(0, Rect::new(r.min.x, r.min.y, r.max.x, top));
        cx.place_child(1, Rect::new(left, top, split - MARGIN, middle - MARGIN));
        cx.place_child(2, Rect::new(left, middle, split - MARGIN, bottom));
        cx.place_child(3, Rect::new(split, top, r.max.x - MARGIN, bottom));
    }
}

fn top_bar(d: Document) -> Element {
    let spacer = Painter::new(
        SizeHint::new(
            Extent::expanding(0.0, 0.0).with_stretch(1.0),
            Extent::fixed(1.0),
        ),
        |_, _| {},
    );
    Flex::row()
        .spacing(10.0)
        .padding(Insets::symmetric(MARGIN + 4.0, 0.0))
        .cross_align(Align::Center)
        .with([
            Label::new(d.name).role(TextRole::Title).into(),
            spacer.into(),
            Tooltip::new("Go back to the terrain the studio opened with")
                .with(Button::new("Reset", move || d.reset())),
            Tooltip::new("Try another seed with the same settings").with(
                Button::new("New terrain", move || {
                    // Steps through all hundred seeds before one repeats.
                    d.seed.update(|s| *s = (*s + 37.0) % 100.0);
                })
                .primary(),
            ),
        ])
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
