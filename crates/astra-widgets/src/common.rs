//! Pieces shared by the widgets: properties that may be constant or reactive, a cache
//! for laid-out text, and frame painting.

use std::sync::Arc;

use astra_core::{Color, Point, Rect, TextStyle, Vec2};
use astra_reactive::{Memo, Signal};
use astra_render::{Border, BoxShadow, DisplayList};
use astra_style::{FrameStyle, Interaction, Styles};
use astra_text::{FontSystem, LayoutOptions, TextLayout};
use astra_ui::{PaintCx, Tween};

/// A widget property: either fixed when the widget is built, or a signal or memo the
/// widget follows. Reading it inside a widget's measure or paint subscribes the widget, so a
/// signal property updates the widget when it changes.
#[derive(Debug)]
pub enum Prop<T: 'static> {
    /// A fixed value.
    Fixed(T),
    /// A value that follows a signal.
    Signal(Signal<T>),
    /// A value computed from signals.
    Memo(Memo<T>),
}

impl<T: Clone + 'static> Prop<T> {
    /// The current value, subscribing the calling widget phase if it is a signal.
    #[must_use]
    pub fn get(&self) -> T {
        match self {
            Prop::Fixed(v) => v.clone(),
            Prop::Signal(s) => s.get(),
            Prop::Memo(m) => m.get(),
        }
    }

    /// The current value without subscribing.
    #[must_use]
    pub fn get_untracked(&self) -> T {
        match self {
            Prop::Fixed(v) => v.clone(),
            Prop::Signal(s) => s.get_untracked(),
            Prop::Memo(m) => m.get_untracked(),
        }
    }
}

impl<T: Clone + 'static> Clone for Prop<T> {
    fn clone(&self) -> Self {
        match self {
            Prop::Fixed(v) => Prop::Fixed(v.clone()),
            Prop::Signal(s) => Prop::Signal(*s),
            Prop::Memo(m) => Prop::Memo(*m),
        }
    }
}

impl<T: 'static> From<Signal<T>> for Prop<T> {
    fn from(signal: Signal<T>) -> Self {
        Prop::Signal(signal)
    }
}

impl<T: 'static> From<Memo<T>> for Prop<T> {
    fn from(memo: Memo<T>) -> Self {
        Prop::Memo(memo)
    }
}

impl From<&str> for Prop<String> {
    fn from(text: &str) -> Self {
        Prop::Fixed(text.to_owned())
    }
}

impl From<String> for Prop<String> {
    fn from(text: String) -> Self {
        Prop::Fixed(text)
    }
}

impl From<f64> for Prop<f64> {
    fn from(value: f64) -> Self {
        Prop::Fixed(value)
    }
}

impl From<bool> for Prop<bool> {
    fn from(value: bool) -> Self {
        Prop::Fixed(value)
    }
}

/// Laid-out text, kept until the text or its style changes.
#[derive(Debug, Default)]
pub struct TextCache {
    wrap_width: Option<f32>,
    entry: Option<(String, TextStyle, Arc<TextLayout>)>,
    /// The text cut to a width it does not fit in, and that width.
    elided: Option<(f32, Arc<TextLayout>)>,
}

impl TextCache {
    /// The layout of `text` in `style`, laid out again only if either changed.
    pub fn get(
        &mut self,
        fonts: &mut FontSystem,
        text: &str,
        style: &TextStyle,
    ) -> Arc<TextLayout> {
        self.get_wrapped(fonts, text, style, None)
    }

    /// Reflow only when the available width, text or font changes.
    pub fn get_wrapped(
        &mut self,
        fonts: &mut FontSystem,
        text: &str,
        style: &TextStyle,
        width: Option<f32>,
    ) -> Arc<TextLayout> {
        if let Some((t, s, layout)) = &self.entry
            && self.wrap_width == width
            && t == text
            && s == style
        {
            return Arc::clone(layout);
        }
        self.wrap_width = width;
        let layout = Arc::new(fonts.layout(
            text,
            style,
            LayoutOptions {
                max_width: width,
                ..Default::default()
            },
        ));
        self.entry = Some((text.to_owned(), style.clone(), Arc::clone(&layout)));
        self.elided = None;
        layout
    }

    /// The layout of `text` in `style`, its end replaced by an ellipsis if it is wider
    /// than `max_width`.
    pub fn get_elided(
        &mut self,
        fonts: &mut FontSystem,
        text: &str,
        style: &TextStyle,
        max_width: f32,
    ) -> Arc<TextLayout> {
        let full = self.get(fonts, text, style);
        if full.size().width <= max_width {
            return full;
        }
        if let Some((width, layout)) = &self.elided
            && *width == max_width
        {
            return Arc::clone(layout);
        }
        let layout = Arc::new(fonts.layout_elided(text, style, max_width));
        self.elided = Some((max_width, Arc::clone(&layout)));
        layout
    }

    /// The last layout, if any.
    #[must_use]
    pub fn last(&self) -> Option<&Arc<TextLayout>> {
        self.entry.as_ref().map(|(_, _, l)| l)
    }
}

/// The interaction state of the widget being painted.
pub(crate) fn interaction(cx: &PaintCx<'_>, disabled: bool, selected: bool) -> Interaction {
    Interaction {
        hovered: !disabled && cx.is_hovered(),
        pressed: !disabled && cx.is_pressed(),
        focused: !disabled && cx.shows_focus(),
        disabled,
        selected,
    }
}

/// Paints a control frame and its focus ring.
pub(crate) fn paint_frame(list: &mut DisplayList, rect: Rect, frame: &FrameStyle) {
    if frame.shadow.a > 0.0 {
        list.box_shadow(
            rect,
            frame.radius,
            BoxShadow {
                offset: Vec2::new(0.0, 1.0),
                blur: 3.0,
                spread: 0.0,
                color: frame.shadow,
            },
        );
    }
    let border = (frame.border_width > 0.0).then(|| Border::new(frame.border_width, frame.border));
    list.rounded_rect(rect, frame.radius, frame.background, border);
    if frame.highlight.a > 0.0 {
        let b = frame.border_width;
        // Along the straight part of the top edge only.
        list.fill_rect(
            Rect::new(
                rect.min.x + frame.radius,
                rect.min.y + b,
                rect.max.x - frame.radius,
                rect.min.y + b + 1.0,
            ),
            frame.highlight,
        );
    }
    if frame.focus_ring.a > 0.0 {
        let w = frame.focus_ring_width;
        list.stroke_rounded_rect(
            rect.inflate(w, w),
            frame.radius + w,
            Border::new(w, frame.focus_ring),
        );
    }
}

/// A check mark in `area`, a square, `amount` of it drawn: 0 for none, 1 for all.
pub(crate) fn paint_check_mark(list: &mut DisplayList, area: Rect, color: Color, amount: f32) {
    let at = |x: f32, y: f32| {
        Point::new(
            area.min.x + area.width() * x,
            area.min.y + area.height() * y,
        )
    };
    let (start, corner, end) = (at(0.26, 0.52), at(0.43, 0.69), at(0.75, 0.33));
    let toward =
        |a: Point, b: Point, t: f32| Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
    let width = area.width() * 0.105;
    // The short stroke is about a third of the mark's length.
    let (first, second) = ((amount * 3.0).min(1.0), (amount * 3.0 - 1.0).max(0.0) / 2.0);
    if first > 0.0 {
        list.line(start, toward(start, corner, first), width, color);
    }
    if second > 0.0 {
        list.line(corner, toward(corner, end, second.min(1.0)), width, color);
    }
}

/// The top-left origin that centres `layout` vertically in `rect`, `x` from its left.
/// The offset is rounded down, which puts 12 px text on the reference's baseline in its
/// 25 px rows.
pub(crate) fn text_origin(rect: Rect, layout: &TextLayout, x: f32) -> Point {
    let top = ((rect.height() - layout.size().height) / 2.0).floor();
    Point::new(x, rect.min.y + top)
}

/// Hover and press amounts that ease over the theme's fast duration.
#[derive(Debug, Clone, Copy)]
pub(crate) struct StateTweens {
    hover: Tween,
    press: Tween,
}

impl Default for StateTweens {
    fn default() -> Self {
        Self {
            hover: Tween::new(0.0),
            press: Tween::new(0.0),
        }
    }
}

impl StateTweens {
    /// Moves toward `state` and returns the current (hover, press) amounts, asking for
    /// another frame while either is moving.
    pub(crate) fn update(
        &mut self,
        cx: &mut PaintCx<'_>,
        styles: &Styles,
        state: Interaction,
    ) -> (f32, f32) {
        let now = cx.elapsed();
        let motion = styles.theme.motion;
        let target = |on: bool| if on { 1.0 } else { 0.0 };
        self.hover
            .set_target(target(state.hovered), now, motion.fast, motion.easing);
        // A press shows at once; its release eases out.
        let press_time = if state.pressed {
            std::time::Duration::ZERO
        } else {
            motion.fast
        };
        self.press
            .set_target(target(state.pressed), now, press_time, motion.easing);
        if self.hover.is_running(now) || self.press.is_running(now) {
            cx.animate();
        }
        (self.hover.value(now), self.press.value(now))
    }
}

/// The frame for `state`, blended by the hover and press amounts so that transitions
/// pass through the styles in between. `resolve` gives the frame for a state.
pub(crate) fn blended_frame(
    resolve: impl Fn(Interaction) -> FrameStyle,
    state: Interaction,
    (hover, press): (f32, f32),
) -> FrameStyle {
    let rest = resolve(Interaction {
        hovered: false,
        pressed: false,
        ..state
    });
    let hovered = resolve(Interaction {
        hovered: true,
        pressed: false,
        ..state
    });
    let pressed = resolve(Interaction {
        hovered: true,
        pressed: true,
        ..state
    });
    rest.mix(hovered, hover).mix(pressed, press)
}
