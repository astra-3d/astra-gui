//! Label: one line of text.

use astra_layout::{Extent, SizeHint};
use astra_style::{Interaction, LabelStyle, TextRole};
use astra_ui::{MeasureCx, PaintCx, Role, Widget};

use crate::common::{Prop, TextCache, text_origin};

/// One line of text in a theme role. Text that does not fit ends in an ellipsis.
#[derive(Debug)]
pub struct Label {
    text: Prop<String>,
    role: TextRole,
    disabled: Prop<bool>,
    cache: TextCache,
}

impl Label {
    /// A body-text label showing `text`, fixed or a signal.
    pub fn new(text: impl Into<Prop<String>>) -> Self {
        Self {
            text: text.into(),
            role: TextRole::Body,
            disabled: Prop::Fixed(false),
            cache: TextCache::default(),
        }
    }

    /// The same label in another role.
    #[must_use]
    pub fn role(mut self, role: TextRole) -> Self {
        self.role = role;
        self
    }

    /// Shows the label as disabled while `disabled` is true.
    #[must_use]
    pub fn disabled(mut self, disabled: impl Into<Prop<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }
}

impl Widget for Label {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let style = LabelStyle::resolve(&cx.styles(), self.role, Interaction::default());
        let text = self.text.get();
        let size = self.cache.get(cx.fonts(), &text, &style.text).size();
        SizeHint::new(
            Extent::new(0.0, size.width.ceil()),
            Extent::fixed(size.height.ceil()),
        )
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let state = Interaction {
            disabled: self.disabled.get(),
            ..Interaction::default()
        };
        let style = LabelStyle::resolve(&cx.styles(), self.role, state);
        let text = self.text.get();
        let rect = cx.rect();
        let layout = self
            .cache
            .get_elided(cx.fonts(), &text, &style.text, rect.width());
        let origin = text_origin(rect, &layout, rect.min.x);
        cx.list().push_clip(rect);
        cx.list().text(origin, &layout, style.color);
        cx.list().pop_clip();
    }

    fn role(&self) -> Role {
        Role::Label
    }

    fn label(&self) -> Option<String> {
        Some(self.text.get_untracked())
    }
}
