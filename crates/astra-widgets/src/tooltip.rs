//! Tooltip: a short text that appears when the pointer rests on a widget.

use astra_core::{Point, Rect, Size, Vec2};
use astra_layout::{Extent, SizeHint};
use astra_render::{Border, BoxShadow};
use astra_style::TooltipStyle;
use astra_ui::{
    ArrangeCx, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Role, TimerId, Widget,
    WidgetId,
};

use crate::common::{Prop, TextCache};

/// Shows `text` near the pointer once it has rested on the wrapped widget for the
/// theme's tooltip delay.
///
/// The tip appears below the pointer, shifted to stay inside the window, or above it when
/// there is no room below. It takes no pointer input and no focus, and it closes when the
/// pointer leaves, and on any press, key or scroll. Moving the pointer restarts the wait,
/// and nothing shows while a press is held.
#[derive(Debug)]
pub struct Tooltip {
    text: Prop<String>,
    timer: Option<TimerId>,
    layer: Option<WidgetId>,
}

impl Tooltip {
    /// A tooltip reading `text`.
    pub fn new(text: impl Into<Prop<String>>) -> Self {
        Self {
            text: text.into(),
            timer: None,
            layer: None,
        }
    }

    /// The tooltip around `content`.
    pub fn with(self, content: impl Into<Element>) -> Element {
        Element::new(self).child(content)
    }

    fn restart(&mut self, cx: &mut EventCx<'_>) {
        if let Some(timer) = self.timer.take() {
            cx.cancel_timer(timer);
        }
        let delay = cx.styles().theme.motion.tooltip_delay;
        self.timer = Some(cx.start_timer(delay));
    }

    fn hide(&mut self, cx: &mut EventCx<'_>) {
        if let Some(timer) = self.timer.take() {
            cx.cancel_timer(timer);
        }
        if let Some(layer) = self.layer.take()
            && cx.is_layer_open(layer)
        {
            cx.close_layer(layer);
        }
    }

    fn is_showing(&self, cx: &EventCx<'_>) -> bool {
        self.layer.is_some_and(|l| cx.is_layer_open(l))
    }
}

impl Widget for Tooltip {
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        match event {
            Event::PointerEnter => self.restart(cx),
            Event::PointerMove { .. } => {
                if !self.is_showing(cx) {
                    self.restart(cx);
                }
            }
            Event::PointerLeave => self.hide(cx),
            Event::Timer(id) if Some(*id) == self.timer => {
                self.timer = None;
                let text = self.text.get_untracked();
                if let Some(pointer) = cx.pointer()
                    && !cx.is_pointer_captured()
                    && !text.is_empty()
                {
                    let layer = Element::new(TipLayer { pointer }).child(TipCard {
                        text,
                        cache: TextCache::default(),
                    });
                    self.layer = Some(cx.open_transient_layer(layer));
                }
                return Propagation::Stop;
            }
            _ => {}
        }
        Propagation::Continue
    }
}

/// The root of an open tip's layer: covers the window and places the card by the pointer.
struct TipLayer {
    pointer: Point,
}

impl Widget for TipLayer {
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let Some(hint) = cx.child_hints().first() else {
            return;
        };
        let style = TooltipStyle::resolve(&cx.styles());
        let window = cx.rect();
        let size = Size::new(hint.width.preferred, hint.height.preferred);
        let m = style.edge_margin;
        let x = self
            .pointer
            .x
            .min(window.max.x - m - size.width)
            .max(window.min.x + m);
        let below = self.pointer.y + style.pointer_gap;
        let y = if below + size.height <= window.max.y - m {
            below
        } else {
            (self.pointer.y - m - size.height).max(window.min.y + m)
        };
        cx.place_child(
            0,
            Rect::from_xywh(x.round(), y.round(), size.width, size.height),
        );
    }

    fn hit_test(&self, _point: Point, _rect: Rect) -> bool {
        false
    }
}

/// The card with the text.
struct TipCard {
    text: String,
    cache: TextCache,
}

impl Widget for TipCard {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let style = TooltipStyle::resolve(&cx.styles());
        let text = self.cache.get(cx.fonts(), &self.text, &style.text).size();
        let (px, py) = style.padding;
        let b = style.border_width;
        SizeHint::new(
            Extent::fixed((text.width + 2.0 * (px + b)).ceil()),
            Extent::fixed((text.height + 2.0 * (py + b)).ceil()),
        )
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let style = TooltipStyle::resolve(&cx.styles());
        let rect = cx.rect();
        if style.shadow.a > 0.0 {
            cx.list().box_shadow(
                rect,
                style.radius,
                BoxShadow {
                    offset: Vec2::new(0.0, 2.0),
                    blur: style.shadow_blur,
                    spread: 0.0,
                    color: style.shadow,
                },
            );
        }
        cx.list().rounded_rect(
            rect,
            style.radius,
            style.background,
            Some(Border::new(style.border_width, style.border)),
        );
        let layout = self.cache.get(cx.fonts(), &self.text, &style.text);
        let (px, py) = style.padding;
        let b = style.border_width;
        let origin = Point::new(rect.min.x + b + px, rect.min.y + b + py);
        cx.list().text(origin, &layout, style.text_color);
    }

    fn hit_test(&self, _point: Point, _rect: Rect) -> bool {
        false
    }

    fn role(&self) -> Role {
        Role::ToolTip
    }

    fn label(&self) -> Option<String> {
        Some(self.text.clone())
    }
}
