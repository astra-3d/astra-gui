//! Tree view: a hierarchical list whose branches fold.

use std::collections::BTreeSet;
use std::rc::Rc;

use astra_core::{Color, CursorIcon, NamedKey, Point, PointerButton, Rect};
use astra_layout::{Extent, SizeHint};
use astra_reactive::Signal;
use astra_render::Border;
use astra_style::{Styles, TreeStyle};
use astra_ui::{
    AccessItem, AccessState, Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget,
};

use crate::common::{Prop, TextCache, text_origin};

/// An item of a [`TreeView`]: a leaf, or a branch if it has children.
#[derive(Clone, Debug, PartialEq)]
pub struct TreeItem {
    text: String,
    tint: Option<Color>,
    children: Vec<TreeItem>,
}

impl TreeItem {
    /// An item without children.
    pub fn leaf(text: impl Into<String>) -> Self {
        Self::branch(text, Vec::new())
    }
    /// An item holding `children`.
    pub fn branch(text: impl Into<String>, children: Vec<TreeItem>) -> Self {
        Self {
            text: text.into(),
            tint: None,
            children,
        }
    }
    /// Colours this row, and more faintly the rows below it.
    #[must_use]
    pub fn tint(mut self, color: Color) -> Self {
        self.tint = Some(color);
        self
    }
    /// What the row shows.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }
    /// Items one level down.
    #[must_use]
    pub fn children(&self) -> &[TreeItem] {
        &self.children
    }
}

impl From<Rc<Vec<TreeItem>>> for Prop<Rc<Vec<TreeItem>>> {
    fn from(items: Rc<Vec<TreeItem>>) -> Self {
        Prop::Fixed(items)
    }
}

/// The position of an item: an index per level, from the root down.
pub type TreePath = Vec<usize>;
type Callback<A> = Option<Box<dyn FnMut(&mut EventCx<'_>, &[usize], A)>>;

#[derive(Debug)]
struct Row {
    path: TreePath,
    text: String,
    fill: Option<(Color, f32)>,
    /// Whether the branch is open; `None` for a leaf.
    open: Option<bool>,
    cache: TextCache,
}

/// A hierarchical list, best placed in a [`ScrollArea`](crate::ScrollArea).
///
/// - A click selects a row; on a branch it also folds or unfolds it.
/// - Double-click or Enter activates a leaf.
/// - Up, Down, Home and End move the selection. Left folds a branch or goes to its
///   parent, Right unfolds it or goes to its first child.
/// - With [`Self::on_drop`], a leaf can be dragged out and dropped elsewhere.
pub struct TreeView {
    items: Prop<Rc<Vec<TreeItem>>>,
    folded: Signal<BTreeSet<TreePath>>,
    filter: Prop<String>,
    name: Prop<String>,
    activate: Callback<()>,
    dropped: Callback<Point>,
    rows: Vec<Row>,
    selected: Option<TreePath>,
    hovered: Option<usize>,
    pressed: Option<(usize, Point, bool)>,
}

impl std::fmt::Debug for TreeView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TreeView")
            .field("rows", &self.rows.len())
            .finish_non_exhaustive()
    }
}

impl TreeView {
    /// A tree over `items`. The application owns which branches are `folded`.
    pub fn new(
        items: impl Into<Prop<Rc<Vec<TreeItem>>>>,
        folded: Signal<BTreeSet<TreePath>>,
    ) -> Self {
        Self {
            items: items.into(),
            folded,
            filter: String::new().into(),
            name: String::from("Tree").into(),
            activate: None,
            dropped: None,
            rows: Vec::new(),
            selected: None,
            hovered: None,
            pressed: None,
        }
    }
    /// Names the tree for assistive technology.
    #[must_use]
    pub fn named(mut self, name: impl Into<Prop<String>>) -> Self {
        self.name = name.into();
        self
    }
    /// Show only items containing this text, ignoring case, with their branches open.
    #[must_use]
    pub fn filter(mut self, filter: impl Into<Prop<String>>) -> Self {
        self.filter = filter.into();
        self
    }
    /// Run when a leaf is double-clicked or Enter is pressed on it.
    #[must_use]
    pub fn on_activate(mut self, mut f: impl FnMut(&mut EventCx<'_>, &[usize]) + 'static) -> Self {
        self.activate = Some(Box::new(move |cx, path, ()| f(cx, path)));
        self
    }
    /// Let leaves be dragged out of the tree. Runs with the point, in window
    /// coordinates, where one was released outside it.
    #[must_use]
    pub fn on_drop(mut self, f: impl FnMut(&mut EventCx<'_>, &[usize], Point) + 'static) -> Self {
        self.dropped = Some(Box::new(f));
        self
    }
    /// The paths of every branch, for folding a whole tree at once.
    #[must_use]
    pub fn branches(items: &[TreeItem]) -> BTreeSet<TreePath> {
        fn walk(items: &[TreeItem], path: &mut TreePath, out: &mut BTreeSet<TreePath>) {
            for (i, item) in items.iter().enumerate() {
                if item.children.is_empty() {
                    continue;
                }
                path.push(i);
                out.insert(path.clone());
                walk(&item.children, path, out);
                path.pop();
            }
        }
        let mut out = BTreeSet::new();
        walk(items, &mut Vec::new(), &mut out);
        out
    }

    fn matches(item: &TreeItem, needle: &str) -> bool {
        item.text.to_lowercase().contains(needle)
            || item.children.iter().any(|c| Self::matches(c, needle))
    }

    fn rebuild(&mut self, tints: (f32, f32)) {
        fn walk(
            items: &[TreeItem],
            path: &mut TreePath,
            tint: Option<Color>,
            needle: &str,
            tints: (f32, f32),
            folded: &BTreeSet<TreePath>,
            out: &mut Vec<Row>,
        ) {
            for (i, item) in items.iter().enumerate() {
                if !needle.is_empty() && !TreeView::matches(item, needle) {
                    continue;
                }
                path.push(i);
                let branch = !item.children.is_empty();
                let open = !needle.is_empty() || !folded.contains(path);
                out.push(Row {
                    path: path.clone(),
                    text: item.text.clone(),
                    fill: item
                        .tint
                        .map(|c| (c, tints.0))
                        .or(tint.map(|c| (c, tints.1))),
                    open: branch.then_some(open),
                    cache: TextCache::default(),
                });
                if branch && open {
                    // A branch that matches by its own name shows everything in it.
                    let inner = if item.text.to_lowercase().contains(needle) {
                        ""
                    } else {
                        needle
                    };
                    let tint = item.tint.or(tint);
                    walk(&item.children, path, tint, inner, tints, folded, out);
                }
                path.pop();
            }
        }
        let needle = self.filter.get().trim().to_lowercase();
        let items = self.items.get();
        self.rows.clear();
        self.folded.with(|folded| {
            walk(
                &items,
                &mut Vec::new(),
                None,
                &needle,
                tints,
                folded,
                &mut self.rows,
            );
        });
    }

    fn row_rect(rect: Rect, index: usize, style: &TreeStyle) -> Rect {
        Rect::from_xywh(
            rect.x(),
            rect.y() + index as f32 * style.row_height,
            rect.width(),
            style.row_height,
        )
    }
    fn row_at(&self, rect: Rect, point: Point, style: &TreeStyle) -> Option<usize> {
        let index = ((point.y - rect.y()) / style.row_height).floor();
        (rect.contains(point) && index >= 0. && (index as usize) < self.rows.len())
            .then_some(index as usize)
    }
    fn selected_row(&self) -> Option<usize> {
        let path = self.selected.as_ref()?;
        self.rows.iter().position(|r| r.path == *path)
    }
    fn toggle(&self, index: usize) {
        let path = &self.rows[index].path;
        self.folded.update(|folded| {
            if !folded.remove(path) {
                folded.insert(path.clone());
            }
        });
    }
    fn select(&mut self, cx: &mut EventCx<'_>, index: usize) {
        self.selected = Some(self.rows[index].path.clone());
        cx.request_paint();
    }
    fn run(&mut self, cx: &mut EventCx<'_>, index: usize) {
        if self.rows[index].open.is_some() {
            self.toggle(index);
        } else if let Some(activate) = &mut self.activate {
            activate(cx, &self.rows[index].path, ());
        }
    }
}

impl Widget for TreeView {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let style = TreeStyle::resolve(&cx.styles());
        self.rebuild(style.tint);
        self.hovered = None;
        SizeHint::new(
            Extent::expanding(0., 160.),
            Extent::fixed(self.rows.len() as f32 * style.row_height),
        )
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let styles = cx.styles();
        let style = TreeStyle::resolve(&styles);
        let rect = cx.rect();
        let selected = self.selected_row();
        let focused = cx.shows_focus();
        for (index, row) in self.rows.iter_mut().enumerate() {
            let depth = row.path.len() as f32;
            let area = Self::row_rect(rect, index, &style);
            let mut fill = area;
            fill.min.x = (area.x() + depth * style.indent).min(area.max.x);
            if let (Some((color, amount)), None) = (row.fill, style.dot) {
                let color = styles.palette.anchors.surface.mix(color, amount);
                cx.list().fill_rounded_rect(fill, style.radius, color);
            }
            if selected == Some(index) {
                cx.list()
                    .fill_rounded_rect(fill, style.radius, style.selection);
                if focused {
                    cx.list().stroke_rounded_rect(
                        fill,
                        style.radius,
                        Border::new(styles.theme.metrics.focus_ring_width, style.focus),
                    );
                }
            } else if self.hovered == Some(index) {
                cx.list().fill_rounded_rect(fill, style.radius, style.hover);
            }
            if let Some(open) = row.open {
                let (w, h) = style.arrow_size;
                let c = Point::new(fill.x() - style.indent * 0.5, area.center().y);
                if style.chevrons {
                    let icon = if open {
                        crate::Icon::CHEVRON_DOWN
                    } else {
                        crate::Icon::CHEVRON_RIGHT
                    };
                    let size = styles.theme.metrics.icon_size;
                    let area = Rect::from_xywh(c.x - size / 2., c.y - size / 2., size, size);
                    icon.paint(cx.list(), area, style.arrow);
                }
                let h = if style.chevrons { 0. } else { h };
                // A solid triangle, one row of pixels at a time.
                for i in 0..h as usize {
                    let (i, half) = (i as f32, w / 2. - i as f32);
                    let bar = if open {
                        Rect::new(
                            c.x - half,
                            c.y - h / 2. + i,
                            c.x + half,
                            c.y - h / 2. + i + 1.,
                        )
                    } else {
                        Rect::new(
                            c.x - h / 2. + i,
                            c.y - half,
                            c.x - h / 2. + i + 1.,
                            c.y + half,
                        )
                    };
                    cx.list().fill_rect(bar, style.arrow);
                }
            }
            let mut x = fill.x() + style.text_inset;
            // Only the item that brings a colour shows it, not the rows below.
            if let (Some((color, amount)), Some(dot)) = (row.fill, style.dot)
                && amount == style.tint.0
            {
                let place = Rect::from_xywh(x, area.center().y - dot / 2., dot, dot);
                cx.list().fill_rounded_rect(place, dot / 2., color);
                x += dot + style.text_inset + 2.;
            }
            let text =
                row.cache
                    .get_elided(cx.fonts(), &row.text, &style.text, (area.max.x - x).max(0.));
            cx.list()
                .text(text_origin(area, &text, x), &text, style.text_color);
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        let style = TreeStyle::resolve(&cx.styles());
        let rect = cx.rect();
        match event {
            Event::PointerLeave => {
                if self.hovered.take().is_some() {
                    cx.request_paint();
                }
                Propagation::Continue
            }
            Event::PointerMove { position } => {
                let row = self.row_at(rect, *position, &style);
                if self.hovered != row {
                    self.hovered = row;
                    cx.request_paint();
                }
                if let Some((index, start, dragging)) = &mut self.pressed {
                    let v = *position - *start;
                    let leaf = self.rows.get(*index).is_some_and(|r| r.open.is_none());
                    *dragging |= self.dropped.is_some() && leaf && v.x.hypot(v.y) > 4.;
                    if *dragging {
                        cx.set_cursor(CursorIcon::Grabbing);
                    }
                    return Propagation::Stop;
                }
                Propagation::Continue
            }
            Event::PointerDown {
                button: PointerButton::Primary,
                position,
                clicks,
            } => {
                let Some(index) = self.row_at(rect, *position, &style) else {
                    return Propagation::Continue;
                };
                self.select(cx, index);
                if *clicks == 2 && self.rows[index].open.is_none() {
                    self.run(cx, index);
                } else {
                    self.pressed = Some((index, *position, false));
                }
                Propagation::Stop
            }
            Event::PointerUp {
                button: PointerButton::Primary,
                position,
            } => {
                let Some((index, _, dragging)) = self.pressed.take() else {
                    return Propagation::Stop;
                };
                if dragging {
                    cx.set_cursor(CursorIcon::Default);
                    if !rect.contains(*position)
                        && let Some(row) = self.rows.get(index)
                        && let Some(dropped) = &mut self.dropped
                    {
                        dropped(cx, &row.path, *position);
                    }
                } else if self.row_at(rect, *position, &style) == Some(index)
                    && self.rows[index].open.is_some()
                {
                    self.toggle(index);
                }
                Propagation::Stop
            }
            Event::Key(k) if k.pressed => {
                if k.key.is(NamedKey::Escape) && self.pressed.take().is_some() {
                    cx.set_cursor(CursorIcon::Default);
                    return Propagation::Stop;
                }
                if self.rows.is_empty() {
                    return Propagation::Continue;
                }
                let last = self.rows.len() - 1;
                let current = self.selected_row();
                let at = current.unwrap_or(0);
                let target = if k.key.is(NamedKey::ArrowDown) {
                    current.map_or(0, |i| (i + 1).min(last))
                } else if k.key.is(NamedKey::ArrowUp) {
                    current.map_or(last, |i| i.saturating_sub(1))
                } else if k.key.is(NamedKey::Home) {
                    0
                } else if k.key.is(NamedKey::End) {
                    last
                } else if current.is_none() {
                    return Propagation::Continue;
                } else if k.key.is(NamedKey::Enter) || k.key.is(NamedKey::Space) {
                    self.run(cx, at);
                    return Propagation::Stop;
                } else if k.key.is(NamedKey::ArrowLeft) {
                    if self.rows[at].open == Some(true) {
                        self.toggle(at);
                        return Propagation::Stop;
                    }
                    let path = &self.rows[at].path;
                    let parent = &path[..path.len() - 1];
                    self.rows
                        .iter()
                        .position(|r| r.path == parent)
                        .unwrap_or(at)
                } else if k.key.is(NamedKey::ArrowRight) {
                    match self.rows[at].open {
                        Some(false) => {
                            self.toggle(at);
                            return Propagation::Stop;
                        }
                        Some(true) => (at + 1).min(last),
                        None => at,
                    }
                } else {
                    return Propagation::Continue;
                };
                self.select(cx, target);
                cx.reveal(Self::row_rect(rect, target, &style));
                Propagation::Stop
            }
            _ => Propagation::Continue,
        }
    }

    fn accepts_focus(&self) -> bool {
        true
    }
    fn role(&self) -> Role {
        Role::List
    }
    fn label(&self) -> Option<String> {
        Some(self.name.get_untracked())
    }
    fn value(&self) -> Option<String> {
        self.selected_row().map(|i| self.rows[i].text.clone())
    }
    fn access_items(&self, rect: Rect, styles: &Styles) -> Vec<AccessItem> {
        let style = TreeStyle::resolve(styles);
        let selected = self.selected_row();
        self.rows
            .iter()
            .enumerate()
            .map(|(i, row)| AccessItem {
                role: Role::ListItem,
                label: row.text.clone(),
                rect: Self::row_rect(rect, i, &style),
                state: AccessState {
                    selected: Some(selected == Some(i)),
                    expanded: row.open,
                    ..AccessState::default()
                },
                ..AccessItem::default()
            })
            .collect()
    }
}
