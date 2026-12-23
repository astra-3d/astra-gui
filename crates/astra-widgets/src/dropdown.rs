//! Anchored dropdowns. All menu levels share a layer so pointer capture, focus
//! restoration and the search field belong to a single interaction.
use crate::{Icon, TextCache, TextField, common::text_origin, icon::icon_area};
use astra_core::{Color, CursorIcon, NamedKey, Point, PointerButton, Rect, ScrollDelta, Vec2};
use astra_reactive::{Scope, Signal, signal};
use astra_render::{Border, BoxShadow, DisplayList};
use astra_style::{DropdownStyle, Styles, TextRole};
use astra_ui::{
    AccessItem, AccessState, ArrangeCx, Element, Event, EventCx, PaintCx, Propagation, Role,
    TimerId, Tween, Widget, WidgetId,
};

use astra_text::TextLayout;
use std::ops::Range;

type Picture = Box<dyn FnMut(&mut PaintCx<'_>, Rect, Color)>;
type Pick = Box<dyn FnMut(&mut EventCx<'_>)>;

/// One command, submenu, heading or separator in a [Dropdown].
pub struct MenuEntry {
    title: String,
    detail: String,
    shortcut: String,
    icon: Option<Icon>,
    picture: Option<(Option<Color>, Picture)>,
    tint: Option<Color>,
    selected: bool,
    disabled: bool,
    action: Option<Pick>,
    children: Vec<Self>,
    cache: TextCache,
    secondary: TextCache,
    keys: TextCache,
}
impl MenuEntry {
    /// A non-interactive group label.
    pub fn heading(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            detail: String::new(),
            shortcut: String::new(),
            icon: None,
            picture: None,
            tint: None,
            selected: false,
            disabled: false,
            action: None,
            children: vec![],
            cache: Default::default(),
            secondary: Default::default(),
            keys: Default::default(),
        }
    }
    /// A horizontal divider between groups.
    #[must_use]
    pub fn separator() -> Self {
        Self::heading("")
    }
    /// A command, optionally with an icon. The callback can open another layer.
    pub fn item(
        title: impl Into<String>,
        icon: impl Into<Option<Icon>>,
        pick: impl FnMut(&mut EventCx<'_>) + 'static,
    ) -> Self {
        Self {
            action: Some(Box::new(pick)),
            icon: icon.into(),
            ..Self::heading(title)
        }
    }
    /// A command that opens another column on hover or Right.
    pub fn submenu(
        title: impl Into<String>,
        icon: impl Into<Option<Icon>>,
        children: Vec<Self>,
    ) -> Self {
        Self {
            children,
            icon: icon.into(),
            ..Self::heading(title)
        }
    }
    /// Show a checkmark next to the label.
    #[must_use]
    pub fn selected(mut self, on: bool) -> Self {
        self.selected = on;
        self
    }
    /// Keep the command visible but skip it during navigation and activation.
    #[must_use]
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
    /// Add a second line of explanatory text.
    #[must_use]
    pub fn detail(mut self, text: impl Into<String>) -> Self {
        self.detail = text.into();
        self
    }
    /// Show the keys that run the command at its right. The application handles them.
    #[must_use]
    pub fn shortcut(mut self, keys: impl Into<String>) -> Self {
        self.shortcut = keys.into();
        self
    }
    /// Draw something else in the place of the icon, such as a glyph of an icon font. It gets a
    /// square and the ink: `color`, or that of the label, or a faint one while disabled.
    #[must_use]
    pub fn picture(
        mut self,
        color: Option<Color>,
        draw: impl FnMut(&mut PaintCx<'_>, Rect, Color) + 'static,
    ) -> Self {
        self.picture = Some((color, Box::new(draw)));
        self
    }
    fn has_picture(&self) -> bool {
        self.icon.is_some() || self.picture.is_some()
    }
    /// Colour the icon and the label, for example by category.
    #[must_use]
    pub fn tint(mut self, color: Color) -> Self {
        self.tint = Some(color);
        self
    }
    fn heading_only(&self) -> bool {
        self.action.is_none() && self.children.is_empty()
    }
    fn enabled(&self) -> bool {
        !self.heading_only() && !self.disabled
    }
    fn height(&self, s: &DropdownStyle) -> f32 {
        if self.title.is_empty() && self.heading_only() {
            2. * s.popup.padding
        } else if self.detail.is_empty() {
            s.popup.item_height
        } else {
            s.detail_height
        }
    }
}

/// An anchored popup. Build the entries when opening it to reflect current state.
pub struct Dropdown {
    entries: Vec<MenuEntry>,
    width: Option<f32>,
    search: Option<(String, String)>,
    open: Option<Signal<bool>>,
    centered: bool,
}
impl Dropdown {
    /// Build a dropdown with the supplied top-level entries.
    #[must_use]
    pub fn new(entries: Vec<MenuEntry>) -> Self {
        Self {
            entries,
            width: None,
            search: None,
            open: None,
            centered: false,
        }
    }
    /// Centre it on its anchor, instead of starting where the anchor does.
    #[must_use]
    pub fn centered(mut self) -> Self {
        self.centered = true;
        self
    }
    /// Preferred width in logical pixels, limited to the window.
    #[must_use]
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }
    /// Show a filter for the main list's command labels and descriptions.
    #[must_use]
    pub fn searchable(mut self, placeholder: impl Into<String>, empty: impl Into<String>) -> Self {
        self.search = Some((placeholder.into(), empty.into()));
        self
    }
    /// Set this signal for the lifetime of the popup, for example to style its opener.
    #[must_use]
    pub fn open_signal(mut self, open: Signal<bool>) -> Self {
        self.open = Some(open);
        self
    }
    /// Anchor to the calling control.
    pub fn open(self, cx: &mut EventCx<'_>) {
        self.open_at(cx, cx.rect())
    }
    /// Anchor to a rectangle in window coordinates.
    pub fn open_at(self, cx: &mut EventCx<'_>, anchor: Rect) {
        if self.entries.is_empty() {
            return;
        }
        let styles = cx.styles();
        let style = DropdownStyle::resolve(&styles);
        let mut animation = Tween::new(0.);
        animation.set_target(
            1.,
            cx.elapsed(),
            styles.theme.motion.fast,
            styles.theme.motion.easing,
        );
        let query = self.search.as_ref().map(|_| {
            let scope = Scope::new();
            (scope, scope.run(|| signal(String::new())))
        });
        let root = Column::new(&self.entries, &style, "");
        let mut layer = Element::new(Layer {
            entries: self.entries,
            columns: vec![root],
            owner: cx.id(),
            open: self.open,
            centered: self.centered,
            anchor,
            width: self.width,
            query,
            filter: String::new(),
            empty: self
                .search
                .as_ref()
                .map_or_else(String::new, |(_, s)| s.clone()),
            empty_cache: Default::default(),
            pointer: None,
            down: None,
            delayed: None,
            animation,
        });
        if let (Some((_, value)), Some((hint, _))) = (query, self.search) {
            layer = layer.child(
                TextField::new(value)
                    .text_role(TextRole::Small)
                    .placeholder(hint)
                    .frameless()
                    .menu_filter()
                    .autofocus(),
            );
        }
        if let Some(open) = self.open {
            open.set(true);
        }
        cx.open_layer(layer);
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Hit {
    depth: usize,
    index: usize,
}
struct Row {
    index: usize,
    top: f32,
    height: f32,
    enabled: bool,
}
struct Column {
    rows: Vec<Row>,
    area: Rect,
    clip: Rect,
    active: Option<usize>,
    offset: f32,
    height: f32,
}
impl Column {
    fn new(entries: &[MenuEntry], style: &DropdownStyle, filter: &str) -> Self {
        let mut rows = Vec::with_capacity(entries.len());
        let mut height = 0.;
        for (index, e) in entries.iter().enumerate() {
            if !filter.is_empty()
                && (e.heading_only()
                    || !(e.title.to_lowercase().contains(filter)
                        || e.detail.to_lowercase().contains(filter)))
            {
                continue;
            }
            let h = e.height(style);
            rows.push(Row {
                index,
                top: height,
                height: h,
                enabled: e.enabled(),
            });
            height += h;
        }
        Self {
            rows,
            area: Rect::ZERO,
            clip: Rect::ZERO,
            active: None,
            offset: 0.,
            height,
        }
    }
    fn first(&self) -> Option<usize> {
        self.rows.iter().find(|r| r.enabled).map(|r| r.index)
    }
    fn select(&mut self, key: NamedKey) {
        let forward = matches!(key, NamedKey::ArrowDown | NamedKey::Home);
        let edge = matches!(key, NamedKey::Home | NamedKey::End);
        let candidates = || self.rows.iter().filter(|r| r.enabled);
        let current = self.active.filter(|_| !edge);
        let next = if forward {
            candidates()
                .find(|r| current.is_none_or(|i| r.index > i))
                .or_else(|| candidates().next())
        } else {
            candidates()
                .rev()
                .find(|r| current.is_none_or(|i| r.index < i))
                .or_else(|| candidates().next_back())
        };
        self.active = next.map(|r| r.index);
        self.reveal();
    }
    fn reveal(&mut self) {
        if let Some(row) = self.rows.iter().find(|r| Some(r.index) == self.active) {
            self.offset = self
                .offset
                .max(row.top + row.height - self.clip.height())
                .min(row.top);
        }
    }
    fn position(&mut self, area: Rect, head: f32, pad: f32) {
        self.area = area;
        self.clip = Rect::new(
            area.x() + pad,
            area.y() + head,
            area.max.x - pad,
            area.max.y - pad,
        );
        self.offset = self.offset.min(self.max_offset());
    }
    fn max_offset(&self) -> f32 {
        (self.height - self.clip.height()).max(0.)
    }
    fn hit(&self, p: Point) -> Option<usize> {
        if !self.clip.contains(p) {
            return None;
        }
        let y = p.y - self.clip.y() + self.offset;
        self.rows
            .get(self.rows.partition_point(|r| r.top + r.height <= y))
            .filter(|r| r.enabled)
            .map(|r| r.index)
    }
    fn row_y(&self, index: usize) -> f32 {
        self.clip.y() - self.offset
            + self
                .rows
                .iter()
                .find(|r| r.index == index)
                .map_or(0., |r| r.top)
    }
}

struct Layer {
    owner: WidgetId,
    open: Option<Signal<bool>>,
    centered: bool,
    anchor: Rect,
    width: Option<f32>,
    entries: Vec<MenuEntry>,
    columns: Vec<Column>,
    query: Option<(Scope, Signal<String>)>,
    filter: String,
    empty: String,
    empty_cache: TextCache,
    pointer: Option<Point>,
    down: Option<Hit>,
    delayed: Option<(TimerId, Hit)>,
    animation: Tween,
}
impl Drop for Layer {
    fn drop(&mut self) {
        if let Some((scope, _)) = self.query.take() {
            scope.dispose()
        }
        if let Some(open) = self.open
            && open.is_alive()
        {
            open.set_if_changed(false)
        }
    }
}

pub(crate) fn panel(list: &mut DisplayList, r: Rect, s: &DropdownStyle) {
    let p = &s.popup;
    list.box_shadow(
        r,
        p.radius,
        BoxShadow {
            offset: Vec2::new(0., p.shadow_offset),
            blur: p.shadow_blur,
            spread: 0.,
            color: p.shadow,
        },
    );
    list.rounded_rect(
        r,
        p.radius,
        p.background,
        Some(Border::new(p.border_width, p.border)),
    );
}
/// Where `wanted`, in small letters, is in `text`, whatever the size of its letters.
#[must_use]
pub fn find_text(text: &str, wanted: &str) -> Vec<Range<usize>> {
    let mut found: Vec<Range<usize>> = vec![];
    if wanted.is_empty() {
        return found;
    }
    for (start, _) in text.char_indices() {
        if found.last().is_some_and(|r| start < r.end) {
            continue;
        }
        let mut left = wanted.chars();
        for (at, c) in text[start..].char_indices() {
            if !c.to_lowercase().all(|c| left.next() == Some(c)) {
                break;
            }
            if left.as_str().is_empty() {
                found.push(start..start + at + c.len_utf8());
                break;
            }
        }
    }
    found
}
/// Marks what a search has found in a line of text. Draw it before the text itself. `wanted`
/// is in small letters, and `layout` shows `text` from `origin` on.
pub fn mark_found(
    list: &mut DisplayList,
    layout: &TextLayout,
    origin: Point,
    text: &str,
    wanted: &str,
    color: Color,
) {
    for range in find_text(text, wanted) {
        for r in layout.selection_rects(range) {
            let r = r.translate(Vec2::new(origin.x, origin.y));
            list.fill_rounded_rect(r.inflate(1., 0.), 2., color);
        }
    }
}
fn draw_entry(
    cx: &mut PaintCx<'_>,
    e: &mut MenuEntry,
    r: Rect,
    [hot, pictures]: [bool; 2],
    filter: &str,
    s: &DropdownStyle,
) {
    let p = &s.popup;
    let mid = r.center().y;
    let heading = e.heading_only();
    if heading && e.title.is_empty() {
        cx.list().fill_rect(
            Rect::from_xywh(r.x(), mid, r.width(), p.border_width),
            s.separator,
        );
        return;
    }
    let color = if e.disabled {
        s.disabled
    } else if heading {
        s.muted
    } else if hot {
        p.highlight_text
    } else if e.selected {
        p.selected_text
    } else {
        e.tint.unwrap_or(p.text_color)
    };
    if hot {
        cx.list().fill_rounded_rect(
            r.inflate(0., -p.border_width),
            p.item_radius,
            p.item_highlight,
        );
    }
    let mut x = r.x() + p.item_inset;
    let square = Rect::from_xywh(x, mid - s.icon / 2., s.icon, s.icon);
    if let Some((own, draw)) = &mut e.picture {
        let ink = own.filter(|_| !e.disabled).unwrap_or(color);
        draw(cx, square, ink);
        x += s.icon + s.icon_gap;
    } else if let Some(icon) = e.icon {
        icon.paint(cx.list(), square, color);
        x += s.icon + s.icon_gap;
    } else if pictures && !heading {
        // Names line up, also those without a picture.
        x += s.icon + s.icon_gap;
    }
    let mut end = r.max.x - p.item_inset;
    for (visible, icon) in [
        (!e.children.is_empty(), Icon::CHEVRON_RIGHT),
        (e.selected, Icon::CHECK),
    ] {
        if visible {
            end -= s.indicator;
            icon.paint(
                cx.list(),
                Rect::from_xywh(end, mid - s.indicator / 2., s.indicator, s.indicator),
                color,
            );
            end -= s.icon_gap;
        }
    }
    if !e.shortcut.is_empty() {
        let keys = e.keys.get(cx.fonts(), &e.shortcut, &s.caption);
        end -= keys.size().width;
        let ink = if e.disabled { s.disabled } else { s.muted };
        cx.list().text(text_origin(r, &keys, end), &keys, ink);
        end -= s.icon_gap;
    }
    let width = end - x;
    if width <= 0. {
        return;
    }
    let font = if heading { &s.caption } else { &p.text };
    let title = e.cache.get_elided(cx.fonts(), &e.title, font, width);
    let shift = if e.detail.is_empty() {
        0.
    } else {
        s.line_step / 2.
    };
    let origin = text_origin(r.translate(Vec2::new(0., -shift)), &title, x);
    mark_found(cx.list(), &title, origin, &e.title, filter, s.found);
    cx.list().text(origin, &title, color);
    if !e.detail.is_empty() {
        let detail = e
            .secondary
            .get_elided(cx.fonts(), &e.detail, &s.caption, width);
        let origin = text_origin(r.translate(Vec2::new(0., shift)), &detail, x);
        mark_found(cx.list(), &detail, origin, &e.detail, filter, s.found);
        cx.list().text(
            origin,
            &detail,
            if e.disabled { s.disabled } else { s.muted },
        );
    }
}
impl Layer {
    fn entry(&self, hit: Hit) -> &MenuEntry {
        let mut entries = &self.entries;
        for column in &self.columns[..hit.depth] {
            entries = &entries[column.active.unwrap()].children;
        }
        &entries[hit.index]
    }
    fn dismiss(&self, cx: &mut EventCx<'_>) {
        cx.close_own_layer();
        cx.set_focus(Some(self.owner));
    }
    fn hit(&self, point: Point) -> Option<Hit> {
        let depth = self.columns.iter().rposition(|c| c.area.contains(point))?;
        self.columns[depth]
            .hit(point)
            .map(|index| Hit { depth, index })
    }
    fn current(&self) -> Option<Hit> {
        self.columns
            .iter()
            .enumerate()
            .rev()
            .find_map(|(depth, col)| col.active.map(|index| Hit { depth, index }))
    }
    fn highlight(&mut self, hit: Hit, cx: &mut EventCx<'_>, enter: bool) {
        let same = self.columns[hit.depth].active == Some(hit.index);
        if same
            && !enter
            && (self.columns.len() > hit.depth + 1 || self.entry(hit).children.is_empty())
        {
            return;
        }
        self.columns.truncate(hit.depth + 1);
        self.columns[hit.depth].active = Some(hit.index);
        let entry = self.entry(hit);
        if !entry.children.is_empty() {
            let style = DropdownStyle::resolve(&cx.styles());
            let mut child = Column::new(&entry.children, &style, "");
            if enter {
                child.active = child.first();
            }
            self.columns.push(child);
            cx.request_layout();
        }
        cx.request_paint();
    }
    fn pick(&mut self, cx: &mut EventCx<'_>, hit: Hit) {
        if !self.entry(hit).enabled() {
            return;
        }
        if !self.entry(hit).children.is_empty() {
            self.highlight(hit, cx, true);
            return;
        }
        self.dismiss(cx);
        let mut entries = &mut self.entries;
        for column in &self.columns[..hit.depth] {
            entries = &mut entries[column.active.unwrap()].children;
        }
        if let Some(action) = &mut entries[hit.index].action
            && let Some(mut opener) = cx.for_widget(self.owner)
        {
            action(&mut opener)
        }
    }
    // Keep the parent open when the pointer travels diagonally across another row.
    fn toward_child(&self, depth: usize, from: Point, to: Point, margin: f32) -> bool {
        let Some(child) = self.columns.get(depth + 1) else {
            return false;
        };
        let parent = self.columns[depth].area;
        if child.area.is_empty() || !parent.contains(from) {
            return false;
        }
        let edge = if child.area.x() > parent.x() {
            child.area.x()
        } else {
            child.area.max.x
        };
        let f = (to.x - from.x) / (edge - from.x);
        f > 0.
            && f < 1.
            && (child.area.y() - margin..=child.area.max.y + margin)
                .contains(&(from.y + (to.y - from.y) / f))
    }
    fn cancel_delay(&mut self, cx: &mut EventCx<'_>) {
        if let Some((timer, _)) = self.delayed.take() {
            cx.cancel_timer(timer);
        }
    }
    fn place(&mut self, cx: &mut ArrangeCx<'_>, s: &DropdownStyle) {
        let p = &s.popup;
        let window = cx.rect().inflate(-s.margin, -s.margin);
        if window.is_empty() {
            for col in &mut self.columns {
                col.area = Rect::ZERO;
                col.clip = Rect::ZERO;
            }
            return;
        }
        let search = if self.query.is_some() {
            s.search_height
        } else {
            0.
        };
        let root = &mut self.columns[0];
        let height = if root.rows.is_empty() {
            p.item_height
        } else {
            root.height
        };
        let desired = height + 2. * p.padding + search;
        let up = (self.anchor.y() - window.y() - p.gap).max(0.);
        let down = (window.max.y - self.anchor.max.y - p.gap).max(0.);
        let above = down < desired && up > down;
        let h = desired
            .min(up.max(down).max(search + 2. * p.padding + p.item_height))
            .min(window.height());
        let w = self.width.unwrap_or(s.width).clamp(0., window.width());
        let x = if self.centered {
            self.anchor.center().x - w / 2.
        } else if self.anchor.x() + w > window.max.x {
            // Without room it ends where the anchor does, so that the two still line up.
            self.anchor.max.x - w
        } else {
            self.anchor.x()
        };
        let x = x.round().min(window.max.x - w).max(window.x());
        let y = if above {
            self.anchor.y() - p.gap - h
        } else {
            self.anchor.max.y + p.gap
        };
        let y = y.min(window.max.y - h).max(window.y());
        root.position(Rect::from_xywh(x, y, w, h), p.padding + search, p.padding);
        if self.query.is_some() {
            let inset = p.padding + s.indicator;
            cx.place_child(
                0,
                Rect::from_xywh(
                    x + inset,
                    y + p.border_width,
                    (w - inset - p.padding).max(0.),
                    search.min(h),
                ),
            );
        }
        for i in 1..self.columns.len() {
            let parent = &self.columns[i - 1];
            let h = (self.columns[i].height + 2. * p.padding).min(window.height());
            let w = s.submenu_width.min(window.width());
            let right = parent.area.max.x - p.border_width;
            let x = if right + w <= window.max.x {
                right
            } else {
                parent.area.x() - w + p.border_width
            };
            let y = parent.row_y(parent.active.unwrap()) - p.padding;
            let r = Rect::from_xywh(
                x.max(window.x()).min(window.max.x - w),
                y.min(window.max.y - h).max(window.y()),
                w,
                h,
            );
            self.columns[i].position(r, p.padding, p.padding);
        }
    }
}
impl Widget for Layer {
    fn mounted(&mut self, cx: &mut EventCx<'_>) {
        cx.request_focus()
    }
    fn role(&self) -> Role {
        Role::Menu
    }
    fn accepts_focus(&self) -> bool {
        self.query.is_none()
    }
    fn value(&self) -> Option<String> {
        self.current().map(|h| self.entry(h).title.clone())
    }
    fn access_items(&self, _: Rect, _: &Styles) -> Vec<AccessItem> {
        let mut out = Vec::new();
        let current = self.current();
        for (depth, column) in self.columns.iter().enumerate() {
            for row in &column.rows {
                let hit = Hit {
                    depth,
                    index: row.index,
                };
                let entry = self.entry(hit);
                let y = column.row_y(row.index);
                let rect = Rect::new(column.clip.x(), y, column.clip.max.x, y + row.height)
                    .intersect(column.clip);
                if entry.title.is_empty() || rect.is_empty() {
                    continue;
                }
                let open = self.columns.len() > depth + 1 && column.active == Some(row.index);
                out.push(AccessItem {
                    role: if entry.heading_only() {
                        Role::Label
                    } else {
                        Role::MenuItem
                    },
                    label: entry.title.clone(),
                    value: (!entry.detail.is_empty()).then(|| entry.detail.clone()),
                    state: AccessState {
                        disabled: entry.disabled,
                        toggled: entry.selected.then_some(true),
                        expanded: (!entry.children.is_empty()).then_some(open),
                        ..AccessState::default()
                    },
                    rect,
                    active: current == Some(hit),
                });
            }
        }
        out
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let s = DropdownStyle::resolve(&cx.styles());
        if let Some((_, q)) = self.query {
            let filter = q.get().trim().to_lowercase();
            if self.filter != filter {
                self.filter = filter;
                self.columns.truncate(1);
                let mut root = Column::new(&self.entries, &s, &self.filter);
                root.active = root.first();
                self.columns[0] = root;
                self.down = None;
            }
        }
        self.place(cx, &s);
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let s = DropdownStyle::resolve(&cx.styles());
        let p = &s.popup;
        let now = cx.elapsed();
        if self.animation.is_running(now) {
            cx.animate()
        }
        let dy = if self.columns[0].area.y() < self.anchor.y() {
            p.gap
        } else {
            -p.gap
        };
        // As a whole, so that the search field comes along with the rest.
        let shown = self.animation.value(now);
        cx.present(shown, Vec2::new(0., dy * (1. - shown)));
        let mut entries = &mut self.entries;
        for (depth, col) in self.columns.iter().enumerate() {
            let area = col.area;
            if area.is_empty() {
                break;
            }
            panel(cx.list(), area, &s);
            if depth == 0 && self.query.is_some() {
                let search = Rect::from_xywh(
                    area.x() + p.padding,
                    area.y(),
                    p.item_inset * 2. + s.indicator,
                    s.search_height,
                );
                Icon::SEARCH.paint(cx.list(), icon_area(search, s.indicator), s.muted);
                cx.list().fill_rect(
                    Rect::from_xywh(
                        area.x(),
                        search.max.y + p.border_width,
                        area.width(),
                        p.border_width,
                    ),
                    s.separator,
                );
            }
            let clip = col.clip;
            if clip.is_empty() {
                break;
            }
            cx.list().push_clip(clip);
            if col.rows.is_empty() {
                let l = self.empty_cache.get_elided(
                    cx.fonts(),
                    &self.empty,
                    &p.text,
                    (clip.width() - 2. * p.item_inset).max(0.),
                );
                cx.list()
                    .text(text_origin(clip, &l, clip.x() + p.item_inset), &l, s.muted);
            }
            let pictures = entries.iter().any(MenuEntry::has_picture);
            let start = col.rows.partition_point(|r| r.top + r.height <= col.offset);
            for row in &col.rows[start..] {
                let y = clip.y() + row.top - col.offset;
                if y >= clip.max.y {
                    break;
                }
                draw_entry(
                    cx,
                    &mut entries[row.index],
                    Rect::from_xywh(clip.x(), y, clip.width(), row.height),
                    [col.active == Some(row.index), pictures],
                    if depth == 0 { &self.filter } else { "" },
                    &s,
                );
            }
            cx.list().pop_clip();
            let Some(active) = col.active else { break };
            entries = &mut entries[active].children;
        }
    }
    fn event(&mut self, cx: &mut EventCx<'_>, e: &Event) -> Propagation {
        use NamedKey::*;
        match e {
            Event::PointerMove { position } => {
                self.cancel_delay(cx);
                let prev = self.pointer.replace(*position);
                if let Some(hit) = self.hit(*position) {
                    cx.set_cursor(CursorIcon::Pointer);
                    let style = DropdownStyle::resolve(&cx.styles());
                    if self.columns[hit.depth].active != Some(hit.index)
                        && prev.is_some_and(|from| {
                            self.toward_child(hit.depth, from, *position, style.popup.item_inset)
                        })
                    {
                        self.delayed = Some((cx.start_timer(style.grace), hit));
                    } else {
                        self.highlight(hit, cx, false)
                    }
                } else if !self.columns.iter().any(|c| c.area.contains(*position)) {
                    self.columns.truncate(1);
                    if self.columns[0].active.take().is_some() {
                        cx.request_paint();
                    }
                }
            }
            Event::Timer(id) if self.delayed.is_some_and(|(timer, _)| timer == *id) => {
                let (_, hit) = self.delayed.take().unwrap();
                if self.pointer.and_then(|p| self.hit(p)) == Some(hit) {
                    self.highlight(hit, cx, false)
                }
            }
            Event::PointerDown {
                position, button, ..
            } => {
                self.cancel_delay(cx);
                self.down = None;
                if !self.columns.iter().any(|c| c.area.contains(*position)) {
                    self.dismiss(cx)
                } else if *button == PointerButton::Primary {
                    self.down = self.hit(*position);
                }
            }
            Event::PointerUp {
                button: PointerButton::Primary,
                position,
            } => {
                if let Some(hit) = self.down.take()
                    && self.hit(*position) == Some(hit)
                {
                    self.pick(cx, hit)
                }
            }
            Event::Scroll { position, delta } => {
                self.cancel_delay(cx);
                if let Some(depth) = self
                    .columns
                    .iter()
                    .rposition(|c| c.area.contains(*position))
                {
                    let d = match delta {
                        ScrollDelta::Lines { y, .. } => {
                            y * DropdownStyle::resolve(&cx.styles()).popup.item_height
                        }
                        ScrollDelta::Pixels { y, .. } => *y,
                    };
                    let col = &mut self.columns[depth];
                    let next = (col.offset - d).clamp(0., col.max_offset());
                    if next != col.offset {
                        col.offset = next;
                        col.active = col.hit(*position);
                        self.columns.truncate(depth + 1);
                        self.down = None;
                        cx.request_paint();
                    }
                }
            }
            Event::Key(k) if k.pressed => {
                self.cancel_delay(cx);
                let key = &k.key;
                if let Some(nav) = [ArrowUp, ArrowDown, Home, End]
                    .into_iter()
                    .find(|&n| key.is(n))
                {
                    let depth = self.current().map_or(0, |hit| hit.depth);
                    self.columns.truncate(depth + 1);
                    self.columns[depth].select(nav);
                } else if (key.is(Escape) || key.is(ArrowLeft)) && self.columns.len() > 1 {
                    self.columns.pop();
                } else if key.is(Escape) || key.is(Tab) {
                    self.dismiss(cx)
                } else if key.is(Enter)
                    || key.is(ArrowRight)
                    || (self.query.is_none() && key.is(Space))
                {
                    if self.current().is_none() {
                        self.columns[0].select(Home)
                    }
                    if let Some(hit) = self.current()
                        && (!key.is(ArrowRight) || !self.entry(hit).children.is_empty())
                    {
                        self.pick(cx, hit)
                    }
                } else {
                    return Propagation::Continue;
                }
                cx.request_paint();
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }
}
