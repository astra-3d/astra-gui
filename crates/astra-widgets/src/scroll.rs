//! Scroll area: shows a window onto content larger than the space it is given.

use std::cell::Cell;
use std::rc::Rc;

use astra_core::{Easing, NamedKey, PointerButton, Rect, ScrollDelta};
use astra_layout::{Axis, Extent, SizeHint};
use astra_reactive::{Signal, signal};
use astra_style::{Interaction, ScrollBarStyle};
use astra_ui::{
    ArrangeCx, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Tween, Widget,
};

/// How far the content reaches past the viewport, shared by the area and its bar.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Extents {
    content: f32,
    viewport: f32,
}

impl Extents {
    fn max_offset(self) -> f32 {
        (self.content - self.viewport).max(0.0)
    }
}

/// State the area creates when mounted and its bar reads.
#[derive(Default)]
struct Shared {
    offset: Cell<Option<Signal<f32>>>,
    extents: Cell<Option<Signal<Extents>>>,
    hover: Cell<Option<Signal<bool>>>,
}

impl Shared {
    fn offset(&self) -> Option<Signal<f32>> {
        self.offset.get()
    }

    fn extents(&self) -> Extents {
        self.extents.get().map(|e| e.get()).unwrap_or_default()
    }

    fn extents_untracked(&self) -> Extents {
        self.extents
            .get()
            .map(|e| e.get_untracked())
            .unwrap_or_default()
    }
}

// Work in vertical coordinates for both axes. Transposing twice restores window space.
fn orient(axis: Axis, r: Rect) -> Rect {
    match axis {
        Axis::Horizontal => Rect::new(r.min.y, r.min.x, r.max.y, r.max.x),
        Axis::Vertical => r,
    }
}

/// A scroll area around one child. Defaults to vertical scrolling.
///
/// The child fills the viewport and can grow to its preferred size along the scroll
/// axis. A thin bar along the right or bottom edge shows where the view is when content
/// overflows; drag its thumb, or press beside it to move a page.
///
/// - The wheel scrolls three lines per notch and eases there over the theme's fast
///   duration; trackpads scroll by their exact distance.
/// - Page Up, Page Down, Home, End and the corresponding arrows scroll when the focused
///   widget inside does not use them.
/// - Keyboard focus reveals the new control, including inside nested areas.
/// - At either end, scrolling further passes to an enclosing scroll area.
///
/// Only content inside the area is painted or hit-tested, so a long list costs what its
/// visible rows cost.
pub struct ScrollArea {
    axis: Axis,
    shared: Rc<Shared>,
    given_offset: Option<Signal<f32>>,
    auto_hide: bool,
    /// The wheel's ease: its target, and the tween once a frame has started it.
    wheel: Option<(f32, Option<Tween>)>,
}

impl std::fmt::Debug for ScrollArea {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ScrollArea").finish_non_exhaustive()
    }
}

impl Default for ScrollArea {
    fn default() -> Self {
        Self::new()
    }
}

impl ScrollArea {
    /// A scroll area that keeps its own offset.
    #[must_use]
    pub fn new() -> Self {
        Self {
            axis: Axis::Vertical,
            shared: Rc::default(),
            given_offset: None,
            auto_hide: false,
            wheel: None,
        }
    }

    /// Scroll from left to right with a trackpad, wheel or arrow keys.
    /// A vertical wheel scrolls this area when no horizontal delta is supplied.
    /// Vertical trackpad movement passes through unless Shift is down.
    /// Nest inside a vertical [ScrollArea] to pan in both directions.
    #[must_use]
    pub fn horizontal() -> Self {
        Self {
            axis: Axis::Horizontal,
            ..Self::new()
        }
    }

    /// Uses `offset`, in logical pixels from the start, as the scroll position, so the
    /// application can read and set it. Values past either end are shown clamped.
    #[must_use]
    pub fn offset(mut self, offset: Signal<f32>) -> Self {
        self.given_offset = Some(offset);
        self
    }

    /// Only show the scrollbar while the pointer is inside the area or dragging the thumb.
    #[must_use]
    pub fn auto_hide(mut self) -> Self {
        self.auto_hide = true;
        self
    }

    /// The scroll area around `content`.
    pub fn with(self, content: impl Into<Element>) -> Element {
        let bar = ScrollBar {
            axis: self.axis,
            shared: self.shared.clone(),
            drag: None,
        };
        Element::new(self).child(content).child(bar).clip(true)
    }

    fn signal(&self) -> Option<Signal<f32>> {
        self.shared.offset()
    }

    /// Scrolls by `delta` pixels at once; returns false if already at that end.
    fn scroll_by(&mut self, delta: f32) -> bool {
        let Some(offset) = self.signal() else {
            return false;
        };
        let max = self.shared.extents_untracked().max_offset();
        let from = offset.get_untracked().clamp(0.0, max);
        let to = (from + delta).clamp(0.0, max);
        self.wheel = None;
        if to == from {
            return false;
        }
        offset.set(to);
        true
    }

    /// Eases toward `delta` past the current target; returns false if already at that
    /// end. The ease starts at the next animation frame, from that frame's time: the
    /// event's own clock is the last frame's, which may be long past.
    fn ease_by(&mut self, cx: &mut EventCx<'_>, delta: f32) -> bool {
        let Some(offset) = self.signal() else {
            return false;
        };
        let max = self.shared.extents_untracked().max_offset();
        let current = offset.get_untracked().clamp(0.0, max);
        let base = self.wheel.as_ref().map_or(current, |(target, _)| *target);
        let to = (base + delta).clamp(0.0, max);
        if to == base {
            return false;
        }
        if cx.styles().theme.motion.fast.is_zero() {
            self.wheel = None;
            offset.set(to);
            return true;
        }
        let tween = self.wheel.take().and_then(|(_, tween)| tween);
        self.wheel = Some((to, tween));
        cx.request_animation();
        true
    }
}

impl Widget for ScrollArea {
    fn mounted(&mut self, _cx: &mut EventCx<'_>) {
        let offset = self.given_offset.unwrap_or_else(|| signal(0.0));
        if self.auto_hide {
            self.shared.hover.set(Some(signal(false)));
        }
        self.shared.offset.set(Some(offset));
        self.shared.extents.set(Some(signal(Extents::default())));
    }

    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let content = cx.child_hints().first().copied().unwrap_or_default();
        let along = Extent::expanding(0.0, content.along(self.axis).preferred);
        match self.axis {
            Axis::Horizontal => SizeHint::new(along, content.height),
            Axis::Vertical => SizeHint::new(content.width, along),
        }
    }

    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let rect = orient(self.axis, cx.rect());
        let Some(content) = cx.child_hints().first().copied() else {
            return;
        };
        let extents = Extents {
            content: content.along(self.axis).preferred.max(rect.height()),
            viewport: rect.height(),
        };
        if let Some(e) = self.shared.extents.get() {
            e.set_if_changed(extents);
        }
        // Reading the offset here relayouts the area, and only the area, when it changes.
        let offset = self.signal().map_or(0.0, |o| o.get());
        let offset = offset.clamp(0.0, extents.max_offset()).round();
        cx.place_child(
            0,
            orient(
                self.axis,
                Rect::from_xywh(
                    rect.min.x,
                    rect.min.y - offset,
                    rect.width(),
                    extents.content,
                ),
            ),
        );
        let style = ScrollBarStyle::resolve(&cx.styles(), Interaction::default());
        let bar = if extents.max_offset() > 0.0 {
            Rect::from_xywh(
                rect.max.x - style.inset - style.width,
                rect.min.y + style.inset,
                style.width,
                (rect.height() - 2.0 * style.inset).max(0.0),
            )
        } else {
            Rect::ZERO
        };
        cx.place_child(1, orient(self.axis, bar));
    }

    fn reveal(&mut self, viewport: Rect, target: Rect) -> Rect {
        let (viewport, target) = (orient(self.axis, viewport), orient(self.axis, target));
        let top = target.y() - viewport.y();
        let bottom = target.max.y - viewport.max.y;
        let delta = if top < 0. || target.height() > viewport.height() {
            top
        } else {
            bottom.max(0.)
        };
        self.scroll_by(delta);
        orient(
            self.axis,
            target
                .translate(astra_core::Vec2::new(0., -delta))
                .intersect(viewport),
        )
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        let style = ScrollBarStyle::resolve(&cx.styles(), Interaction::default());
        let viewport = self.shared.extents_untracked().viewport;
        let page = (viewport - style.line_step).max(style.line_step);
        let moved = match event {
            Event::PointerEnter | Event::PointerLeave => {
                if let Some(h) = self.shared.hover.get() {
                    h.set_if_changed(matches!(event, Event::PointerEnter))
                }
                return Propagation::Continue;
            }
            Event::Scroll { delta, .. } => {
                let (x, y, lines) = match *delta {
                    ScrollDelta::Lines { x, y } => (x, y, true),
                    ScrollDelta::Pixels { x, y } => (x, y, false),
                };
                let amount = match self.axis {
                    Axis::Horizontal if x == 0. && (lines || cx.modifiers().shift) => y,
                    Axis::Horizontal => x,
                    Axis::Vertical => y,
                };
                if amount == 0. {
                    return Propagation::Continue;
                }
                if lines {
                    self.ease_by(cx, -amount * style.wheel_step)
                } else {
                    self.scroll_by(-amount)
                }
            }
            Event::Key(k) if k.pressed => {
                let key = &k.key;
                let (back, forward) = match self.axis {
                    Axis::Horizontal => (NamedKey::ArrowLeft, NamedKey::ArrowRight),
                    Axis::Vertical => (NamedKey::ArrowUp, NamedKey::ArrowDown),
                };
                if key.is(NamedKey::PageDown) {
                    self.scroll_by(page)
                } else if key.is(NamedKey::PageUp) {
                    self.scroll_by(-page)
                } else if key.is(forward) {
                    self.scroll_by(style.line_step)
                } else if key.is(back) {
                    self.scroll_by(-style.line_step)
                } else if key.is(NamedKey::Home) {
                    self.scroll_by(f32::NEG_INFINITY)
                } else if key.is(NamedKey::End) {
                    self.scroll_by(f32::INFINITY)
                } else {
                    false
                }
            }
            Event::AnimationFrame { elapsed } => {
                let now = *elapsed;
                let motion = cx.styles().theme.motion;
                let signal = self.signal();
                if let (Some((target, tween)), Some(offset)) = (&mut self.wheel, signal) {
                    let tween = tween.get_or_insert_with(|| Tween::new(offset.get_untracked()));
                    if tween.target() != *target {
                        tween.set_target(*target, now, motion.fast, Easing::EaseOut);
                    }
                    offset.set(tween.value(now));
                    if tween.is_running(now) {
                        cx.request_animation();
                    } else {
                        self.wheel = None;
                    }
                }
                return Propagation::Stop;
            }
            _ => return Propagation::Continue,
        };
        if moved {
            Propagation::Stop
        } else {
            Propagation::Continue
        }
    }

    fn role(&self) -> Role {
        Role::ScrollArea
    }
}

/// The bar of a scroll area, over the content along its scrolling axis.
struct ScrollBar {
    axis: Axis,
    shared: Rc<Shared>,
    /// While dragging: the pointer's coordinate and the offset when the drag began.
    drag: Option<(f32, f32)>,
}

impl ScrollBar {
    /// The thumb within the bar's rectangle, for `offset`.
    fn thumb(&self, bar: Rect, extents: Extents, offset: f32, style: &ScrollBarStyle) -> Rect {
        let max = extents.max_offset();
        if max <= 0.0 || extents.content <= 0.0 {
            return Rect::ZERO;
        }
        let bar = orient(self.axis, bar);
        let length = (bar.height() * extents.viewport / extents.content)
            .max(style.min_thumb)
            .min(bar.height());
        let top = bar.min.y + (bar.height() - length) * (offset.clamp(0.0, max) / max);
        orient(
            self.axis,
            Rect::from_xywh(bar.min.x, top.round(), bar.width(), length.round()),
        )
    }
}

impl Widget for ScrollBar {
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        if self.drag.is_none() && self.shared.hover.get().is_some_and(|h| !h.get()) {
            return;
        }
        let extents = self.shared.extents();
        let offset = self.shared.offset().map_or(0.0, |o| o.get());
        let state = Interaction {
            hovered: cx.is_hovered(),
            pressed: self.drag.is_some(),
            ..Interaction::default()
        };
        let style = ScrollBarStyle::resolve(&cx.styles(), state);
        let bar = cx.rect();
        if style.track.a > 0.0 {
            cx.list()
                .fill_rounded_rect(bar, style.width / 2.0, style.track);
        }
        let thumb = self.thumb(bar, extents, offset, &style);
        if !thumb.is_empty() {
            cx.list()
                .fill_rounded_rect(thumb, style.width / 2.0, style.thumb);
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        let Some(offset) = self.shared.offset() else {
            return Propagation::Continue;
        };
        let style = ScrollBarStyle::resolve(&cx.styles(), Interaction::default());
        let extents = self.shared.extents_untracked();
        let bar = cx.rect();
        let coord = |point: astra_core::Point| match self.axis {
            Axis::Horizontal => point.x,
            Axis::Vertical => point.y,
        };
        match event {
            Event::PointerDown {
                button: PointerButton::Primary,
                position,
                ..
            } => {
                let current = offset.get_untracked().clamp(0.0, extents.max_offset());
                let thumb = self.thumb(bar, extents, current, &style);
                if coord(*position) < coord(thumb.min) {
                    offset.set((current - extents.viewport).max(0.0));
                } else if coord(*position) >= coord(thumb.max) {
                    offset.set((current + extents.viewport).min(extents.max_offset()));
                } else {
                    self.drag = Some((coord(*position), current));
                    cx.request_paint();
                }
                Propagation::Stop
            }
            Event::PointerMove { position } => {
                if let Some((start_position, start_offset)) = self.drag {
                    let thumb = self.thumb(bar, extents, start_offset, &style);
                    let travel =
                        orient(self.axis, bar).height() - orient(self.axis, thumb).height();
                    if travel > 0.0 {
                        let per_pixel = extents.max_offset() / travel;
                        let to = start_offset + (coord(*position) - start_position) * per_pixel;
                        offset.set(to.clamp(0.0, extents.max_offset()));
                    }
                }
                Propagation::Stop
            }
            Event::PointerUp {
                button: PointerButton::Primary,
                ..
            } => {
                if self.drag.take().is_some() {
                    cx.request_paint();
                }
                Propagation::Stop
            }
            Event::Key(k) if k.pressed && k.key.is(NamedKey::Escape) => {
                if let Some((_, start)) = self.drag.take() {
                    offset.set(start);
                    cx.request_paint();
                    return Propagation::Stop;
                }
                Propagation::Continue
            }
            _ => Propagation::Continue,
        }
    }

    fn role(&self) -> Role {
        Role::ScrollBar
    }

    fn value(&self) -> Option<String> {
        let extents = self.shared.extents_untracked();
        let offset = self.shared.offset().map_or(0.0, |o| o.get_untracked());
        let max = extents.max_offset();
        (max > 0.0).then(|| format!("{:.0}%", 100.0 * offset.clamp(0.0, max) / max))
    }
}
