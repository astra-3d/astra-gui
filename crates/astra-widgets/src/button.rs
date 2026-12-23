//! Push button.

use astra_layout::{Extent, SizeHint};
use astra_style::{ButtonStyle, Interaction, Styles};
use astra_ui::{AccessState, Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget};

use crate::common::{
    Prop, StateTweens, TextCache, blended_frame, interaction, paint_frame, text_origin,
};
use crate::icon_button::{Click, click};

enum Shape {
    Standard,
    Flat,
    Pill,
    Dialog,
}

/// A button that runs an action when clicked, or activated with Space or Enter while
/// focused.
///
/// A click counts only if the primary button is released over the button; releasing
/// elsewhere, or pressing Escape while held, cancels it.
pub struct Button {
    text: Prop<String>,
    disabled: Prop<bool>,
    loading: Prop<bool>,
    selected: Option<Prop<bool>>,
    on_click: Box<dyn FnMut(&mut EventCx<'_>)>,
    primary: bool,
    shape: Shape,
    trailing: Option<crate::Icon>,
    cancelled: bool,
    cache: TextCache,
    tweens: StateTweens,
}

impl Button {
    /// A button labelled `text` that calls `on_click` when activated.
    pub fn new(text: impl Into<Prop<String>>, mut on_click: impl FnMut() + 'static) -> Self {
        Self::with_context(text, move |_| on_click())
    }

    /// An action that can open a menu or dialog through the event context.
    pub fn with_context(
        text: impl Into<Prop<String>>,
        on_click: impl FnMut(&mut EventCx<'_>) + 'static,
    ) -> Self {
        Self {
            text: text.into(),
            disabled: Prop::Fixed(false),
            loading: false.into(),
            selected: None,
            on_click: Box::new(on_click),
            primary: false,
            shape: Shape::Standard,
            trailing: None,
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

    /// Makes the button show whether something is on: it fills with the accent colour
    /// while `selected` is true.
    #[must_use]
    pub fn selected(mut self, selected: impl Into<Prop<bool>>) -> Self {
        self.selected = Some(selected.into());
        self
    }

    /// Use the compact, rounded toolbar shape.
    #[must_use]
    pub fn pill(mut self) -> Self {
        self.shape = Shape::Pill;
        self
    }

    /// Without a light edge or a shadow, for calm panels.
    #[must_use]
    pub fn flat(mut self) -> Self {
        self.shape = Shape::Flat;
        self
    }

    pub(crate) fn dialog_action(mut self) -> Self {
        self.shape = Shape::Dialog;
        self
    }

    /// Place an icon after the label.
    #[must_use]
    pub fn trailing_icon(mut self, icon: crate::Icon) -> Self {
        self.trailing = Some(icon);
        self
    }

    fn style(&self, styles: &Styles, state: Interaction) -> ButtonStyle {
        let style = if self.primary {
            ButtonStyle::primary(styles, state)
        } else {
            ButtonStyle::resolve(styles, state)
        };
        match self.shape {
            Shape::Standard => style,
            Shape::Flat => style.flat(),
            Shape::Pill => style.pill(styles),
            Shape::Dialog => style.dialog(styles),
        }
    }

    /// Show a spinner and block interaction while work is in progress.
    /// An explicitly disabled control stays disabled after loading ends.
    #[must_use]
    pub fn loading(mut self, loading: impl Into<Prop<bool>>) -> Self {
        self.loading = loading.into();
        self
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
        let suffix = if self.trailing.is_some() {
            style.text.size + cx.styles().theme.metrics.row_spacing
        } else {
            0.
        };
        let width = (size.width + 2.0 * style.padding + suffix)
            .ceil()
            .max(style.min_width);
        // Like a Qt push button: it may grow to fill the width a layout offers across
        // its axis, but takes no spare room along it.
        SizeHint::new(
            Extent::new(width.min(2.0 * style.padding), width).with_max(f32::INFINITY),
            Extent::fixed(style.height),
        )
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let loading = self.loading.get();
        let selected = self.selected.as_ref().is_some_and(Prop::get);
        let mut state = interaction(cx, self.disabled.get(), selected);
        if state.disabled || loading {
            self.cancelled = true;
            if cx.has_focus() {
                cx.request_animation();
            }
        }
        if loading {
            state.pressed = false;
            state.hovered = false;
            state.focused = false;
        }
        let state = Interaction {
            pressed: state.pressed && !self.cancelled,
            ..state
        };
        let styles = cx.styles();
        let style = self.style(&styles, state);
        let amounts = self.tweens.update(cx, &styles, state);
        let frame = blended_frame(|s| self.style(&styles, s).frame, state, amounts);
        let rect = cx.rect();
        paint_frame(cx.list(), rect, &frame);
        if loading && !state.disabled {
            crate::spinner::paint(
                cx,
                rect,
                astra_style::SpinnerStyle::resolve(&styles),
                style.text_color,
            );
            return;
        }
        let text = self.text.get();
        let suffix = if self.trailing.is_some() {
            style.text.size + styles.theme.metrics.row_spacing
        } else {
            0.
        };
        let layout = self.cache.get_elided(
            cx.fonts(),
            &text,
            &style.text,
            (rect.width() - suffix).max(0.),
        );
        let x = (rect.center().x - (layout.size().width + suffix) / 2.0).round();
        let origin = text_origin(rect, &layout, x.max(rect.min.x));
        cx.list().push_clip(rect);
        cx.list().text(origin, &layout, style.text_color);
        if let Some(icon) = self.trailing {
            let d = style.text.size;
            icon.paint(
                cx.list(),
                astra_core::Rect::from_xywh(
                    origin.x + layout.size().width + styles.theme.metrics.row_spacing,
                    rect.center().y - d / 2.,
                    d,
                    d,
                ),
                style.text_color,
            );
        }
        cx.list().pop_clip();
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        if !self.accepts_focus() {
            self.cancelled = true;
            if cx.has_focus() {
                cx.release_focus();
            }
            return Propagation::Continue;
        }
        match click(cx, event, &mut self.cancelled) {
            Click::Activated => {
                (self.on_click)(cx);
                Propagation::Stop
            }
            Click::Handled => Propagation::Stop,
            Click::Ignored => Propagation::Continue,
        }
    }

    fn accepts_focus(&self) -> bool {
        !self.disabled.get_untracked() && !self.loading.get_untracked()
    }

    fn access_state(&self) -> AccessState {
        AccessState {
            disabled: self.disabled.get_untracked(),
            busy: self.loading.get_untracked(),
            toggled: self.selected.as_ref().map(Prop::get_untracked),
            ..AccessState::default()
        }
    }

    fn role(&self) -> Role {
        Role::Button
    }

    fn value(&self) -> Option<String> {
        if self.disabled.get_untracked() {
            Some("disabled".into())
        } else {
            self.loading.get_untracked().then(|| "loading".into())
        }
    }

    fn label(&self) -> Option<String> {
        Some(self.text.get_untracked())
    }
}
