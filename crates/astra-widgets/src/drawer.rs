//! Drawer: a panel at a side of the window that slides open and shut.

use astra_core::Rect;
use astra_layout::{Extent, SizeHint};
use astra_reactive::Signal;
use astra_ui::{ArrangeCx, Element, MeasureCx, Role, Tween, Widget};

/// The side of the window a [`Drawer`] is at, toward which it slides shut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Side {
    Left,
    Right,
    Bottom,
}

/// A panel that slides open and shut as `open` changes, such as a sidebar.
///
/// It takes its size along the axis it slides on from the application, and between open
/// and shut asks its container for part of that size, so its neighbours fill the room it
/// leaves. The content keeps its full size and slides with the edge instead of being
/// squeezed. Shut, it takes no room, input or focus.
#[derive(Debug)]
pub struct Drawer {
    open: Signal<bool>,
    side: Side,
    size: f32,
    slide: Option<Tween>,
}

impl Drawer {
    /// A drawer at `side`, `size` wide (tall at the bottom), open while `open` is true.
    #[must_use]
    pub fn new(side: Side, size: f32, open: Signal<bool>) -> Self {
        Self {
            open,
            side,
            size,
            slide: None,
        }
    }

    /// The drawer around `content`.
    pub fn with(self, content: impl Into<Element>) -> Element {
        Element::new(self).child(content).clip(true)
    }
}

impl Widget for Drawer {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let target = if self.open.get() { 1.0 } else { 0.0 };
        let now = cx.elapsed();
        let motion = cx.styles().theme.motion;
        // It opens the window as it is, without sliding.
        let slide = self.slide.get_or_insert_with(|| Tween::new(target));
        slide.set_target(target, now, motion.normal, motion.easing);
        let shown = (self.size * slide.value(now)).round();
        if slide.is_running(now) {
            cx.animate();
        }
        let along = Extent::fixed(shown);
        let across = Extent::expanding(0.0, 0.0).with_stretch(1.0);
        match self.side {
            Side::Left | Side::Right => SizeHint::new(along, across),
            Side::Bottom => SizeHint::new(across, along),
        }
    }

    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        let content = match self.side {
            // The edge that moves is the one toward the window's middle.
            Side::Left => Rect::new(r.max.x - self.size, r.min.y, r.max.x, r.max.y),
            Side::Right => Rect::new(r.min.x, r.min.y, r.min.x + self.size, r.max.y),
            Side::Bottom => Rect::new(r.min.x, r.min.y, r.max.x, r.min.y + self.size),
        };
        cx.place_child(0, content);
    }

    fn role(&self) -> Role {
        Role::Group
    }
}
