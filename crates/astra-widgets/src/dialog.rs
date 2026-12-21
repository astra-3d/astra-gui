//! Modal layers, with focus return and layer-owned draft state.
use crate::{Button, ComboBox, Flex, RichText, Section, TextCache, TextField, common::text_origin};
use astra_core::{NamedKey, PointerButton, Rect, ScrollDelta};
use astra_layout::{Align, Extent, SizeHint};
use astra_reactive::{Scope, Signal, signal};
use astra_style::{DocumentStyle, PopupStyle, Styles};
use astra_ui::{
    AccessItem, AccessState, ArrangeCx, Element, Event, EventCx, MeasureCx, PaintCx, Propagation,
    Role, Widget, WidgetId,
};
use std::rc::Rc;

enum Surface {
    Dialog(Option<Rc<dyn Fn()>>, crate::Prop<bool>),
    Palette,
    Settings,
}

struct Modal {
    owner: WidgetId,
    scope: Scope,
    title: String,
    surface: Surface,
    area: Rect,
}
impl Drop for Modal {
    fn drop(&mut self) {
        self.scope.dispose()
    }
}
pub(crate) fn dismiss(cx: &mut EventCx<'_>, owner: WidgetId) {
    cx.close_own_layer();
    cx.set_focus(Some(owner));
}
impl Widget for Modal {
    fn mounted(&mut self, cx: &mut EventCx<'_>) {
        cx.request_focus()
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        let styles = cx.styles();
        let (width, height) = match self.surface {
            Surface::Settings => {
                let s = astra_style::SettingsStyle::resolve(&styles);
                let margin = s.gap.min(r.width() / 16.);
                (
                    (r.width() - margin * 2.).min(s.width),
                    (r.height() * s.height_fraction).round(),
                )
            }
            _ => {
                let s = DocumentStyle::resolve(&styles);
                let width = if matches!(self.surface, Surface::Palette) {
                    s.width * 0.75
                } else {
                    s.dialog_width
                };
                (
                    width.min(r.width()),
                    cx.child_hints()[0].height.preferred.min(r.height()),
                )
            }
        };
        self.area = Rect::from_xywh(
            (r.center().x - width / 2.).round(),
            (r.center().y - height / 2.).round(),
            width,
            height,
        );
        cx.place_child(0, self.area);
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        let scrim = match self.surface {
            Surface::Settings => astra_style::SettingsStyle::resolve(&cx.styles()).scrim,
            _ => DocumentStyle::resolve(&cx.styles()).scrim,
        };
        cx.list().fill_rect(r, scrim);
    }
    fn event(&mut self, cx: &mut EventCx<'_>, e: &Event) -> Propagation {
        match e {
            Event::PointerDown { position, .. } if !self.area.contains(*position) => {
                dismiss(cx, self.owner)
            }
            Event::Key(k) if k.pressed && k.key.is(NamedKey::Escape) => dismiss(cx, self.owner),
            Event::Key(k) if k.pressed && k.key.is(NamedKey::Enter) => {
                if let Surface::Dialog(action, enabled) = &self.surface
                    && enabled.get_untracked()
                {
                    if let Some(action) = action {
                        action();
                    }
                    dismiss(cx, self.owner);
                }
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }
    fn role(&self) -> Role {
        Role::Dialog
    }
    fn label(&self) -> Option<String> {
        Some(self.title.clone())
    }
}

/// Ready-made modal dialogs. Escape or an outside press dismisses the layer.
/// Input and choice values are committed on confirmation only.
pub struct Dialog;
impl Dialog {
    fn show(
        cx: &mut EventCx<'_>,
        title: &str,
        content: Element,
        scope: Scope,
        accept: Option<Rc<dyn Fn()>>,
    ) {
        Self::show_if(cx, title, content, scope, accept, true.into())
    }
    fn show_if(
        cx: &mut EventCx<'_>,
        title: &str,
        content: Element,
        scope: Scope,
        accept: Option<Rc<dyn Fn()>>,
        enabled: crate::Prop<bool>,
    ) {
        let owner = cx.id();
        let mut buttons = vec![];
        if accept.is_some() {
            buttons.push(
                Button::with_context("Cancel", move |cx| dismiss(cx, owner))
                    .dialog_action()
                    .into(),
            );
        }
        let action = accept.clone();
        let valid = enabled.clone();
        let disabled = scope.run(|| astra_reactive::memo(move || !valid.get()));
        buttons.push(
            Button::with_context("OK", move |cx| {
                if let Some(action) = &action {
                    action();
                }
                dismiss(cx, owner)
            })
            .primary()
            .disabled(disabled)
            .dialog_action()
            .into(),
        );
        let panel = Section::dialog(title).with([
            content,
            Flex::row()
                .spacing(cx.styles().theme.metrics.spacing)
                .main_align(Align::End)
                .with(buttons),
        ]);
        cx.open_layer(
            Element::new(Modal {
                owner,
                scope,
                title: title.into(),
                surface: Surface::Dialog(accept, enabled),
                area: Rect::ZERO,
            })
            .child(panel),
        );
    }
    /// A title and wrapping message.
    pub fn message(cx: &mut EventCx<'_>, title: &str, text: &str) {
        Self::show(
            cx,
            title,
            RichText::new(text).dialog().into(),
            Scope::new(),
            None,
        )
    }
    /// An error message.
    pub fn error(cx: &mut EventCx<'_>, message: &str) {
        Self::message(cx, "Error", message)
    }
    /// Application name and details.
    pub fn about(cx: &mut EventCx<'_>, name: &str, details: &str) {
        Self::message(cx, &format!("About {name}"), details)
    }
    pub(crate) fn hex(
        cx: &mut EventCx<'_>,
        initial: String,
        accept: impl Fn(astra_core::Color) + 'static,
    ) {
        let scope = Scope::new();
        let draft = scope.run(|| signal(initial));
        let color = scope.run(|| {
            astra_reactive::memo(move || draft.with(|s| astra_core::Color::parse_hex(s.trim())))
        });
        let valid = scope.run(|| astra_reactive::memo(move || color.get().is_some()));
        let content = Flex::column()
            .spacing(cx.styles().theme.metrics.row_spacing)
            .with([
                TextField::new(draft).autofocus().into(),
                crate::Label::new("#RGB, #RRGGBB or #RRGGBBAA")
                    .role(astra_style::TextRole::Muted)
                    .into(),
            ]);
        Self::show_if(
            cx,
            "Hex color",
            content,
            scope,
            Some(Rc::new(move || {
                if let Some(c) = color.get_untracked() {
                    accept(c);
                }
            })),
            valid.into(),
        );
    }
    /// Edit a colour in a private draft. Cancel or Escape leaves the source untouched.
    pub fn color(
        cx: &mut EventCx<'_>,
        title: &str,
        initial: astra_core::Color,
        accept: impl Fn(astra_core::Color) + 'static,
    ) {
        let scope = Scope::new();
        let draft = scope.run(|| signal(initial));
        Self::show(
            cx,
            title,
            crate::ColorPicker::new("Color", draft).into(),
            scope,
            Some(Rc::new(move || accept(draft.get_untracked()))),
        );
    }
    /// Edit a private draft and write back when confirmed.
    pub fn input(cx: &mut EventCx<'_>, title: &str, value: Signal<String>) {
        Self::prompt(cx, title, value.get_untracked(), move |text| {
            value.set(text)
        });
    }
    /// Collect text, notifying the application only when the user confirms.
    pub fn prompt(
        cx: &mut EventCx<'_>,
        title: &str,
        initial: String,
        accept: impl Fn(String) + 'static,
    ) {
        let scope = Scope::new();
        let draft = scope.run(|| signal(initial));
        Self::show(
            cx,
            title,
            TextField::new(draft).autofocus().into(),
            scope,
            Some(Rc::new(move || accept(draft.get_untracked()))),
        )
    }
    /// Choose a single index. No dialog opens for an empty list.
    pub fn choice(cx: &mut EventCx<'_>, title: &str, options: Vec<String>, value: Signal<usize>) {
        if options.is_empty() {
            return;
        }
        let scope = Scope::new();
        let index = scope.run(|| signal(value.get_untracked().min(options.len() - 1)));
        Self::show(
            cx,
            title,
            ComboBox::new(options, index).into(),
            scope,
            Some(Rc::new(move || value.set(index.get_untracked()))),
        )
    }
    pub(crate) fn settings_sheet(cx: &mut EventCx<'_>, scope: Scope, content: Element) {
        let modal = Modal {
            owner: cx.id(),
            scope,
            title: "Settings".into(),
            surface: Surface::Settings,
            area: Rect::ZERO,
        };
        cx.open_layer(Element::new(modal).child(content));
    }

    /// A compact panel for live settings. For a searchable sidebar see [crate::SettingsDialog].
    pub fn settings(cx: &mut EventCx<'_>, content: impl Into<Element>) {
        Self::show(cx, "Settings", content.into(), Scope::new(), None)
    }
}

enum ResultRow {
    Item(usize),
    Folder(String, usize),
}
#[derive(Default)]
struct Trail {
    path: Vec<String>,
    crumbs: Vec<(Rect, TextCache)>,
    footer: TextCache,
    pressed: Option<usize>,
}

/// Search category and title by ordered, case-insensitive subsequence.
/// Contiguous matches rank ahead of widely separated ones.
pub struct SearchPalette {
    owner: WidgetId,
    items: Vec<(String, String)>,
    query: Signal<String>,
    last: Option<String>,
    results: Vec<ResultRow>,
    tree: Option<Trail>,
    current: usize,
    caches: Vec<(TextCache, TextCache)>,
    first: usize,
    on_pick: Box<dyn Fn(usize)>,
    down: Option<usize>,
}
impl SearchPalette {
    /// Open a searchable list of (category, title) pairs. The callback receives
    /// the original index, independent of filtering and ranking.
    pub fn open(
        cx: &mut EventCx<'_>,
        items: Vec<(String, String)>,
        on_pick: impl Fn(usize) + 'static,
    ) {
        Self::open_titled(cx, "Search", items, on_pick);
    }
    /// Name the action performed when a result is chosen.
    pub fn open_titled(
        cx: &mut EventCx<'_>,
        title: &str,
        items: Vec<(String, String)>,
        on_pick: impl Fn(usize) + 'static,
    ) {
        Self::show(cx, title, items, on_pick, false);
    }
    /// Browse slash-separated categories, or search the full list from any depth.
    /// Choosing a leaf reports its index in the original list.
    pub fn open_tree(
        cx: &mut EventCx<'_>,
        title: &str,
        items: Vec<(String, String)>,
        on_pick: impl Fn(usize) + 'static,
    ) {
        Self::show(cx, title, items, on_pick, true);
    }
    fn show(
        cx: &mut EventCx<'_>,
        title: &str,
        items: Vec<(String, String)>,
        on_pick: impl Fn(usize) + 'static,
        tree: bool,
    ) {
        let scope = Scope::new();
        let query = scope.run(|| signal(String::new()));
        let field = TextField::new(query).placeholder("Search…").autofocus();
        let field = if tree { field.menu_filter() } else { field };
        let owner = cx.id();
        let search = Element::new(Self {
            owner,
            items,
            query,
            last: None,
            results: vec![],
            tree: tree.then(Trail::default),
            current: 0,
            caches: vec![],
            first: 0,
            on_pick: Box::new(on_pick),
            down: None,
        })
        .child(field);
        let modal = Modal {
            owner,
            scope,
            title: title.into(),
            surface: Surface::Palette,
            area: Rect::ZERO,
        };
        // The reference's cards are outlines; over other content they need a surface.
        let card = match cx.styles().theme.look {
            astra_style::Look::Reference => Section::dialog(title),
            astra_style::Look::Astra | astra_style::Look::Editor => Section::new(title.to_owned()),
        };
        cx.open_layer(Element::new(modal).child(card.with([search])));
    }
    fn filter(&mut self) {
        let query = self.query.get().to_lowercase();
        if self.last.as_ref() == Some(&query) {
            return;
        }
        self.first = 0;
        self.current = 0;
        self.down = None;
        self.last = Some(query.clone());
        if let Some(tree) = &mut self.tree {
            tree.pressed = None;
            if query.is_empty() {
                self.results.clear();
                let mut folders = std::collections::HashMap::new();
                for (i, (category, _)) in self.items.iter().enumerate() {
                    let mut path = category.split('/').filter(|s| !s.is_empty());
                    if !tree
                        .path
                        .iter()
                        .all(|segment| path.next() == Some(segment.as_str()))
                    {
                        continue;
                    }
                    if let Some(folder) = path.next() {
                        let index = *folders.entry(folder).or_insert_with(|| {
                            self.results.push(ResultRow::Folder(folder.into(), 0));
                            self.results.len() - 1
                        });
                        if let ResultRow::Folder(_, count) = &mut self.results[index] {
                            *count += 1;
                        }
                    } else {
                        self.results.push(ResultRow::Item(i));
                    }
                }
                return;
            }
        }
        let mut ranked: Vec<_> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, (category, title))| {
                let name = format!("{category} {title}").to_lowercase();
                let mut it = name.chars().enumerate();
                let mut gap = 0;
                let mut prev = None;
                for c in query.chars().filter(|c| !c.is_whitespace()) {
                    let (j, _) = it.find(|(_, v)| *v == c)?;
                    if let Some(p) = prev {
                        gap += j - p - 1
                    }
                    prev = Some(j);
                }
                Some((gap, i))
            })
            .collect();
        ranked.sort_unstable();
        self.results = ranked.into_iter().map(|r| ResultRow::Item(r.1)).collect();
    }
    fn choose(&mut self, cx: &mut EventCx<'_>) {
        match self.results.get(self.current) {
            Some(ResultRow::Item(i)) => {
                dismiss(cx, self.owner);
                (self.on_pick)(*i);
            }
            Some(ResultRow::Folder(name, _)) => {
                if let Some(tree) = &mut self.tree {
                    tree.path.push(name.clone());
                    cx.request_layout();
                    self.last = None;
                    self.filter();
                }
            }
            None => {}
        }
    }
    fn up(&mut self, depth: usize) {
        if let Some(tree) = &mut self.tree {
            let prev = tree.path.get(depth).cloned();
            tree.path.truncate(depth);
            self.last = None;
            self.filter();
            if let Some(i) = self
                .results
                .iter()
                .position(|r| matches!(r,ResultRow::Folder(name,_) if Some(name)==prev.as_ref()))
            {
                self.current = i;
            }
        }
    }
    fn list_rect(&self, mut r: Rect, h: f32, s: &PopupStyle) -> Rect {
        r.min.y += h + s.padding;
        if self.tree.is_some() && r.height() >= 3. * s.item_height {
            r.min.y += s.item_height;
            r.max.y -= s.item_height;
        }
        r
    }
}
impl Widget for SearchPalette {
    fn role(&self) -> Role {
        Role::List
    }
    fn access_items(&self, rect: Rect, styles: &Styles) -> Vec<AccessItem> {
        let s = PopupStyle::resolve(styles);
        let list = self.list_rect(rect, styles.theme.metrics.control_height, &s);
        let count = ((list.height() / s.item_height) as usize).max(1);
        let rows = self.results.iter().enumerate().skip(self.first).take(count);
        rows.map(|(i, row)| {
            let (label, value) = match row {
                ResultRow::Item(item) => {
                    let (category, title) = &self.items[*item];
                    (title.clone(), category.clone())
                }
                ResultRow::Folder(name, n) => (name.clone(), format!("Folder, {n} items")),
            };
            AccessItem {
                role: Role::ListItem,
                label,
                value: (!value.is_empty()).then_some(value),
                state: AccessState {
                    selected: Some(i == self.current),
                    ..AccessState::default()
                },
                rect: Rect::from_xywh(
                    list.x(),
                    list.y() + (i - self.first) as f32 * s.item_height,
                    list.width(),
                    s.item_height,
                ),
                active: false,
            }
        })
        .collect()
    }
    fn label(&self) -> Option<String> {
        Some("Search results".into())
    }
    fn value(&self) -> Option<String> {
        self.results.get(self.current).map(|row| match row {
            ResultRow::Item(i) => self.items[*i].1.clone(),
            ResultRow::Folder(name, _) => name.clone(),
        })
    }
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let h = cx.styles().theme.metrics.control_height;
        let s = PopupStyle::resolve(&cx.styles());
        let height = if self.tree.is_some() {
            self.filter();
            let rows = self.results.len().clamp(3, 7).min(self.items.len().max(1));
            h + s.padding + s.item_height * (rows + 2) as f32
        } else {
            h * (self.items.len().clamp(1, 7) + 2) as f32
        };
        SizeHint::new(
            Extent::expanding(0., cx.child_hints()[0].width.preferred),
            Extent::expanding(0., height),
        )
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let mut r = cx.rect();
        r.max.y = r.y() + cx.styles().theme.metrics.control_height;
        cx.place_child(0, r);
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        self.filter();
        let s = PopupStyle::resolve(&cx.styles());
        let r = cx.rect();
        let list = self.list_rect(r, cx.styles().theme.metrics.control_height, &s);
        let start = list.y();
        let count = ((list.height() / s.item_height) as usize).max(1);
        let styles = cx.styles();
        let caption = &styles.theme.typography.caption;
        let muted = styles.theme.anchors.text_muted;
        if let Some(tree) = &mut self.tree {
            tree.crumbs
                .resize_with(tree.path.len() + 1, Default::default);
            let searching = self.last.as_deref() != Some("");
            let mut x = r.x() + s.item_inset;
            for (i, (area, cache)) in tree.crumbs.iter_mut().enumerate() {
                *area = Rect::ZERO;
                if list.max.y == r.max.y || (searching && i > 0) || x >= r.max.x {
                    continue;
                }
                let name = if searching {
                    "Search results"
                } else if i == 0 {
                    "All"
                } else {
                    &tree.path[i - 1]
                };
                let label = cache.get_elided(
                    cx.fonts(),
                    name,
                    caption,
                    (r.max.x - x - s.item_inset).max(0.),
                );
                let row =
                    Rect::from_xywh(x, start - s.item_height, label.size().width, s.item_height);
                let active = i == tree.path.len() || searching;
                cx.list().text(
                    text_origin(row, &label, x),
                    &label,
                    if active {
                        s.text_color
                    } else {
                        styles.theme.anchors.accent
                    },
                );
                x = row.max.x + s.padding;
                if !active {
                    *area = row.inflate(s.padding, 0.);
                    let icon = Rect::from_xywh(
                        x,
                        row.center().y - caption.size / 2.,
                        caption.size,
                        caption.size,
                    );
                    crate::Icon::CHEVRON_RIGHT.paint(cx.list(), icon, muted);
                    x = icon.max.x + s.padding;
                }
            }
            if list.max.y < r.max.y {
                let row = Rect::from_xywh(r.x(), list.max.y, r.width(), s.item_height);
                let hint = if tree.path.is_empty() || searching {
                    "Esc close"
                } else {
                    "Left back"
                };
                let text = format!(
                    "{} {}    ·    Up/Down move    ·    Enter select    ·    {hint}",
                    self.results.len(),
                    if self.results.len() == 1 {
                        "result"
                    } else {
                        "results"
                    }
                );
                let label = tree.footer.get_elided(
                    cx.fonts(),
                    &text,
                    caption,
                    (r.width() - 2. * s.item_inset).max(0.),
                );
                cx.list().text(
                    text_origin(row, &label, r.x() + s.item_inset),
                    &label,
                    muted,
                );
            }
        }
        self.first = self
            .first
            .min(self.current)
            .max((self.current + 1).saturating_sub(count));
        self.caches.resize_with(count, Default::default);
        cx.list().push_clip(list);
        for (row, (left, right)) in self.caches.iter_mut().enumerate() {
            let idx = row + self.first;
            let area = Rect::from_xywh(
                r.x(),
                start + row as f32 * s.item_height,
                r.width(),
                s.item_height,
            );
            let Some(result) = self.results.get(idx) else {
                if row == 0 {
                    let l = left.get(cx.fonts(), "No results", &s.text);
                    cx.list().text(
                        text_origin(area, &l, r.x() + s.item_inset),
                        &l,
                        s.text_color,
                    );
                }
                break;
            };
            let count;
            let (category, title) = match result {
                ResultRow::Item(i) => (&self.items[*i].0, &self.items[*i].1),
                ResultRow::Folder(name, n) => {
                    count = n.to_string();
                    (&count, name)
                }
            };
            let color = if idx == self.current {
                cx.list()
                    .fill_rounded_rect(area, s.item_radius, s.item_highlight);
                s.highlight_text
            } else {
                s.text_color
            };
            let mut x = r.x() + s.item_inset;
            let mut end = r.max.x - s.item_inset;
            if matches!(result, ResultRow::Folder(..)) {
                let y = area.center().y - s.text.size * 0.5;
                crate::Icon::FOLDER.paint(
                    cx.list(),
                    Rect::from_xywh(x, y, s.text.size, s.text.size),
                    color,
                );
                x += s.text.size + s.item_inset;
                end -= s.text.size;
                crate::Icon::CHEVRON_RIGHT.paint(
                    cx.list(),
                    Rect::from_xywh(end, y, s.text.size, s.text.size),
                    color,
                );
                end -= s.padding;
            }
            let label = left.get_elided(
                cx.fonts(),
                title,
                &s.text,
                ((end - x) * 0.65 - s.padding).max(0.),
            );
            let note = right.get_elided(
                cx.fonts(),
                category,
                if self.tree.is_some() {
                    caption
                } else {
                    &s.text
                },
                ((end - x) * 0.35).max(0.),
            );
            cx.list().text(text_origin(area, &label, x), &label, color);
            cx.list().text(
                text_origin(area, &note, end - note.size().width),
                &note,
                muted,
            );
        }
        cx.list().pop_clip();
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        self.filter();
        let last = self.results.len().saturating_sub(1);
        let s = PopupStyle::resolve(&cx.styles());
        let r = cx.rect();
        let list = self.list_rect(r, cx.styles().theme.metrics.control_height, &s);
        let start = list.y();
        let crumb = event.position().and_then(|p| {
            self.tree
                .as_ref()?
                .crumbs
                .iter()
                .position(|(area, _)| area.contains(p))
        });
        let hit = event.position().and_then(|p| {
            let index = self.first + ((p.y - start) / s.item_height) as usize;
            (list.contains(p)
                && index < self.results.len()
                && index - self.first < ((list.height() / s.item_height) as usize).max(1))
            .then_some(index)
        });
        match event {
            Event::Key(k)
                if k.pressed
                    && self.last.as_deref() == Some("")
                    && self.tree.as_ref().is_some_and(|t| !t.path.is_empty())
                    && (k.key.is(NamedKey::ArrowLeft)
                        || k.key.is(NamedKey::Backspace)
                        || k.key.is(NamedKey::Escape)) =>
            {
                if let Some(tree) = &self.tree {
                    self.up(tree.path.len() - 1);
                    cx.request_layout();
                }
            }
            Event::Key(k)
                if k.pressed
                    && (k.key.is(NamedKey::Enter)
                        || (k.key.is(NamedKey::ArrowRight)
                            && matches!(
                                self.results.get(self.current),
                                Some(ResultRow::Folder(..))
                            ))) =>
            {
                self.choose(cx)
            }
            Event::Key(k) if k.pressed && k.key.is(NamedKey::ArrowUp) => {
                self.current = self.current.saturating_sub(1)
            }
            Event::Key(k) if k.pressed && k.key.is(NamedKey::ArrowDown) => {
                self.current = (self.current + 1).min(last)
            }
            Event::Scroll { delta, .. } => {
                let lines = match delta {
                    ScrollDelta::Lines { y, .. } => *y,
                    ScrollDelta::Pixels { y, .. } => y / s.item_height,
                };
                self.current = self
                    .current
                    .saturating_add_signed((-lines.signum() * lines.abs().ceil()) as isize)
                    .min(last);
            }
            Event::PointerMove { .. } if hit.is_some() => self.current = hit.unwrap_or_default(),
            Event::PointerDown {
                button: PointerButton::Primary,
                ..
            } => {
                self.down = hit;
                if let Some(tree) = &mut self.tree {
                    tree.pressed = crumb;
                }
            }
            Event::PointerUp {
                button: PointerButton::Primary,
                ..
            } => {
                if let Some(depth) = self.tree.as_mut().and_then(|t| t.pressed.take())
                    && Some(depth) == crumb
                {
                    self.up(depth);
                    cx.request_layout();
                } else if let Some(index) = self.down.take()
                    && Some(index) == hit
                {
                    self.current = index;
                    self.choose(cx);
                }
            }
            _ => return Propagation::Continue,
        }
        cx.request_paint();
        Propagation::Stop
    }
}
