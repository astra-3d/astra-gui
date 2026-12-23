//! Tooltip: a short text that appears when the pointer rests on a widget.

use astra_core::{Point, Rect, Size, Vec2};
use astra_render::{Border, BoxShadow};
use astra_style::TooltipStyle;
use astra_text::TextLayout;
use astra_ui::{
    ArrangeCx, Element, Event, EventCx, PaintCx, Propagation, Role, TimerId, Widget, WidgetId,
};
use std::{cell::RefCell, rc::Rc, sync::Arc};

use crate::common::{Prop, TextCache};

/// Shows `text` near the pointer once it has rested on the wrapped widget for the
/// theme's tooltip delay. Nearby tips show immediately after leaving a visible one.
/// Explicit line breaks are preserved and long lines wrap to fit the window.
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
        let delay = cx.tooltip_delay();
        self.timer = Some(cx.start_timer(delay));
    }

    fn hide(&mut self, cx: &mut EventCx<'_>) {
        if let Some(timer) = self.timer.take() {
            cx.cancel_timer(timer);
        }
        if let Some(layer) = self.layer.take()
            && cx.is_layer_open(layer)
        {
            cx.tooltip_left();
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
                    // A press that opened a menu may not have come by here.
                    && !cx.is_covered()
                    && !text.is_empty()
                {
                    let card = Rc::new(TipCard {
                        text,
                        layout: RefCell::default(),
                    });
                    let layer = Element::new(TipLayer {
                        pointer,
                        card: card.clone(),
                        cache: TextCache::default(),
                    })
                    .child(TipContent(card));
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
    card: Rc<TipCard>,
    cache: TextCache,
}

impl Widget for TipLayer {
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let style = TooltipStyle::resolve(&cx.styles());
        let window = cx.rect();
        let m = style.edge_margin;
        let (px, py) = style.padding;
        let dx = 2. * (px + style.border_width);
        let dy = 2. * (py + style.border_width);
        let available = (window.width() - 2. * m).max(0.);
        let width = style.max_width.min(available - dx).max(1.);
        let layout = self
            .cache
            .get_wrapped(cx.fonts(), &self.card.text, &style.text, Some(width));
        let size = Size::new(
            (layout.size().width + dx).ceil().min(available),
            (layout.size().height + dy)
                .ceil()
                .min((window.height() - 2. * m).max(0.)),
        );
        self.card.layout.replace(Some(layout));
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
    layout: RefCell<Option<Arc<TextLayout>>>,
}

struct TipContent(Rc<TipCard>);

impl Widget for TipContent {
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
        let layout = self.0.layout.borrow();
        let Some(layout) = layout.as_ref() else {
            return;
        };
        let (px, py) = style.padding;
        let b = style.border_width;
        let origin = Point::new(rect.min.x + b + px, rect.min.y + b + py);
        cx.list().push_clip(rect);
        cx.list().text(origin, layout, style.text_color);
        cx.list().pop_clip();
    }

    fn hit_test(&self, _point: Point, _rect: Rect) -> bool {
        false
    }

    fn role(&self) -> Role {
        Role::ToolTip
    }

    fn label(&self) -> Option<String> {
        Some(self.0.text.clone())
    }
}
