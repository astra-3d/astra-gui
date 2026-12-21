//! Cards with a title bar, inputs at the left, outputs at the right and a picture between.
use super::*;
use astra_core::{CornerRadii, FontWeight, TextStyle};
use astra_style::SplitCards;

/// How much of a card is shown at a zoom.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Detail {
    Shapes,
    Titles,
    Full,
}
impl Detail {
    fn at(z: f32, c: &SplitCards) -> Self {
        match z {
            z if z >= c.detail[0] => Self::Full,
            z if z >= c.detail[1] => Self::Titles,
            _ => Self::Shapes,
        }
    }
}

pub(super) fn scaled(style: &TextStyle, z: f32) -> TextStyle {
    let mut style = style.clone();
    style.size *= z;
    if let astra_core::LineHeight::Absolute(h) = &mut style.line_height {
        *h *= z;
    }
    style
}

/// Top of a layout with this first baseline when its text is centred on `y`: capitals and
/// figures of `size` stand evenly around it.
fn centred(baseline: f32, y: f32, size: f32) -> f32 {
    (y + size * 0.35).round() - baseline
}

fn dot(list: &mut DisplayList, at: Point, radius: f32, fill: Color, border: Option<Border>) {
    let r = Rect::from_xywh(at.x - radius, at.y - radius, radius * 2., radius * 2.);
    list.rounded_rect(r, radius, fill, border);
}

/// On whole pixels, so that hairlines stay sharp.
pub(super) fn snapped(r: Rect) -> Rect {
    let (x, y) = (r.x().round(), r.y().round());
    Rect::from_xywh(x, y, r.width().round(), r.height().round())
}

impl Renderer {
    pub(super) fn split_card(
        &mut self,
        cx: &mut PaintCx<'_>,
        graph: &Graph,
        frame: &Frame<'_>,
        n: &Node,
        s: &GraphStyle,
        labels: &mut PortLabels,
    ) {
        let Some(c) = &s.split else { return };
        let z = frame.camera.zoom();
        let detail = Detail::at(z, c);
        let r = snapped(frame.rect(n.id, n.rect));
        let radius = (s.radius * z).max(1.);
        let status = self.status.borrow().as_ref().and_then(|f| f(n));
        let failed = matches!(status, Some(Status::Failed));
        let pinned = self.pinned.get().is_some_and(|p| p.get() == Some(n.id));
        let list = cx.list();
        if z >= s.shadow_zoom {
            let [down, spread] = c.shadow.map(|v| v * z);
            let shade = r.translate(Vec2::new(0., down)).inflate(spread, spread);
            list.fill_rounded_rect(shade, radius, s.shadow);
        }
        let outline = if frame.selected.contains(&n.id) {
            Some(s.accent)
        } else if failed {
            Some(c.states[0])
        } else if matches!(status, Some(Status::Computing(_))) {
            Some(c.states[1])
        } else if pinned {
            Some(c.outlines[1])
        } else if frame.hovered == Some(n.id) {
            Some(c.outlines[0])
        } else {
            None
        };
        if let Some(color) = outline {
            let w = s.strokes[1];
            list.stroke_rounded_rect(
                r.inflate(w + 1., w + 1.),
                radius + w - 1.,
                Border::new(w, color),
            );
        }
        let half = s.strokes[0] / 2.;
        list.rounded_rect(
            r.inflate(half, half),
            radius,
            s.surface,
            Some(Border::new(s.strokes[0], c.edge)),
        );
        let category = self
            .color(&n.category)
            .unwrap_or_else(|| name_color(&n.category));
        let bar = match detail {
            // A smaller title needs less than its share of the bar.
            Detail::Titles => (c.small_title + 5.).max(s.header * z),
            _ => s.header * z,
        };
        let bar = Rect::from_xywh(r.x(), r.y(), r.width(), bar.round().min(r.height()));
        list.fill_rounded_rect(bar, CornerRadii::top(radius), category);

        let picture = c.picture.map(|v| (v * z).round());
        let picture_top = bar.max.y + picture[1];
        let shows_picture = !n.folded
            && detail >= Detail::Titles
            && picture_top + picture[0] + picture[2] <= r.max.y;
        let middle = bar.center().y;
        match detail {
            Detail::Full => {
                let block =
                    Rect::from_xywh(bar.x(), bar.y(), (c.block.0 * z).round(), bar.height());
                let list = cx.list();
                list.fill_rounded_rect(
                    block,
                    CornerRadii {
                        top_left: radius,
                        ..CornerRadii::ZERO
                    },
                    c.block.1,
                );
                if let Some(icon) = self.icons.borrow().as_ref().and_then(|f| f(n)) {
                    let size = c.icons[0] * z;
                    icon.paint(list, square(block.center(), size), c.ink);
                }
                let size = c.icons[1] * z;
                let mark = if shows_picture {
                    Icon::CHEVRON_DOWN
                } else {
                    Icon::CHEVRON_RIGHT
                };
                let at = c.arrow(r, s.header, z);
                mark.paint(list, square(at, size), c.ink);
                let start = block.max.x + (6. * z).round();
                let style = scaled(&s.title, z);
                let title = labels.0.get_elided(
                    cx.fonts(),
                    &n.title,
                    &style,
                    (at.x - size - start).max(0.),
                );
                let y = centred(title.first_baseline(), middle, style.size);
                cx.list().text(Point::new(start, y), &title, c.ink);
            }
            Detail::Titles => {
                let mut style = s.title.clone();
                style.size = c.small_title;
                let room = (r.width() - 8.).max(0.);
                let title = labels.0.get_elided(cx.fonts(), &n.title, &style, room);
                let y = centred(title.first_baseline(), middle, style.size);
                cx.list().text(Point::new(r.x() + 4., y), &title, c.ink);
            }
            Detail::Shapes => return,
        }

        let wiring = self.wiring.get();
        let ports = n.inputs.len() + n.outputs.len();
        labels.1.resize_with(ports, TextCache::default);
        let connected = |pin: Pin| {
            graph.incident.get(&n.id).is_some_and(|links| {
                links.iter().any(|&i| {
                    let link = graph.links[i];
                    pin.socket == if pin.input { link.to } else { link.from }
                })
            })
        };
        let inset = (c.label_inset * z).round();
        // How far names reach in from the left and right edges.
        let mut reach = [0f32; 2];
        for (row, pin) in Pin::all(n).enumerate() {
            let p = pin.position(n, r, z, s);
            if p.y > r.max.y {
                continue;
            }
            let color = self.port_color(pin.port(n), s);
            let on = connected(pin);
            let active =
                wiring.hover == Some(pin) || wiring.start.is_some_and(|(start, _)| start == pin);
            let list = cx.list();
            let size = (s.port * z).round().max(2.5) + 0.5;
            if active {
                dot(list, p, size + 5.5, color.with_alpha(0.28), None);
            }
            dot(list, p, size + 0.5, c.edge, None);
            let fill = if on || active { color } else { s.surface };
            dot(list, p, size, fill, Some(Border::new(1., color)));
            if detail < Detail::Full {
                continue;
            }
            let style = scaled(&c.label, z);
            let label = labels.1[row].get_elided(
                cx.fonts(),
                &pin.port(n).label,
                &style,
                (r.width() - 2. * inset).max(0.),
            );
            let width = label.size().width;
            let x = if pin.input {
                p.x + inset
            } else {
                (p.x - inset - width).round()
            };
            let side = &mut reach[usize::from(!pin.input)];
            *side = side.max(inset + width);
            let ink = if on { c.connected } else { s.text };
            let y = centred(label.first_baseline(), p.y, style.size);
            cx.list().text(Point::new(x, y), &label, ink);
        }

        if shows_picture {
            let [side, _, edge] = picture;
            let half = side / 2. + edge;
            let center = if n.outputs.is_empty() {
                r.max.x - inset - side / 2.
            } else {
                // Centred, and out of the way of long names.
                let clear = inset + half;
                let least = r.x() + reach[0] + clear;
                let most = r.max.x - reach[1] - clear;
                r.center().x.min(most).max(least.min(r.max.x - half))
            };
            let area = Rect::from_xywh((center - side / 2.).round(), picture_top, side, side);
            let list = cx.list();
            list.rounded_rect(
                area.inflate(edge + 0.5, edge + 0.5),
                2.,
                c.frame[0],
                Some(Border::new(1., c.frame[1])),
            );
            (self.preview)(list, n, area);
        }
        let base = |height: f32| {
            Rect::from_xywh(r.x() + 2., r.max.y - height - 1., r.width() - 4., height)
        };
        match status {
            Some(Status::Computing(done)) => {
                let track = base(4.);
                let list = cx.list();
                list.fill_rounded_rect(track, 2., s.preview);
                let done = Rect::from_xywh(
                    track.x(),
                    track.y(),
                    track.width() * done.clamp(0., 1.),
                    track.height(),
                );
                list.fill_rounded_rect(done, 2., c.states[1]);
            }
            Some(Status::Failed) => cx.list().fill_rect(base(2.), c.states[0]),
            _ => {}
        }
    }

    /// The box behind the members of a group, with its title bar.
    pub(super) fn group_box(
        &mut self,
        cx: &mut PaintCx<'_>,
        card: Rect,
        title: &str,
        category: Option<&str>,
        style: (&GraphStyle, &SplitCards, f32),
        cache: &mut TextCache,
    ) {
        let (s, c, z) = style;
        let card = snapped(card);
        let tint = category
            .and_then(|name| self.color(name))
            .unwrap_or_else(|| name_color(title));
        let [fill, edge, header] = c.group_tones(tint);
        let list = cx.list();
        list.rounded_rect(card, s.radius, fill, Some(Border::new(s.strokes[0], edge)));
        let bar = Rect::from_xywh(
            card.x() + 1.,
            card.y() + 1.,
            card.width() - 2.,
            (c.group_header * z).round().min(card.height() - 2.),
        );
        list.fill_rounded_rect(bar, s.radius / 2., header);
        let middle = bar.center().y;
        let mut text = s.title.clone().with_weight(FontWeight::new(550.));
        match Detail::at(z, c) {
            Detail::Shapes => return,
            Detail::Titles => text.size = c.small_title,
            Detail::Full => {
                text = scaled(&text, z);
                let size = c.icons[1] * z;
                let at = c.dots(card, z);
                Icon::MORE.paint(list, square(at, size), s.text.mix(s.preview, 0.4));
            }
        }
        let room = (card.width() - 36. * z).max(0.);
        let layout = cache.get_elided(cx.fonts(), title, &text, room);
        let y = centred(layout.first_baseline(), middle, text.size);
        cx.list()
            .text(Point::new(card.x() + 9., y), &layout, s.text);
    }
}

fn square(center: Point, size: f32) -> Rect {
    Rect::from_xywh(center.x - size / 2., center.y - size / 2., size, size)
}
