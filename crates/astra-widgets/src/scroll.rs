//! Scroll area: shows a window onto content taller than the space it is given.

use std::cell::Cell;
use std::rc::Rc;

use astra_core::{Easing, NamedKey, PointerButton, Rect, ScrollDelta};
use astra_layout::{Extent, SizeHint};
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

/// A vertical scroll area around one child.
///
/// The child gets the area's width and its own preferred height, or the area's height if
/// that is more; the area shows the part at the scroll offset and clips the rest. A thin
/// bar at the right edge, over the content, shows where the view is when the content
/// overflows; drag its thumb, or press beside it to move a page.
///
/// - The wheel scrolls three lines per notch and eases there over the theme's fast
///   duration; trackpads scroll by their exact distance.
/// - Page Up, Page Down, Home, End and the up and down arrows scroll when the focused
///   widget inside does not use them.
/// - At either end, scrolling further passes to an enclosing scroll area.
///
/// Only content inside the area is painted or hit-tested, so a long list costs what its
/// visible rows cost.
pub struct ScrollArea {
    shared: Rc<Shared>,
    given_offset: Option<Signal<f32>>,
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
            shared: Rc::default(),
            given_offset: None,
            wheel: None,
        }
    }

    /// Uses `offset`, in logical pixels from the top, as the scroll position, so the
    /// application can read and set it. Values past either end are shown clamped.
    #[must_use]
    pub fn offset(mut self, offset: Signal<f32>) -> Self {
        self.given_offset = Some(offset);
        self
    }

    /// The scroll area around `content`.
    pub fn with(self, content: impl Into<Element>) -> Element {
        let bar = ScrollBar {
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
        self.shared.offset.set(Some(offset));
        self.shared.extents.set(Some(signal(Extents::default())));
    }

    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let content = cx.child_hints().first().copied().unwrap_or_default();
        SizeHint::new(
            content.width,
            Extent::expanding(0.0, content.height.preferred),
        )
    }

    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let rect = cx.rect();
        let Some(content) = cx.child_hints().first().copied() else {
            return;
        };
        let extents = Extents {
            content: content.height.preferred.max(rect.height()),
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
            Rect::from_xywh(
                rect.min.x,
                rect.min.y - offset,
                rect.width(),
                extents.content,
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
        cx.place_child(1, bar);
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        let style = ScrollBarStyle::resolve(&cx.styles(), Interaction::default());
        let viewport = self.shared.extents_untracked().viewport;
        let page = (viewport - style.line_step).max(style.line_step);
        let moved = match event {
            Event::Scroll { delta, .. } => match *delta {
                ScrollDelta::Lines { y, .. } => {
                    if y == 0.0 {
                        return Propagation::Continue;
                    }
                    self.ease_by(cx, -y * style.wheel_step)
                }
                ScrollDelta::Pixels { y, .. } => {
                    if y == 0.0 {
                        return Propagation::Continue;
                    }
                    self.scroll_by(-y)
                }
            },
            Event::Key(k) if k.pressed => {
                let key = &k.key;
                if key.is(NamedKey::PageDown) {
                    self.scroll_by(page)
                } else if key.is(NamedKey::PageUp) {
                    self.scroll_by(-page)
                } else if key.is(NamedKey::ArrowDown) {
                    self.scroll_by(style.line_step)
                } else if key.is(NamedKey::ArrowUp) {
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

/// The bar of a scroll area, over the content at its right edge.
struct ScrollBar {
    shared: Rc<Shared>,
    /// While dragging: the pointer's y and the offset when the drag began.
    drag: Option<(f32, f32)>,
}

impl ScrollBar {
    /// The thumb within the bar's rectangle, for `offset`.
    fn thumb(&self, bar: Rect, extents: Extents, offset: f32, style: &ScrollBarStyle) -> Rect {
        let max = extents.max_offset();
        if max <= 0.0 || extents.content <= 0.0 {
            return Rect::ZERO;
        }
        let length = (bar.height() * extents.viewport / extents.content)
            .max(style.min_thumb)
            .min(bar.height());
        let top = bar.min.y + (bar.height() - length) * (offset.clamp(0.0, max) / max);
        Rect::from_xywh(bar.min.x, top.round(), bar.width(), length.round())
    }
}

impl Widget for ScrollBar {
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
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
        match event {
            Event::PointerDown {
                button: PointerButton::Primary,
                position,
                ..
            } => {
                let current = offset.get_untracked().clamp(0.0, extents.max_offset());
                let thumb = self.thumb(bar, extents, current, &style);
                if position.y < thumb.min.y {
                    offset.set((current - extents.viewport).max(0.0));
                } else if position.y >= thumb.max.y {
                    offset.set((current + extents.viewport).min(extents.max_offset()));
                } else {
                    self.drag = Some((position.y, current));
                    cx.request_paint();
                }
                Propagation::Stop
            }
            Event::PointerMove { position } => {
                if let Some((start_y, start_offset)) = self.drag {
                    let thumb = self.thumb(bar, extents, start_offset, &style);
                    let travel = bar.height() - thumb.height();
                    if travel > 0.0 {
                        let per_pixel = extents.max_offset() / travel;
                        let to = start_offset + (position.y - start_y) * per_pixel;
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
