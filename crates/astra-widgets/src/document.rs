//! Wrapping documents and a virtual conversation viewport.
use crate::{
    Prop,
    common::text_origin,
    markup::{Block, markdown},
};
use astra_core::{CursorIcon, NamedKey, Point, PointerButton, Rect, ScrollDelta, Vec2};
use astra_layout::{Extent, SizeHint};
use astra_reactive::Signal;
use astra_render::Border;
use astra_style::{DocumentStyle, Styles};
use astra_text::{FontSystem, LayoutOptions, TextLayout, TextSpan};
use astra_ui::{
    AccessItem, Event, EventCx, MeasureCx, PaintCx, Propagation, Role, TimerId, Widget,
};
use std::{collections::BTreeMap, rc::Rc, sync::Arc};

/// A wrapping paragraph assembled from literal runs.
pub struct RichText(View);
impl RichText {
    /// Start with plain text.
    pub fn new(text: impl Into<String>) -> Self {
        Self(View::new(Source::Rich(Block {
            text: text.into(),
            ..Default::default()
        })))
    }
    pub(crate) fn dialog(mut self) -> Self {
        self.0.dialog = true;
        self
    }
    fn block(&mut self) -> &mut Block {
        let Source::Rich(b) = &mut self.0.source else {
            unreachable!()
        };
        b
    }
    /// Append literal text.
    #[must_use]
    pub fn plain(mut self, text: &str) -> Self {
        self.block().text.push_str(text);
        self
    }
    /// Append bold text.
    #[must_use]
    pub fn bold(mut self, text: &str) -> Self {
        self.block().append(
            text,
            TextSpan {
                bold: true,
                ..Default::default()
            },
        );
        self
    }
    /// Append italic text.
    #[must_use]
    pub fn italic(mut self, text: &str) -> Self {
        self.block().append(
            text,
            TextSpan {
                italic: true,
                ..Default::default()
            },
        );
        self
    }
    /// Append a clickable label. Use on_link to handle activation.
    #[must_use]
    pub fn link(mut self, label: &str, target: impl Into<String>) -> Self {
        let b = self.block();
        let start = b.text.len();
        b.text.push_str(label);
        b.link(start, target.into());
        self
    }
}

/// CommonMark prose, lists, links, headings and code. HTML displays literally.
pub struct MarkdownView(View);
impl MarkdownView {
    /// Render static or reactive Markdown.
    pub fn new(text: impl Into<Prop<String>>) -> Self {
        Self(View::new(Source::Markdown(text.into())))
    }
}

/// Highlighted, wrapping source with a clipboard action.
pub struct CodeBlock(View);
impl CodeBlock {
    /// Pass a language label and the unmodified source.
    pub fn new(language: impl Into<String>, code: impl Into<Prop<String>>) -> Self {
        Self(View::new(Source::Code(language.into(), code.into())))
    }
}

/// A conversation entry. User input stays literal, assistant responses use Markdown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// Text entered by the user.
    User(String),
    /// Markdown returned by the assistant.
    Assistant(String),
}
/// Windowed history. Append entries or extend the final response with Signal::update.
/// Follows new text until scrolled away. End resumes following.
pub struct MessageList(View);
impl MessageList {
    /// Display a live conversation, starting at the latest reply.
    #[must_use]
    pub fn new(messages: Signal<Vec<Message>>) -> Self {
        Self(View::new(Source::History(messages)))
    }
    /// Reset the scroll position when switching conversations in place.
    #[must_use]
    pub fn conversation(mut self, id: Signal<usize>) -> Self {
        self.0.conversation = Some((id, id.get_untracked()));
        self
    }
}

macro_rules! link_handler {
    ($name:ident) => {
        impl $name {
            /// Receive the destination verbatim. The application decides which targets to allow.
            #[must_use]
            pub fn on_link(mut self, action: impl FnMut(&str) + 'static) -> Self {
                self.0.actions.link = Some(Box::new(action));
                self
            }
        }
    };
}
link_handler!(RichText);
link_handler!(MessageList);
link_handler!(MarkdownView);

enum Source {
    Rich(Block),
    Markdown(Prop<String>),
    Code(String, Prop<String>),
    History(Signal<Vec<Message>>),
}

#[derive(Clone, PartialEq)]
enum Action {
    Link(Rc<str>),
    Copy(Rc<str>),
}
type LinkHandler = Box<dyn FnMut(&str)>;
#[derive(Default)]
struct Actions {
    link: Option<LinkHandler>,
    hits: Vec<(Rect, Action)>,
    down: Option<Action>,
    hover: Option<Point>,
    current: usize,
    copied: Option<(Rc<str>, TimerId)>,
}
impl Actions {
    fn at(&self, p: Point) -> Option<Action> {
        self.hits
            .iter()
            .find(|(r, _)| r.contains(p))
            .map(|(_, a)| a.clone())
    }
    fn activate(&mut self, cx: &mut EventCx<'_>, action: Action) {
        match action {
            Action::Link(url) => {
                if let Some(f) = &mut self.link {
                    f(&url)
                }
            }
            Action::Copy(code) => {
                cx.set_clipboard_text(&code);
                if let Some((_, timer)) = self.copied.take() {
                    cx.cancel_timer(timer)
                }
                self.copied = Some((code, cx.start_timer(cx.styles().theme.motion.tooltip_delay)));
                cx.request_paint();
            }
        }
    }
}

struct Paragraph {
    y: f32,
    layout: Arc<TextLayout>,
    links: Vec<(Rect, Rc<str>)>,
    header: Option<Header>,
}
struct Header {
    source: Rc<str>,
    language: Arc<TextLayout>,
    copy: Arc<TextLayout>,
    copied: Arc<TextLayout>,
}
struct Row {
    message: Message,
    paragraphs: Vec<Paragraph>,
    height: f32,
    bubble: Option<f32>,
}
impl Row {
    fn layout(
        message: &Message,
        source: &Source,
        fonts: &mut FontSystem,
        s: &DocumentStyle,
        width: f32,
    ) -> Self {
        let user = matches!(message, Message::User(_));
        let pad = if user { s.pad } else { 0. };
        let available = if user { width * 0.84 } else { width };
        let blocks = match (source, message) {
            (Source::Rich(b), _) => vec![b.clone()],
            (Source::Code(lang, _), Message::Assistant(code)) => vec![Block {
                text: code.clone(),
                language: Some(lang.clone()),
                ..Default::default()
            }],
            (_, Message::User(text)) => vec![Block {
                text: text.clone(),
                ..Default::default()
            }],
            (_, Message::Assistant(text)) => markdown(text, s),
        };
        let mut paragraphs = Vec::new();
        let mut height = pad;
        let mut widest = 0f32;
        for mut b in blocks {
            b.style(s);
            if !paragraphs.is_empty() {
                height += s.gap
            }
            let mut w = available - 2. * pad;
            let header = b.language.map(|lang| {
                w -= 2. * s.pad;
                let mut label =
                    |text: &str| Arc::new(fonts.layout(text, &s.caption, Default::default()));
                Header {
                    source: Rc::from(b.text.as_str()),
                    language: label(&lang),
                    copy: label("Copy"),
                    copied: label("Copied"),
                }
            });
            let font = if header.is_some() {
                &s.code
            } else if b.heading {
                &s.heading
            } else {
                &s.body
            };
            let layout = Arc::new(fonts.layout_spans(
                &b.text,
                font,
                LayoutOptions {
                    max_width: Some(w.max(s.stroke)),
                    ..Default::default()
                },
                &b.spans,
            ));
            let mut links = Vec::new();
            for (range, target) in b.links {
                let url: Rc<str> = target.into();
                for r in layout.selection_rects(range) {
                    links.push((r, url.clone()))
                }
            }
            let y = height;
            height += layout.size().height;
            if header.is_some() {
                height += s.bar + s.pad
            }
            widest = widest.max(layout.size().width);
            paragraphs.push(Paragraph {
                layout,
                y,
                links,
                header,
            });
        }
        height += pad;
        Self {
            message: message.clone(),
            paragraphs,
            height: height.max(s.gap),
            bubble: user.then_some((widest + 2. * pad).min(width)),
        }
    }

    fn draw(&self, cx: &mut PaintCx<'_>, s: &DocumentStyle, top: f32, actions: &mut Actions) {
        let view = cx.rect();
        let mut left = view.x();
        let mut width = view.width();
        if let Some(w) = self.bubble {
            left = view.max.x - w;
            cx.list().fill_rounded_rect(
                Rect::from_xywh(left, top, w, self.height),
                s.radius,
                s.bubble,
            );
            left += s.pad;
            width = w - 2. * s.pad;
        }
        for p in &self.paragraphs {
            let y = top + p.y;
            let h = p.layout.size().height
                + if p.header.is_some() {
                    s.bar + s.pad
                } else {
                    0.
                };
            let area = Rect::from_xywh(left, y, width, h);
            if !view.overlaps(area) {
                continue;
            }
            let mut origin = area.min;
            if let Some(header) = &p.header {
                let list = cx.list();
                list.fill_rounded_rect(area, s.radius, s.panel);
                let bar = Rect::from_xywh(left, y, width, s.bar);
                let button = Rect::new(
                    (bar.max.x - header.copied.size().width - 2. * s.pad).max(left),
                    y,
                    bar.max.x,
                    y + s.bar,
                );
                list.push_clip(Rect::new(left, y, button.x(), y + s.bar));
                list.text(
                    text_origin(bar, &header.language, left + s.pad),
                    &header.language,
                    s.muted,
                );
                list.pop_clip();
                if actions.hover.is_some_and(|pt| button.contains(pt)) {
                    list.fill_rounded_rect(button, s.radius, s.bubble);
                }
                let label = if actions
                    .copied
                    .as_ref()
                    .is_some_and(|(src, _)| Rc::ptr_eq(src, &header.source))
                {
                    &header.copied
                } else {
                    &header.copy
                };
                list.text(
                    text_origin(bar, label, button.center().x - label.size().width / 2.),
                    label,
                    s.ink,
                );
                if button.overlaps(view) {
                    actions
                        .hits
                        .push((button, Action::Copy(header.source.clone())))
                }
                origin = Point::new(left + s.pad, y + s.bar);
            }
            cx.list().text(origin, &p.layout, s.ink);
            for (rect, url) in &p.links {
                let r = rect.translate(Vec2::new(origin.x, origin.y));
                if !view.overlaps(r) {
                    continue;
                }
                if actions.hover.is_some_and(|pt| r.contains(pt)) {
                    cx.list().fill_rect(
                        Rect::new(r.x(), r.max.y - s.stroke, r.max.x, r.max.y),
                        s.link,
                    );
                }
                if actions.link.is_some() {
                    actions.hits.push((r, Action::Link(url.clone())));
                }
            }
        }
    }
}

struct View {
    source: Source,
    conversation: Option<(Signal<usize>, usize)>,
    rows: BTreeMap<usize, Row>,
    actions: Actions,
    first: usize,
    offset: f32,
    follow: bool,
    key: Option<(f32, DocumentStyle)>,
    /// The message of a dialog, which grows with its text.
    dialog: bool,
}
impl View {
    fn new(source: Source) -> Self {
        Self {
            conversation: None,
            follow: matches!(source, Source::History(_)),
            source,
            rows: Default::default(),
            actions: Default::default(),
            first: 0,
            offset: 0.,
            key: None,
            dialog: false,
        }
    }
    fn height(&self, cx: &mut MeasureCx<'_>, s: &DocumentStyle) -> f32 {
        let least = s.bar * 3.;
        let Source::Rich(block) = &self.source else {
            return least;
        };
        if !self.dialog {
            return least;
        }
        let padding = astra_style::CardStyle::dialog(&cx.styles()).padding;
        let width = s.dialog_width - padding.left - padding.right;
        let message = Message::Assistant(block.text.clone());
        let row = Row::layout(&message, &self.source, cx.fonts(), s, width);
        row.height.ceil().max(least)
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        let s = DocumentStyle::resolve(&cx.styles());
        if !self
            .key
            .as_ref()
            .is_some_and(|(width, theme)| *width == r.width() && *theme == s)
        {
            self.key = Some((r.width(), s.clone()));
            self.rows.clear();
        }
        if let Some((id, previous)) = &mut self.conversation {
            let current = id.get();
            if *previous != current {
                self.follow = true;
                *previous = current;
                self.actions.current = 0;
                self.actions.down = None;
            }
        }
        self.actions.hits.clear();
        cx.list().push_clip(r);
        match &self.source {
            Source::History(messages) => {
                let signal = *messages;
                signal.with(|items| self.show(items, &s, cx))
            }
            source => {
                let text = match source {
                    Source::Rich(b) => b.text.clone(),
                    Source::Markdown(t) | Source::Code(_, t) => t.get(),
                    _ => unreachable!(),
                };
                self.show(&[Message::Assistant(text)], &s, cx)
            }
        }
        if cx.shows_focus() {
            let focus = self
                .actions
                .hits
                .get(self.actions.current)
                .map_or(r, |h| h.0);
            cx.list()
                .stroke_rounded_rect(focus, s.stroke, Border::new(s.stroke, s.focus));
        }
        cx.list().pop_clip();
    }
    // Keep an item and its pixel offset as an anchor. No prefix sums or estimates
    // for unseen entries are needed, even when the width or tail changes.
    fn show(&mut self, items: &[Message], s: &DocumentStyle, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        let n = items.len();
        let history = matches!(self.source, Source::History(_));
        let gap = if history { 2. * s.gap } else { 0. };
        if self.first >= n {
            self.follow = history;
            self.first = 0;
            self.offset = 0.;
        }
        let mut height = |i: usize| {
            if self.rows.get(&i).is_none_or(|row| row.message != items[i]) {
                self.rows.insert(
                    i,
                    Row::layout(&items[i], &self.source, cx.fonts(), s, r.width()),
                );
            }
            self.rows[&i].height + gap
        };
        let (mut first, mut y) = if self.follow {
            (n, r.height())
        } else {
            (self.first, self.offset)
        };
        while first > 0 && y > 0. {
            first -= 1;
            y -= height(first);
        }
        y = y.min(0.);
        while first < n && y + height(first) <= 0. {
            y += height(first);
            first += 1;
        }
        let mut end = first;
        let mut bottom = y;
        while end < n && bottom < r.height() {
            bottom += height(end);
            end += 1;
        }
        self.follow = end == n && bottom <= r.height() + f32::EPSILON;
        if self.follow {
            y += r.height() - bottom;
            while first > 0 && y > 0. {
                first -= 1;
                y -= height(first);
            }
            y = y.min(0.);
        }
        self.first = first;
        self.offset = y;
        self.rows.retain(|&i, _| i >= first && i < end);
        for row in self.rows.values() {
            row.draw(cx, s, r.y() + y, &mut self.actions);
            y += row.height + gap;
        }
        self.actions.current = self
            .actions
            .current
            .min(self.actions.hits.len().saturating_sub(1));
    }
    /// The messages on screen, each with its text.
    fn access_items(&self, rect: Rect, s: &DocumentStyle) -> Vec<AccessItem> {
        if !matches!(self.source, Source::History(_)) {
            return Vec::new();
        }
        let mut y = rect.y() + self.offset;
        self.rows
            .values()
            .map(|row| {
                let (who, text) = match &row.message {
                    Message::User(text) => ("You", text),
                    Message::Assistant(text) => ("Reply", text),
                };
                let area = Rect::new(rect.x(), y, rect.max.x, y + row.height);
                y += row.height + 2. * s.gap;
                AccessItem {
                    role: Role::Group,
                    label: who.to_owned(),
                    value: Some(text.clone()),
                    rect: area.intersect(rect),
                    ..AccessItem::default()
                }
            })
            .collect()
    }
    fn scroll(&mut self, dy: f32) -> bool {
        if dy == 0. || (dy < 0. && self.follow) || (dy > 0. && self.first == 0 && self.offset >= 0.)
        {
            return false;
        }
        self.follow = false;
        self.offset += dy;
        true
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        let line = cx.styles().theme.metrics.control_height;
        let page = cx.rect().height();
        let a = &mut self.actions;
        match event {
            Event::PointerMove { position } => {
                if a.at(*position).is_some() {
                    cx.set_cursor(CursorIcon::Pointer);
                }
                let old = a.hover.and_then(|p| a.at(p));
                a.hover = Some(*position);
                if old != a.at(*position) {
                    cx.request_paint();
                }
                return Propagation::Continue;
            }
            Event::PointerLeave => {
                a.hover = None;
                cx.request_paint();
                return Propagation::Continue;
            }
            Event::PointerDown {
                position,
                button: PointerButton::Primary,
                ..
            } => {
                a.down = a.at(*position);
                if a.down.is_none() {
                    return Propagation::Continue;
                }
            }
            Event::PointerUp {
                position,
                button: PointerButton::Primary,
                ..
            } => {
                if let Some(hit) = a.down.take()
                    && a.at(*position).as_ref() == Some(&hit)
                {
                    a.activate(cx, hit)
                }
            }
            Event::Timer(id) if a.copied.as_ref().is_some_and(|p| p.1 == *id) => {
                a.copied = None;
            }
            Event::Scroll { delta, .. } => {
                if !self.scroll(match delta {
                    ScrollDelta::Pixels { y, .. } => *y,
                    ScrollDelta::Lines { y, .. } => y * line,
                }) {
                    return Propagation::Continue;
                }
            }
            Event::Key(k) if k.pressed => {
                use NamedKey::*;
                let astra_core::Key::Named(key) = k.key else {
                    return Propagation::Continue;
                };
                match key {
                    Home => {
                        self.follow = false;
                        self.first = 0;
                        self.offset = 0.;
                    }
                    End => self.follow = true,
                    ArrowRight if a.current + 1 < a.hits.len() => a.current += 1,
                    ArrowLeft if a.current > 0 => a.current -= 1,
                    Enter | Space if !a.hits.is_empty() => {
                        a.activate(cx, a.hits[a.current].1.clone())
                    }
                    PageUp | PageDown | ArrowUp | ArrowDown => {
                        if !self.scroll(match key {
                            PageUp => page,
                            PageDown => -page,
                            ArrowUp => line,
                            _ => -line,
                        }) {
                            return Propagation::Continue;
                        }
                    }
                    Escape => a.down = None,
                    _ => return Propagation::Continue,
                }
            }
            _ => return Propagation::Continue,
        }
        cx.request_paint();
        Propagation::Stop
    }
}

macro_rules! widget {
    ($name:ident,$role:ident,$label:literal) => {
        impl Widget for $name {
            fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
                let s = DocumentStyle::resolve(&cx.styles());
                let height = self.0.height(cx, &s);
                SizeHint::new(
                    Extent::expanding(0., s.width),
                    Extent::expanding(0., height),
                )
            }
            fn paint(&mut self, cx: &mut PaintCx<'_>) {
                self.0.paint(cx)
            }
            fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
                self.0.event(cx, event)
            }
            fn role(&self) -> Role {
                Role::$role
            }
            fn label(&self) -> Option<String> {
                Some($label.to_owned())
            }
            fn value(&self) -> Option<String> {
                Some(match &self.0.source {
                    Source::History(items) => items.with(|v| format!("{} messages", v.len())),
                    Source::Rich(b) => b.text.clone(),
                    Source::Code(_, code) | Source::Markdown(code) => code.get_untracked(),
                })
            }
            fn accepts_focus(&self) -> bool {
                true
            }
            fn access_items(&self, rect: Rect, styles: &Styles) -> Vec<AccessItem> {
                self.0.access_items(rect, &DocumentStyle::resolve(styles))
            }
        }
    };
}
widget!(MessageList, List, "Conversation");
widget!(RichText, Label, "Rich text");
widget!(MarkdownView, Group, "Markdown");
widget!(CodeBlock, Group, "Code");

#[cfg(test)]
mod tests {
    use super::*;
    use astra_core::{Key, Size};
    use astra_reactive::signal;
    use astra_ui::{Clipboard, Element, InputEvent, Ui};
    use std::time::Duration;
    fn ui(root: impl Into<Element>) -> Ui {
        let mut fonts = FontSystem::without_system_fonts();
        fonts.register_font(include_bytes!("../../../assets/fonts/NotoSans-Regular.ttf").to_vec());
        let mut ui = Ui::new(fonts, root);
        ui.set_size(Size::new(320., 200.));
        ui.frame(Duration::ZERO);
        ui
    }
    fn click(u: &mut Ui, x: f32, y: f32) {
        u.handle_input(InputEvent::PointerMove(Point::new(x, y)));
        for pressed in [true, false] {
            u.handle_input(InputEvent::PointerButton {
                button: PointerButton::Primary,
                pressed,
            });
        }
    }
    struct Clip(Signal<String>);
    impl Clipboard for Clip {
        fn text(&mut self) -> Option<String> {
            Some(self.0.get())
        }
        fn set_text(&mut self, text: &str) {
            self.0.set(text.to_owned())
        }
    }
    #[test]
    fn fenced_source_copies_exactly() {
        let mut u = ui(MarkdownView::new("~~~rust\nlet π = 3;\n~~~"));
        let clip = signal(String::new());
        u.set_clipboard(Box::new(Clip(clip)));
        click(&mut u, 292., 16.);
        assert_eq!(clip.get(), "let π = 3;\n");
        u.frame(Duration::from_secs(2));
        assert_eq!(u.frame(Duration::from_secs(3)).1.painted, 0);
    }
    #[test]
    fn links_and_reflow() {
        let target = signal(String::new());
        let mut u = ui(RichText::new("")
            .link("Astra", "demo")
            .bold(" Bold")
            .italic(" Italic")
            .on_link(move |url| target.set(url.to_owned())));
        click(&mut u, 7., 10.);
        assert_eq!(target.get(), "demo");
        for width in [0., 24., 600.] {
            u.set_size(Size::new(width, 180.));
            u.frame(Duration::ZERO);
            assert_eq!(u.frame(Duration::ZERO).1.painted, 0);
        }
    }
    #[test]
    fn windowed_history_and_streaming() {
        let history = signal(
            (0..10000)
                .map(|i| Message::Assistant(format!("Row {i}")))
                .collect(),
        );
        let mut u = ui(MessageList::new(history));
        let tail = u.frame(Duration::ZERO).0.commands().len();
        assert!((1..30).contains(&tail));
        u.set_focus(Some(u.root()));
        let jump = |u: &mut Ui, k| {
            u.handle_input(InputEvent::Key {
                key: Key::Named(k),
                pressed: true,
                repeat: false,
                text: None,
            })
        };
        jump(&mut u, NamedKey::Home);
        let head = u.frame(Duration::ZERO).0.commands().len();
        history.update(|v| v.push(Message::Assistant("long ".repeat(500))));
        assert_eq!(u.frame(Duration::ZERO).0.commands().len(), head);
        jump(&mut u, NamedKey::End);
        assert!(u.frame(Duration::ZERO).0.commands().len() < head);
        history.set(Vec::new());
        u.frame(Duration::ZERO);
        assert_eq!(u.frame(Duration::ZERO).1.painted, 0);
    }
}
