//! The widget tree and the frame pipeline: routing input, layout, paint.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use astra_core::{
    CursorIcon, FileDialogRequest, Key, Modifiers, NamedKey, Point, PointerButton, Rect, Role,
    Size, WindowAction, WindowChrome, WindowPlace,
};
use astra_layout::SizeHint;
use astra_reactive::{Scope, Signal, Tracker, signal};
use astra_render::DisplayList;
use astra_style::{Styles, Theme};
use astra_text::FontSystem;

use crate::context::{ArrangeCx, EventCx, MeasureCx, PaintCx};
use crate::event::{Event, InputEvent, KeyEvent};
use crate::widget::{Element, Propagation, Widget};

type FilePicker = Box<dyn FnMut(&FileDialogRequest) -> Option<PathBuf>>;

/// Identifies a widget in a [`Ui`]. Stays valid until the widget is removed; a removed
/// widget's id is never reused for another widget.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WidgetId {
    pub(crate) index: u32,
    pub(crate) generation: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dirt {
    Layout,
    Paint,
}

pub(crate) struct Node {
    generation: u32,
    alive: bool,
    /// Taken out while one of its methods runs.
    pub(crate) widget: Option<Box<dyn Widget>>,
    parent: Option<WidgetId>,
    pub(crate) children: Vec<WidgetId>,
    pub(crate) clip: bool,
    /// The name to use when the widget has no label.
    pub(crate) name: Option<crate::widget::NameFn>,
    pub(crate) rect: Rect,
    hint: SizeHint,
    /// Own measurement or arrangement is out of date.
    layout_dirty: bool,
    /// Some descendant's layout is out of date.
    subtree_layout_dirty: bool,
    paint_dirty: bool,
    /// Some descendant needs paint.
    subtree_paint_dirty: bool,
    /// The widget's drawing, kept until it repaints. Taken out while it paints.
    fragment: DisplayList,
    scope: Scope,
    layout_tracker: Tracker,
    paint_tracker: Tracker,
}

impl Node {
    /// The widget's label, or else the name its container gave it.
    pub(crate) fn label(&self) -> Option<String> {
        let own = self.widget.as_ref().and_then(|w| w.label());
        own.or_else(|| self.name.as_ref().map(|name| name()))
    }
}

/// One entry of [`Ui::semantics`].
#[derive(Clone, Debug, PartialEq)]
pub struct SemanticNode {
    /// The widget.
    pub id: WidgetId,
    /// Its role.
    pub role: Role,
    /// Its label, if any.
    pub label: Option<String>,
    /// Its value, if any.
    pub value: Option<String>,
    /// Its condition.
    pub state: astra_core::AccessState,
    /// Its rectangle.
    pub rect: Rect,
    /// Depth in the tree; layer roots and the root are 0.
    pub depth: usize,
    /// Whether it can take focus.
    pub focusable: bool,
    /// Whether it has focus.
    pub focused: bool,
}

/// What one call to [`Ui::frame`] did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameStats {
    /// Widgets measured.
    pub measured: usize,
    /// Widgets arranged.
    pub arranged: usize,
    /// Widgets that re-recorded their drawing.
    pub painted: usize,
    /// Widgets that received an animation frame.
    pub animated: usize,
}

/// Presses of one button closer together than this count as a double or triple click.
/// Windows' default; macOS and Linux desktops use about the same.
pub const MULTI_CLICK_TIME: Duration = Duration::from_millis(500);

/// How far, in logical pixels along each axis, the pointer may move between the presses
/// of a double click.
pub const MULTI_CLICK_DISTANCE: f32 = 4.0;

/// A tree of widgets and everything needed to run it: layout, painting, input routing,
/// focus, hover, pointer capture, animation and overlay layers.
///
/// A `Ui` does not own a window. The application runner feeds it input and draws the
/// display list it produces; tests do the same without a window.
pub struct Ui {
    pub(crate) nodes: Vec<Node>,
    free: Vec<u32>,
    pub(crate) root: WidgetId,
    pub(crate) layers: Vec<WidgetId>,
    size: Size,
    pub(crate) fonts: FontSystem,
    /// Owns every widget's scope and the UI's own signals; disposed on drop.
    scope: Scope,
    /// The theme and its palette. Widgets that read it are updated when it changes.
    pub(crate) styles: Signal<Rc<Styles>>,
    /// Widgets whose tracked signals changed, reported by their trackers.
    reported: Rc<RefCell<Vec<(WidgetId, Dirt)>>>,
    hover_path: Vec<WidgetId>,
    pub(crate) capture: Option<WidgetId>,
    pub(crate) focus: Option<WidgetId>,
    pub(crate) pending_focus: Option<Option<WidgetId>>,
    /// Whether the last press was a key, so that focus is worth pointing out.
    pub(crate) keyboard_led: bool,
    pub(crate) pointer: Option<Point>,
    pub(crate) modifiers: Modifiers,
    pub(crate) animating: Vec<WidgetId>,
    /// Widgets that asked, while painting, to paint again next frame.
    pub(crate) repaint_next: Vec<WidgetId>,
    /// Layers to close once the current event or frame step is over.
    pub(crate) pending_close: Vec<WidgetId>,
    /// Layers that close on any press, key or scroll and take no pointer or focus, such
    /// as tooltips. Also listed in `layers`.
    pub(crate) transient: Vec<WidgetId>,
    pub(crate) tooltip_until: Duration,
    /// Running timers: when each runs out, whose it is, and its id.
    pub(crate) timers: Vec<(Duration, WidgetId, crate::event::TimerId)>,
    pub(crate) next_timer_id: u64,
    /// The last press: when, where, which button and how many in the series.
    last_click: Option<(Duration, Point, PointerButton, u8)>,
    pub(crate) file_picker: FilePicker,
    pub(crate) window_place: Box<dyn Fn() -> Option<WindowPlace>>,
    pub(crate) clipboard: Box<dyn crate::Clipboard>,
    /// The focused widget's caret area while it takes text input, for the input method.
    pub(crate) text_input: Option<(WidgetId, Rect)>,
    pub(crate) cursor: CursorIcon,
    /// The widget that has the pointer locked.
    pub(crate) pointer_lock: Option<WidgetId>,
    /// The state of the window's frame. Title bars read it and follow it.
    pub(crate) chrome: Signal<WindowChrome>,
    /// What widgets asked of the window since the runner last took it.
    pub(crate) window_actions: Vec<WindowAction>,
    /// Widgets that asked, while being measured, to be measured again next frame.
    pub(crate) relayout_next: Vec<WidgetId>,
    pub(crate) elapsed: Duration,
    list: DisplayList,
    list_stale: bool,
}

impl Ui {
    /// A UI whose root is `root`, laying text out with `fonts`, in the default theme.
    pub fn new(fonts: FontSystem, root: impl Into<Element>) -> Self {
        Self::with_theme(fonts, Theme::default(), root)
    }

    /// A UI whose root is `root`, laying text out with `fonts`, in `theme`.
    pub fn with_theme(fonts: FontSystem, theme: Theme, root: impl Into<Element>) -> Self {
        let scope = Scope::new();
        let styles = scope.run(|| signal(Rc::new(Styles::new(theme))));
        let chrome = scope.run(|| signal(WindowChrome::default()));
        let mut ui = Self {
            nodes: Vec::new(),
            free: Vec::new(),
            root: WidgetId {
                index: 0,
                generation: 0,
            },
            layers: Vec::new(),
            size: Size::ZERO,
            fonts,
            scope,
            styles,
            reported: Rc::default(),
            hover_path: Vec::new(),
            capture: None,
            focus: None,
            pending_focus: None,
            keyboard_led: false,
            pointer: None,
            modifiers: Modifiers::NONE,
            animating: Vec::new(),
            repaint_next: Vec::new(),
            pending_close: Vec::new(),
            transient: Vec::new(),
            tooltip_until: Duration::ZERO,
            timers: Vec::new(),
            next_timer_id: 0,
            last_click: None,
            file_picker: Box::new(|_| None),
            window_place: Box::new(|| None),
            clipboard: Box::new(crate::MemoryClipboard::default()),
            text_input: None,
            cursor: CursorIcon::Default,
            pointer_lock: None,
            chrome,
            window_actions: Vec::new(),
            relayout_next: Vec::new(),
            elapsed: Duration::ZERO,
            list: DisplayList::new(),
            list_stale: true,
        };
        ui.root = ui.insert(None, root.into());
        ui
    }

    // ---- Tree ------------------------------------------------------------------------

    /// The root widget.
    #[must_use]
    pub fn root(&self) -> WidgetId {
        self.root
    }

    pub(crate) fn node(&self, id: WidgetId) -> Option<&Node> {
        self.nodes
            .get(id.index as usize)
            .filter(|n| n.alive && n.generation == id.generation)
    }

    /// The widget now in slot `index` of the tree.
    pub(crate) fn id_in_slot(&self, index: usize) -> Option<WidgetId> {
        let node = self.nodes.get(index).filter(|n| n.alive)?;
        Some(WidgetId {
            index: index as u32,
            generation: node.generation,
        })
    }

    fn node_mut(&mut self, id: WidgetId) -> Option<&mut Node> {
        self.nodes
            .get_mut(id.index as usize)
            .filter(|n| n.alive && n.generation == id.generation)
    }

    /// Whether `id` names a widget in the tree.
    #[must_use]
    pub fn contains(&self, id: WidgetId) -> bool {
        self.node(id).is_some()
    }

    /// The parent of `id`.
    #[must_use]
    pub fn parent(&self, id: WidgetId) -> Option<WidgetId> {
        self.node(id)?.parent
    }

    /// The children of `id`, in paint order.
    #[must_use]
    pub fn children(&self, id: WidgetId) -> &[WidgetId] {
        self.node(id).map_or(&[], |n| &n.children)
    }

    /// The rectangle of `id` from the last layout.
    #[must_use]
    pub fn rect(&self, id: WidgetId) -> Option<Rect> {
        self.node(id).map(|n| n.rect)
    }

    /// The widget `id`, if it is a `W`.
    #[must_use]
    pub fn widget<W: Widget>(&self, id: WidgetId) -> Option<&W> {
        let widget: &dyn std::any::Any = self.node(id)?.widget.as_deref()?;
        widget.downcast_ref()
    }

    /// The widget `id`, if it is a `W`, for changing it. Changes made this way are not
    /// tracked: call [`Ui::request_layout`] or [`Ui::request_paint`] afterwards.
    pub fn widget_mut<W: Widget>(&mut self, id: WidgetId) -> Option<&mut W> {
        let widget: &mut dyn std::any::Any = self.node_mut(id)?.widget.as_deref_mut()?;
        widget.downcast_mut()
    }

    /// Adds `element` as the last child of `parent` and returns its id.
    ///
    /// # Panics
    ///
    /// If `parent` is not in the tree.
    pub fn add_child(&mut self, parent: WidgetId, element: impl Into<Element>) -> WidgetId {
        assert!(
            self.contains(parent),
            "add_child: parent is not in the tree"
        );
        let id = self.insert(Some(parent), element.into());
        self.mark_layout(parent);
        id
    }

    /// Opens an overlay layer above the root and everything opened before it, such as a
    /// popup or a dialog. Its root fills the window; place the popup inside it.
    pub fn push_layer(&mut self, element: impl Into<Element>) -> WidgetId {
        let id = self.insert(None, element.into());
        self.layers.push(id);
        self.mark_layout(id);
        self.list_stale = true;
        id
    }

    /// Opens a transient layer, such as a tooltip: drawn above everything, but invisible
    /// to the pointer and to focus traversal, and closed by any press, key or scroll.
    pub fn push_transient_layer(&mut self, element: impl Into<Element>) -> WidgetId {
        let id = self.push_layer(element);
        self.transient.push(id);
        id
    }

    /// The open layers, bottom to top.
    #[must_use]
    pub fn layers(&self) -> &[WidgetId] {
        &self.layers
    }

    /// Removes `id` and its descendants, disposing their reactive state. The root cannot
    /// be removed.
    pub fn remove(&mut self, id: WidgetId) {
        if id == self.root || !self.contains(id) {
            return;
        }
        let parent = self.parent(id);
        if let Some(parent) = parent {
            if let Some(p) = self.node_mut(parent) {
                p.children.retain(|&c| c != id);
            }
            self.mark_layout(parent);
        }
        self.layers.retain(|&l| l != id);
        self.transient.retain(|&l| l != id);
        self.remove_subtree(id);
        self.list_stale = true;
    }

    fn remove_subtree(&mut self, id: WidgetId) {
        let children = self.children(id).to_vec();
        for child in children {
            self.remove_subtree(child);
        }
        if self.focus == Some(id) {
            self.focus = None;
        }
        if self.capture == Some(id) {
            self.capture = None;
        }
        self.hover_path.retain(|&h| h != id);
        self.animating.retain(|&a| a != id);
        self.repaint_next.retain(|&a| a != id);
        self.relayout_next.retain(|&a| a != id);
        self.timers.retain(|&(_, owner, _)| owner != id);
        let Some(node) = self.node_mut(id) else {
            return;
        };
        node.alive = false;
        let scope = node.scope;
        let widget = node.widget.take();
        node.fragment = DisplayList::new();
        self.free.push(id.index);
        // Disposing may run destructors that touch the reactive runtime; nothing of the
        // tree is borrowed now.
        scope.dispose();
        drop(widget);
    }

    fn insert(&mut self, parent: Option<WidgetId>, element: Element) -> WidgetId {
        let parent_scope = parent.and_then(|p| self.node(p)).map(|n| n.scope);
        let scope = match parent_scope {
            Some(s) => s.run(Scope::new),
            None => self.scope.run(Scope::new),
        };
        let index = self.free.pop();
        let generation = index.map_or(0, |i| self.nodes[i as usize].generation.wrapping_add(1));
        let index = index.unwrap_or(self.nodes.len() as u32);
        let id = WidgetId { index, generation };
        let (layout_tracker, paint_tracker) = scope.run(|| {
            let reported = Rc::clone(&self.reported);
            let layout = Tracker::new(move || reported.borrow_mut().push((id, Dirt::Layout)));
            let reported = Rc::clone(&self.reported);
            let paint = Tracker::new(move || reported.borrow_mut().push((id, Dirt::Paint)));
            (layout, paint)
        });
        let node = Node {
            generation,
            alive: true,
            widget: Some(element.widget),
            parent,
            children: Vec::new(),
            clip: element.clip,
            name: element.name,
            rect: Rect::ZERO,
            hint: SizeHint::default(),
            layout_dirty: true,
            subtree_layout_dirty: false,
            paint_dirty: true,
            subtree_paint_dirty: false,
            fragment: DisplayList::new(),
            scope,
            layout_tracker,
            paint_tracker,
        };
        if (index as usize) < self.nodes.len() {
            self.nodes[index as usize] = node;
        } else {
            self.nodes.push(node);
        }
        if let Some(p) = parent.and_then(|p| self.node_mut(p)) {
            p.children.push(id);
        }
        self.mark_paint(id);
        scope.run(|| {
            self.with_widget(id, |widget, ui| widget.mounted(&mut EventCx { ui, id }));
        });
        for child in element.children {
            self.insert(Some(id), child);
        }
        id
    }

    /// Calls `f` with the widget taken out of its node, so `f` may use the rest of the UI.
    fn with_widget<R>(
        &mut self,
        id: WidgetId,
        f: impl FnOnce(&mut dyn Widget, &mut Ui) -> R,
    ) -> Option<R> {
        let mut widget = self.node_mut(id)?.widget.take()?;
        let result = f(widget.as_mut(), self);
        if let Some(node) = self.node_mut(id) {
            node.widget = Some(widget);
        }
        Some(result)
    }

    // ---- Dirty state -----------------------------------------------------------------

    /// Measures and arranges `id` again in the next frame.
    pub fn request_layout(&mut self, id: WidgetId) {
        self.mark_layout(id);
    }

    /// Repaints `id` in the next frame.
    pub fn request_paint(&mut self, id: WidgetId) {
        self.mark_paint(id);
    }

    pub(crate) fn mark_layout(&mut self, id: WidgetId) {
        let Some(node) = self.node_mut(id) else {
            return;
        };
        node.layout_dirty = true;
        let mut parent = node.parent;
        while let Some(p) = parent.and_then(|p| self.node_mut(p)) {
            if p.subtree_layout_dirty {
                break;
            }
            p.subtree_layout_dirty = true;
            parent = p.parent;
        }
        self.mark_paint(id);
    }

    pub(crate) fn mark_paint(&mut self, id: WidgetId) {
        let Some(node) = self.node_mut(id) else {
            return;
        };
        node.paint_dirty = true;
        let mut parent = node.parent;
        self.list_stale = true;
        while let Some(p) = parent.and_then(|p| self.node_mut(p)) {
            if p.subtree_paint_dirty {
                break;
            }
            p.subtree_paint_dirty = true;
            parent = p.parent;
        }
    }

    fn apply_reports(&mut self) {
        let reports = std::mem::take(&mut *self.reported.borrow_mut());
        for (id, dirt) in reports {
            match dirt {
                Dirt::Layout => self.mark_layout(id),
                Dirt::Paint => self.mark_paint(id),
            }
        }
    }

    /// Whether a frame would change anything: something needs layout or paint, or a
    /// widget is animating. When false, the application should not draw.
    #[must_use]
    pub fn needs_frame(&self) -> bool {
        if self.list_stale
            || self.timers.iter().any(|&(at, _, _)| at <= self.elapsed)
            || !self.pending_close.is_empty()
            || !self.animating.is_empty()
            || !self.repaint_next.is_empty()
            || !self.relayout_next.is_empty()
            || !self.reported.borrow().is_empty()
        {
            return true;
        }
        self.tops().any(|id| {
            self.node(id)
                .is_some_and(|n| n.layout_dirty || n.subtree_layout_dirty)
        })
    }

    /// Counts a press toward a double or triple click: the same button again within
    /// [`MULTI_CLICK_TIME`] and [`MULTI_CLICK_DISTANCE`] of the last press.
    fn count_click(&mut self, position: Point, button: PointerButton) -> u8 {
        let now = self.elapsed;
        let clicks = match self.last_click {
            Some((at, p, b, n))
                if b == button
                    && now.saturating_sub(at) <= MULTI_CLICK_TIME
                    && (p.x - position.x).abs() <= MULTI_CLICK_DISTANCE
                    && (p.y - position.y).abs() <= MULTI_CLICK_DISTANCE =>
            {
                n.saturating_add(1)
            }
            _ => 1,
        };
        self.last_click = Some((now, position, button, clicks));
        clicks
    }

    /// Tells the tree where its window is, whenever a widget asks. For the runner.
    pub fn set_window_place(&mut self, place: impl Fn() -> WindowPlace + 'static) {
        self.window_place = Box::new(move || Some(place()));
    }

    /// Supply the path chooser for this tree. The window runner installs a native
    /// chooser. A headless tree treats requests as cancelled until configured.
    pub fn set_file_picker(
        &mut self,
        picker: impl FnMut(&FileDialogRequest) -> Option<PathBuf> + 'static,
    ) {
        self.file_picker = Box::new(picker);
    }

    /// Uses `clipboard` for copy and paste, instead of the in-memory one a `Ui` starts
    /// with. The application runner installs the operating system's clipboard.
    pub fn set_clipboard(&mut self, clipboard: Box<dyn crate::Clipboard>) {
        self.clipboard = clipboard;
    }

    /// The caret area of the focused widget while it takes text input, in logical
    /// pixels: allow input methods while this is `Some`, and open their candidate window
    /// by the area.
    #[must_use]
    pub fn text_input_area(&self) -> Option<Rect> {
        self.text_input
            .filter(|&(owner, _)| Some(owner) == self.focus)
            .map(|(_, area)| area)
    }

    /// Tells the UI the time now, since it started, before handling input: widgets read
    /// it to start transitions and timers. [`Ui::frame`] sets it too. Time never goes
    /// back; an earlier value is ignored.
    pub fn set_time(&mut self, elapsed: Duration) {
        self.elapsed = self.elapsed.max(elapsed);
    }

    /// When the next timer runs out, as time since the UI started. The application should
    /// wake by then, call [`Ui::set_time`], and draw if [`Ui::needs_frame`] says so;
    /// a frame delivers the timers that have run out.
    #[must_use]
    pub fn next_timer(&self) -> Option<Duration> {
        self.timers.iter().map(|&(at, _, _)| at).min()
    }

    fn fire_timers(&mut self) {
        let now = self.elapsed;
        let mut due: Vec<_> = self
            .timers
            .iter()
            .copied()
            .filter(|&(at, _, _)| at <= now)
            .collect();
        if due.is_empty() {
            return;
        }
        self.timers.retain(|&(at, _, _)| at > now);
        due.sort_by_key(|&(at, _, _)| at);
        for (_, owner, id) in due {
            self.dispatch_to(owner, &Event::Timer(id));
        }
        self.close_pending_layers();
        self.apply_focus_change();
    }

    /// Whether some widget asked for animation frames.
    #[must_use]
    pub fn is_animating(&self) -> bool {
        !self.animating.is_empty()
            || !self.repaint_next.is_empty()
            || !self.relayout_next.is_empty()
    }

    pub(crate) fn tops(&self) -> impl Iterator<Item = WidgetId> + '_ {
        std::iter::once(self.root).chain(self.layers.iter().copied())
    }

    // ---- Theme -----------------------------------------------------------------------

    /// The current theme and palette, without subscribing to changes. Widgets read it
    /// through their context instead, which updates them when it changes.
    #[must_use]
    pub fn styles(&self) -> Rc<Styles> {
        self.styles.get_untracked()
    }

    /// Changes the theme. Widgets that read it while measuring relayout; widgets that
    /// read it while painting repaint; others are not visited.
    pub fn set_theme(&mut self, theme: Theme) {
        self.styles.set(Rc::new(Styles::new(theme)));
    }

    // ---- Frame -----------------------------------------------------------------------

    /// The window's size in logical pixels.
    #[must_use]
    pub fn size(&self) -> Size {
        self.size
    }

    /// Sets the window's size in logical pixels.
    pub fn set_size(&mut self, size: Size) {
        if size != self.size {
            self.size = size;
            for id in self.tops().collect::<Vec<_>>() {
                self.mark_layout(id);
            }
        }
    }

    /// Runs animations, layout and paint as needed, and returns the frame's drawing.
    /// `elapsed` is the time since the UI started, for animations.
    pub fn frame(&mut self, elapsed: Duration) -> (&DisplayList, FrameStats) {
        let mut stats = FrameStats::default();
        self.set_time(elapsed);
        // Reuse the assembled list without building any temporary traversal vectors.
        if self.pending_focus.is_none() && !self.needs_frame() {
            return (&self.list, stats);
        }
        self.close_pending_layers();
        self.fire_timers();
        for id in std::mem::take(&mut self.repaint_next) {
            self.mark_paint(id);
        }
        for id in std::mem::take(&mut self.relayout_next) {
            self.mark_layout(id);
        }
        let animating = std::mem::take(&mut self.animating);
        for id in animating {
            stats.animated += 1;
            self.dispatch_to(id, &Event::AnimationFrame { elapsed });
        }
        self.apply_focus_change();
        self.apply_reports();

        let window = Rect::from_origin_size(Point::ZERO, self.size);
        for id in self.tops().collect::<Vec<_>>() {
            self.measure(id, &mut stats);
            self.arrange(id, window, &mut stats);
        }
        // Painting may read signals that layout changed; take any new reports first.
        self.apply_reports();
        for id in self.tops().collect::<Vec<_>>() {
            self.paint(id, window, &mut stats);
        }
        if self.list_stale || stats.painted > 0 {
            self.list.clear();
            for id in self.tops().collect::<Vec<_>>() {
                self.assemble(id, window);
            }
            self.list_stale = false;
        }
        (&self.list, stats)
    }

    /// The drawing of the last frame.
    #[must_use]
    pub fn display_list(&self) -> &DisplayList {
        &self.list
    }

    fn measure(&mut self, id: WidgetId, stats: &mut FrameStats) -> SizeHint {
        let Some(node) = self.node(id) else {
            return SizeHint::default();
        };
        if !node.layout_dirty && !node.subtree_layout_dirty {
            return node.hint;
        }
        let own_dirty = node.layout_dirty;
        let children = node.children.clone();
        let old: Vec<SizeHint> = children
            .iter()
            .map(|&c| self.node(c).map(|n| n.hint).unwrap_or_default())
            .collect();
        let hints: Vec<SizeHint> = children.iter().map(|&c| self.measure(c, stats)).collect();
        let node = self.node(id).expect("measured node exists");
        if !own_dirty && hints == old {
            return node.hint;
        }
        let tracker = node.layout_tracker;
        stats.measured += 1;
        let hint = self
            .with_widget(id, |widget, ui| {
                tracker.track(|| {
                    widget.measure(&mut MeasureCx {
                        ui,
                        id,
                        child_hints: &hints,
                    })
                })
            })
            .unwrap_or_default();
        if let Some(node) = self.node_mut(id) {
            node.hint = hint;
            // The children's hints changed, so they need placing again.
            node.layout_dirty = true;
        }
        hint
    }

    fn arrange(&mut self, id: WidgetId, rect: Rect, stats: &mut FrameStats) {
        let Some(node) = self.node_mut(id) else {
            return;
        };
        let moved = node.rect != rect;
        node.rect = rect;
        let needs = moved || node.layout_dirty;
        let descend = node.subtree_layout_dirty;
        node.layout_dirty = false;
        node.subtree_layout_dirty = false;
        if !needs && !descend {
            return;
        }
        let children = node.children.clone();
        let tracker = node.layout_tracker;
        if moved {
            self.mark_paint(id);
        }
        if needs {
            stats.arranged += 1;
            let hints: Vec<SizeHint> = children
                .iter()
                .map(|&c| self.node(c).map(|n| n.hint).unwrap_or_default())
                .collect();
            let mut rects = vec![Rect::ZERO; children.len()];
            self.with_widget(id, |widget, ui| {
                tracker.track_more(|| {
                    widget.arrange(&mut ArrangeCx {
                        ui,
                        id,
                        rect,
                        child_hints: &hints,
                        child_rects: &mut rects,
                    });
                });
            });
            for (child, r) in children.iter().zip(rects) {
                self.arrange(*child, r, stats);
            }
        } else if descend {
            for child in children {
                let r = self.node(child).map_or(Rect::ZERO, |n| n.rect);
                self.arrange(child, r, stats);
            }
        }
    }

    /// Paints the dirty widgets of the subtree at `id` that intersect `visible`, the
    /// window narrowed by every clipping ancestor. Widgets outside it are skipped and stay
    /// dirty, so they paint when scrolling or a resize brings them into view; assembly
    /// skips them by the same rule, so their stale drawing never shows. Returns whether
    /// anything in the subtree is still dirty.
    fn paint(&mut self, id: WidgetId, visible: Rect, stats: &mut FrameStats) -> bool {
        let Some(node) = self.node_mut(id) else {
            return false;
        };
        if node.rect.intersect(visible).is_empty() {
            return node.paint_dirty || node.subtree_paint_dirty;
        }
        let visible = if node.clip {
            visible.intersect(node.rect)
        } else {
            visible
        };
        let descend = node.subtree_paint_dirty;
        node.subtree_paint_dirty = false;
        if node.paint_dirty {
            node.paint_dirty = false;
            let rect = node.rect;
            let tracker = node.paint_tracker;
            let mut list = std::mem::take(&mut node.fragment);
            list.clear();
            stats.painted += 1;
            self.with_widget(id, |widget, ui| {
                tracker.track(|| {
                    widget.paint(&mut PaintCx {
                        ui,
                        id,
                        rect,
                        list: &mut list,
                    });
                });
            });
            if let Some(node) = self.node_mut(id) {
                node.fragment = list;
            }
        }
        if descend {
            // Painting cannot add or remove widgets, so the child list is stable here.
            let count = self.children(id).len();
            let mut still_dirty = false;
            for i in 0..count {
                let child = self.children(id)[i];
                still_dirty |= self.paint(child, visible, stats);
            }
            if still_dirty && let Some(node) = self.node_mut(id) {
                node.subtree_paint_dirty = true;
            }
            return still_dirty;
        }
        false
    }

    fn assemble(&mut self, id: WidgetId, visible: Rect) {
        let mut list = std::mem::take(&mut self.list);
        self.assemble_into(id, visible, &mut list);
        self.list = list;
    }

    fn assemble_into(&self, id: WidgetId, visible: Rect, list: &mut DisplayList) {
        let Some(node) = self.node(id) else {
            return;
        };
        if node.rect.is_empty() || node.rect.intersect(visible).is_empty() {
            return;
        }
        list.extend_from(&node.fragment);
        let visible = if node.clip {
            list.push_clip(node.rect);
            visible.intersect(node.rect)
        } else {
            visible
        };
        for &child in &node.children {
            self.assemble_into(child, visible, list);
        }
        if node.clip {
            list.pop_clip();
        }
    }

    // ---- Input -----------------------------------------------------------------------

    /// Whether a widget has the pointer locked: the runner hides it, holds it in place and
    /// sends [`InputEvent::PointerMotion`] instead of movements.
    #[must_use]
    pub fn is_pointer_locked(&self) -> bool {
        self.pointer_lock.is_some_and(|id| self.contains(id))
    }

    /// The cursor the window should show.
    #[must_use]
    pub fn cursor(&self) -> CursorIcon {
        self.cursor
    }

    /// Tells the interface about its window's frame. Title bars follow it.
    pub fn set_window_chrome(&mut self, chrome: WindowChrome) {
        self.chrome.set_if_changed(chrome);
        self.apply_reports();
    }

    /// What widgets have asked of the window since the last call, oldest first. The
    /// runner calls this after each input event and carries the requests out.
    pub fn take_window_actions(&mut self) -> Vec<WindowAction> {
        std::mem::take(&mut self.window_actions)
    }

    /// The widget with keyboard focus.
    #[must_use]
    pub fn focus(&self) -> Option<WidgetId> {
        self.focus
    }

    /// Gives keyboard focus to `id`, or clears it.
    pub fn set_focus(&mut self, id: Option<WidgetId>) {
        self.pending_focus = Some(id);
        self.apply_focus_change();
    }

    /// The widget holding the pointer after a press.
    #[must_use]
    pub fn pointer_capture(&self) -> Option<WidgetId> {
        self.capture
    }

    pub(crate) fn is_hovered(&self, id: WidgetId) -> bool {
        self.hover_path.contains(&id)
    }

    /// The topmost widget at `point`.
    #[must_use]
    pub fn hit_test(&self, point: Point) -> Option<WidgetId> {
        let tops: Vec<WidgetId> = self
            .tops()
            .filter(|t| !self.transient.contains(t))
            .collect();
        tops.iter().rev().find_map(|&top| self.hit_node(top, point))
    }

    fn hit_node(&self, id: WidgetId, point: Point) -> Option<WidgetId> {
        let node = self.node(id)?;
        if !node.rect.contains(point) {
            return None;
        }
        for &child in node.children.iter().rev() {
            if let Some(hit) = self.hit_node(child, point) {
                return Some(hit);
            }
        }
        node.widget
            .as_ref()
            .is_some_and(|w| w.hit_test(point, node.rect))
            .then_some(id)
    }

    fn path_to(&self, id: WidgetId) -> Vec<WidgetId> {
        let mut path = vec![id];
        let mut cur = self.parent(id);
        while let Some(p) = cur {
            path.push(p);
            cur = self.parent(p);
        }
        path.reverse();
        path
    }

    /// Sends `event` to `id` only. Returns whether it was handled.
    pub(crate) fn dispatch_to(&mut self, id: WidgetId, event: &Event) -> Propagation {
        self.with_widget(id, |widget, ui| {
            widget.event(&mut EventCx { ui, id }, event)
        })
        .unwrap_or(Propagation::Continue)
    }

    /// Sends `event` to `target`, then its ancestors until one handles it. Returns the
    /// widget that handled it.
    pub(crate) fn bubble(&mut self, target: WidgetId, event: &Event) -> Option<WidgetId> {
        let mut cur = Some(target);
        while let Some(id) = cur {
            if self.dispatch_to(id, event) == Propagation::Stop {
                return Some(id);
            }
            cur = self.parent(id);
        }
        None
    }

    fn update_hover(&mut self, target: Option<WidgetId>) {
        let new_path = target.map(|t| self.path_to(t)).unwrap_or_default();
        if new_path == self.hover_path {
            return;
        }
        let old_path = std::mem::replace(&mut self.hover_path, new_path.clone());
        for &id in old_path.iter().rev() {
            if !new_path.contains(&id) {
                self.mark_paint(id);
                self.dispatch_to(id, &Event::PointerLeave);
            }
        }
        for &id in &new_path {
            if !old_path.contains(&id) {
                self.mark_paint(id);
                self.dispatch_to(id, &Event::PointerEnter);
            }
        }
    }

    fn apply_focus_change(&mut self) {
        let Some(next) = self.pending_focus.take() else {
            return;
        };
        let next = next.filter(|&id| self.contains(id));
        if next == self.focus {
            return;
        }
        if let Some(old) = self.focus.take() {
            self.mark_paint(old);
            self.dispatch_to(old, &Event::FocusOut);
            if self.text_input.is_some_and(|(owner, _)| owner == old) {
                self.text_input = None;
            }
            if self.pointer_lock == Some(old) {
                self.pointer_lock = None;
            }
        }
        self.focus = next;
        if let Some(new) = next {
            self.mark_paint(new);
            self.dispatch_to(new, &Event::FocusIn);
            if self.keyboard_led {
                self.scroll_into_view(new);
            }
        }
    }

    /// Ask each enclosing scroll container, innermost first, to reveal a
    /// laid-out widget. The new positions take effect on the next frame.
    pub fn scroll_into_view(&mut self, id: WidgetId) {
        if let Some(rect) = self.rect(id) {
            self.scroll_rect_into_view(id, rect);
        }
    }

    pub(crate) fn scroll_rect_into_view(&mut self, id: WidgetId, mut target: Rect) {
        if target.is_empty() {
            return;
        }
        let mut parent = self.parent(id);
        while let Some(p) = parent {
            let Some(node) = self.node_mut(p) else { break };
            if let Some(widget) = node.widget.as_mut() {
                target = widget.reveal(node.rect, target);
            }
            parent = node.parent;
        }
    }

    /// Focusable widgets in tree order, root first, then layers.
    fn focus_order(&self) -> Vec<WidgetId> {
        fn walk(ui: &Ui, id: WidgetId, out: &mut Vec<WidgetId>) {
            let Some(node) = ui.node(id) else { return };
            if node.rect.is_empty() {
                return;
            }
            if node.widget.as_ref().is_some_and(|w| w.accepts_focus()) {
                out.push(id);
            }
            for &child in &node.children {
                walk(ui, child, out);
            }
        }
        let mut out = Vec::new();
        walk(self, self.active_top(), &mut out);
        out
    }

    /// The tree that takes input: the topmost layer, as in a modal dialog, else the root.
    /// Transient layers, such as tooltips, do not count.
    pub(crate) fn active_top(&self) -> WidgetId {
        self.layers
            .iter()
            .rev()
            .find(|l| !self.transient.contains(l))
            .copied()
            .unwrap_or(self.root)
    }

    fn move_focus(&mut self, backwards: bool) {
        let order = self.focus_order();
        if order.is_empty() {
            return;
        }
        let pos = self.focus.and_then(|f| order.iter().position(|&o| o == f));
        let next = match (pos, backwards) {
            (None, false) => 0,
            (None, true) => order.len() - 1,
            (Some(i), false) => (i + 1) % order.len(),
            (Some(i), true) => (i + order.len() - 1) % order.len(),
        };
        self.pending_focus = Some(Some(order[next]));
    }

    /// Routes one input event to the widgets. Call [`Ui::needs_frame`] afterwards to know
    /// whether to draw.
    pub fn handle_input(&mut self, input: InputEvent) {
        let dismisses = matches!(
            input,
            InputEvent::PointerButton { pressed: true, .. }
                | InputEvent::Key { pressed: true, .. }
                | InputEvent::Scroll(_)
                | InputEvent::WindowFocusLost
        );
        if dismisses {
            self.tooltip_until = Duration::ZERO;
            for layer in std::mem::take(&mut self.transient) {
                self.remove(layer);
            }
        }
        let keyboard_led = match input {
            InputEvent::Key { pressed: true, .. } => true,
            InputEvent::PointerButton { pressed: true, .. } => false,
            _ => self.keyboard_led,
        };
        if keyboard_led != self.keyboard_led {
            self.keyboard_led = keyboard_led;
            if let Some(focus) = self.focus {
                self.mark_paint(focus);
            }
        }
        match input {
            // A system that cannot hold the pointer still lets it wander about unseen.
            InputEvent::PointerMove(_) | InputEvent::PointerLeave if self.is_pointer_locked() => {}
            InputEvent::PointerMotion(delta) => {
                if let Some(owner) = self.pointer_lock.filter(|&id| self.contains(id)) {
                    self.dispatch_to(owner, &Event::PointerMotion { delta });
                }
            }
            InputEvent::PointerMove(position) => {
                self.pointer = Some(position);
                self.cursor = CursorIcon::Default;
                let hit = self.hit_test(position);
                if self.capture.is_none() {
                    self.update_hover(hit);
                }
                let target = self.capture.or(hit);
                if let Some(target) = target {
                    self.bubble(target, &Event::PointerMove { position });
                }
            }
            InputEvent::PointerLeave => {
                self.pointer = None;
                if self.capture.is_none() {
                    self.update_hover(None);
                }
            }
            InputEvent::PointerButton { button, pressed } => {
                let Some(position) = self.pointer else {
                    return;
                };
                if pressed {
                    let Some(target) = self.capture.or_else(|| self.hit_test(position)) else {
                        return;
                    };
                    if button == PointerButton::Primary {
                        // Clicking focuses the nearest focusable widget under the pointer.
                        let focusable = self.path_to(target).into_iter().rev().find(|&id| {
                            self.node(id)
                                .and_then(|n| n.widget.as_ref())
                                .is_some_and(|w| w.accepts_focus())
                        });
                        if focusable.is_some() {
                            self.pending_focus = Some(focusable);
                        }
                    }
                    let clicks = self.count_click(position, button);
                    let handler = self.bubble(
                        target,
                        &Event::PointerDown {
                            position,
                            button,
                            clicks,
                        },
                    );
                    if self.capture.is_none() {
                        self.capture = handler;
                        if let Some(h) = handler {
                            self.mark_paint(h);
                        }
                    }
                } else {
                    let target = self.capture.or_else(|| self.hit_test(position));
                    if let Some(target) = target {
                        self.bubble(target, &Event::PointerUp { position, button });
                    }
                    if let Some(captured) = self.capture.take() {
                        self.mark_paint(captured);
                        let hit = self.hit_test(position);
                        self.update_hover(hit);
                    }
                }
            }
            InputEvent::Scroll(delta) => {
                if let Some(position) = self.pointer
                    && let Some(target) = self.hit_test(position)
                {
                    self.bubble(target, &Event::Scroll { position, delta });
                }
            }
            InputEvent::Key {
                key,
                pressed,
                repeat,
                text,
            } => {
                let event = Event::Key(KeyEvent {
                    key: key.clone(),
                    pressed,
                    repeat,
                    text,
                    modifiers: self.modifiers,
                });
                // While a drag holds the pointer, the dragging widget sees keys first, so
                // Escape can cancel a drag on a widget that takes no focus.
                let by_capture = self
                    .capture
                    .filter(|&c| Some(c) != self.focus)
                    .is_some_and(|c| self.dispatch_to(c, &event) == Propagation::Stop);
                let handled =
                    by_capture || self.focus.and_then(|f| self.bubble(f, &event)).is_some();
                if !handled && pressed && key == Key::Named(NamedKey::Tab) {
                    self.move_focus(self.modifiers.shift);
                }
            }
            InputEvent::Modifiers(modifiers) => self.modifiers = modifiers,
            InputEvent::Ime(ime) => {
                if let Some(focus) = self.focus {
                    self.bubble(focus, &Event::Ime(ime));
                }
            }
            InputEvent::WindowFocusLost => {
                self.modifiers = Modifiers::NONE;
                self.pointer_lock = None;
                let captured = self.capture.take();
                if let Some(id) = captured {
                    self.dispatch_to(id, &Event::WindowFocusLost);
                    self.mark_paint(id);
                }
                if let Some(id) = self.focus
                    && Some(id) != captured
                {
                    self.dispatch_to(id, &Event::WindowFocusLost);
                }
            }
        }
        self.settle();
    }

    /// Carries out what widgets asked for while handling an event.
    pub(crate) fn settle(&mut self) {
        self.close_pending_layers();
        self.apply_focus_change();
        self.apply_reports();
    }

    fn close_pending_layers(&mut self) {
        for id in std::mem::take(&mut self.pending_close) {
            self.remove(id);
        }
    }

    /// The layer whose tree contains `id`, if `id` is inside a layer.
    pub(crate) fn layer_of(&self, id: WidgetId) -> Option<WidgetId> {
        let mut cur = Some(id);
        while let Some(c) = cur {
            if self.layers.contains(&c) {
                return Some(c);
            }
            cur = self.parent(c);
        }
        None
    }

    // ---- Semantics -------------------------------------------------------------------

    /// A snapshot of the tree as assistive technology would see it: every widget with its
    /// role, label and rectangle, in tree order, root first, then layers.
    #[must_use]
    pub fn semantics(&self) -> Vec<SemanticNode> {
        fn walk(ui: &Ui, id: WidgetId, depth: usize, out: &mut Vec<SemanticNode>) {
            let Some(node) = ui.node(id) else { return };
            let Some(widget) = node.widget.as_ref() else {
                return;
            };
            out.push(SemanticNode {
                id,
                role: widget.role(),
                label: node.label(),
                value: widget.value(),
                state: widget.access_state(),
                rect: node.rect,
                depth,
                focusable: widget.accepts_focus(),
                focused: ui.focus == Some(id),
            });
            for &child in &node.children {
                walk(ui, child, depth + 1, out);
            }
        }
        let mut out = Vec::new();
        for top in self.tops() {
            walk(self, top, 0, &mut out);
        }
        out
    }
}

impl Drop for Ui {
    fn drop(&mut self) {
        // Widgets go first, while the signals they may touch in `drop` still exist.
        for node in &mut self.nodes {
            node.widget = None;
        }
        self.scope.dispose();
    }
}

impl std::fmt::Debug for Ui {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ui")
            .field("widgets", &self.nodes.iter().filter(|n| n.alive).count())
            .field("layers", &self.layers.len())
            .field("size", &self.size)
            .field("focus", &self.focus)
            .finish_non_exhaustive()
    }
}
