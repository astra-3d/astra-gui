//! Combo box: a box showing the chosen option, with a popup list of all options.

use astra_core::{Color, CursorIcon, NamedKey, Point, PointerButton, Rect, Size, Vec2};
use astra_layout::{Extent, SizeHint};
use astra_reactive::Signal;
use astra_render::{Border, BoxShadow, DisplayList};
use astra_style::{ComboStyle, DropIndicator, Interaction, PopupStyle, ScrollBarStyle, Styles};
use astra_ui::{
    AccessItem, AccessState, ArrangeCx, Element, Event, EventCx, MeasureCx, PaintCx, Propagation,
    Role, Widget, WidgetId,
};

use crate::common::{
    Prop, StateTweens, TextCache, blended_frame, interaction, paint_check_mark, paint_frame,
    text_origin,
};

impl<const N: usize> From<[&str; N]> for Prop<Vec<String>> {
    fn from(options: [&str; N]) -> Self {
        Prop::Fixed(options.iter().map(|s| (*s).to_owned()).collect())
    }
}

impl From<Vec<String>> for Prop<Vec<String>> {
    fn from(options: Vec<String>) -> Self {
        Prop::Fixed(options)
    }
}

/// A combo box: shows the option at index `selected` and lets the user choose another
/// from a popup list.
///
/// - Click, Space, Enter or Alt+Down opens the list; it opens below the box, or above it
///   when there is no room below.
/// - In the list: the pointer or Up and Down highlight an option, a click or Enter
///   chooses it, Escape or a click outside closes the list without choosing. Focus
///   returns to the combo box.
/// - With focus and the list closed, Up and Down choose the previous or next option.
///
/// With a label, the label sits at the left and the box takes the right half, as in the
/// reference's attribute rows.
#[derive(Debug)]
pub struct ComboBox {
    label: Option<Prop<String>>,
    name: Option<Prop<String>>,
    options: Prop<Vec<String>>,
    selected: Signal<usize>,
    disabled: Prop<bool>,
    overlay: bool,
    placeholder: Prop<String>,
    popup: Option<WidgetId>,
    label_cache: TextCache,
    value_cache: TextCache,
    tweens: StateTweens,
}

impl ComboBox {
    /// A combo box choosing `selected` among `options`.
    pub fn new(options: impl Into<Prop<Vec<String>>>, selected: Signal<usize>) -> Self {
        Self {
            label: None,
            name: None,
            options: options.into(),
            selected,
            disabled: Prop::Fixed(false),
            overlay: false,
            placeholder: "".into(),
            popup: None,
            label_cache: TextCache::default(),
            value_cache: TextCache::default(),
            tweens: StateTweens::default(),
        }
    }

    /// Adds a label at the left; the box then takes the right half.
    #[must_use]
    pub fn label(mut self, label: impl Into<Prop<String>>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Names the combo box for assistive technology where no label of its own is shown.
    #[must_use]
    pub fn named(mut self, name: impl Into<Prop<String>>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Draws the box to lie on a picture: it only darkens what is behind it.
    #[must_use]
    pub fn overlay(mut self) -> Self {
        self.overlay = true;
        self
    }

    /// Disables the combo box while `disabled` is true.
    #[must_use]
    pub fn disabled(mut self, disabled: impl Into<Prop<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /// Shown muted while `selected` is not the index of an option.
    #[must_use]
    pub fn placeholder(mut self, text: impl Into<Prop<String>>) -> Self {
        self.placeholder = text.into();
        self
    }

    /// The box within the widget's rectangle. Measured in the reference: the box of a
    /// labelled row starts one pixel right of the row's middle.
    fn box_rect(&self, rect: Rect) -> Rect {
        if self.label.is_some() {
            Rect::new(
                (rect.min.x + rect.width() / 2.0 + 1.0).round(),
                rect.min.y,
                rect.max.x,
                rect.max.y,
            )
        } else {
            rect
        }
    }

    fn style(&self, styles: &Styles, state: Interaction) -> ComboStyle {
        let style = ComboStyle::resolve(styles, state);
        if self.overlay {
            style.overlay(styles)
        } else {
            style
        }
    }

    fn is_open(&self, cx: &EventCx<'_>) -> bool {
        self.popup.is_some_and(|p| cx.is_layer_open(p))
    }

    fn open(&mut self, cx: &mut EventCx<'_>) {
        if self.is_open(cx) {
            return;
        }
        let options = self.options.get_untracked();
        if options.is_empty() {
            return;
        }
        let selected = self.selected.get_untracked().min(options.len() - 1);
        let anchor = self.box_rect(cx.rect());
        let list = PopupList {
            options,
            selected: self.selected,
            first: 0,
            partial_rows: 0.,
            drag: None,
            reveal: true,
            highlight: selected,
            owner: cx.id(),
            caches: Vec::new(),
        };
        let layer = Element::new(PopupLayer {
            anchor,
            owner: cx.id(),
        })
        .child(list);
        self.popup = Some(cx.open_layer(layer));
    }

    fn step(&self, delta: isize) {
        let count = self.options.get_untracked().len();
        if count == 0 {
            return;
        }
        let current = self.selected.get_untracked().min(count - 1) as isize;
        let next = (current + delta).clamp(0, count as isize - 1) as usize;
        self.selected.set_if_changed(next);
    }
}

impl Widget for ComboBox {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let style = self.style(&cx.styles(), Default::default());
        let widest = self
            .options
            .get()
            .iter()
            .map(|o| {
                cx.fonts()
                    .layout(o, &style.text, Default::default())
                    .size()
                    .width
            })
            .fold(0.0, f32::max);
        let label_w = match &self.label {
            Some(label) => {
                let text = label.get();
                self.label_cache
                    .get(cx.fonts(), &text, &style.text)
                    .size()
                    .width
            }
            None => 0.0,
        };
        let box_w = style.text_inset * 2.0 + widest + style.height;
        let preferred = if self.label.is_some() {
            2.0 * label_w.max(box_w)
        } else {
            box_w
        };
        SizeHint::new(
            Extent::new(style.height * 2.0, preferred.ceil()).with_max(f32::INFINITY),
            Extent::fixed(style.height),
        )
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let state = interaction(cx, self.disabled.get(), false);
        let styles = cx.styles();
        let style = self.style(&styles, state);
        let amounts = self.tweens.update(cx, &styles, state);
        let frame = blended_frame(|s| self.style(&styles, s).frame, state, amounts);
        let rect = cx.rect();
        let boxed = self.box_rect(rect);
        paint_frame(cx.list(), boxed, &frame);

        cx.list().push_clip(rect);
        if let Some(label) = &self.label {
            let text = label.get();
            let room = boxed.min.x - rect.min.x - style.text_inset;
            let layout = self
                .label_cache
                .get_elided(cx.fonts(), &text, &style.text, room);
            let origin = text_origin(rect, &layout, rect.min.x);
            cx.list().text(origin, &layout, style.label_color);
        }
        let options = self.options.get();
        let chosen = options.get(self.selected.get()).cloned();
        let color = if chosen.is_some() || state.disabled {
            style.text_color
        } else {
            style.placeholder_color
        };
        let value = chosen.unwrap_or_else(|| self.placeholder.get());
        let button = match style.indicator {
            DropIndicator::Button => paint_drop_button(cx.list(), boxed, &style),
            DropIndicator::Chevron => paint_chevron(cx.list(), boxed, &style),
            DropIndicator::Cell => paint_drop_cell(cx.list(), boxed, &style),
        };
        let left = boxed.min.x + style.text_inset;
        let layout =
            self.value_cache
                .get_elided(cx.fonts(), &value, &style.text, button.min.x - left);
        let origin = text_origin(boxed, &layout, left);
        cx.list().push_clip(Rect::new(
            boxed.min.x,
            boxed.min.y,
            button.min.x,
            boxed.max.y,
        ));
        cx.list().text(origin, &layout, color);
        cx.list().pop_clip();
        cx.list().pop_clip();
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        if self.disabled.get_untracked() {
            return Propagation::Continue;
        }
        match event {
            Event::PointerMove { position } => {
                if self.box_rect(cx.rect()).contains(*position) {
                    cx.set_cursor(CursorIcon::Pointer);
                }
                Propagation::Continue
            }
            Event::PointerDown {
                button: PointerButton::Primary,
                position,
                ..
            } if self.box_rect(cx.rect()).contains(*position) => {
                self.open(cx);
                Propagation::Stop
            }
            Event::Key(k) if k.pressed => {
                let key = &k.key;
                if key.is(NamedKey::Space)
                    || key.is(NamedKey::Enter)
                    || (key.is(NamedKey::ArrowDown) && k.modifiers.alt)
                {
                    self.open(cx);
                } else if key.is(NamedKey::ArrowDown) {
                    self.step(1);
                } else if key.is(NamedKey::ArrowUp) {
                    self.step(-1);
                } else {
                    return Propagation::Continue;
                }
                Propagation::Stop
            }
            // The list gives focus back when it closes.
            Event::FocusIn => {
                self.popup = None;
                Propagation::Continue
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
            expanded: Some(self.popup.is_some()),
            ..AccessState::default()
        }
    }

    fn role(&self) -> Role {
        Role::ComboBox
    }

    fn label(&self) -> Option<String> {
        let name = self.label.as_ref().or(self.name.as_ref());
        name.map(Prop::get_untracked)
    }

    fn press_point(&self, rect: Rect) -> Point {
        self.box_rect(rect).center()
    }

    fn value(&self) -> Option<String> {
        self.options
            .get_untracked()
            .get(self.selected.get_untracked())
            .cloned()
    }
}

/// Paints the raised drop-down button inside the box's right end, and its arrow, and
/// returns the button's rectangle. Measured in the reference: the button spans from 16
/// to 1 px before the box's right edge and from 2 px below its top to 1 px above its
/// bottom; light edges at the top and left, a two-step shadow at the bottom and right.
fn paint_drop_button(list: &mut DisplayList, boxed: Rect, style: &ComboStyle) -> Rect {
    let b = style.frame.border_width;
    let button = Rect::new(
        boxed.max.x - b - style.button_width,
        boxed.min.y + 2.0 * b,
        boxed.max.x - b,
        boxed.max.y - b,
    );
    let (x0, y0, x1, y1) = (button.min.x, button.min.y, button.max.x, button.max.y);
    // Outer shadow: the bottom row (one pixel further left) and the right column.
    list.fill_rect(Rect::new(x0 - 1.0, y1 - 1.0, x1, y1), style.button_dark);
    list.fill_rect(Rect::new(x1 - 1.0, y0, x1, y1), style.button_dark);
    // Inner shadow, just inside it.
    list.fill_rect(
        Rect::new(x0, y1 - 2.0, x1 - 1.0, y1 - 1.0),
        style.button_shade,
    );
    list.fill_rect(
        Rect::new(x1 - 2.0, y0, x1 - 1.0, y1 - 1.0),
        style.button_shade,
    );
    // Light top and left edges.
    list.fill_rect(Rect::new(x0, y0, x1 - 2.0, y0 + 1.0), style.button_light);
    list.fill_rect(Rect::new(x0, y0, x0 + 1.0, y1 - 2.0), style.button_light);
    let inner = Rect::new(x0 + 1.0, y0 + 1.0, x1 - 2.0, y1 - 2.0);
    paint_arrow(list, inner, style.arrow, style.arrow_size);
    button
}

/// A triangle on a darker cell inside the box's outline.
fn paint_drop_cell(list: &mut DisplayList, boxed: Rect, style: &ComboStyle) -> Rect {
    let b = style.frame.border_width;
    let cell = Rect::new(
        boxed.max.x - b - style.button_width,
        boxed.min.y + b,
        boxed.max.x - b,
        boxed.max.y - b,
    );
    list.fill_rect(cell, style.button_dark);
    paint_arrow(list, cell, style.arrow, style.arrow_size);
    cell
}

/// A chevron pointing down, centred in a square area at the box's right end. Returns the
/// area.
fn paint_chevron(list: &mut DisplayList, boxed: Rect, style: &ComboStyle) -> Rect {
    let area = Rect::new(
        boxed.max.x - style.button_width,
        boxed.min.y,
        boxed.max.x,
        boxed.max.y,
    );
    let (width, height) = style.arrow_size;
    let c = area.center();
    let (top, bottom) = (c.y - height / 2.0, c.y + height / 2.0);
    let points = [
        Point::new(c.x - width / 2.0, top),
        Point::new(c.x, bottom),
        Point::new(c.x + width / 2.0, top),
    ];
    list.polyline(&points, style.arrow_stroke, style.arrow);
    area
}

/// A downward triangle of `width` by `height` centred in `area`, filled with exact
/// per-pixel coverage, one pixel-sized rectangle per touched pixel, until the renderer
/// draws paths. It is a dozen or two rectangles for an arrow, and is only repainted with
/// its combo box.
fn paint_arrow(list: &mut DisplayList, area: Rect, color: Color, (width, height): (f32, f32)) {
    let center = area.center();
    let top = center.y - height / 2.0;
    let half = width / 2.0;
    // Inside when below the top edge and within the two sides that meet at the apex.
    let inside = |x: f32, y: f32| {
        let dy = y - top;
        dy >= 0.0 && dy <= height && (x - center.x).abs() <= half * (1.0 - dy / height)
    };
    const SAMPLES: usize = 8;
    let (x0, x1) = ((center.x - half).floor(), (center.x + half).ceil());
    let (y0, y1) = (top.floor(), (top + height).ceil());
    let mut y = y0;
    while y < y1 {
        let mut x = x0;
        while x < x1 {
            let mut hits = 0;
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let px = x + (sx as f32 + 0.5) / SAMPLES as f32;
                    let py = y + (sy as f32 + 0.5) / SAMPLES as f32;
                    hits += usize::from(inside(px, py));
                }
            }
            if hits > 0 {
                let coverage = hits as f32 / (SAMPLES * SAMPLES) as f32;
                list.fill_rect(
                    Rect::from_xywh(x, y, 1.0, 1.0),
                    color.with_alpha(color.a * coverage),
                );
            }
            x += 1.0;
        }
        y += 1.0;
    }
}

/// The layer root of an open list: covers the window, places the list next to the
/// combo box, and closes the list when the pointer is pressed anywhere else.
struct PopupLayer {
    anchor: Rect,
    owner: WidgetId,
}

impl Widget for PopupLayer {
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let window = cx.rect();
        let Some(hint) = cx.child_hints().first() else {
            return;
        };
        let style = PopupStyle::resolve(&cx.styles());
        let below = self.anchor.max.y + style.gap;
        let above = self.anchor.min.y - style.gap;
        let bottom_room = window.max.y - below;
        let top_room = above - window.min.y;
        let frame = 2. * (style.padding + style.border_width);
        let rows = ((bottom_room.max(top_room) - frame) / style.item_height)
            .floor()
            .clamp(1., style.max_rows as f32);
        let height = hint
            .height
            .preferred
            .min(frame + rows * style.item_height)
            .min(window.height());
        let size = Size::new(self.anchor.width().min(window.width()), height);
        let y = if height <= bottom_room || bottom_room >= top_room {
            below
        } else {
            above - height
        };
        let y = y.clamp(window.y(), (window.max.y - size.height).max(window.y()));
        let x = self
            .anchor
            .min
            .x
            .min(window.max.x - size.width)
            .max(window.min.x);
        cx.place_child(0, Rect::from_xywh(x, y, size.width, size.height));
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        match event {
            Event::PointerDown { .. } => {
                cx.close_own_layer();
                cx.set_focus(Some(self.owner));
                Propagation::Stop
            }
            _ => Propagation::Continue,
        }
    }
}

/// The list of options.
struct PopupList {
    options: Vec<String>,
    selected: Signal<usize>,
    first: usize,
    partial_rows: f32,
    drag: Option<(f32, usize)>,
    reveal: bool,
    highlight: usize,
    owner: WidgetId,
    caches: Vec<TextCache>,
}

impl PopupList {
    fn count(rect: Rect, style: &PopupStyle) -> usize {
        (((rect.height() - 2. * (style.padding + style.border_width)) / style.item_height).floor()
            as usize)
            .max(1)
    }
    fn thumb(&self, rect: Rect, style: &PopupStyle, bar: &ScrollBarStyle) -> Option<(Rect, f32)> {
        let count = Self::count(rect, style);
        let last = self.options.len().saturating_sub(count);
        if last == 0 {
            return None;
        }
        let inset = style.border_width + style.padding;
        let track = (rect.height() - 2. * inset).max(0.);
        let height = (track * count as f32 / self.options.len() as f32)
            .max(bar.min_thumb)
            .min(track);
        let step = (track - height) / last as f32;
        let y = rect.y() + inset + step * self.first.min(last) as f32;
        Some((
            Rect::from_xywh(rect.max.x - inset - bar.width, y.round(), bar.width, height),
            step,
        ))
    }

    /// The row `row` places below the first one shown, `reserve` narrower for the bar.
    fn row_rect(rect: Rect, style: &PopupStyle, row: usize, reserve: f32) -> Rect {
        let inset = style.border_width + style.padding;
        Rect::from_xywh(
            rect.min.x + inset,
            rect.min.y + inset + row as f32 * style.item_height,
            (rect.width() - 2.0 * inset - reserve).max(0.),
            style.item_height,
        )
    }

    fn item_at(&self, cx: &EventCx<'_>, style: &PopupStyle, y: f32) -> Option<usize> {
        let top = cx.rect().min.y + style.border_width + style.padding;
        let index = ((y - top) / style.item_height).floor();
        (index >= 0.0
            && (index as usize) < Self::count(cx.rect(), style)
            && self.first + (index as usize) < self.options.len())
        .then_some(self.first + index as usize)
    }

    fn close(&self, cx: &mut EventCx<'_>) {
        cx.close_own_layer();
        cx.set_focus(Some(self.owner));
    }

    fn choose(&self, cx: &mut EventCx<'_>, index: usize) {
        self.close(cx);
        self.selected.set_if_changed(index);
    }
}

impl Widget for PopupList {
    fn mounted(&mut self, cx: &mut EventCx<'_>) {
        cx.request_focus();
    }

    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let style = PopupStyle::resolve(&cx.styles());
        let height = self.options.len() as f32 * style.item_height
            + 2.0 * (style.padding + style.border_width);
        SizeHint::new(Extent::expanding(0.0, 0.0), Extent::fixed(height))
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let style = PopupStyle::resolve(&cx.styles());
        let rect = cx.rect();
        if style.shadow.a > 0.0 {
            cx.list().box_shadow(
                rect,
                style.radius,
                BoxShadow {
                    offset: Vec2::new(0.0, style.shadow_offset),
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
        let selected = self.selected.get();
        let count = Self::count(rect, &style).min(self.options.len());
        self.first = self.first.min(self.options.len() - count);
        if self.reveal {
            self.partial_rows = 0.;
            self.first = self
                .first
                .min(self.highlight)
                .max((self.highlight + 1).saturating_sub(count));
            self.reveal = false;
        }
        cx.list().push_clip(rect);
        self.caches.resize_with(count, TextCache::default);
        let inset = style.border_width + style.padding;
        let bar = ScrollBarStyle::resolve(
            &cx.styles(),
            Interaction {
                hovered: cx.is_hovered(),
                pressed: self.drag.is_some(),
                ..Default::default()
            },
        );
        let reserve = if let Some((thumb, _)) = self.thumb(rect, &style, &bar) {
            cx.list()
                .fill_rounded_rect(thumb, bar.width / 2., bar.thumb);
            bar.width + bar.inset
        } else {
            0.
        };
        for (row, option) in self.options.iter().skip(self.first).take(count).enumerate() {
            let i = self.first + row;
            let item = Self::row_rect(rect, &style, row, reserve);
            let color = if i == self.highlight {
                cx.list()
                    .fill_rounded_rect(item, style.item_radius, style.item_highlight);
                style.highlight_text
            } else if i == selected {
                style.selected_text
            } else {
                style.text_color
            };
            if i == selected && style.check.a > 0.0 {
                let side = 18.0_f32.min(item.height());
                let mark = Rect::from_xywh(
                    item.max.x - side - inset,
                    item.center().y - side / 2.0,
                    side,
                    side,
                );
                paint_check_mark(cx.list(), mark, style.check, 1.0);
            }
            let layout = self.caches[row].get_elided(
                cx.fonts(),
                option,
                &style.text,
                item.width()
                    - style.item_inset
                    - if i == selected && style.check.a > 0. {
                        style.item_height
                    } else {
                        0.
                    },
            );
            let origin = text_origin(item, &layout, item.min.x + style.item_inset - inset);
            cx.list().text(origin, &layout, color);
        }
        cx.list().pop_clip();
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        let style = PopupStyle::resolve(&cx.styles());
        match event {
            Event::Scroll { delta, .. } => {
                let rows = match delta {
                    astra_core::ScrollDelta::Lines { y, .. } => *y,
                    astra_core::ScrollDelta::Pixels { y, .. } => y / style.item_height,
                };
                let last = self
                    .options
                    .len()
                    .saturating_sub(Self::count(cx.rect(), &style));
                // A trackpad often emits just a pixel or two per event.
                let next = (self.first as f32 + self.partial_rows - rows).clamp(0., last as f32);
                let first = next.round() as usize;
                self.partial_rows = next - first as f32;
                if first != self.first {
                    self.first = first;
                    self.reveal = false;
                    cx.request_paint();
                }
                Propagation::Stop
            }
            Event::PointerDown {
                button: PointerButton::Primary,
                position,
                ..
            } => {
                let bar = ScrollBarStyle::resolve(&cx.styles(), Interaction::default());
                if let Some((thumb, _)) = self.thumb(cx.rect(), &style, &bar)
                    && position.x >= thumb.x()
                {
                    let page = Self::count(cx.rect(), &style);
                    if position.y < thumb.y() {
                        self.first = self.first.saturating_sub(page);
                    } else if position.y >= thumb.max.y {
                        self.first = (self.first + page).min(self.options.len() - page);
                    }
                    self.drag = Some((position.y, self.first));
                    self.partial_rows = 0.;
                    self.reveal = false;
                    cx.request_paint();
                }
                Propagation::Stop
            }
            Event::PointerMove { position } => {
                let bar = ScrollBarStyle::resolve(&cx.styles(), Interaction::default());
                if let Some((thumb, step)) = self.thumb(cx.rect(), &style, &bar) {
                    if let Some((start, first)) = self.drag {
                        let last = self.options.len() - Self::count(cx.rect(), &style);
                        if step > 0. {
                            let delta = (position.y - start) / step;
                            self.first =
                                (first as f32 + delta).round().clamp(0., last as f32) as usize;
                            cx.request_paint();
                        }
                        return Propagation::Stop;
                    }
                    if position.x >= thumb.x() {
                        return Propagation::Stop;
                    }
                }
                if let Some(i) = self.item_at(cx, &style, position.y)
                    && i != self.highlight
                {
                    self.highlight = i;
                    cx.request_paint();
                }
                Propagation::Stop
            }
            Event::PointerDown { .. } => Propagation::Stop,
            Event::PointerUp {
                button: PointerButton::Primary,
                position,
            } => {
                if self.drag.take().is_some() {
                    cx.request_paint();
                    return Propagation::Stop;
                }
                if cx.rect().contains(*position)
                    && let Some(i) = self.item_at(cx, &style, position.y)
                {
                    self.choose(cx, i);
                }
                Propagation::Stop
            }
            Event::Key(k) if k.pressed => {
                let last = self.options.len().saturating_sub(1);
                let key = &k.key;
                let highlight = if key.is(NamedKey::ArrowDown) {
                    (self.highlight + 1).min(last)
                } else if key.is(NamedKey::ArrowUp) {
                    self.highlight.saturating_sub(1)
                } else if key.is(NamedKey::PageDown) {
                    (self.highlight + Self::count(cx.rect(), &style)).min(last)
                } else if key.is(NamedKey::PageUp) {
                    self.highlight
                        .saturating_sub(Self::count(cx.rect(), &style))
                } else if key.is(NamedKey::Home) {
                    0
                } else if key.is(NamedKey::End) {
                    last
                } else {
                    if key.is(NamedKey::Enter) || key.is(NamedKey::Space) {
                        self.choose(cx, self.highlight);
                    } else if key.is(NamedKey::Escape) || key.is(NamedKey::Tab) {
                        self.close(cx);
                    } else {
                        return Propagation::Continue;
                    }
                    return Propagation::Stop;
                };
                if highlight != self.highlight
                    || highlight < self.first
                    || highlight >= self.first + Self::count(cx.rect(), &style)
                {
                    self.highlight = highlight;
                    self.reveal = true;
                    cx.request_paint();
                }
                Propagation::Stop
            }
            _ => Propagation::Continue,
        }
    }

    fn accepts_focus(&self) -> bool {
        true
    }

    fn role(&self) -> Role {
        Role::List
    }

    fn value(&self) -> Option<String> {
        self.options.get(self.highlight).cloned()
    }

    fn access_items(&self, rect: Rect, styles: &Styles) -> Vec<AccessItem> {
        let style = PopupStyle::resolve(styles);
        let count = Self::count(rect, &style);
        let rows = self.options.iter().enumerate().skip(self.first).take(count);
        rows.map(|(i, option)| AccessItem {
            role: Role::ListItem,
            label: option.clone(),
            state: AccessState {
                selected: Some(i == self.selected.get_untracked()),
                ..AccessState::default()
            },
            rect: Self::row_rect(rect, &style, i - self.first, 0.0),
            active: i == self.highlight,
            ..AccessItem::default()
        })
        .collect()
    }
}
