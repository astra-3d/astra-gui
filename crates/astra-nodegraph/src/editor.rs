use crate::{Edit, Graph, Link, Node, NodeType, Route, Socket};
use astra_canvas::{Camera, Canvas, Frame, Scene, Selection};
use astra_core::{Color, CursorIcon, Key, NamedKey, Point, PointerButton, Rect, Vec2};
use astra_layout::SizeHint;
use astra_reactive::Signal;
use astra_render::{Border, BoxShadow, DisplayList};
use astra_style::{CanvasStyle, GraphStyle, SplitCards, Styles, name_color};
use astra_ui::{
    AccessItem, AccessState, ArrangeCx, Element, Event, EventCx, MeasureCx, PaintCx, Propagation,
    Role, Widget,
};
use astra_widgets::{
    Dialog, Dropdown, Flex, Icon, IconButton, MenuEntry, Prop, SearchPalette, TextCache, Tooltip,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

mod split;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pin {
    socket: Socket,
    input: bool,
}
impl Pin {
    fn pair(self, other: Self) -> Option<Link> {
        if self.input == other.input {
            return None;
        }
        let (source, target) = if self.input {
            (other, self)
        } else {
            (self, other)
        };
        Some(Link {
            from: source.socket,
            to: target.socket,
        })
    }
    /// Centre of the port, for a card shown at `r` and zoom `z`.
    fn position(self, n: &Node, r: Rect, z: f32, s: &GraphStyle) -> Point {
        let header = s.header * z;
        if let Some(cards) = &s.split {
            let [first, pitch] = cards.ports;
            return Point::new(
                if self.input { r.x() } else { r.max.x },
                (r.y() + (first + self.socket.port as f32 * pitch) * z).round(),
            );
        }
        if let Some(rows) = &s.rows {
            let row = self.socket.port + if self.input { 0 } else { n.inputs.len() };
            return Point::new(
                if self.input { r.x() } else { r.max.x },
                r.y() + header + (rows.first + row as f32 * rows.pitch) * z,
            );
        }
        let count = if self.input {
            n.inputs.len()
        } else {
            n.outputs.len()
        };
        let fraction = (self.socket.port + 1) as f32 / (count + 1) as f32;
        let h = header.min(r.height());
        Point::new(
            if self.input { r.x() } else { r.max.x },
            r.y() + h + (r.height() - h) * fraction,
        )
    }
    fn all(node: &Node) -> impl Iterator<Item = Self> + '_ {
        [true, false].into_iter().flat_map(move |input| {
            let count = if input {
                node.inputs.len()
            } else {
                node.outputs.len()
            };
            (0..count).map(move |port| Self {
                socket: Socket {
                    node: node.id,
                    port,
                },
                input,
            })
        })
    }
    fn port(self, node: &Node) -> &crate::Port {
        let ports = if self.input {
            &node.inputs
        } else {
            &node.outputs
        };
        &ports[self.socket.port]
    }
}
#[derive(Clone, Copy, Default)]
struct Wiring {
    start: Option<(Pin, Point)>,
    hover: Option<Pin>,
    over: Option<Link>,
    selected: Option<Link>,
    persistent: bool,
}
/// A point of a wire under the pointer.
#[derive(Clone, Copy, PartialEq)]
struct Bending {
    link: Link,
    index: usize,
    /// Where it is, in the scene.
    at: Point,
    /// The button is down.
    held: bool,
}
type Preview = Box<dyn FnMut(&mut DisplayList, &Node, Rect)>;
type Handler = Rc<dyn Fn(Edit)>;
type Colors = Rc<dyn Fn(&str) -> Option<Color>>;
type Look = Rc<RefCell<Option<Box<dyn Fn(&Styles) -> GraphStyle>>>>;

/// The application's own style, or that of the theme.
fn resolved(look: &Look, styles: &Styles) -> GraphStyle {
    let look = look.borrow();
    look.as_ref()
        .map_or_else(|| GraphStyle::resolve(styles), |f| f(styles))
}

/// What an application is doing with a node, for cards that show it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Status {
    /// Being computed; how much of it is done, from 0 to 1.
    Computing(f32),
    /// Its computation failed.
    Failed,
}
type Of<T> = Rc<RefCell<Option<Box<dyn Fn(&Node) -> Option<T>>>>>;

struct Renderer {
    style: Look,
    icons: Of<Icon>,
    status: Of<Status>,
    labels: Vec<TextCache>,
    ports: Vec<PortLabels>,
    captions: Vec<TextCache>,
    wires: Vec<usize>,
    via: Vec<Point>,
    bending: Rc<Cell<Option<Bending>>>,
    preview: Preview,
    wiring: Rc<Cell<Wiring>>,
    straight: Rc<Cell<Signal<bool>>>,
    colors: Rc<RefCell<Option<Colors>>>,
    pinned: Rc<Cell<Option<Signal<Option<u64>>>>>,
}
/// The title and port names of one card.
type PortLabels = (TextCache, Vec<TextCache>);

fn rows_label(rows: &astra_style::PortRows, z: f32) -> astra_core::TextStyle {
    let mut style = rows.label.clone();
    style.size *= z;
    style
}

/// A dashed outline with solid corners.
fn dashed(list: &mut DisplayList, r: Rect, radius: f32, dash: [f32; 2], width: f32, color: Color) {
    let k = radius * 0.448;
    let r = r.inflate(-width / 2., -width / 2.);
    for (x, y, sx, sy) in [
        (r.x(), r.y(), 1., 1.),
        (r.max.x, r.y(), -1., 1.),
        (r.x(), r.max.y, 1., -1.),
        (r.max.x, r.max.y, -1., -1.),
    ] {
        list.cubic(
            Point::new(x, y + sy * radius),
            Point::new(x, y + sy * k),
            Point::new(x + sx * k, y),
            Point::new(x + sx * radius, y),
            width,
            color,
        );
    }
    let step = dash[0] + dash[1];
    let mut edge = |length: f32, bar: &dyn Fn(f32, f32) -> Rect| {
        let count = (length / step).floor().max(1.);
        let scale = length / count;
        for i in 0..count as usize {
            let from = i as f32 * scale + dash[1] / 2.;
            list.fill_rect(bar(from, from + scale - dash[1]), color);
        }
    };
    let h = width / 2.;
    for y in [r.y(), r.max.y] {
        edge(r.width() - 2. * radius, &|a, b| {
            Rect::new(r.x() + radius + a, y - h, r.x() + radius + b, y + h)
        });
    }
    for x in [r.x(), r.max.x] {
        edge(r.height() - 2. * radius, &|a, b| {
            Rect::new(x - h, r.y() + radius + a, x + h, r.y() + radius + b)
        });
    }
}

struct Curve {
    a: Point,
    b: Point,
    bend: Option<Vec2>,
    width: f32,
}
impl Curve {
    /// The curves of a wire that passes `via` on its way from `a` to `b`.
    fn chain(
        a: Point,
        via: &[Point],
        b: Point,
        z: f32,
        s: &GraphStyle,
        straight: bool,
    ) -> impl Iterator<Item = Self> {
        let count = via.len() + 1;
        (0..count).map(move |i| {
            let from = if i == 0 { a } else { via[i - 1] };
            let to = if i + 1 == count { b } else { via[i] };
            let mut curve = Self::new(from, to, z, s, straight);
            if count > 1 && to.x >= from.x {
                // Between points that someone placed, a curve must not swing past them.
                curve.bend = curve.bend.map(|_| Vec2::new((to.x - from.x) * 0.5, 0.));
            }
            curve
        })
    }
    fn new(a: Point, b: Point, z: f32, s: &GraphStyle, straight: bool) -> Self {
        let reach = ((b.x - a.x).abs() * 0.5).max(s.reach * z);
        Self {
            a,
            b,
            bend: (!straight && z >= s.shadow_zoom).then_some(Vec2::new(reach, 0.)),
            width: if s.split.is_some() {
                s.strokes[usize::from(z >= s.shadow_zoom)]
            } else {
                (s.strokes[1] * z).max(s.strokes[0] * 0.5)
            },
        }
    }
    fn draw(&self, list: &mut DisplayList, color: Color, extra: f32) {
        if let Some(dx) = self.bend {
            list.cubic(
                self.a,
                self.a + dx,
                self.b - dx,
                self.b,
                self.width + extra,
                color,
            );
        } else {
            list.line(self.a, self.b, self.width + extra, color);
        }
    }
    fn distance(&self, p: Point) -> f32 {
        let segment = |(a, b): (Point, Point)| {
            let v = b - a;
            let w = p - a;
            let t =
                ((v.x * w.x + v.y * w.y) / (v.x * v.x + v.y * v.y).max(f32::EPSILON)).clamp(0., 1.);
            let d = p - (a + v * t);
            d.x.hypot(d.y)
        };
        if let Some(dx) = self.bend {
            DisplayList::cubic_segments(self.a, self.a + dx, self.b - dx, self.b)
                .map(segment)
                .fold(f32::INFINITY, f32::min)
        } else {
            segment((self.a, self.b))
        }
    }
}

impl Renderer {
    fn color(&self, name: &str) -> Option<Color> {
        self.colors.borrow().as_ref().and_then(|f| f(name))
    }
    fn port_color(&self, port: &crate::Port, s: &GraphStyle) -> Color {
        self.color(&port.kind).unwrap_or_else(|| match &s.rows {
            Some(rows) => rows.port,
            None => name_color(&port.kind),
        })
    }
    /// A card with a row per port.
    fn listed_card(
        &mut self,
        cx: &mut PaintCx<'_>,
        frame: &Frame<'_>,
        n: &Node,
        s: &GraphStyle,
        rows: &astra_style::PortRows,
        labels: &mut PortLabels,
    ) {
        let z = frame.camera.zoom();
        let r = frame.rect(n.id, n.rect);
        let selected = frame.selected.contains(&n.id);
        let hover = frame.hovered == Some(n.id);
        let pinned = self.pinned.get().is_some_and(|p| p.get() == Some(n.id));
        let (radius, header) = (s.radius * z, s.header * z);
        let list = cx.list();
        if z >= s.shadow_zoom {
            list.box_shadow(
                r,
                radius,
                BoxShadow {
                    offset: Vec2::new(0., 3.) * z,
                    blur: if hover || selected { 14. } else { 8. } * z,
                    spread: 0.,
                    color: s.shadow,
                },
            );
        }
        let body = if hover { s.hover } else { s.surface };
        list.fill_rounded_rect(r, radius, body);
        let category = self
            .color(&n.category)
            .unwrap_or_else(|| name_color(&n.category));
        list.fill_rounded_rect(
            Rect::new(r.x(), r.y(), r.max.x, r.y() + header.min(r.height())),
            astra_core::CornerRadii::top(radius),
            category,
        );
        let ports = n.inputs.len() + n.outputs.len();
        let top = r.y()
            + header
            + (rows.first + ports.saturating_sub(1) as f32 * rows.pitch + rows.gap) * z;
        let side = r.width() - 2. * rows.side * z;
        let picture = Rect::from_xywh(r.x() + rows.side * z, top, side, side);
        if picture.max.y <= r.max.y && side > 2. {
            let line = (z * 0.9).max(1.);
            list.fill_rect(picture, s.preview);
            (self.preview)(list, n, picture.inflate(-line, -line));
        }
        let (width, color) = if selected {
            (s.strokes[1], rows.outlines[1])
        } else {
            (s.strokes[usize::from(hover)], rows.outlines[0])
        };
        if pinned && !selected {
            dashed(
                list,
                r,
                radius,
                rows.dash.map(|v| v * z),
                2.6 * z,
                rows.outlines[2],
            );
        } else {
            list.stroke_rounded_rect(r, radius, Border::new(width * z, color));
        }
        if z >= s.detail_zoom {
            let title = labels.0.get(cx.fonts(), &n.title, &s.title);
            let at = Point::new(
                r.x() + 6. * z,
                r.y() - rows.title_gap * z - title.size().height,
            );
            let ink = if selected {
                rows.outlines[1]
            } else {
                rows.title
            };
            cx.list().text(at, &title, ink);
        }
        let wiring = self.wiring.get();
        labels.1.resize_with(ports, TextCache::default);
        for (row, pin) in Pin::all(n).enumerate() {
            let p = pin.position(n, r, z, s);
            let port = pin.port(n);
            let active =
                wiring.hover == Some(pin) || wiring.start.is_some_and(|(start, _)| start == pin);
            let rad = (s.port + 0.8) * z * if active { 1.3 } else { 1. };
            cx.list().rounded_rect(
                Rect::from_xywh(p.x - rad, p.y - rad, rad * 2., rad * 2.),
                rad,
                self.port_color(port, s),
                Some(Border::new(s.strokes[0] * z, rows.port_outline)),
            );
            if z >= s.detail_zoom {
                let inset = rows.label_inset * z;
                let label = labels.1[row].get_elided(
                    cx.fonts(),
                    &port.label,
                    &rows_label(rows, z),
                    (r.width() - 2. * inset).max(0.),
                );
                let size = label.size();
                let x = if pin.input {
                    p.x + inset
                } else {
                    p.x - inset - size.width
                };
                cx.list().text(
                    Point::new(x, (p.y - size.height / 2.).round()),
                    &label,
                    s.text,
                );
            }
        }
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>, graph: &Graph, frame: &Frame<'_>) {
        let mut s = resolved(&self.style, &cx.styles());
        let z = frame.camera.zoom();
        s.title.size = (s.title.size * z).max(s.min_title);
        let mut captions = std::mem::take(&mut self.captions);
        captions.resize_with(graph.groups.len(), TextCache::default);
        for (group, cache) in graph.groups.iter().zip(&mut captions) {
            let bounds = group
                .members
                .iter()
                .map(|&id| {
                    let r = graph.node(id).unwrap().rect;
                    if frame.selected.contains(&id) {
                        r.translate(frame.delta)
                    } else {
                        r
                    }
                })
                .reduce(Rect::union)
                .unwrap();
            let rect = s.frame(bounds);
            let p = frame.camera.project(frame.viewport, rect.min);
            let card = Rect::from_xywh(p.x, p.y, rect.width() * z, rect.height() * z);
            if !card.overlaps(frame.viewport) {
                continue;
            }
            if let Some(cards) = &s.split {
                let first = group.members.iter().next();
                let category = first.map(|&id| graph.node(id).unwrap().category.as_str());
                let mut caption = std::mem::take(cache);
                self.group_box(
                    cx,
                    card,
                    &group.title,
                    category,
                    (&s, cards, z),
                    &mut caption,
                );
                *cache = caption;
                continue;
            }
            let color = name_color(&group.title);
            cx.list().rounded_rect(
                card,
                s.radius * z * 2.,
                color.with_alpha(0.12),
                Some(Border::new(s.strokes[0] * z, color)),
            );
            if z >= s.detail_zoom {
                let text = cache.get_elided(
                    cx.fonts(),
                    &group.title,
                    &s.title,
                    (card.width() - 4. * s.inset * z).max(0.),
                );
                cx.list()
                    .text(p + Vec2::new(s.inset * 2., s.inset) * z, &text, s.text);
            }
        }
        self.captions = captions;
        let wiring = self.wiring.get();
        let straight = self.straight.get().get();
        let header = s.header * z;
        let position = |pin: Pin| {
            let n = graph.node(pin.socket.node)?;
            let ports = if pin.input { &n.inputs } else { &n.outputs };
            ports.get(pin.socket.port)?;
            Some(pin.position(n, frame.rect(n.id, n.rect), z, &s))
        };
        let margin = s.reach * z + s.port;
        graph.wires.query(
            frame.camera.visible(frame.viewport.inflate(margin, margin)),
            &mut self.wires,
        );
        if frame.delta != Vec2::ZERO {
            for id in frame.selected {
                if let Some(links) = graph.incident.get(id) {
                    self.wires.extend_from_slice(links);
                }
            }
            self.wires.sort_unstable();
            self.wires.dedup();
        }
        for &i in &self.wires {
            let Link { from, to } = graph.links[i];
            let output = Pin {
                socket: from,
                input: false,
            };
            let input = Pin {
                socket: to,
                input: true,
            };
            let selected = wiring.selected == Some(graph.links[i]);
            let active = selected || wiring.over == Some(graph.links[i]);
            let color = if active || wiring.hover == Some(input) || wiring.hover == Some(output) {
                s.accent
            } else {
                let color = self.port_color(output.port(graph.node(from.node).unwrap()), &s);
                if s.rows.is_some() {
                    color
                } else {
                    color.mix(s.text, 0.25)
                }
            };
            let color = if s.split.is_some() && !active {
                self.port_color(output.port(graph.node(from.node).unwrap()), &s)
            } else {
                color
            };
            let link = graph.links[i];
            let along = frame.selected.contains(&from.node) && frame.selected.contains(&to.node);
            self.via.clear();
            self.via.extend_from_slice(graph.route(link));
            for p in &mut self.via {
                let moved = if along { *p + frame.delta } else { *p };
                *p = frame.camera.project(frame.viewport, moved);
            }
            let bending = self.bending.get();
            if let Some(b) = bending.filter(|b| b.link == link)
                && let Some(p) = self.via.get_mut(b.index)
            {
                *p = frame.camera.project(frame.viewport, b.at);
            }
            let (a, b) = (position(output).unwrap(), position(input).unwrap());
            // Every layer is drawn over the whole wire, so that curves meet cleanly.
            let mut draw = |color, extra| {
                for mut curve in Curve::chain(a, &self.via, b, z, &s, straight) {
                    if s.rows.is_some() {
                        curve.width *= 0.5;
                    }
                    curve.draw(cx.list(), color, extra);
                }
            };
            if active {
                draw(
                    color.with_alpha(if selected { 0.24 } else { 0.13 }),
                    s.link_emphasis[1],
                );
            }
            if let Some(cards) = &s.split {
                draw(cards.edge, 2.);
            }
            draw(color, if active { s.link_emphasis[0] } else { 0. });
            for (index, &p) in self.via.iter().enumerate() {
                let hot = bending.is_some_and(|b| b.link == link && b.index == index);
                let r = (s.bend.0 * z).max(2.) + if hot { 1. } else { 0. };
                cx.list().fill_rounded_rect(
                    Rect::from_xywh(p.x - r, p.y - r, 2. * r, 2. * r).inflate(s.bend.1, s.bend.1),
                    r + s.bend.1,
                    s.split.as_ref().map_or(s.border, |c| c.edge),
                );
                cx.list().fill_rounded_rect(
                    Rect::from_xywh(p.x - r, p.y - r, 2. * r, 2. * r),
                    r,
                    color,
                );
            }
        }
        self.labels
            .resize_with(frame.visible.len(), TextCache::default);
        self.ports
            .resize_with(frame.visible.len(), Default::default);
        for (row, &i) in frame.visible.iter().enumerate() {
            if i >= graph.nodes.len() {
                let note = &graph.comments[i - graph.nodes.len()];
                let rect = frame.rect(note.id, note.rect);
                let border = if frame.selected.contains(&note.id) {
                    s.accent
                } else {
                    s.border
                };
                let fill = if frame.hovered == Some(note.id) {
                    s.hover
                } else {
                    s.surface
                };
                cx.list().rounded_rect(
                    rect,
                    s.radius * z,
                    fill.mix(s.accent, 0.14).with_alpha(0.96),
                    Some(Border::new(s.strokes[0] * z, border)),
                );
                if z >= s.detail_zoom {
                    let inner = rect.inflate(-s.inset * z, -s.inset * z);
                    if !inner.is_empty() {
                        let text = self.labels[row].get_wrapped(
                            cx.fonts(),
                            &note.text,
                            &s.title,
                            Some(inner.width()),
                        );
                        cx.list().push_clip(inner);
                        cx.list().text(inner.min, &text, s.text);
                        cx.list().pop_clip();
                    }
                }
                continue;
            }
            let n = &graph.nodes[i];
            if s.split.is_some() {
                let mut labels = std::mem::take(&mut self.ports[row]);
                self.split_card(cx, graph, frame, n, &s, &mut labels);
                self.ports[row] = labels;
                continue;
            }
            if let Some(rows) = &s.rows {
                let mut labels = std::mem::take(&mut self.ports[row]);
                self.listed_card(cx, frame, n, &s, rows, &mut labels);
                self.ports[row] = labels;
                continue;
            }
            let r = frame.rect(n.id, n.rect);
            let selected = frame.selected.contains(&n.id);
            let hover = frame.hovered == Some(n.id);
            let radius = s.radius * z;
            let inset = s.inset * z;
            let body = if hover { s.hover } else { s.surface };
            let list = cx.list();
            if z >= s.shadow_zoom {
                list.box_shadow(
                    r,
                    radius,
                    BoxShadow {
                        offset: Vec2::new(0., inset * 0.6),
                        blur: if hover || selected {
                            radius * 2.
                        } else {
                            radius
                        },
                        spread: 0.,
                        color: s.shadow,
                    },
                );
            }
            if selected {
                let glow = s.strokes[1] * z;
                list.stroke_rounded_rect(
                    r.inflate(glow, glow),
                    radius + glow,
                    Border::new(glow * 1.5, s.accent.with_alpha(0.3)),
                );
            }
            let stroke = if selected {
                s.accent
            } else if hover {
                s.text
            } else {
                s.border
            };
            let category = name_color(&n.category);
            list.rounded_rect(
                r,
                radius,
                if z < s.detail_zoom {
                    body.mix(category, 0.26)
                } else {
                    body
                },
                Some(Border::new(
                    s.strokes[usize::from(selected || hover)] * z,
                    stroke,
                )),
            );
            if z >= s.detail_zoom && r.height() >= header && r.width() > inset * 4. {
                let y = r.y() + header / 2.;
                list.fill_rounded_rect(
                    Rect::from_xywh(r.x() + inset * 1.5, y - inset / 2., inset, inset),
                    inset / 2.,
                    category,
                );
                let text = self.labels[row].get_elided(
                    cx.fonts(),
                    &n.title,
                    &s.title,
                    (r.width() - 4.5 * inset).max(0.),
                );
                let at = Point::new(r.x() + 3.5 * inset, (y - text.size().height / 2.).round());
                cx.list().text(at, &text, s.text);
                let area = Rect::new(
                    r.x() + inset,
                    r.y() + header,
                    r.max.x - inset,
                    r.max.y - inset,
                );
                if !area.is_empty() {
                    let list = cx.list();
                    list.fill_rounded_rect(area, radius * 0.65, s.preview);
                    list.push_rounded_clip(area, radius * 0.65);
                    (self.preview)(list, n, area);
                    list.pop_clip();
                }
            }
            for pin in Pin::all(n) {
                let p = pin.position(n, r, z, &s);
                let active = wiring.hover == Some(pin)
                    || wiring.start.is_some_and(|(start, _)| start == pin);
                let rad = s.port * z * if active { 1.35 } else { 1. };
                let color = if active {
                    s.accent
                } else {
                    self.port_color(pin.port(n), &s)
                };
                cx.list().rounded_rect(
                    Rect::from_xywh(p.x - rad, p.y - rad, rad * 2., rad * 2.),
                    rad,
                    color,
                    Some(Border::new(s.strokes[0] * z, body)),
                );
            }
        }
        if let Some((start, end)) = wiring.start
            && let Some(a) = position(start)
        {
            let mut b = end;
            if let Some(target) = wiring.hover
                && let Some(link) = start.pair(target)
                && graph.compatible(link)
                && let Some(point) = position(target)
            {
                b = point;
            }
            let (a, b) = if start.input { (b, a) } else { (a, b) };
            Curve::new(a, b, z, &s, straight).draw(cx.list(), s.accent, 0.);
        }
    }
}

/// Scene editor over an application-owned graph snapshot. Drag either end of a
/// proposed connection to the opposite port. Right-click an input to disconnect.
/// Double-click a wire to lead it through a point, which can be dragged, and right-click
/// the point to remove it.
pub struct GraphEditor {
    graph: Signal<Rc<Graph>>,
    canvas: Canvas<Graph>,
    camera: Signal<Option<Camera>>,
    selection: Signal<Selection>,
    wiring: Rc<Cell<Wiring>>,
    bending: Rc<Cell<Option<Bending>>>,
    straight: Rc<Cell<Signal<bool>>>,
    /// Whether texts are asked for in dialogs.
    asks: bool,
    style: Look,
    colors: Rc<RefCell<Option<Colors>>>,
    pinned: Rc<Cell<Option<Signal<Option<u64>>>>>,
    icons: Of<Icon>,
    status: Of<Status>,
    view: Option<Signal<Option<(Rect, Camera)>>>,
    reserved: f32,
    candidates: Vec<usize>,
    handler: Handler,
    types: Rc<Vec<NodeType>>,
    picker: Picker,
    center: Rc<Cell<Point>>,
    toolbar: Rect,
    disabled: Prop<bool>,
    can_undo: Prop<bool>,
    can_redo: Prop<bool>,
}
type OpenPicker = dyn Fn(&mut EventCx<'_>, Vec<(usize, Edit)>);
/// What the user chooses new nodes from.
#[derive(Clone)]
enum Picker {
    /// A list to search.
    Flat,
    /// Categories to browse, or to search.
    Nested,
    Custom(Rc<OpenPicker>),
}
impl GraphEditor {
    /// Bind an editor. The preview callback paints inside each visible node's body.
    pub fn new(
        graph: Signal<Rc<Graph>>,
        camera: Signal<Option<Camera>>,
        selection: Signal<Selection>,
        preview: impl FnMut(&mut DisplayList, &Node, Rect) + 'static,
        handler: impl Fn(Edit) + 'static,
    ) -> Self {
        let wiring = Rc::new(Cell::new(Wiring::default()));
        let bending = Rc::new(Cell::new(None));
        let straight = Rc::new(Cell::new(astra_reactive::signal(false)));
        let colors = Rc::new(RefCell::new(None));
        let style = Look::default();
        let pinned = Rc::new(Cell::new(None));
        let (icons, status) = (Of::default(), Of::default());
        let mut painter = Renderer {
            straight: straight.clone(),
            colors: colors.clone(),
            style: Rc::clone(&style),
            pinned: pinned.clone(),
            icons: Rc::clone(&icons),
            status: Rc::clone(&status),
            labels: vec![],
            ports: vec![],
            captions: vec![],
            wires: vec![],
            via: vec![],
            bending: bending.clone(),
            preview: Box::new(preview),
            wiring: wiring.clone(),
        };
        let handler: Handler = Rc::new(handler);
        let moved = handler.clone();
        let canvas = Canvas::new(graph, camera, selection, move |cx, g, f| {
            painter.paint(cx, g, f)
        })
        .on_move(move |ids, delta| moved(Edit::Move(ids.clone(), delta)))
        .named("Node graph");
        Self {
            graph,
            canvas,
            camera,
            selection,
            wiring,
            bending,
            straight,
            colors,
            asks: true,
            style,
            pinned,
            icons,
            status,
            view: None,
            reserved: 0.,
            candidates: vec![],
            handler,
            types: Rc::default(),
            picker: Picker::Flat,
            center: Rc::default(),
            toolbar: Rect::ZERO,
            disabled: false.into(),
            can_undo: true.into(),
            can_redo: true.into(),
        }
    }
    /// Category and name pairs to offer on right click, double click or Insert.
    #[must_use]
    pub fn picker(mut self, types: Vec<(String, String)>) -> Self {
        self.types = Rc::new(
            types
                .into_iter()
                .map(|(category, title)| NodeType {
                    category,
                    title,
                    inputs: vec![],
                    outputs: vec![],
                })
                .collect(),
        );
        self.picker = Picker::Flat;
        self
    }
    /// Offer a hierarchical picker and filter by compatible sockets on a link drop.
    #[must_use]
    pub fn node_types(mut self, types: Vec<NodeType>) -> Self {
        self.types = Rc::new(types);
        self.picker = Picker::Nested;
        self
    }
    /// Draw cards and links in another style than the one of the theme, such as with the cards of
    /// the editor look in a window that has a look of its own. It has to be the same for the same
    /// styles.
    #[must_use]
    pub fn style(self, style: impl Fn(&Styles) -> GraphStyle + 'static) -> Self {
        *self.style.borrow_mut() = Some(Box::new(style));
        self
    }
    /// Leave the texts of notes and groups to the application, instead of asking for them in
    /// dialogs. New notes and groups come with an empty text.
    #[must_use]
    pub fn without_dialogs(mut self) -> Self {
        self.asks = false;
        self
    }
    /// Colour categories and port types by name. Names without a colour get a stable one
    /// of their own.
    #[must_use]
    pub fn colors(self, colors: impl Fn(&str) -> Option<Color> + 'static) -> Self {
        *self.colors.borrow_mut() = Some(Rc::new(colors));
        self
    }
    /// Keep the choice between straight and curved links in the application's signal.
    #[must_use]
    pub fn straight_links(self, straight: Signal<bool>) -> Self {
        self.straight.set(straight);
        self
    }
    /// Mark the node with this id as pinned, on cards that list their ports.
    #[must_use]
    pub fn pinned(self, pinned: Signal<Option<u64>>) -> Self {
        self.pinned.set(Some(pinned));
        self
    }
    /// Icons in the title bars of cards that have room for one.
    #[must_use]
    pub fn icons(self, icons: impl Fn(&Node) -> Option<Icon> + 'static) -> Self {
        *self.icons.borrow_mut() = Some(Box::new(icons));
        self
    }
    /// Show on the cards what the application is doing with their nodes. Signals read here
    /// repaint the graph when they change.
    #[must_use]
    pub fn status(self, status: impl Fn(&Node) -> Option<Status> + 'static) -> Self {
        *self.status.borrow_mut() = Some(Box::new(status));
        self
    }
    /// Report the editor's rectangle and camera, so that the application can turn a
    /// point in the window into one in the scene.
    #[must_use]
    pub fn view(mut self, view: Signal<Option<(Rect, Camera)>>) -> Self {
        self.view = Some(view);
        self
    }
    /// While this is on, dragging with the primary button moves the view instead of
    /// selecting, as it does while Space is held.
    #[must_use]
    pub fn hand(mut self, on: impl Into<Prop<bool>>) -> Self {
        self.canvas.set_hand(on);
        self
    }
    /// Keep fitted content clear of this much width at the sides, for controls the
    /// application places over the canvas.
    #[must_use]
    pub fn reserve_sides(mut self, width: f32) -> Self {
        self.reserved = width;
        self
    }
    /// Disable the graph and its toolbar.
    #[must_use]
    pub fn disabled(mut self, disabled: impl Into<Prop<bool>>) -> Self {
        self.disabled = disabled.into();
        self.canvas = self.canvas.disabled(self.disabled.clone());
        self
    }
    /// Follow the application's undo and redo stacks when enabling commands.
    #[must_use]
    pub fn history(mut self, undo: impl Into<Prop<bool>>, redo: impl Into<Prop<bool>>) -> Self {
        self.can_undo = undo.into();
        self.can_redo = redo.into();
        self
    }
    /// Overlay common commands on the right edge of the canvas.
    pub fn with_toolbar(self) -> Element {
        let mut buttons = Vec::new();
        let disabled = self.disabled.clone();
        if !self.types.is_empty() {
            let picker = self.picker.clone();
            let (types, handler, at) = (
                self.types.clone(),
                self.handler.clone(),
                self.center.clone(),
            );
            buttons.push(
                Tooltip::new("Add node  ·  Insert").with(
                    IconButton::with_context(Icon::PLUS, "Add node", move |cx| {
                        Self::pick(cx, &types, &picker, handler.clone(), at.get(), None)
                    })
                    .disabled(disabled.clone()),
                ),
            );
        }
        let camera = self.camera;
        buttons.push(
            Tooltip::new("Fit graph  ·  F").with(
                IconButton::new(Icon::MAXIMIZE, "Fit graph", move || camera.set(None))
                    .disabled(disabled.clone()),
            ),
        );
        let straight = self.straight.get();
        buttons.push(
            Tooltip::new("Straight links  ·  L").with(
                IconButton::new(Icon::GRAPH, "Straight links", move || {
                    straight.update(|on| *on = !*on)
                })
                .selected(straight)
                .disabled(disabled.clone()),
            ),
        );
        let handler = self.handler.clone();
        let asks = self.asks;
        let graph = self.graph;
        let selection = self.selection;
        let cannot_group = disabled.clone();
        buttons.push(
            Tooltip::new("Group selected nodes").with(
                IconButton::with_context(Icon::RESTORE, "Group selected nodes", move |cx| {
                    Self::group(cx, selection.get_untracked(), asks, handler.clone());
                })
                .disabled(astra_reactive::memo(move || {
                    cannot_group.get()
                        || graph.with(|g| {
                            selection.with(|ids| {
                                ids.iter()
                                    .filter(|id| g.node(**id).is_some())
                                    .take(2)
                                    .count()
                                    < 2
                            })
                        })
                })),
            ),
        );
        let handler = self.handler.clone();
        let at = self.center.clone();
        buttons.push(
            Tooltip::new("Add comment  ·  C").with(
                IconButton::with_context(Icon::CHAT, "Add comment", move |cx| {
                    Self::comment(cx, at.get(), None, asks, handler.clone());
                })
                .disabled(disabled.clone()),
            ),
        );
        for (name, icon, command, available) in [
            (
                "Undo graph edit",
                Icon::UNDO,
                Edit::Undo,
                self.can_undo.clone(),
            ),
            (
                "Redo graph edit",
                Icon::REDO,
                Edit::Redo,
                self.can_redo.clone(),
            ),
        ] {
            let disabled = disabled.clone();
            let handler = self.handler.clone();
            buttons.push(Tooltip::new(name).with(
                IconButton::new(icon, name, move || handler(command.clone())).disabled(
                    astra_reactive::memo(move || disabled.get() || !available.get()),
                ),
            ));
        }
        Element::new(self)
            .child(Flex::column().with(buttons))
            .clip(true)
    }
    fn group(cx: &mut EventCx<'_>, ids: Selection, asks: bool, handler: Handler) {
        if ids.len() < 2 {
            return;
        }
        if !asks {
            return handler(Edit::Group(ids, String::new()));
        }
        Dialog::prompt(cx, "Group selected nodes", "Group".into(), move |name| {
            if !name.trim().is_empty() {
                handler(Edit::Group(ids.clone(), name.trim().into()));
            }
        });
    }
    fn comment(
        cx: &mut EventCx<'_>,
        at: Point,
        existing: Option<&crate::Comment>,
        asks: bool,
        handler: Handler,
    ) {
        if !asks {
            if existing.is_none() {
                handler(Edit::Comment(at, String::new()));
            }
            return;
        }
        let id = existing.map(|c| c.id);
        let value = existing.map(|c| c.text.clone()).unwrap_or_default();
        Dialog::prompt(
            cx,
            if id.is_some() {
                "Edit comment"
            } else {
                "Add comment"
            },
            value,
            move |value| {
                let text = value.trim().to_owned();
                if !text.is_empty() {
                    handler(if let Some(id) = id {
                        Edit::SetComment(id, text)
                    } else {
                        Edit::Comment(at, text)
                    });
                }
            },
        );
    }
    /// Open a picker of the application's own instead of the standard one. It gets the
    /// node types that fit, by their index, with the edits that add them.
    #[must_use]
    pub fn custom_picker(
        mut self,
        open: impl Fn(&mut EventCx<'_>, Vec<(usize, Edit)>) + 'static,
    ) -> Self {
        self.picker = Picker::Custom(Rc::new(open));
        self
    }
    fn pick(
        cx: &mut EventCx<'_>,
        types: &[NodeType],
        picker: &Picker,
        handler: Handler,
        at: Point,
        source: Option<(Pin, &crate::Port)>,
    ) {
        let mut items = Vec::new();
        let mut edits = Vec::new();
        let mut kinds = Vec::new();
        for (kind, t) in types.iter().enumerate() {
            let edit = if let Some((pin, required)) = source {
                let ports = if pin.input { &t.outputs } else { &t.inputs };
                let Some(port) = ports.iter().position(|p| p.kind == required.kind) else {
                    continue;
                };
                Edit::AddConnected {
                    kind,
                    at,
                    socket: pin.socket,
                    input: pin.input,
                    port,
                }
            } else {
                Edit::Add(kind, at)
            };
            items.push((t.category.clone(), t.title.clone()));
            edits.push(edit);
            kinds.push(kind);
        }
        if items.is_empty() {
            return;
        }
        if let Picker::Custom(open) = picker {
            return open(cx, kinds.into_iter().zip(edits).collect());
        }
        let choose = move |i: usize| handler(edits[i].clone());
        if matches!(picker, Picker::Nested) {
            SearchPalette::open_tree(
                cx,
                if source.is_some() {
                    "Connect node"
                } else {
                    "Add node"
                },
                items,
                choose,
            );
        } else {
            SearchPalette::open_titled(cx, "Add node", items, choose);
        }
    }
    fn finish_link(&mut self, cx: &mut EventCx<'_>, pin: Pin, pos: Point, persistent: bool) {
        self.wiring.set(Wiring::default());
        cx.request_paint();
        cx.set_cursor(CursorIcon::Default);
        if !cx.rect().contains(pos) || self.toolbar.contains(pos) {
            return;
        }
        let graph = self.graph.get_untracked();
        let Some(n) = graph.node(pin.socket.node) else {
            return;
        };
        let ports = if pin.input { &n.inputs } else { &n.outputs };
        let Some(port) = ports.get(pin.socket.port) else {
            return;
        };
        if let Some(other) = self.pin_at(cx, pos) {
            if let Some(link) = pin.pair(other)
                && graph.compatible(link)
            {
                (self.handler)(Edit::Connect(link));
            }
            if persistent {
                self.wiring.set(Wiring {
                    start: Some((pin, pos)),
                    hover: Some(other),
                    persistent: true,
                    ..Default::default()
                });
                cx.set_cursor(CursorIcon::Crosshair);
            }
        } else if !matches!(self.picker, Picker::Flat) {
            let at = self
                .canvas
                .view(cx.rect(), CanvasStyle::resolve(&cx.styles()))
                .world(cx.rect(), pos);
            if graph.index.hit(at).is_none() && self.link_at(cx, pos).is_none() {
                Self::pick(
                    cx,
                    &self.types,
                    &self.picker,
                    self.handler.clone(),
                    at,
                    Some((pin, port)),
                );
            }
        }
    }
    /// The wire under the pointer, and which part of it, counted from its output.
    fn link_at(&mut self, cx: &EventCx<'_>, pos: Point) -> Option<(Link, usize)> {
        let styles = cx.styles();
        let cam = self.canvas.view(cx.rect(), CanvasStyle::resolve(&styles));
        let world = cam.world(cx.rect(), pos);
        let graph = self.graph.get_untracked();
        if graph.index.hit(world).is_some() {
            return None;
        }
        let s = resolved(&self.style, &styles);
        let z = cam.zoom();
        let margin = s.reach * z + s.link_hit + s.strokes[1] * z;
        graph.wires.query(
            Rect::from_xywh(
                world.x - margin / z,
                world.y - margin / z,
                margin * 2. / z,
                margin * 2. / z,
            ),
            &mut self.candidates,
        );
        let straight = self.straight.get().get_untracked();
        let project = |socket: Socket, input| {
            let n = graph.node(socket.node).unwrap();
            cam.project(cx.rect(), Pin { socket, input }.position(n, n.rect, 1., &s))
        };
        let mut best = None;
        let mut nearest = f32::INFINITY;
        for &i in self.candidates.iter().rev() {
            let l = graph.links[i];
            let via: Vec<Point> = (graph.route(l).iter())
                .map(|&p| cam.project(cx.rect(), p))
                .collect();
            let (a, b) = (project(l.from, false), project(l.to, true));
            for (part, curve) in Curve::chain(a, &via, b, z, &s, straight).enumerate() {
                let distance = curve.distance(pos);
                if distance < nearest && distance <= s.link_hit + curve.width * 0.5 {
                    nearest = distance;
                    best = Some((l, part));
                }
            }
        }
        best
    }
    /// The point of a wire under the pointer.
    fn bend_at(&mut self, cx: &EventCx<'_>, pos: Point) -> Option<Bending> {
        let styles = cx.styles();
        let cam = self.canvas.view(cx.rect(), CanvasStyle::resolve(&styles));
        let s = resolved(&self.style, &styles);
        let graph = self.graph.get_untracked();
        if graph.routes.is_empty() {
            return None;
        }
        let reach = s.hit.max(s.bend.0 * cam.zoom());
        let world = cam.world(cx.rect(), pos);
        let side = reach / cam.zoom();
        graph.wires.query(
            Rect::from_xywh(world.x - side, world.y - side, 2. * side, 2. * side),
            &mut self.candidates,
        );
        for &i in self.candidates.iter().rev() {
            let link = graph.links[i];
            for (index, &at) in graph.route(link).iter().enumerate() {
                let v = cam.project(cx.rect(), at) - pos;
                if v.x.hypot(v.y) <= reach {
                    return Some(Bending {
                        link,
                        index,
                        at,
                        held: false,
                    });
                }
            }
        }
        None
    }
    /// Presses the arrow of a card or the dots of a group, if one of them is at `pos`.
    fn press_mark(&self, cx: &mut EventCx<'_>, pos: Point) -> bool {
        let styles = cx.styles();
        let s = resolved(&self.style, &styles);
        let camera = self.canvas.view(cx.rect(), CanvasStyle::resolve(&styles));
        let z = camera.zoom();
        // Without a size they are not there.
        let has_marks = |c: &&SplitCards| z >= c.detail[0] && c.icons[1] > 0.;
        let Some(cards) = s.split.as_ref().filter(has_marks) else {
            return false;
        };
        let graph = self.graph.get_untracked();
        let shown = |r: Rect| {
            let p = camera.project(cx.rect(), r.min);
            Rect::from_xywh(p.x, p.y, r.width() * z, r.height() * z)
        };
        let near = |p: Point| {
            let v = p - pos;
            v.x.abs().max(v.y.abs()) <= s.hit
        };
        if let Some(id) = graph.index.hit(camera.world(cx.rect(), pos)) {
            let node = graph.node(id);
            let hit = node.is_some_and(|n| near(cards.arrow(shown(n.rect), s.header, z)));
            if hit {
                (self.handler)(Edit::Fold(id));
            }
            return hit;
        }
        for group in graph.groups.iter().rev() {
            let members = group.members.iter().filter_map(|&id| graph.node(id));
            let Some(bounds) = members.map(|n| n.rect).reduce(Rect::union) else {
                continue;
            };
            let at = cards.dots(shown(s.frame(bounds)), z);
            if near(at) {
                let (members, title) = (group.members.clone(), group.title.clone());
                let (rename, ungroup) = (self.handler.clone(), self.handler.clone());
                let same = members.clone();
                Dropdown::new(vec![
                    MenuEntry::item("Rename…", None, move |cx| {
                        let (members, rename) = (same.clone(), rename.clone());
                        Dialog::prompt(cx, "Rename the group", title.clone(), move |name| {
                            if !name.trim().is_empty() {
                                rename(Edit::Group(members.clone(), name.trim().into()));
                            }
                        });
                    }),
                    MenuEntry::item("Ungroup", None, move |_| {
                        ungroup(Edit::Ungroup(members.clone()));
                    }),
                ])
                .open_at(cx, Rect::from_xywh(at.x, at.y + s.hit, 1., 1.));
                return true;
            }
        }
        false
    }
    /// Ask for another way of a wire.
    fn reroute(&self, link: Link, change: impl FnOnce(&mut Vec<Point>)) {
        let graph = self.graph.get_untracked();
        let mut points = graph.route(link).to_vec();
        change(&mut points);
        if points != graph.route(link) {
            (self.handler)(Edit::Route(Route { link, points }));
        }
    }
    fn pin_at(&mut self, cx: &EventCx<'_>, pos: Point) -> Option<Pin> {
        let styles = cx.styles();
        let cam = self.canvas.view(cx.rect(), CanvasStyle::resolve(&styles));
        let point = cam.world(cx.rect(), pos);
        let s = resolved(&self.style, &styles);
        let radius = (s.hit / cam.zoom()).max(s.port);
        let graph = self.graph.get_untracked();
        graph.index().query(
            Rect::from_xywh(point.x - radius, point.y - radius, 2. * radius, 2. * radius),
            &mut self.candidates,
        );
        let mut best = None;
        let mut distance = radius;
        for &i in self.candidates.iter().rev() {
            let Some(node) = graph.nodes.get(i) else {
                if graph.index.items()[i].1.contains(point) {
                    break;
                }
                continue;
            };
            for pin in Pin::all(node) {
                let v = pin.position(node, node.rect, 1., &s) - point;
                let d = v.x.hypot(v.y);
                if d < distance {
                    distance = d;
                    best = Some(pin);
                }
            }
            if best.is_some() || node.rect.contains(point) {
                break;
            }
        }
        best
    }
}

impl Widget for GraphEditor {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        self.canvas.measure(cx)
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        self.canvas.set_horizontal_margin(self.reserved);
        let Some(controls) = cx.child_hints().first() else {
            return;
        };
        let m = resolved(&self.style, &cx.styles()).toolbar_margin;
        let size = controls.preferred();
        let r = cx.rect();
        self.toolbar = if r.height() > size.height + 2. * m && r.width() > 3. * size.width {
            Rect::from_xywh(r.max.x - size.width - m, r.y() + m, size.width, size.height)
        } else {
            Rect::ZERO
        };
        self.canvas
            .set_horizontal_margin(self.toolbar.width().max(self.reserved));
        cx.place_child(0, self.toolbar);
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let styles = cx.styles();
        if self.disabled.get() {
            self.wiring.set(Wiring::default())
        }
        let camera = self.canvas.view(cx.rect(), CanvasStyle::resolve(&styles));
        self.center.set(camera.center);
        if let Some(view) = self.view {
            view.set_if_changed(Some((cx.rect(), camera)));
        }
        self.canvas.paint(cx);
        if !self.toolbar.is_empty() {
            let s = resolved(&self.style, &styles);
            cx.list().rounded_rect(
                self.toolbar,
                s.radius,
                s.surface,
                Some(Border::new(styles.theme.metrics.border_width, s.border)),
            );
        }
    }
    fn event(&mut self, cx: &mut EventCx<'_>, e: &Event) -> Propagation {
        if !self.accepts_focus() {
            self.wiring.set(Wiring::default());
            return self.canvas.event(cx, e);
        }
        if self.canvas.dragging() {
            return self.canvas.event(cx, e);
        }
        let mut wiring = self.wiring.get();
        if let Some(mut bend) = self.bending.get().filter(|b| b.held) {
            match e {
                Event::PointerMove { position } => {
                    let camera = self
                        .canvas
                        .view(cx.rect(), CanvasStyle::resolve(&cx.styles()));
                    bend.at = camera.world(cx.rect(), *position);
                    self.bending.set(Some(bend));
                }
                Event::PointerUp {
                    button: PointerButton::Primary,
                    ..
                } => {
                    self.bending.set(None);
                    self.reroute(bend.link, |points| {
                        if let Some(p) = points.get_mut(bend.index) {
                            *p = bend.at;
                        }
                    });
                }
                Event::WindowFocusLost | Event::FocusOut => self.bending.set(None),
                Event::Key(k) if k.pressed && k.key.is(NamedKey::Escape) => self.bending.set(None),
                _ => return Propagation::Stop,
            }
            cx.request_paint();
            return Propagation::Stop;
        }
        if matches!(e, Event::WindowFocusLost | Event::FocusOut)
            || matches!(e,Event::Key(k) if k.pressed && k.key.is(NamedKey::Escape) && (wiring.start.is_some() || wiring.selected.is_some()))
        {
            self.wiring.set(Wiring::default());
            cx.request_paint();
            if matches!(e, Event::Key(_)) {
                return Propagation::Stop;
            }
        } else if let Some((pin, _)) = wiring.start {
            match e {
                Event::PointerMove { position } => {
                    wiring.start = Some((pin, *position));
                    wiring.hover = self.pin_at(cx, *position);
                    self.wiring.set(wiring);
                    cx.set_cursor(CursorIcon::Crosshair);
                    cx.request_paint();
                }
                Event::PointerUp {
                    position,
                    button: PointerButton::Primary,
                } => {
                    self.finish_link(cx, pin, *position, wiring.persistent);
                }
                Event::PointerDown {
                    button: PointerButton::Secondary,
                    ..
                } => {
                    self.wiring.set(Wiring::default());
                    cx.set_cursor(CursorIcon::Default);
                    cx.request_paint();
                }
                Event::Scroll { .. } if wiring.persistent => return self.canvas.event(cx, e),
                _ => {}
            }
            return Propagation::Stop;
        } else if let Some(pos) = e.position()
            && self.toolbar.contains(pos)
        {
            if wiring.hover.take().is_some() | wiring.over.take().is_some() {
                self.wiring.set(wiring);
                cx.request_paint();
            }
            return Propagation::Continue;
        } else {
            match e {
                Event::PointerLeave | Event::Scroll { .. } => {
                    if wiring.hover.take().is_some() | wiring.over.take().is_some() {
                        self.wiring.set(wiring);
                        cx.request_paint();
                    }
                }
                Event::PointerMove { position } if !self.canvas.pan_mode() => {
                    let bend = self.bend_at(cx, *position);
                    if self.bending.replace(bend) != bend {
                        cx.request_paint();
                    }
                    let pin = self.pin_at(cx, *position).filter(|_| bend.is_none());
                    let link = if pin.is_none() && bend.is_none() {
                        self.link_at(cx, *position).map(|l| l.0)
                    } else {
                        None
                    };
                    if wiring.hover != pin || wiring.over != link {
                        wiring.over = link;
                        wiring.hover = pin;
                        self.wiring.set(wiring);
                        cx.request_paint();
                    }
                    let result = self.canvas.event(cx, e);
                    if bend.is_some() {
                        cx.set_cursor(CursorIcon::Grab);
                    } else if pin.is_some() || link.is_some() {
                        cx.set_cursor(CursorIcon::Crosshair);
                    }
                    return result;
                }
                Event::PointerDown {
                    position,
                    button,
                    clicks,
                } if !self.canvas.pan_mode() => {
                    let graph = self.graph.get_untracked();
                    if wiring.selected.take().is_some() {
                        self.wiring.set(wiring);
                        cx.request_paint();
                    }
                    if let Some(bend) = self.bend_at(cx, *position) {
                        match button {
                            PointerButton::Primary => {
                                self.bending.set(Some(Bending { held: true, ..bend }));
                                cx.set_cursor(CursorIcon::Grabbing);
                                cx.request_paint();
                            }
                            PointerButton::Secondary => {
                                self.bending.set(None);
                                self.reroute(bend.link, |points| {
                                    points.remove(bend.index);
                                });
                            }
                            _ => return self.canvas.event(cx, e),
                        }
                        return Propagation::Stop;
                    }
                    if *button == PointerButton::Primary && self.press_mark(cx, *position) {
                        return Propagation::Stop;
                    }
                    if let Some(pin) = self.pin_at(cx, *position) {
                        if *button == PointerButton::Secondary && pin.input {
                            if let Some(&link) = graph.links.iter().find(|l| l.to == pin.socket) {
                                (self.handler)(Edit::Disconnect(link));
                            }
                            return Propagation::Stop;
                        }
                        if *button == PointerButton::Primary {
                            wiring.persistent = cx.modifiers().shift;
                            wiring.start = Some((pin, *position));
                            self.wiring.set(wiring);
                            cx.request_paint();
                            return Propagation::Stop;
                        }
                    }
                    if matches!(button, PointerButton::Primary | PointerButton::Secondary)
                        && let Some((link, part)) = self.link_at(cx, *position)
                    {
                        if *button == PointerButton::Secondary {
                            (self.handler)(Edit::Disconnect(link));
                        } else if *clicks == 2 {
                            let camera = self
                                .canvas
                                .view(cx.rect(), CanvasStyle::resolve(&cx.styles()));
                            let at = camera.world(cx.rect(), *position);
                            self.reroute(link, |points| points.insert(part, at));
                            // The new point follows the pointer until the button is up.
                            if self.graph.get_untracked().route(link).get(part) == Some(&at) {
                                self.bending.set(Some(Bending {
                                    link,
                                    index: part,
                                    at,
                                    held: true,
                                }));
                            }
                            cx.request_paint();
                        } else {
                            self.selection.set_if_changed(Selection::new());
                            wiring.selected = Some(link);
                            self.wiring.set(wiring);
                            cx.request_paint();
                        }
                        return Propagation::Stop;
                    }
                    let world = self
                        .canvas
                        .view(cx.rect(), CanvasStyle::resolve(&cx.styles()))
                        .world(cx.rect(), *position);
                    if *button == PointerButton::Primary
                        && *clicks == 2
                        && self.asks
                        && let Some(id) = graph.index.hit(world)
                        && let Some(note) = graph.comments.iter().find(|c| c.id == id)
                    {
                        Self::comment(cx, world, Some(note), true, self.handler.clone());
                        return Propagation::Stop;
                    }
                    if graph.index.hit(world).is_none() {
                        for group in graph.groups.iter().rev() {
                            let bounds = group
                                .members
                                .iter()
                                .map(|&id| graph.node(id).unwrap().rect)
                                .reduce(Rect::union)
                                .unwrap();
                            let style = resolved(&self.style, &cx.styles());
                            if style.frame(bounds).contains(world) && world.y < bounds.y() {
                                if *button == PointerButton::Secondary {
                                    (self.handler)(Edit::Ungroup(group.members.clone()));
                                } else if *button == PointerButton::Primary {
                                    self.canvas.begin_move(*position, group.members.clone());
                                } else {
                                    return self.canvas.event(cx, e);
                                }
                                return Propagation::Stop;
                            }
                        }
                    }
                    if (*button == PointerButton::Secondary
                        || (*button == PointerButton::Primary && *clicks == 2))
                        && graph.index().hit(world).is_none()
                        && !self.types.is_empty()
                    {
                        Self::pick(
                            cx,
                            &self.types,
                            &self.picker,
                            self.handler.clone(),
                            world,
                            None,
                        );
                        return Propagation::Stop;
                    }
                }
                Event::Key(k) if k.pressed => {
                    let cmd = k.modifiers.command();
                    if let Some(link) = wiring.selected.take() {
                        self.wiring.set(wiring);
                        cx.request_paint();
                        if matches!(k.key, Key::Named(NamedKey::Delete | NamedKey::Backspace)) {
                            if !k.repeat && self.graph.with(|g| g.links.contains(&link)) {
                                (self.handler)(Edit::Disconnect(link));
                            }
                            return Propagation::Stop;
                        }
                    }
                    if k.key.is(NamedKey::Insert) && !self.types.is_empty() {
                        Self::pick(
                            cx,
                            &self.types,
                            &self.picker,
                            self.handler.clone(),
                            self.center.get(),
                            None,
                        );
                        return Propagation::Stop;
                    }
                    if let Key::Character(c) = &k.key {
                        if !cmd && c.eq_ignore_ascii_case("l") {
                            if !k.repeat {
                                self.straight.get().update(|on| *on = !*on);
                            }
                            return Propagation::Stop;
                        }
                        if c.eq_ignore_ascii_case("g") && cmd {
                            let ids = self.selection.get_untracked();
                            if k.modifiers.shift {
                                (self.handler)(Edit::Ungroup(ids));
                            } else {
                                Self::group(cx, ids, self.asks, self.handler.clone());
                            }
                            return Propagation::Stop;
                        }
                        if cmd && c.eq_ignore_ascii_case("c") {
                            if !k.repeat
                                && let Some(text) = self
                                    .graph
                                    .get_untracked()
                                    .fragment(&self.selection.get_untracked())
                                    .clipboard_text()
                            {
                                cx.set_clipboard_text(&text);
                            }
                            return Propagation::Stop;
                        }
                        if (!cmd && c.eq_ignore_ascii_case("c"))
                            || (cmd && c.eq_ignore_ascii_case("v"))
                        {
                            let at = cx
                                .pointer()
                                .filter(|p| cx.rect().contains(*p) && !self.toolbar.contains(*p))
                                .map(|p| {
                                    self.canvas
                                        .view(cx.rect(), CanvasStyle::resolve(&cx.styles()))
                                        .world(cx.rect(), p)
                                })
                                .unwrap_or(self.center.get());
                            if cmd {
                                if !k.repeat
                                    && let Some(data) = cx
                                        .clipboard_text()
                                        .as_deref()
                                        .and_then(crate::Fragment::from_clipboard)
                                {
                                    (self.handler)(Edit::Paste(data, at));
                                }
                            } else {
                                Self::comment(cx, at, None, self.asks, self.handler.clone());
                            }
                            return Propagation::Stop;
                        }
                    }
                    let edit = match &k.key {
                        Key::Named(NamedKey::Delete | NamedKey::Backspace) => {
                            Edit::Delete(self.selection.get_untracked())
                        }
                        Key::Character(c) if cmd && c.eq_ignore_ascii_case("d") => {
                            Edit::Duplicate(self.selection.get_untracked())
                        }
                        Key::Character(c) if cmd && c.eq_ignore_ascii_case("z") => {
                            if k.modifiers.shift {
                                Edit::Redo
                            } else {
                                Edit::Undo
                            }
                        }
                        Key::Character(c) if cmd && c.eq_ignore_ascii_case("y") => Edit::Redo,
                        _ => return self.canvas.event(cx, e),
                    };
                    let enabled = match edit {
                        Edit::Undo => self.can_undo.get_untracked(),
                        Edit::Redo => self.can_redo.get_untracked(),
                        _ => true,
                    };
                    if enabled && !k.repeat {
                        (self.handler)(edit);
                    }
                    return Propagation::Stop;
                }
                _ => {}
            }
        }
        self.canvas.event(cx, e)
    }
    fn accepts_focus(&self) -> bool {
        self.canvas.accepts_focus()
    }
    fn role(&self) -> Role {
        Role::Canvas
    }
    fn access_state(&self) -> AccessState {
        self.canvas.access_state()
    }
    fn label(&self) -> Option<String> {
        self.canvas.label()
    }
    fn value(&self) -> Option<String> {
        self.canvas.value()
    }
    fn access_items(&self, rect: Rect, styles: &Styles) -> Vec<AccessItem> {
        let camera = self.canvas.view(rect, CanvasStyle::resolve(styles));
        let graph = self.graph.get_untracked();
        let selection = self.selection.get_untracked();
        let ports = |name: &str, n: usize| {
            let plural = if n == 1 { "" } else { "s" };
            format!("{n} {name}{plural}")
        };
        let nodes = graph.nodes().iter().map(|n| {
            let value = format!(
                "{}, {}",
                ports("input", n.inputs.len()),
                ports("output", n.outputs.len())
            );
            (n.id, n.rect, n.title.clone(), Some(value))
        });
        let notes = graph
            .comments()
            .iter()
            .map(|c| (c.id, c.rect, c.text.clone(), Some("Comment".to_owned())));
        nodes
            .chain(notes)
            .filter_map(|(id, world, label, value)| {
                let area = Rect::new(
                    camera.project(rect, world.min).x,
                    camera.project(rect, world.min).y,
                    camera.project(rect, world.max).x,
                    camera.project(rect, world.max).y,
                )
                .intersect(rect);
                (!area.is_empty()).then(|| AccessItem {
                    role: Role::ListItem,
                    label,
                    value,
                    state: AccessState {
                        selected: Some(selection.contains(&id)),
                        ..AccessState::default()
                    },
                    rect: area,
                    active: false,
                })
            })
            .collect()
    }
}
