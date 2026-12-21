//! Two resizable panes.
use crate::Prop;
use astra_core::{CursorIcon, NamedKey, Point, PointerButton, Rect};
use astra_layout::{Axis, Extent, SizeHint};
use astra_reactive::Signal;
use astra_style::ShellStyle;
use astra_ui::{ArrangeCx, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget};
use std::{cell::Cell, rc::Rc};

/// Two panes separated by a draggable handle. The signal is the first pane's
/// requested size in logical pixels, preserved when the window shrinks.
pub struct Splitter {
    axis: Axis,
    size: Signal<f32>,
    limits: Rc<Cell<(f32, f32)>>,
    minimum: (f32, f32),
    collapsed: Prop<bool>,
    auto_hide: bool,
}
impl Splitter {
    /// Choose the direction in which panes are laid out.
    #[must_use]
    pub fn new(axis: Axis, size: Signal<f32>) -> Self {
        Self {
            axis,
            size,
            limits: Default::default(),
            minimum: (0., 0.),
            collapsed: false.into(),
            auto_hide: false,
        }
    }
    /// Minimum size of each pane along the split.
    #[must_use]
    pub fn minimum(mut self, first: f32, second: f32) -> Self {
        self.minimum = (first.max(0.), second.max(0.));
        self
    }
    /// Hide the first pane and handle while collapsed.
    #[must_use]
    pub fn collapsed(mut self, collapsed: impl Into<Prop<bool>>) -> Self {
        self.collapsed = collapsed.into();
        self
    }
    /// Draw the divider only when hovered, focused or dragged.
    #[must_use]
    pub fn auto_hide(mut self) -> Self {
        self.auto_hide = true;
        self
    }
    /// Build the two panes.
    pub fn with(self, first: impl Into<Element>, second: impl Into<Element>) -> Element {
        let handle = Grip {
            axis: self.axis,
            size: self.size,
            limits: self.limits.clone(),
            drag: None,
            auto_hide: self.auto_hide,
        };
        Element::new(self)
            .child(first)
            .child(handle)
            .child(second)
            .clip(true)
    }
}
impl Widget for Splitter {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let hints = cx.child_hints();
        if hints.len() < 3 {
            return SizeHint::default();
        }
        let main = Extent::expanding(0., self.size.get() + hints[2].along(self.axis).preferred);
        let cross = Extent::expanding(
            0.,
            hints[2]
                .along(self.axis.cross())
                .preferred
                .max(hints[0].along(self.axis.cross()).preferred),
        );
        if self.axis == Axis::Horizontal {
            SizeHint::new(main, cross)
        } else {
            SizeHint::new(cross, main)
        }
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        if self.collapsed.get() {
            cx.place_child(0, Rect::ZERO);
            cx.place_child(1, Rect::ZERO);
            cx.place_child(2, r);
            return;
        }
        let horizontal = self.axis == Axis::Horizontal;
        let length = if horizontal { r.width() } else { r.height() };
        let gap = ShellStyle::resolve(&cx.styles()).splitter_gap.min(length);
        let space = length - gap;
        let max = (space - self.minimum.1).max(0.);
        let min = self.minimum.0.min(max);
        self.limits.set((min, max));
        let pos = self.size.get().clamp(min, max);
        for (i, (a, b)) in [(0., pos), (pos, pos + gap), (pos + gap, length)]
            .into_iter()
            .enumerate()
        {
            cx.place_child(
                i,
                if horizontal {
                    Rect::new(r.x() + a, r.y(), r.x() + b, r.max.y)
                } else {
                    Rect::new(r.x(), r.y() + a, r.max.x, r.y() + b)
                },
            );
        }
    }
    fn role(&self) -> Role {
        Role::Group
    }
}
struct Grip {
    auto_hide: bool,
    axis: Axis,
    size: Signal<f32>,
    limits: Rc<Cell<(f32, f32)>>,
    drag: Option<(f32, f32)>,
}
impl Widget for Grip {
    fn role(&self) -> Role {
        Role::Splitter
    }
    fn label(&self) -> Option<String> {
        Some("Resize panes".into())
    }
    fn value(&self) -> Option<String> {
        Some(self.size.get_untracked().to_string())
    }
    fn accepts_focus(&self) -> bool {
        true
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let s = cx.styles();
        let r = cx.rect();
        let color = if cx.shows_focus() || cx.is_pressed() {
            s.theme.anchors.accent
        } else if cx.is_hovered() {
            s.theme.anchors.text_muted
        } else if self.auto_hide {
            return;
        } else {
            s.palette.separator
        };
        let (a, b) = if self.axis == Axis::Horizontal {
            (
                Point::new(r.center().x, r.y()),
                Point::new(r.center().x, r.max.y),
            )
        } else {
            (
                Point::new(r.x(), r.center().y),
                Point::new(r.max.x, r.center().y),
            )
        };
        if let Some((length, width)) = ShellStyle::resolve(&s).handle {
            let c = r.center();
            let (w, h) = if self.axis == Axis::Horizontal {
                (width, length.min(r.height()))
            } else {
                (length.min(r.width()), width)
            };
            let handle = Rect::from_xywh(c.x - w / 2., c.y - h / 2., w, h);
            cx.list().fill_rounded_rect(handle, width / 2., color);
            return;
        }
        cx.list().line(a, b, s.theme.metrics.border_width, color);
    }
    fn event(&mut self, cx: &mut EventCx<'_>, e: &Event) -> Propagation {
        let horizontal = self.axis == Axis::Horizontal;
        let coord = |p: Point| if horizontal { p.x } else { p.y };
        let (min, max) = self.limits.get();
        let size = self.size.get_untracked().clamp(min, max);
        match e {
            Event::PointerDown {
                button: PointerButton::Primary,
                position,
                ..
            } => self.drag = Some((coord(*position), size)),
            Event::PointerMove { position } => {
                cx.set_cursor(if horizontal {
                    CursorIcon::ResizeHorizontal
                } else {
                    CursorIcon::ResizeVertical
                });
                if let Some((from, start)) = self.drag
                    && cx.is_pressed()
                {
                    self.size
                        .set((start + coord(*position) - from).clamp(min, max))
                }
            }
            Event::PointerUp { .. } => self.drag = None,
            Event::Key(k) if k.pressed => {
                let step = cx.styles().theme.metrics.spacing;
                let (less, more) = if horizontal {
                    (NamedKey::ArrowLeft, NamedKey::ArrowRight)
                } else {
                    (NamedKey::ArrowUp, NamedKey::ArrowDown)
                };
                if k.key.is(NamedKey::Escape)
                    && let Some((_, old)) = self.drag.take()
                {
                    self.size.set(old)
                } else if k.key.is(less) {
                    self.size.set((size - step).max(min))
                } else if k.key.is(more) {
                    self.size.set((size + step).min(max))
                } else {
                    return Propagation::Continue;
                }
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }
}
