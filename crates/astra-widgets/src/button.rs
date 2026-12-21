//! Push button.

use astra_core::{CursorIcon, NamedKey, PointerButton};
use astra_layout::{Extent, SizeHint};
use astra_style::{ButtonStyle, Interaction, Styles};
use astra_ui::{Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget};

use crate::common::{
    Prop, StateTweens, TextCache, blended_frame, interaction, paint_frame, text_origin,
};

/// A button that runs an action when clicked, or activated with Space or Enter while
/// focused.
///
/// A click counts only if the primary button is released over the button; releasing
/// elsewhere, or pressing Escape while held, cancels it.
pub struct Button {
    text: Prop<String>,
    disabled: Prop<bool>,
    on_click: Box<dyn FnMut()>,
    primary: bool,
    cancelled: bool,
    cache: TextCache,
    tweens: StateTweens,
}

impl Button {
    /// A button labelled `text` that calls `on_click` when activated.
    pub fn new(text: impl Into<Prop<String>>, on_click: impl FnMut() + 'static) -> Self {
        Self {
            text: text.into(),
            disabled: Prop::Fixed(false),
            on_click: Box::new(on_click),
            primary: false,
            cancelled: false,
            cache: TextCache::default(),
            tweens: StateTweens::default(),
        }
    }

    /// Fills the button with the accent colour, for a view's main action. Use one per view.
    #[must_use]
    pub fn primary(mut self) -> Self {
        self.primary = true;
        self
    }

    fn style(&self, styles: &Styles, state: Interaction) -> ButtonStyle {
        if self.primary {
            ButtonStyle::primary(styles, state)
        } else {
            ButtonStyle::resolve(styles, state)
        }
    }

    /// Disables the button while `disabled` is true.
    #[must_use]
    pub fn disabled(mut self, disabled: impl Into<Prop<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }
}

impl std::fmt::Debug for Button {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Button")
            .field("text", &self.text)
            .finish_non_exhaustive()
    }
}

impl Widget for Button {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let style = self.style(&cx.styles(), Default::default());
        let text = self.text.get();
        let size = self.cache.get(cx.fonts(), &text, &style.text).size();
        let width = (size.width + 2.0 * style.padding).ceil();
        // Like a Qt push button: it may grow to fill the width a layout offers across
        // its axis, but takes no spare room along it.
        SizeHint::new(
            Extent::new(width.min(2.0 * style.padding), width).with_max(f32::INFINITY),
            Extent::fixed(style.height),
        )
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let state = interaction(cx, self.disabled.get(), false);
        let state = Interaction {
            pressed: state.pressed && !self.cancelled,
            ..state
        };
        let styles = cx.styles();
        let style = self.style(&styles, state);
        let amounts = self.tweens.update(cx, &styles, state);
        let frame = blended_frame(|s| self.style(&styles, s).frame, state, amounts);
        let text = self.text.get();
        let layout = self.cache.get(cx.fonts(), &text, &style.text);
        let rect = cx.rect();
        paint_frame(cx.list(), rect, &frame);
        let x = (rect.center().x - layout.size().width / 2.0).round();
        let origin = text_origin(rect, &layout, x.max(rect.min.x));
        cx.list().push_clip(rect);
        cx.list().text(origin, &layout, style.text_color);
        cx.list().pop_clip();
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        if self.disabled.get_untracked() {
            return Propagation::Continue;
        }
        match event {
            Event::PointerMove { .. } => {
                cx.set_cursor(CursorIcon::Pointer);
                Propagation::Continue
            }
            Event::PointerDown {
                button: PointerButton::Primary,
                ..
            } => {
                self.cancelled = false;
                Propagation::Stop
            }
            Event::PointerUp {
                button: PointerButton::Primary,
                position,
            } => {
                if !self.cancelled && cx.rect().contains(*position) {
                    (self.on_click)();
                }
                self.cancelled = false;
                Propagation::Stop
            }
            Event::Key(k) if k.pressed => {
                if k.key.is(NamedKey::Escape) && cx.is_pressed() {
                    self.cancelled = true;
                    cx.request_paint();
                    Propagation::Stop
                } else if !k.repeat && (k.key.is(NamedKey::Space) || k.key.is(NamedKey::Enter)) {
                    (self.on_click)();
                    Propagation::Stop
                } else {
                    Propagation::Continue
                }
            }
            _ => Propagation::Continue,
        }
    }

    fn accepts_focus(&self) -> bool {
        !self.disabled.get_untracked()
    }

    fn role(&self) -> Role {
        Role::Button
    }

    fn label(&self) -> Option<String> {
        Some(self.text.get_untracked())
    }
}
