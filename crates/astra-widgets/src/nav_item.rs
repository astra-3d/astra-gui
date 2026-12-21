//! Navigation item: a row of a sidebar.

use astra_layout::{Extent, SizeHint};
use astra_render::Border;
use astra_style::{Interaction, NavItemStyle};
use astra_ui::{AccessState, Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget};

use crate::common::{Prop, StateTweens, TextCache, interaction, text_origin};
use crate::icon::{Icon, icon_area};
use crate::icon_button::{Click, click};

/// A row of a sidebar: an optional icon, a name, and a short note at the right, such as a
/// count or a date. A long name ends in an ellipsis before the note.
///
/// Clicking works as for [`Button`](crate::Button).
pub struct NavItem {
    icon: Option<Icon>,
    name: Prop<String>,
    note: Option<Prop<String>>,
    selected: Prop<bool>,
    on_click: Box<dyn FnMut(&mut EventCx<'_>)>,
    cancelled: bool,
    name_cache: TextCache,
    note_cache: TextCache,
    tweens: StateTweens,
}

impl NavItem {
    /// A row named `name` that calls `on_click` when activated.
    pub fn new(name: impl Into<Prop<String>>, mut on_click: impl FnMut() + 'static) -> Self {
        Self::with_context(name, move |_| on_click())
    }

    /// An action that can open a menu or dialog through the event context.
    pub fn with_context(
        name: impl Into<Prop<String>>,
        on_click: impl FnMut(&mut EventCx<'_>) + 'static,
    ) -> Self {
        Self {
            icon: None,
            name: name.into(),
            note: None,
            selected: Prop::Fixed(false),
            on_click: Box::new(on_click),
            cancelled: false,
            name_cache: TextCache::default(),
            note_cache: TextCache::default(),
            tweens: StateTweens::default(),
        }
    }

    /// Shows `icon` before the name.
    #[must_use]
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Shows `note` at the right.
    #[must_use]
    pub fn note(mut self, note: impl Into<Prop<String>>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// Marks the row as the one shown while `selected` is true.
    #[must_use]
    pub fn selected(mut self, selected: impl Into<Prop<bool>>) -> Self {
        self.selected = selected.into();
        self
    }
}

impl std::fmt::Debug for NavItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NavItem")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

impl Widget for NavItem {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let style = NavItemStyle::resolve(&cx.styles(), Interaction::default());
        let name = self.name.get();
        let mut width = 2.0 * style.padding
            + self
                .name_cache
                .get(cx.fonts(), &name, &style.text)
                .size()
                .width;
        if self.icon.is_some() {
            width += style.icon_size + style.gap;
        }
        if let Some(note) = &self.note {
            let note = note.get();
            let layout = self.note_cache.get(cx.fonts(), &note, &style.note);
            width += style.gap + layout.size().width;
        }
        SizeHint::new(
            Extent::new(style.height.min(width), width.ceil()).with_max(f32::INFINITY),
            Extent::fixed(style.height),
        )
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let state = interaction(cx, false, self.selected.get());
        let state = Interaction {
            pressed: state.pressed && !self.cancelled,
            ..state
        };
        let styles = cx.styles();
        let resolve = |hovered, pressed| {
            NavItemStyle::resolve(
                &styles,
                Interaction {
                    hovered,
                    pressed,
                    ..state
                },
            )
        };
        let (hover, press) = self.tweens.update(cx, &styles, state);
        let (style, over, down) = (
            resolve(false, false),
            resolve(true, false),
            resolve(true, true),
        );
        let background = style
            .background
            .mix(over.background, hover)
            .mix(down.background, press);
        let text_color = style.text_color.mix(over.text_color, hover);

        let rect = cx.rect();
        cx.list().fill_rounded_rect(rect, style.radius, background);
        if style.focus_ring.a > 0.0 {
            let border = Border::new(style.focus_ring_width, style.focus_ring);
            cx.list().stroke_rounded_rect(rect, style.radius, border);
        }
        cx.list().push_clip(rect);
        let mut left = rect.min.x + style.padding;
        if let Some(icon) = &self.icon {
            let mut area = icon_area(rect, style.icon_size);
            (area.min.x, area.max.x) = (left, left + style.icon_size);
            icon.paint(cx.list(), area, style.icon);
            left += style.icon_size + style.gap;
        }
        let mut right = rect.max.x - style.padding;
        if let Some(note) = &self.note {
            let note = note.get();
            let layout = self.note_cache.get(cx.fonts(), &note, &style.note);
            let origin = text_origin(rect, &layout, right - layout.size().width);
            cx.list().text(origin, &layout, style.note_color);
            right = origin.x - style.gap;
        }
        let name = self.name.get();
        let room = (right - left).max(0.0);
        let layout = self
            .name_cache
            .get_elided(cx.fonts(), &name, &style.text, room);
        cx.list()
            .text(text_origin(rect, &layout, left), &layout, text_color);
        cx.list().pop_clip();
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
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
        true
    }

    fn access_state(&self) -> AccessState {
        AccessState {
            selected: Some(self.selected.get_untracked()),
            ..AccessState::default()
        }
    }

    fn role(&self) -> Role {
        Role::ListItem
    }

    fn label(&self) -> Option<String> {
        Some(self.name.get_untracked())
    }

    fn value(&self) -> Option<String> {
        self.selected.get_untracked().then(|| "selected".to_owned())
    }
}
