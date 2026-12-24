//! What a widget can see and do from each of its methods.

use std::rc::Rc;
use std::time::Duration;

use astra_core::{CursorIcon, Modifiers, Rect, WindowAction, WindowChrome, WindowPlace};
use astra_layout::SizeHint;
use astra_render::DisplayList;
use astra_style::Styles;
use astra_text::FontSystem;

use crate::ui::{Ui, WidgetId};

/// Passed to [`Widget::measure`](crate::Widget::measure).
pub struct MeasureCx<'a> {
    pub(crate) ui: &'a mut Ui,
    pub(crate) id: WidgetId,
    pub(crate) child_hints: &'a [SizeHint],
}

impl MeasureCx<'_> {
    /// The state of the window's frame. The widget is updated when it changes.
    #[must_use]
    pub fn window_chrome(&self) -> WindowChrome {
        self.ui.chrome.get()
    }

    /// Time since the UI was created, as of the current frame. For animating a size.
    #[must_use]
    pub fn elapsed(&self) -> Duration {
        self.ui.elapsed
    }

    /// Measures the widget again in the next frame, to animate its size.
    pub fn animate(&mut self) {
        if !self.ui.relayout_next.contains(&self.id) {
            self.ui.relayout_next.push(self.id);
        }
    }

    /// The widget being measured.
    #[must_use]
    pub fn id(&self) -> WidgetId {
        self.id
    }

    /// The size hints of the widget's children, in order.
    #[must_use]
    pub fn child_hints(&self) -> &[SizeHint] {
        self.child_hints
    }

    /// The theme and palette. Reading it here subscribes the widget to theme changes.
    #[must_use]
    pub fn styles(&self) -> Rc<Styles> {
        self.ui.styles.get()
    }

    /// Fonts, for laying out text.
    pub fn fonts(&mut self) -> &mut FontSystem {
        &mut self.ui.fonts
    }
}

/// Passed to [`Widget::arrange`](crate::Widget::arrange).
pub struct ArrangeCx<'a> {
    pub(crate) ui: &'a mut Ui,
    pub(crate) id: WidgetId,
    pub(crate) rect: Rect,
    pub(crate) child_hints: &'a [SizeHint],
    pub(crate) child_rects: &'a mut [Rect],
}

impl ArrangeCx<'_> {
    /// The state of the window's frame. The widget is updated when it changes.
    #[must_use]
    pub fn window_chrome(&self) -> WindowChrome {
        self.ui.chrome.get()
    }

    /// The widget being arranged.
    #[must_use]
    pub fn id(&self) -> WidgetId {
        self.id
    }

    /// The widget's own rectangle.
    #[must_use]
    pub fn rect(&self) -> Rect {
        self.rect
    }

    /// The number of children.
    #[must_use]
    pub fn child_count(&self) -> usize {
        self.child_hints.len()
    }

    /// The size hints of the children, in order.
    #[must_use]
    pub fn child_hints(&self) -> &[SizeHint] {
        self.child_hints
    }

    /// Gives child `index` the rectangle `rect`. A child not placed keeps an empty
    /// rectangle and is neither drawn nor hit.
    pub fn place_child(&mut self, index: usize, rect: Rect) {
        if let Some(slot) = self.child_rects.get_mut(index) {
            *slot = rect;
        }
    }

    /// The theme and palette. Reading it here subscribes the widget to theme changes.
    #[must_use]
    pub fn styles(&self) -> Rc<Styles> {
        self.ui.styles.get()
    }

    /// Fonts, for laying out text.
    pub fn fonts(&mut self) -> &mut FontSystem {
        &mut self.ui.fonts
    }
}

/// Passed to [`Widget::paint`](crate::Widget::paint).
pub struct PaintCx<'a> {
    pub(crate) ui: &'a mut Ui,
    pub(crate) id: WidgetId,
    pub(crate) rect: Rect,
    pub(crate) list: &'a mut DisplayList,
}

impl PaintCx<'_> {
    /// The state of the window's frame. The widget is updated when it changes.
    #[must_use]
    pub fn window_chrome(&self) -> WindowChrome {
        self.ui.chrome.get()
    }

    /// The widget being painted.
    #[must_use]
    pub fn id(&self) -> WidgetId {
        self.id
    }

    /// The widget's rectangle.
    #[must_use]
    pub fn rect(&self) -> Rect {
        self.rect
    }

    /// Where to record drawing. It holds only this widget's drawing, kept until the widget
    /// repaints.
    pub fn list(&mut self) -> &mut DisplayList {
        self.list
    }

    /// Time since the UI was created, as of the current frame. The clock for
    /// [`Tween`](crate::Tween)s.
    #[must_use]
    pub fn elapsed(&self) -> Duration {
        self.ui.elapsed
    }

    /// Deliver an animation event before the next frame. Useful for starting
    /// a timed sequence in response to a change observed while painting.
    pub fn request_animation(&mut self) {
        if !self.ui.animating.contains(&self.id) {
            self.ui.animating.push(self.id);
        }
    }

    /// Paints the widget again in the next frame, for a transition in progress. Ask on
    /// every frame the transition runs; stop asking when it settles.
    pub fn animate(&mut self) {
        if !self.ui.repaint_next.contains(&self.id) {
            self.ui.repaint_next.push(self.id);
        }
    }

    /// Whether the pointer is over the widget or one of its children. The widget is
    /// repainted when this changes.
    #[must_use]
    pub fn is_hovered(&self) -> bool {
        self.ui.is_hovered(self.id)
    }

    /// Whether the widget holds the pointer after handling a press. The widget is
    /// repainted when this changes.
    #[must_use]
    pub fn is_pressed(&self) -> bool {
        self.ui.capture == Some(self.id)
    }

    /// Whether the widget has keyboard focus and should point it out: only once the user
    /// has turned to the keyboard, not after a click. Widgets that take text show their
    /// focus always and use [`has_focus`](Self::has_focus).
    #[must_use]
    pub fn shows_focus(&self) -> bool {
        self.has_focus() && self.ui.keyboard_led
    }

    /// Whether the widget has keyboard focus. The widget is repainted when this changes.
    #[must_use]
    pub fn has_focus(&self) -> bool {
        self.ui.focus == Some(self.id)
    }

    /// The theme and palette. Reading it here subscribes the widget to theme changes.
    #[must_use]
    pub fn styles(&self) -> Rc<Styles> {
        self.ui.styles.get()
    }

    /// Fonts, for laying out text.
    pub fn fonts(&mut self) -> &mut FontSystem {
        &mut self.ui.fonts
    }
}

/// Passed to [`Widget::event`](crate::Widget::event) and
/// [`Widget::mounted`](crate::Widget::mounted).
pub struct EventCx<'a> {
    pub(crate) ui: &'a mut Ui,
    pub(crate) id: WidgetId,
}

impl EventCx<'_> {
    /// The state of the window's frame. The widget is updated when it changes.
    #[must_use]
    pub fn window_chrome(&self) -> WindowChrome {
        self.ui.chrome.get()
    }

    /// Asks something of the window: to move with the pointer, to minimise, to close.
    /// Takes effect once the current event is handled.
    ///
    /// After [`WindowAction::StartDrag`] and [`WindowAction::StartResize`] the operating
    /// system holds the pointer and may not report the button's release, so do not stop
    /// the press that starts them.
    pub fn window_action(&mut self, action: WindowAction) {
        self.ui.window_actions.push(action);
    }

    /// The widget handling the event.
    #[must_use]
    pub fn id(&self) -> WidgetId {
        self.id
    }

    /// The widget's rectangle from the last layout.
    #[must_use]
    pub fn rect(&self) -> Rect {
        self.ui.rect(self.id).unwrap_or(Rect::ZERO)
    }

    /// Repaints the widget in the next frame. Only needed for state that is not in
    /// signals; signals read while painting repaint the widget by themselves.
    pub fn request_paint(&mut self) {
        self.ui.mark_paint(self.id);
    }

    /// Measures and arranges the widget again in the next frame.
    pub fn request_layout(&mut self) {
        self.ui.mark_layout(self.id);
    }

    /// Asks for an [`Event::AnimationFrame`](crate::Event::AnimationFrame) before the
    /// next frame. Ask again from that event to keep animating.
    pub fn request_animation(&mut self) {
        if !self.ui.animating.contains(&self.id) {
            self.ui.animating.push(self.id);
        }
    }

    /// Removes the widget's children and adds these instead.
    pub fn replace_children(&mut self, children: impl IntoIterator<Item = crate::Element>) {
        for child in self.ui.children(self.id).to_vec() {
            self.ui.remove(child);
        }
        for child in children {
            self.ui.add_child(self.id, child);
        }
    }

    /// Scrolls the areas around the widget until `area`, a part of it, is in view.
    pub fn reveal(&mut self, area: Rect) {
        self.ui.scroll_rect_into_view(self.id, area);
    }

    /// Takes keyboard focus.
    pub fn request_focus(&mut self) {
        self.ui.pending_focus = Some(Some(self.id));
    }

    /// Starts a timer: the widget receives [`Event::Timer`](crate::Event::Timer) with the returned id once
    /// `after` has passed. No frames are drawn while it runs.
    pub fn start_timer(&mut self, after: std::time::Duration) -> crate::event::TimerId {
        let id = crate::event::TimerId(self.ui.next_timer_id);
        self.ui.next_timer_id += 1;
        self.ui.timers.push((self.ui.elapsed + after, self.id, id));
        id
    }

    /// Stops a timer before it runs out. Does nothing if it already has.
    pub fn cancel_timer(&mut self, timer: crate::event::TimerId) {
        self.ui.timers.retain(|&(_, _, t)| t != timer);
    }

    /// Start the window's short interval for immediately showing adjacent tooltips.
    pub fn tooltip_left(&mut self) {
        self.ui.tooltip_until = self
            .elapsed()
            .saturating_add(self.styles().theme.motion.tooltip_grace);
    }

    /// Wait for a resting pointer unless another tooltip just closed.
    #[must_use]
    pub fn tooltip_delay(&self) -> Duration {
        if self.elapsed() < self.ui.tooltip_until {
            Duration::ZERO
        } else {
            self.styles().theme.motion.tooltip_delay
        }
    }

    /// Opens a transient layer, such as a tooltip, and returns its root: drawn above
    /// everything, invisible to the pointer and to focus traversal, and closed by any
    /// press, key or scroll.
    pub fn open_transient_layer(&mut self, element: impl Into<crate::Element>) -> WidgetId {
        self.ui.push_transient_layer(element)
    }

    /// Where the pointer is, if it is over the window.
    #[must_use]
    pub fn pointer(&self) -> Option<astra_core::Point> {
        self.ui.pointer
    }

    /// Where the window is now, and whether it has the keyboard. `None` without a window.
    #[must_use]
    pub fn window_place(&self) -> Option<WindowPlace> {
        (self.ui.window_place)()
    }

    /// Ask the host to choose a path. Returns None on cancellation.
    pub fn pick_path(
        &mut self,
        request: &astra_core::FileDialogRequest,
    ) -> Option<std::path::PathBuf> {
        (self.ui.file_picker)(request)
    }

    /// The clipboard's text, if it holds text.
    pub fn clipboard_text(&mut self) -> Option<String> {
        self.ui.clipboard.text()
    }

    /// Puts `text` on the clipboard.
    pub fn set_clipboard_text(&mut self, text: &str) {
        self.ui.clipboard.set_text(text);
    }

    /// Declares that the widget takes text input, with its caret at `area` in window
    /// coordinates, or with `None` that it no longer does. Only the focused widget's
    /// declaration counts, and it lapses when the widget loses focus. The runner allows
    /// input methods while one is in effect and places their candidate window by `area`.
    pub fn set_text_input(&mut self, area: Option<astra_core::Rect>) {
        self.ui.text_input = area.map(|a| (self.id, a));
    }

    /// Whether some widget holds the pointer for a press or drag.
    #[must_use]
    pub fn is_pointer_captured(&self) -> bool {
        self.ui.capture.is_some()
    }

    /// Borrow the event context of a live widget. A popup can run a command
    /// on behalf of its opener so a new layer returns focus to that opener.
    pub fn for_widget(&mut self, id: WidgetId) -> Option<EventCx<'_>> {
        self.ui.contains(id).then_some(EventCx { ui: self.ui, id })
    }

    /// Gives keyboard focus to `id`, or clears it, once the current event is handled.
    pub fn set_focus(&mut self, id: Option<WidgetId>) {
        self.ui.pending_focus = Some(id);
    }

    /// Opens an overlay layer above everything, such as a popup, and returns its root.
    /// The root fills the window; place the popup inside it.
    pub fn open_layer(&mut self, element: impl Into<crate::Element>) -> WidgetId {
        self.ui.push_layer(element)
    }

    /// Closes the layer this widget is in, once the current event is handled. Does
    /// nothing outside a layer.
    pub fn close_own_layer(&mut self) {
        if let Some(layer) = self.ui.layer_of(self.id) {
            self.close_layer(layer);
        }
    }

    /// Closes the layer `layer`, once the current event is handled.
    pub fn close_layer(&mut self, layer: WidgetId) {
        if !self.ui.pending_close.contains(&layer) {
            self.ui.pending_close.push(layer);
        }
    }

    /// Whether `layer` is an open layer that is not about to close.
    #[must_use]
    pub fn is_layer_open(&self, layer: WidgetId) -> bool {
        self.ui.layers().contains(&layer) && !self.ui.pending_close.contains(&layer)
    }

    /// Whether a popup or dialog has opened above the layer that this widget is in.
    #[must_use]
    pub fn is_covered(&self) -> bool {
        let own = self.ui.layer_of(self.id);
        let mut above = self.ui.layers().iter().rev();
        above
            .find(|&&l| Some(l) == own || self.is_layer_open(l))
            .is_some_and(|&l| Some(l) != own)
    }

    /// The window's size in logical pixels.
    #[must_use]
    pub fn window_size(&self) -> astra_core::Size {
        self.ui.size()
    }

    /// Gives up keyboard focus, if the widget has it.
    pub fn release_focus(&mut self) {
        if self.ui.focus == Some(self.id) {
            self.ui.pending_focus = Some(None);
        }
    }

    /// Hides the pointer and holds it in place, as games in the first person do, or gives it
    /// back. Meanwhile the widget gets [`Event::PointerMotion`](crate::Event::PointerMotion)
    /// instead of movements. The widget needs the focus: the lock lapses when the widget or
    /// the window loses it. Always leave the user a way out, such as Escape.
    pub fn lock_pointer(&mut self, locked: bool) {
        if locked {
            self.ui.pointer_lock = Some(self.id);
        } else if self.ui.pointer_lock == Some(self.id) {
            self.ui.pointer_lock = None;
        }
    }

    /// Whether this widget has the pointer locked.
    #[must_use]
    pub fn has_pointer_lock(&self) -> bool {
        self.ui.pointer_lock == Some(self.id)
    }

    /// Sets the cursor shown while the pointer is over the widget. Reset to the default
    /// on every pointer move, so set it when handling one.
    pub fn set_cursor(&mut self, cursor: CursorIcon) {
        self.ui.cursor = cursor;
    }

    /// Whether the pointer is over the widget or one of its children.
    #[must_use]
    pub fn is_hovered(&self) -> bool {
        self.ui.is_hovered(self.id)
    }

    /// Whether the widget holds the pointer after handling a press.
    #[must_use]
    pub fn is_pressed(&self) -> bool {
        self.ui.capture == Some(self.id)
    }

    /// Whether the widget has keyboard focus.
    #[must_use]
    pub fn has_focus(&self) -> bool {
        self.ui.focus == Some(self.id)
    }

    /// The modifier keys held now.
    #[must_use]
    pub fn modifiers(&self) -> Modifiers {
        self.ui.modifiers
    }

    /// Time since the UI was created, as of the current frame.
    #[must_use]
    pub fn elapsed(&self) -> Duration {
        self.ui.elapsed
    }

    /// The theme and palette. Reading it here subscribes the widget to theme changes.
    #[must_use]
    pub fn styles(&self) -> Rc<Styles> {
        self.ui.styles.get()
    }

    /// Fonts, for laying out text.
    pub fn fonts(&mut self) -> &mut FontSystem {
        &mut self.ui.fonts
    }
}
