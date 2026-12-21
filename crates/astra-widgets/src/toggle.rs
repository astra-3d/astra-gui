//! Toggle switch.

use astra_core::{CursorIcon, NamedKey, PointerButton, Rect};
use astra_layout::{Extent, SizeHint};
use astra_reactive::Signal;
use astra_render::Border;
use astra_style::ToggleStyle;
use astra_ui::{AccessState, Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Tween, Widget};

use crate::common::{Prop, TextCache, interaction, text_origin};

/// A switch with an optional label that turns `on` on and off. A click, Space or Enter
/// flips it; releasing the pointer outside cancels the click. The thumb slides over the
/// theme's normal duration.
#[derive(Debug)]
pub struct Toggle {
    label: Option<Prop<String>>,
    name: Option<Prop<String>>,
    on: Signal<bool>,
    disabled: Prop<bool>,
    cache: TextCache,
    slide: Option<Tween>,
}

impl Toggle {
    /// A switch editing `on`.
    pub fn new(on: Signal<bool>) -> Self {
        Self {
            label: None,
            name: None,
            on,
            disabled: Prop::Fixed(false),
            cache: TextCache::default(),
            slide: None,
        }
    }

    /// Adds a label to the right of the switch.
    #[must_use]
    pub fn label(mut self, label: impl Into<Prop<String>>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Names the switch for assistive technology where no label of its own is shown.
    #[must_use]
    pub fn named(mut self, name: impl Into<Prop<String>>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Disables the switch while `disabled` is true.
    #[must_use]
    pub fn disabled(mut self, disabled: impl Into<Prop<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    fn flip(&self) {
        self.on.update(|on| *on = !*on);
    }
}

impl Widget for Toggle {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let style = ToggleStyle::resolve(&cx.styles(), Default::default());
        let (mut width, mut height) = (style.width, style.height);
        if let Some(label) = &self.label {
            let text = label.get();
            let size = self.cache.get(cx.fonts(), &text, &style.text).size();
            width += style.gap + size.width;
            height = height.max(size.height);
        }
        SizeHint::new(
            Extent::new(style.width, width.ceil()),
            Extent::fixed(height.ceil()),
        )
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let on = self.on.get();
        let state = interaction(cx, self.disabled.get(), on);
        let styles = cx.styles();
        let style = ToggleStyle::resolve(&styles, state);

        let now = cx.elapsed();
        let motion = styles.theme.motion;
        let target = if on { 1.0 } else { 0.0 };
        let slide = self.slide.get_or_insert_with(|| Tween::new(target));
        slide.set_target(target, now, motion.normal, motion.easing);
        let t = slide.value(now);
        if slide.is_running(now) {
            cx.animate();
        }

        let rect = cx.rect();
        let top = (rect.min.y + (rect.height() - style.height) / 2.0).round();
        let track = Rect::from_xywh(rect.min.x, top, style.width, style.height);
        let radius = style.height / 2.0;
        if style.focus_ring.a > 0.0 {
            let w = style.focus_ring_width;
            cx.list().rounded_rect(
                track.inflate(w + 1.0, w + 1.0),
                radius + w + 1.0,
                astra_core::Color::TRANSPARENT,
                Some(Border::new(w, style.focus_ring)),
            );
        }
        cx.list().rounded_rect(
            track,
            radius,
            style.track.mix(style.track_on, t),
            Some(Border::new(
                style.border_width,
                style.track_border.mix(style.track_on, t),
            )),
        );
        let d = style.height - 2.0 * style.thumb_inset;
        let travel = style.width - 2.0 * style.thumb_inset - d;
        let thumb = Rect::from_xywh(
            track.min.x + style.thumb_inset + travel * t,
            track.min.y + style.thumb_inset,
            d,
            d,
        );
        cx.list()
            .fill_rounded_rect(thumb, d / 2.0, style.thumb.mix(style.thumb_on, t));

        if let Some(label) = &self.label {
            let text = label.get();
            let layout = self.cache.get_elided(
                cx.fonts(),
                &text,
                &style.text,
                rect.max.x - track.max.x - style.gap,
            );
            let origin = text_origin(rect, &layout, track.max.x + style.gap);
            cx.list().push_clip(rect);
            cx.list().text(origin, &layout, style.text_color);
            cx.list().pop_clip();
        }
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
                    self.flip();
                }
                Propagation::Stop
            }
            Event::Key(k)
                if k.pressed
                    && !k.repeat
                    && (k.key.is(NamedKey::Space) || k.key.is(NamedKey::Enter)) =>
            {
                self.flip();
                Propagation::Stop
            }
            _ => Propagation::Continue,
        }
    }

    fn accepts_focus(&self) -> bool {
        !self.disabled.get_untracked()
    }

    fn access_state(&self) -> AccessState {
        AccessState {
            disabled: self.disabled.get_untracked(),
            toggled: Some(self.on.get_untracked()),
            ..AccessState::default()
        }
    }

    fn role(&self) -> Role {
        Role::Switch
    }

    fn label(&self) -> Option<String> {
        let name = self.label.as_ref().or(self.name.as_ref());
        name.map(Prop::get_untracked)
    }

    fn value(&self) -> Option<String> {
        Some(if self.on.get_untracked() { "on" } else { "off" }.to_owned())
    }
}
