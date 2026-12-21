//! Check box.

use astra_core::{Color, CursorIcon, NamedKey, PointerButton, Rect};
use astra_layout::{Extent, SizeHint};
use astra_reactive::Signal;
use astra_style::CheckStyle;
use astra_ui::{Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget};

use astra_ui::Tween;

use crate::common::{
    Prop, StateTweens, TextCache, blended_frame, interaction, paint_frame, text_origin,
};

/// A box with a label that toggles `checked` when clicked, or with Space while focused.
/// Releasing the pointer outside the widget cancels the click.
#[derive(Debug)]
pub struct CheckBox {
    label: Prop<String>,
    checked: Signal<bool>,
    disabled: Prop<bool>,
    cache: TextCache,
    tweens: StateTweens,
    check: Option<Tween>,
}

impl CheckBox {
    /// A check box labelled `label` that edits `checked`.
    pub fn new(label: impl Into<Prop<String>>, checked: Signal<bool>) -> Self {
        Self {
            label: label.into(),
            checked,
            disabled: Prop::Fixed(false),
            cache: TextCache::default(),
            tweens: StateTweens::default(),
            check: None,
        }
    }

    /// Disables the check box while `disabled` is true.
    #[must_use]
    pub fn disabled(mut self, disabled: impl Into<Prop<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    fn toggle(&self) {
        self.checked.update(|c| *c = !*c);
    }
}

impl Widget for CheckBox {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let style = CheckStyle::resolve(&cx.styles(), Default::default());
        let label = self.label.get();
        let text = self.cache.get(cx.fonts(), &label, &style.text).size();
        let width = (style.size + style.gap + text.width).ceil();
        let height = style.size.max(text.height).ceil();
        SizeHint::new(Extent::new(style.size, width), Extent::fixed(height))
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let checked = self.checked.get();
        let state = interaction(cx, self.disabled.get(), checked);
        let styles = cx.styles();
        let style = CheckStyle::resolve(&styles, state);
        let amounts = self.tweens.update(cx, &styles, state);
        let mut frame = blended_frame(|s| CheckStyle::resolve(&styles, s).frame, state, amounts);
        // The checked fill fades in and out; the first paint shows the state as it is.
        let now = cx.elapsed();
        let motion = styles.theme.motion;
        let target = if checked { 1.0 } else { 0.0 };
        let tween = self.check.get_or_insert_with(|| Tween::new(target));
        tween.set_target(target, now, motion.fast, motion.easing);
        let amount = tween.value(now);
        if tween.is_running(now) {
            cx.animate();
        }
        frame.background = frame.background.mix(style.checked_background, amount);
        frame.border = frame.border.mix(style.checked_background, amount);
        let rect = cx.rect();
        let top = (rect.min.y + (rect.height() - style.size) / 2.0).round();
        let indicator = Rect::from_xywh(rect.min.x, top, style.size, style.size);
        paint_frame(cx.list(), indicator, &frame);
        if amount > 0.0 {
            paint_check_mark(cx, indicator, style.mark.with_alpha(style.mark.a * amount));
        }
        let label = self.label.get();
        let layout = self.cache.get(cx.fonts(), &label, &style.text);
        let origin = text_origin(rect, &layout, indicator.max.x + style.gap);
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
            } => Propagation::Stop,
            Event::PointerUp {
                button: PointerButton::Primary,
                position,
            } => {
                if cx.rect().contains(*position) {
                    self.toggle();
                }
                Propagation::Stop
            }
            Event::Key(k) if k.pressed && !k.repeat && k.key.is(NamedKey::Space) => {
                self.toggle();
                Propagation::Stop
            }
            _ => Propagation::Continue,
        }
    }

    fn accepts_focus(&self) -> bool {
        !self.disabled.get_untracked()
    }

    fn role(&self) -> Role {
        Role::CheckBox
    }

    fn label(&self) -> Option<String> {
        Some(self.label.get_untracked())
    }

    fn value(&self) -> Option<String> {
        Some(
            if self.checked.get_untracked() {
                "checked"
            } else {
                "unchecked"
            }
            .to_owned(),
        )
    }
}

/// Marks the checked state with a centred square. The renderer has no strokes or paths
/// yet; a drawn check mark replaces this when it does.
fn paint_check_mark(cx: &mut PaintCx<'_>, indicator: Rect, color: Color) {
    let side = (indicator.width() * 0.4).round();
    let c = indicator.center();
    let dot = Rect::from_xywh(
        (c.x - side / 2.0).round(),
        (c.y - side / 2.0).round(),
        side,
        side,
    );
    cx.list().fill_rounded_rect(dot, 1.0, color);
}
