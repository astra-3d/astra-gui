//! An offline conversation demo. Replies are local examples, streamed on the UI clock.
use astra::layout::{Align, Axis, Extent, SizeHint};
use astra::reactive::{Signal, memo, signal};
use astra::render::{Border, BoxShadow, DisplayList};
use astra::style::{TextRole, Theme};
use astra::ui::{
    ArrangeCx, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, TimerId, Widget,
};
use astra::widgets::{
    Dialog, Flex, Icon, Label, Message, MessageList, ScrollArea, SearchPalette, Splitter, TextArea,
    TextCache, TitleBar,
};
use astra::{Color, Insets, Point, Rect, Vec2};
use std::time::Duration;

mod composer;
mod controls;
mod settings;
mod sidebar;
use astra::widgets::{Dropdown, MenuEntry as Entry};
use controls::*;

const FONT: &str = "Google Sans Flex";

pub fn register_font(fonts: &mut astra::text::FontSystem) {
    let data = include_bytes!("../../../assets/fonts/GoogleSansFlex.ttf");
    let names = fonts.register_font(data.to_vec());
    debug_assert!(names.iter().any(|name| name == FONT));
}

// Chat typography uses logical pixels. The window applies display scaling once.
mod type_scale {
    const REM: f32 = 16.;
    pub const CAPTION: f32 = 0.6875 * REM;
    pub const XS: f32 = 0.75 * REM;
    pub const SM: f32 = 0.875 * REM;
    pub const BODY: f32 = 0.90625 * REM;
    pub const LG: f32 = 1.125 * REM;
    pub const XL: f32 = 1.25 * REM;
    pub const GREETING: f32 = 1.4375 * REM;
}

pub fn theme(light: bool) -> Theme {
    let mut t = if light { Theme::light() } else { Theme::dark() };
    if !light {
        t.anchors.background = Color::from_hex(0x111114);
        t.anchors.surface = Color::from_hex(0x15151a);
        t.anchors.canvas = Color::from_hex(0x070708);
        t.anchors.text_muted = Color::from_hex(0x95959f);
        t.anchors.border = Color::from_hex(0x29292e);
    } else {
        t.anchors.canvas = Color::WHITE;
    }
    t.anchors.accent = Color::from_hex(if light { 0x265fcd } else { 0x367cee });
    t = t.with_font_family(astra::FontFamily::named(FONT));
    let fonts = &mut t.typography;
    fonts.body.size = type_scale::BODY;
    fonts.body.weight = astra::FontWeight::MEDIUM;
    fonts.body.letter_spacing = -0.45;
    fonts.title.size = type_scale::BODY;
    fonts.title.weight = astra::FontWeight::SEMI_BOLD;
    fonts.title.letter_spacing = -0.42;
    fonts.small.size = type_scale::XS;
    fonts.small.weight = astra::FontWeight::MEDIUM;
    fonts.small.letter_spacing = -0.30;
    fonts.caption.size = type_scale::CAPTION;
    fonts.caption.weight = astra::FontWeight::MEDIUM;
    fonts.caption.letter_spacing = -0.20;
    t.metrics.title_bar_height = 40.;
    t.metrics.nav_item_height = 34.;
    t
}

const EXAMPLES: [(&str, &str, &str, &str); 16] = [
    (
        "astra",
        "Build a chat interface",
        "2h",
        "Compose the window with a **Splitter**, a scrollable sidebar and a message column. Bind a multiline editor to the draft.",
    ),
    (
        "astra",
        "Markdown rendering and syntax colours",
        "1d",
        "Use *one* Markdown view for prose and fenced code. Each block has its own **Copy** action.",
    ),
    (
        "astra",
        "Keyboard shortcuts",
        "3d",
        "- **Enter** sends a message.\n- **Shift + Enter** inserts a new line.\n- **End** returns to the latest response.",
    ),
    (
        "terrain-studio",
        "Contour map rendering",
        "5d",
        "Sample the height field and trace the isolines. Use thicker strokes for every fifth contour.",
    ),
    (
        "terrain-studio",
        "Erosion parameters",
        "6d",
        "Start with **strength** and **iterations**. Adjust one parameter at a time and compare the resulting slope.",
    ),
    (
        "terrain-studio",
        "Camera controls",
        "9d",
        "Keep the terrain under the cursor fixed while zooming. Store camera state outside the scene.",
    ),
    (
        "atlas",
        "Navigation and search",
        "12d",
        "Group recent searches by project. Keep the active result visible when the query changes.",
    ),
    (
        "atlas",
        "Local workspace setup",
        "14d",
        "Run the gallery from the root of the workspace with `cargo run -p showcase -- --gallery`.",
    ),
    (
        "design-system",
        "Colour palette",
        "18d",
        "Derive secondary surfaces from the theme and test foreground contrast in both presets.",
    ),
    (
        "design-system",
        "Icon sizing",
        "22d",
        "Draw the icons in logical pixels and let the renderer apply the display scale.",
    ),
    (
        "studio",
        "Node graph layout and interaction",
        "23d",
        "Drag a selection to move the nodes together.",
    ),
    (
        "studio",
        "Keyboard navigation in menus",
        "24d",
        "Use the arrow keys to navigate and press Escape to dismiss the menu.",
    ),
    (
        "studio",
        "Viewport lighting",
        "24d",
        "Set a key light and a softer fill light.",
    ),
    (
        "studio",
        "Inspector controls",
        "25d",
        "Group controls by their purpose.",
    ),
    (
        "sandbox",
        "Building a custom widget",
        "26d",
        "Implement the Widget trait to draw a custom control.",
    ),
    (
        "sandbox",
        "Profile a long message list",
        "28d",
        "Measure the cost of drawing the visible rows while scrolling.",
    ),
];
const CODE: &str = "\n\n```rust\nlet draft = signal(String::new());\nlet input = TextArea::new(draft)\n    .placeholder(\"Write a message…\");\n```";
const TIP: &str = "\n\nTry **Shift + Enter** for a new line.";
#[derive(Clone, Copy)]
struct Session {
    draft: Signal<String>,
    active: Signal<usize>,
    saved: Signal<Vec<Vec<Message>>>,
    drafts: Signal<Vec<String>>,
    titles: Signal<Vec<String>>,
    messages: Signal<Vec<Message>>,
    pending: Signal<String>,
    fast: Signal<bool>,
    code: Signal<bool>,
    effort: Signal<usize>,
    command: Signal<bool>,
    snow: Signal<bool>,
    archived: Signal<bool>,
    project: Signal<&'static str>,
    projects: Signal<Vec<&'static str>>,
    names: Signal<Vec<Signal<String>>>,
    back: Signal<Vec<usize>>,
    forward: Signal<Vec<usize>>,
}
impl Session {
    fn new() -> Self {
        let mut saved = vec![Vec::new()];
        for (i, (_, title, _, description)) in EXAMPLES.iter().enumerate() {
            saved.push(vec![
                Message::User((*title).into()),
                Message::Assistant(format!("{}{}", description, if i <= 1 { CODE } else { "" })),
            ]);
        }
        Self {
            drafts: signal(vec![String::new(); saved.len()]),
            titles: signal(vec![String::new(); saved.len()]),
            draft: signal(String::new()),
            active: signal(0),
            messages: signal(vec![]),
            saved: signal(saved),
            pending: signal(String::new()),
            fast: signal(false),
            code: signal(true),
            effort: signal(2),
            command: signal(false),
            snow: signal(true),
            archived: signal(false),
            project: signal(EXAMPLES[0].0),
            projects: signal(
                std::iter::once(EXAMPLES[0].0)
                    .chain(EXAMPLES.iter().map(|e| e.0))
                    .collect(),
            ),
            names: signal(EXAMPLES.iter().map(|e| signal(e.1.to_owned())).collect()),
            back: signal(vec![]),
            forward: signal(vec![]),
        }
    }
    fn search(self, cx: &mut EventCx<'_>) {
        let items = self.projects.with(|projects| {
            self.titles.with(|titles| {
                self.names.with(|names| {
                    (1..titles.len())
                        .map(|i| {
                            (
                                projects[i].to_string(),
                                names
                                    .get(i - 1)
                                    .map_or_else(|| titles[i].clone(), |n| n.get_untracked()),
                            )
                        })
                        .collect::<Vec<_>>()
                })
            })
        });
        SearchPalette::open(cx, items, move |i| self.select(i + 1));
    }
    fn navigate(self, back: bool) {
        let (from, to) = if back {
            (self.back, self.forward)
        } else {
            (self.forward, self.back)
        };
        let Some(index) = from.with(|v| v.last().copied()) else {
            return;
        };
        from.update(|v| {
            v.pop();
        });
        to.update(|v| v.push(self.active.get_untracked()));
        self.switch(index);
    }
    fn select(self, index: usize) {
        let previous = self.active.get_untracked();
        if previous != index {
            self.back.update(|v| v.push(previous));
            self.forward.update(Vec::clear);
        }
        self.switch(index);
    }
    fn switch(self, index: usize) {
        if index > 0 {
            self.project.set(self.projects.with(|v| v[index]));
        }
        let previous = self.active.get_untracked();
        if previous == index && index != 0 {
            return;
        }
        self.pending.set(String::new());
        self.drafts.update(|v| {
            v[previous] = self.draft.get_untracked();
            self.draft.set(v[index].clone())
        });
        self.saved.update(|saved| {
            self.messages.update(|messages| {
                std::mem::swap(messages, &mut saved[previous]);
                if index == 0 {
                    saved[0].clear();
                    self.draft.set(String::new());
                }
                std::mem::swap(messages, &mut saved[index]);
            })
        });
        self.active.set(index);
    }
    fn submit(self) {
        if self.pending.with(|t| !t.is_empty()) {
            return;
        }
        let text = self.draft.get_untracked();
        if text.trim().is_empty() {
            return;
        }
        let query = text.to_lowercase();
        let description = EXAMPLES
            .iter()
            .find(|(_, title, _, _)| {
                title
                    .split_whitespace()
                    .any(|word| word.len() > 3 && query.contains(&word.to_lowercase()))
            })
            .or_else(|| {
                EXAMPLES
                    .iter()
                    .find(|e| e.0 == self.project.get_untracked())
            })
            .unwrap_or(&EXAMPLES[0])
            .3;
        let reply = if self.code.get_untracked() {
            match self.effort.get_untracked() {
                0 => format!("{description}\n\nUse `TextArea::new(draft)` to edit a message."),
                1 => format!("{description}{CODE}"),
                2 => format!("{description}{CODE}{TIP}"),
                _ => format!(
                    "{description}{CODE}{TIP}\n\n**Next steps**\n- Bind the draft to a signal.\n- Test sending multiline input."
                ),
            }
        } else {
            description.to_owned()
        };
        if self.active.get_untracked() == 0 {
            self.saved.update(|v| v.push(Vec::new()));
            self.drafts.update(|v| v.push(String::new()));
            self.projects
                .update(|v| v.push(self.project.get_untracked()));
            self.forward.update(Vec::clear);
            self.titles.update(|titles| {
                titles.push(
                    text.trim()
                        .lines()
                        .next()
                        .unwrap_or_default()
                        .chars()
                        .take(64)
                        .collect(),
                )
            });
            self.active.set(self.titles.with(|v| v.len() - 1));
        }
        self.messages
            .update(|v| v.extend([Message::User(text), Message::Assistant(String::new())]));
        self.pending.set(reply);
        self.draft.set(String::new());
    }
    fn advance(self) -> bool {
        let mut more = false;
        self.pending.update(|pending| {
            if pending.is_empty() {
                return;
            }
            let count = if self.fast.get_untracked() { 12 } else { 3 };
            let end = pending
                .char_indices()
                .nth(count)
                .map_or(pending.len(), |p| p.0);
            self.messages.update(|v| {
                if let Some(Message::Assistant(text)) = v.last_mut() {
                    text.push_str(&pending[..end])
                }
            });
            pending.drain(..end);
            more = !pending.is_empty();
        });
        more
    }
}

pub fn root() -> Element {
    let session = Session::new();
    let hidden = signal(false);
    let title = TitleBar::new().with([
        Action::icon("Toggle sidebar", Icon::PANEL_LEFT, move |_, _| {
            hidden.update(|v| *v = !*v)
        })
        .into(),
        Action::icon("Back", Icon::ARROW_LEFT, move |_, _| session.navigate(true)).into(),
        Action::icon("Forward", Icon::ARROW_RIGHT, move |_, _| {
            session.navigate(false)
        })
        .into(),
        Action::icon("Search conversations", Icon::SEARCH, move |cx, _| {
            session.search(cx)
        })
        .into(),
        Spacer.into(),
        astra::widgets::Button::with_context("Download Updates", |cx| {
            Dialog::message(
                cx,
                "Download Updates",
                &format!(
                    "Astra {} · Offline demo\n\nUpdate downloads are unavailable in this preview.",
                    astra::VERSION
                ),
            )
        })
        .primary()
        .pill()
        .trailing_icon(Icon::ARROW_RIGHT)
        .into(),
        Action::icon("More options", MORE, move |cx, open| {
            Dropdown::new(vec![
                Entry::item("Settings", GEAR, move |cx| settings::show(cx, session)),
                Entry::item("About Astra", Icon::PEAKS, |cx| {
                    Dialog::about(
                        cx,
                        "Astra",
                        "Offline chat demo. All replies are local examples.",
                    )
                }),
            ])
            .width(200.)
            .open_signal(open)
            .open(cx)
        })
        .into(),
    ]);
    let sidebar = sidebar::build(session);
    let pane = Element::new(ChatPane {
        session,
        timer: None,
        greeting: Default::default(),

        empty: memo(move || session.messages.with(Vec::is_empty)),
        streaming: memo(move || session.pending.with(|p| !p.is_empty())),
        extra_lines: memo(move || {
            session
                .draft
                .with(|text| text.matches('\n').take(4).count())
        }),
    })
    .child(MessageList::new(session.messages).conversation(session.active))
    .child(
        TextArea::new(session.draft)
            .frameless()
            .text_role(TextRole::Title)
            .text_weight(astra::FontWeight::NORMAL)
            .submit_with_modifier(session.command)
            .placeholder("Ask anything, or try a project example")
            .on_submit(move |_| session.submit()),
    )
    .child(composer::model(session, Kind::Compact))
    .child(composer::speed(session, Kind::Compact))
    .child(Send(session))
    .child(composer::insert(session))
    .child(composer::computer())
    .child(composer::project(session))
    .child(composer::checkout(session))
    .child(
        Element::new(SnowHover {
            over: signal(false),
        })
        .child(
            Action::new(Kind::Option, "Hide snow", Some(Icon::CLOSE), move |_, _| {
                session.snow.set(false)
            })
            .selected(true),
        ),
    )
    .clip(true);
    Flex::column().with([
        title,
        Splitter::new(Axis::Horizontal, signal(362.))
            .auto_hide()
            .minimum(190., 470.)
            .collapsed(hidden)
            .with(sidebar, pane),
    ])
}

struct Spacer;
impl Widget for Spacer {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0., 0.), Extent::fixed(0.))
    }
}
struct Send(Session);
impl Widget for Send {
    fn role(&self) -> astra::ui::Role {
        astra::ui::Role::Button
    }
    fn label(&self) -> Option<String> {
        Some(
            if self.0.pending.with(String::is_empty) {
                "Send"
            } else {
                "Stop"
            }
            .into(),
        )
    }
    fn accepts_focus(&self) -> bool {
        true
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        let a = cx.styles().theme.anchors;
        let fg = if cx.is_hovered() || cx.shows_focus() {
            a.accent
        } else {
            a.text
        };
        cx.list().fill_rounded_rect(r, r.width() / 2., fg);
        if self.0.pending.with(String::is_empty) {
            Icon::ARROW_UP.paint(cx.list(), r.inflate(-6., -6.), a.canvas);
        } else {
            cx.list()
                .fill_rounded_rect(r.inflate(-10., -10.), 2., a.canvas);
        }
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        use astra::{NamedKey, PointerButton};
        match event {
            Event::PointerMove { .. } => {
                cx.set_cursor(astra::CursorIcon::Pointer);
                return Propagation::Continue;
            }
            Event::PointerDown {
                button: PointerButton::Primary,
                ..
            } => return Propagation::Stop,
            Event::PointerUp {
                button: PointerButton::Primary,
                position,
                ..
            } if cx.rect().contains(*position) && cx.is_pointer_captured() => {}
            Event::Key(k)
                if k.pressed
                    && !k.repeat
                    && (k.key.is(NamedKey::Enter) || k.key.is(NamedKey::Space)) => {}
            _ => return Propagation::Continue,
        }
        if self.0.pending.with(String::is_empty) {
            self.0.submit()
        } else {
            self.0.pending.set(String::new())
        }
        Propagation::Stop
    }
}
struct SnowHover {
    over: Signal<bool>,
}
impl Widget for SnowHover {
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        if self.over.get() {
            let r = cx.rect();
            cx.place_child(0, Rect::from_xywh(r.max.x - 112., r.y() + 4., 112., 26.));
        }
    }
    fn event(&mut self, _: &mut EventCx<'_>, event: &Event) -> Propagation {
        match event {
            Event::PointerEnter => self.over.set(true),
            Event::PointerLeave => self.over.set(false),
            _ => {}
        }
        Propagation::Continue
    }
}
struct ChatPane {
    session: Session,
    timer: Option<TimerId>,
    greeting: TextCache,

    empty: astra::reactive::Memo<bool>,
    streaming: astra::reactive::Memo<bool>,
    extra_lines: astra::reactive::Memo<usize>,
}
fn composer(r: Rect, lines: usize) -> Rect {
    let extra = lines as f32 * 19.;
    let width = (r.width() - 32.).clamp(0., 778.);
    Rect::from_xywh(
        (r.center().x - width / 2.).round(),
        r.max.y - 146. - extra,
        width,
        127. + extra,
    )
}
fn canvas(r: Rect) -> Rect {
    Rect::new(r.x(), r.y(), r.max.x - 8., r.max.y - 8.)
}
impl Widget for ChatPane {
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = canvas(cx.rect());
        let c = composer(r, self.extra_lines.get());
        let (x, y, right, bottom) = (c.x(), c.y(), c.max.x, c.max.y);
        cx.place_child(0, Rect::new(x, r.y() + 20., right, y - 14.));
        cx.place_child(1, Rect::new(x + 7., y + 48., right - 10., bottom - 42.));
        let speed = cx.child_hints()[3].width.preferred;
        let model = cx.child_hints()[2]
            .width
            .preferred
            .min((c.width() - speed - 102.).max(0.));
        cx.place_child(2, Rect::from_xywh(x + 40., bottom - 40., model, 28.));
        cx.place_child(
            3,
            Rect::from_xywh(right - 48. - speed, bottom - 40., speed, 28.),
        );
        cx.place_child(4, Rect::from_xywh(right - 40., bottom - 40., 28., 28.));
        cx.place_child(5, Rect::from_xywh(x + 12., bottom - 40., 28., 28.));
        let mut start = x + 10.;
        for i in 6..9 {
            let width = cx.child_hints()[i].width.preferred;
            if start + width > right - 6. {
                break;
            }
            cx.place_child(i, Rect::from_xywh(start, y + 9., width, 28.));
            start += width + 1.;
        }
        if self.empty.get() && self.session.snow.get() && c.y() - r.y() > 310. {
            cx.place_child(9, Rect::from_xywh(x, y - 100., c.width(), 100.));
        }
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        match event {
            Event::AnimationFrame { .. } if self.timer.is_none() => {}
            Event::Timer(t) if Some(*t) == self.timer => self.timer = None,
            _ => return Propagation::Continue,
        }
        if self.session.advance() {
            self.timer = Some(cx.start_timer(Duration::from_millis(32)))
        }
        Propagation::Stop
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = canvas(cx.rect());
        let c = composer(r, self.extra_lines.get());
        let styles = cx.styles();
        let t = &styles.theme;
        let a = t.anchors;
        let empty = self.empty.get();
        if self.streaming.get() && self.timer.is_none() {
            cx.request_animation()
        }
        cx.list().rounded_rect(
            r,
            12.,
            a.canvas,
            Some(Border::new(1., styles.palette.separator)),
        );
        let snow = empty && self.session.snow.get();
        if empty && c.y() - r.y() > 176. {
            let center = Point::new(r.center().x, r.y() + (c.y() - r.y()) * 0.314);
            let mut font = t.typography.body.clone().with_size(if r.width() > 610. {
                type_scale::GREETING
            } else {
                type_scale::LG
            });
            font.letter_spacing = -0.65;
            let hello = self.greeting.get_elided(
                cx.fonts(),
                "Welcome back, Astra. Where should we pick up?",
                &font,
                r.width() - 32.,
            );
            mark(cx.list(), center, a.text);
            cx.list().text(
                Point::new((center.x - hello.size().width / 2.).round(), center.y + 80.),
                &hello,
                a.text,
            );
            if snow && c.y() - r.y() > 310. {
                dust(cx.list(), c, a.text);
            }
        }
        let list = cx.list();
        list.box_shadow(
            c,
            23.,
            BoxShadow {
                offset: Vec2::new(0., 8.),
                blur: 26.,
                spread: 0.,
                color: Color::BLACK.with_alpha(0.18),
            },
        );
        if snow {
            list.fill_rounded_rect(
                c.inflate(-12., 0.).translate(Vec2::new(0., -4.)),
                26.,
                a.text.mix(a.accent, 0.20),
            );
        }
        list.rounded_rect(
            c,
            25.,
            a.background.mix(a.canvas, 0.4),
            Some(Border::new(1., a.border)),
        );

        let input = Rect::new(c.x() + 5., c.y() + 41., c.max.x - 5., c.max.y - 5.);
        list.rounded_rect(input, 20., a.surface, Some(Border::new(1., a.border)));
        if snow {
            list.push_rounded_clip(input, 20.);
            for i in 1..350 {
                let u = (i as f32 * 2.4).sin().abs();
                let v = (i as f32 * 17.23).sin().abs();
                let dx = u * u * 120.;
                let dy = v * v * 58.;
                let p = if i % 4 == 0 {
                    Point::new(input.x() + dx * 0.5, input.max.y - dy)
                } else {
                    Point::new(input.max.x - dx, input.y() + dy)
                };
                list.fill_rounded_rect(
                    square(p, 1.25),
                    0.6,
                    a.text.with_alpha(0.25 * (1. - u * v)),
                );
            }
            list.pop_clip();
        }
    }
}
// A softly shaded arch drawn as thin vertical slices.
fn mark(list: &mut DisplayList, center: Point, ink: Color) {
    for i in -42..=42 {
        let x = i as f32 / 42.;
        let y = 40. - 78. * (-3.8 * x.abs().powf(2.55)).exp();
        let h = 41. * (-3.6 * x.abs().powf(2.55)).exp();
        list.fill_rect(
            Rect::from_xywh(center.x.round() + i as f32, center.y + y, 1., h),
            ink.with_alpha(0.04 + 0.115 * (1. - x.abs())),
        );
    }
}
fn dust(list: &mut DisplayList, c: Rect, ink: Color) {
    let mut seed = 91u32;
    let mut rand = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed as f32 / u32::MAX as f32
    };
    for _ in 0..52 {
        let d = rand() * 1.9 + 0.9;
        let x = c.x() + 15. + rand() * (c.width() - 30.);
        let f = rand();
        list.fill_rounded_rect(
            Rect::from_xywh(x, c.y() - 3. - f * 96., d, d),
            d,
            ink.with_alpha((1. - f) * 0.74),
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use astra::ui::{InputEvent, Role, Ui};
    use astra::{Key, NamedKey, Size};

    #[test]
    fn chat_type_scale_is_shared_by_both_themes() {
        for light in [false, true] {
            let fonts = theme(light).typography;
            assert_eq!(fonts.small.size, 12.);
            assert_eq!(fonts.caption.size, 11.);
            assert_eq!(fonts.title.weight, astra::FontWeight::SEMI_BOLD);
        }
    }

    fn chat_fonts() -> astra::text::FontSystem {
        let mut fonts = astra::text::FontSystem::without_system_fonts();
        register_font(&mut fonts);
        fonts
    }

    #[test]
    fn chat_font_covers_turkish_at_both_weights() {
        let mut fonts = chat_fonts();
        let typography = theme(false).typography;
        let sample = "ÇçĞğİıÖöŞşÜü";
        let coords = [typography.body, typography.title].map(|style| {
            let layout = fonts.layout(sample, &style, Default::default());
            let run = layout.glyph_runs().next().unwrap();
            assert_eq!(run.glyphs().count(), sample.chars().count());
            assert!(run.glyphs().all(|glyph| glyph.id != 0));
            run.normalized_coords().collect::<Vec<_>>()
        });
        assert_ne!(coords[0], coords[1]);
    }

    fn chat_ui() -> Ui {
        let mut t = theme(false);
        t.motion = astra::style::Motion::NONE;
        let mut ui = Ui::with_theme(chat_fonts(), t, root());
        ui.set_size(Size::new(1440., 860.));
        ui.frame(Duration::ZERO);
        ui
    }
    fn find(ui: &Ui, label: &str) -> Option<Rect> {
        ui.semantics()
            .into_iter()
            .find(|n| n.label.as_deref() == Some(label) && !n.rect.is_empty())
            .map(|n| n.rect)
    }
    fn hover(ui: &mut Ui, position: Point) {
        ui.handle_input(InputEvent::PointerMove(position));
        ui.frame(Duration::ZERO);
    }
    fn click(ui: &mut Ui, position: Point) {
        hover(ui, position);
        for pressed in [true, false] {
            ui.handle_input(InputEvent::PointerButton {
                button: astra::PointerButton::Primary,
                pressed,
            });
        }
        ui.frame(Duration::ZERO);
    }
    fn press(ui: &mut Ui, label: &str) {
        let at = find(ui, label)
            .unwrap_or_else(|| panic!("missing {label}"))
            .center();
        click(ui, at);
    }
    fn key(ui: &mut Ui, key: NamedKey) {
        ui.handle_input(InputEvent::Key {
            key: Key::Named(key),
            pressed: true,
            repeat: false,
            text: None,
        });
        ui.frame(Duration::ZERO);
    }
    #[test]
    fn update_dialog_has_a_balanced_action_and_returns_focus() {
        let mut ui = chat_ui();
        let owner = ui
            .semantics()
            .into_iter()
            .find(|n| n.label.as_deref() == Some("Download Updates"))
            .unwrap()
            .id;
        press(&mut ui, "Download Updates");
        assert_eq!(ui.layers().len(), 1);
        let ok = find(&ui, "OK").unwrap();
        assert_eq!((ok.width(), ok.height()), (80., 30.));
        click(&mut ui, ok.center());
        assert!(ui.layers().is_empty());
        assert_eq!(ui.focus(), Some(owner));
    }
    #[test]
    fn thread_actions_follow_hover_and_open_independently() {
        let mut ui = chat_ui();
        let thread = find(&ui, EXAMPLES[0].1).unwrap();
        assert!(find(&ui, "Archive").is_none());
        hover(&mut ui, thread.center());
        assert!(find(&ui, "Archive").is_some());
        assert!(find(&ui, "Project menu").is_some());
        press(&mut ui, "Conversation menu");
        assert_eq!(ui.layers().len(), 1);
        key(&mut ui, NamedKey::Escape);
        assert!(ui.layers().is_empty());
        hover(&mut ui, thread.center());
        press(&mut ui, "Archive");
        assert!(find(&ui, EXAMPLES[0].1).is_none());
        press(&mut ui, "Archived conversations");
        assert!(find(&ui, EXAMPLES[0].1).is_some());
        hover(&mut ui, Point::new(800., 140.));
        assert!(find(&ui, "Project menu").is_none());
    }
    #[test]
    fn model_submenu_accepts_diagonal_pointer_travel_and_keyboard() {
        let mut ui = chat_ui();
        press(&mut ui, "Astra Code  High");
        hover(&mut ui, Point::new(630., 614.));
        hover(&mut ui, Point::new(785., 674.));
        click(&mut ui, Point::new(910., 664.));
        assert!(ui.layers().is_empty());
        press(&mut ui, "Astra Code  Medium");
        for k in [
            NamedKey::ArrowDown,
            NamedKey::ArrowDown,
            NamedKey::ArrowRight,
            NamedKey::Enter,
        ] {
            key(&mut ui, k);
        }
        assert!(ui.layers().is_empty());
        assert!(find(&ui, "Astra Code  Low").is_some());
    }
    #[test]
    fn settings_project_search_and_host_menus() {
        let mut ui = chat_ui();
        press(&mut ui, "This Computer");
        assert_eq!(ui.layers().len(), 1);
        click(&mut ui, Point::new(200., 55.));
        assert!(ui.layers().is_empty());
        let project = ui
            .semantics()
            .into_iter()
            .find(|n| n.label.as_deref() == Some("astra") && n.rect.x() > 400.)
            .unwrap();
        click(&mut ui, project.rect.center());
        ui.handle_input(InputEvent::Key {
            key: Key::Character("t".into()),
            pressed: true,
            repeat: false,
            text: Some("terrain".into()),
        });
        ui.frame(Duration::ZERO);
        key(&mut ui, NamedKey::Enter);
        assert!(ui.layers().is_empty());
        assert!(
            ui.semantics()
                .iter()
                .any(|n| n.rect.x() > 400. && n.label.as_deref() == Some("terrain-studio"))
        );
        press(&mut ui, "Settings");
        press(&mut ui, "Concise");
        press(&mut ui, "Appearance");
        assert!(find(&ui, "Hide").is_some());
        press(&mut ui, "Hide");
        key(&mut ui, NamedKey::Escape);
        assert!(ui.layers().is_empty());
        assert!(find(&ui, "Astra Concise").is_some());
        hover(&mut ui, Point::new(1150., 660.));
        assert!(find(&ui, "Hide snow").is_none());
    }

    #[test]
    fn submit_stream_finish_and_reopen() {
        let mut ui = Ui::with_theme(chat_fonts(), theme(false), root());
        ui.set_size(Size::new(960., 640.));
        ui.frame(Duration::ZERO);
        let field = ui
            .semantics()
            .into_iter()
            .find(|n| n.role == Role::TextInput)
            .unwrap()
            .id;
        ui.set_focus(Some(field));
        let send = |ui: &mut Ui, key, text: Option<String>| {
            ui.handle_input(InputEvent::Key {
                key,
                pressed: true,
                repeat: false,
                text,
            })
        };
        send(&mut ui, Key::Character("ç".into()), Some("ç".into()));
        send(&mut ui, Key::Named(NamedKey::Enter), None);
        ui.frame(Duration::ZERO);
        let has = |ui: &Ui, label: &str| {
            ui.semantics()
                .iter()
                .any(|n| n.label.as_deref() == Some(label))
        };
        assert!(has(&ui, "Stop"));
        ui.frame(Duration::from_millis(1));
        assert!(ui.next_timer().is_some());
        for i in 1..140 {
            ui.frame(Duration::from_millis(i * 40));
        }
        assert!(has(&ui, "Send"));
        assert!(
            ui.semantics()
                .iter()
                .any(|n| n.value.as_deref() == Some("2 messages"))
        );
        ui.set_focus(None);
        ui.frame(Duration::from_secs(6));
        ui.frame(Duration::from_secs(7));
        assert!(!ui.needs_frame());
        let activate = |ui: &mut Ui, name: &str| {
            let id = ui
                .semantics()
                .into_iter()
                .find(|n| n.label.as_deref() == Some(name))
                .unwrap()
                .id;
            ui.set_focus(Some(id));
            send(ui, Key::Named(NamedKey::Enter), None);
            ui.frame(Duration::from_secs(8));
        };
        activate(&mut ui, "New Conversation");
        activate(&mut ui, "Search conversations");
        send(&mut ui, Key::Character("ç".into()), Some("ç".into()));
        send(&mut ui, Key::Named(NamedKey::Enter), None);
        ui.frame(Duration::from_secs(9));
        assert!(ui.layers().is_empty());
        assert!(
            ui.semantics()
                .iter()
                .any(|n| n.value.as_deref() == Some("2 messages"))
        );
    }
}
