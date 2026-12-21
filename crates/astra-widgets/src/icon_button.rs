//! Icon button: a quiet square button showing only an icon.

use astra_core::{CursorIcon, NamedKey, PointerButton};
use astra_layout::{Extent, SizeHint};
use astra_render::Border;
use astra_style::{IconButtonStyle, Interaction};
use astra_ui::{Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget};

use crate::common::{Prop, StateTweens, interaction};
use crate::icon::{Icon, icon_area};

/// A button showing only an icon, for toolbars and title bars. It has no box until the
/// pointer is over it.
///
/// It is named by text all the same, for assistive technology; wrap it in a
/// [`Tooltip`](crate::Tooltip) to show the name to everyone. Clicking works as for
/// [`Button`](crate::Button).
pub struct IconButton {
    icon: Icon,
    name: Prop<String>,
    selected: Option<Prop<bool>>,
    disabled: Prop<bool>,
    on_click: Box<dyn FnMut()>,
    cancelled: bool,
    tweens: StateTweens,
}

impl IconButton {
    /// A button showing `icon`, named `name`, that calls `on_click` when activated.
    pub fn new(
        icon: Icon,
        name: impl Into<Prop<String>>,
        on_click: impl FnMut() + 'static,
    ) -> Self {
        Self {
            icon,
            name: name.into(),
            selected: None,
            disabled: Prop::Fixed(false),
            on_click: Box::new(on_click),
            cancelled: false,
            tweens: StateTweens::default(),
        }
    }

    /// Makes it a toggle that shows as on while `selected` is true.
    #[must_use]
    pub fn selected(mut self, selected: impl Into<Prop<bool>>) -> Self {
        self.selected = Some(selected.into());
        self
    }

    /// Disables the button while `disabled` is true.
    #[must_use]
    pub fn disabled(mut self, disabled: impl Into<Prop<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }
}

impl std::fmt::Debug for IconButton {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IconButton")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

impl Widget for IconButton {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let style = IconButtonStyle::resolve(&cx.styles(), Interaction::default());
        SizeHint::new(Extent::fixed(style.size), Extent::fixed(style.size))
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let selected = self.selected.as_ref().is_some_and(Prop::get);
        let state = interaction(cx, self.disabled.get(), selected);
        let state = Interaction {
            pressed: state.pressed && !self.cancelled,
            ..state
        };
        let styles = cx.styles();
        let resolve = |hovered, pressed| {
            IconButtonStyle::resolve(
                &styles,
                Interaction {
                    hovered,
                    pressed,
                    ..state
                },
            )
        };
        let (hover, press) = self.tweens.update(cx, &styles, state);
        let (rest, over, down) = (
            resolve(false, false),
            resolve(true, false),
            resolve(true, true),
        );
        let background = rest
            .background
            .mix(over.background, hover)
            .mix(down.background, press);
        let icon = rest.icon.mix(over.icon, hover);
        let area = icon_area(cx.rect(), rest.size);
        cx.list().fill_rounded_rect(area, rest.radius, background);
        if rest.focus_ring.a > 0.0 {
            let border = Border::new(rest.focus_ring_width, rest.focus_ring);
            cx.list().stroke_rounded_rect(area, rest.radius, border);
        }
        self.icon
            .paint(cx.list(), icon_area(area, rest.icon_size), icon);
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        if self.disabled.get_untracked() {
            return Propagation::Continue;
        }
        match click(cx, event, &mut self.cancelled) {
            Click::Activated => {
                (self.on_click)();
                Propagation::Stop
            }
            Click::Handled => Propagation::Stop,
            Click::Ignored => Propagation::Continue,
        }
    }

    fn accepts_focus(&self) -> bool {
        !self.disabled.get_untracked()
    }

    fn role(&self) -> Role {
        Role::Button
    }

    fn label(&self) -> Option<String> {
        Some(self.name.get_untracked())
    }

    fn value(&self) -> Option<String> {
        let on = self.selected.as_ref()?.get_untracked();
        Some(if on { "on" } else { "off" }.to_owned())
    }
}

/// What an event meant to something clickable.
pub(crate) enum Click {
    Activated,
    Handled,
    Ignored,
}

/// The behaviour of everything that is clicked: activated by releasing the primary button
/// over the widget, or by Space or Enter with focus; Escape while held cancels.
pub(crate) fn click(cx: &mut EventCx<'_>, event: &Event, cancelled: &mut bool) -> Click {
    match event {
        Event::PointerMove { .. } => {
            cx.set_cursor(CursorIcon::Pointer);
            Click::Ignored
        }
        Event::PointerDown {
            button: PointerButton::Primary,
            ..
        } => {
            *cancelled = false;
            Click::Handled
        }
        Event::PointerUp {
            button: PointerButton::Primary,
            position,
        } => {
            let inside = !std::mem::take(cancelled) && cx.rect().contains(*position);
            if inside {
                Click::Activated
            } else {
                Click::Handled
            }
        }
        Event::Key(k) if k.pressed => {
            if k.key.is(NamedKey::Escape) && cx.is_pressed() {
                *cancelled = true;
                cx.request_paint();
                Click::Handled
            } else if !k.repeat && (k.key.is(NamedKey::Space) || k.key.is(NamedKey::Enter)) {
                Click::Activated
            } else {
                Click::Ignored
            }
        }
        _ => Click::Ignored,
    }
}
