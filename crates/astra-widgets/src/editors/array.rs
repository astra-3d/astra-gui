//! Small, fixed-size brush masks.
use super::{Border, EditorStyle, Heading, Point, Prop, Rect, cancel, finish, fraction};
use crate::common::{StateTweens, interaction};
use astra_core::{CursorIcon, Key, NamedKey, PointerButton};
use astra_layout::{Extent, SizeHint};
use astra_reactive::Signal;
use astra_ui::{Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget};

type Cell = (usize, usize);
type Mask<const R: usize, const C: usize> = [[f32; C]; R];

#[derive(Debug)]
struct Stroke<const R: usize, const C: usize> {
    original: Box<Mask<R, C>>,
    latest: Box<Mask<R, C>>,
    button: PointerButton,
    last: Cell,
    ink: f32,
}

/// A small row-major brush mask with values in 0..=1. The top left cell is `[0][0]`.
/// Paint with the primary button or Space, erase with the secondary button or Delete.
/// The arrow keys move the active cell and Escape restores the entire stroke.
#[derive(Debug)]
pub struct ArrayEditor<const ROWS: usize, const COLS: usize> {
    heading: Heading,
    value: Signal<Mask<ROWS, COLS>>,
    disabled: Prop<bool>,
    brush: Prop<f64>,
    size: Prop<f64>,
    square: bool,
    selected: Cell,
    hover: Option<Cell>,
    stroke: Option<Stroke<ROWS, COLS>>,
    tweens: StateTweens,
}

impl<const R: usize, const C: usize> ArrayEditor<R, C> {
    /// Bind a rectangular mask. Dimensions are inferred from the signal.
    pub fn new(label: impl Into<Prop<String>>, value: Signal<Mask<R, C>>) -> Self {
        Self {
            heading: Heading::new(label),
            value,
            disabled: false.into(),
            brush: Prop::Fixed(1.),
            size: Prop::Fixed(1.),
            square: false,
            selected: (0, 0),
            hover: None,
            stroke: None,
            tweens: StateTweens::default(),
        }
    }
    /// Set the primary brush intensity, sampled once at the start of each stroke.
    #[must_use]
    pub fn brush(mut self, brush: impl Into<Prop<f64>>) -> Self {
        self.brush = brush.into();
        self
    }
    /// Set the diameter of the brush in cells, 1 at first. It is round and also erases.
    #[must_use]
    pub fn brush_size(mut self, cells: impl Into<Prop<f64>>) -> Self {
        self.size = cells.into();
        self
    }
    /// Keep cells as wide as they are high, for masks that stand for an area. The grid is
    /// centered in the space it gets, and asks for more height than without this.
    #[must_use]
    pub fn square(mut self) -> Self {
        self.square = true;
        self
    }
    /// Ignore input and skip keyboard traversal.
    #[must_use]
    pub fn disabled(mut self, disabled: impl Into<Prop<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }
    fn ink(&self) -> f32 {
        let v = self.brush.get_untracked();
        if v.is_finite() {
            v.clamp(0., 1.) as f32
        } else {
            0.
        }
    }
    fn grid(&self, r: Rect, s: &EditorStyle) -> Rect {
        let all = Rect::new(r.x(), r.y() + s.header, r.max.x, r.max.y);
        if !self.square || all.is_empty() || R == 0 || C == 0 {
            return all;
        }
        let side = (all.width() / C as f32).min(all.height() / R as f32);
        let (w, h) = (side * C as f32, side * R as f32);
        let middle = all.center();
        Rect::from_xywh(middle.x - w / 2., middle.y - h / 2., w, h)
    }
    /// Colours the cells under the brush.
    fn dab(m: &mut Mask<R, C>, (i, j): Cell, radius: f64, ink: f32) {
        let reach = radius as usize;
        for (y, row) in m.iter_mut().enumerate().take(i + reach + 1) {
            for (x, v) in row.iter_mut().enumerate().take(j + reach + 1) {
                let (dy, dx) = (y.abs_diff(i) as f64, x.abs_diff(j) as f64);
                if dx * dx + dy * dy <= radius * radius {
                    *v = ink;
                }
            }
        }
    }
    fn cell(r: Rect, p: Point) -> Cell {
        let index = |x: f32, n: usize| ((x * n as f32) as usize).min(n - 1);
        (
            index(fraction(p.y, r.y(), r.height()), R),
            index(fraction(p.x, r.x(), r.width()), C),
        )
    }
    fn text(&self, cell: Cell) -> String {
        let (i, j) = cell;
        self.value
            .with(|m| match m.get(i).and_then(|row| row.get(j)) {
                Some(v) => format!("({}, {})    ·    {:.0}%", j + 1, i + 1, v * 100.),
                None => String::new(),
            })
    }
    fn line(&mut self, from: Cell, to: Cell, ink: f32) {
        let steps = from.0.abs_diff(to.0).max(from.1.abs_diff(to.1));
        // One signal notification per pointer sample, even across a whole row.
        let mut m = self.value.get_untracked();
        let size = self.size.get_untracked();
        let most = R.max(C) as f64 * 2.;
        let radius = if size.is_finite() {
            size.clamp(1., most) / 2.
        } else {
            0.5
        };
        for i in 0..=steps {
            let at = |a: usize, b: usize| {
                let t = i as f64 / steps.max(1) as f64;
                (a as f64 * (1. - t) + b as f64 * t).round() as usize
            };
            Self::dab(&mut m, (at(from.0, to.0), at(from.1, to.1)), radius, ink);
        }
        if let Some(d) = &mut self.stroke {
            *d.latest = m;
        }
        self.value.set_if_changed(m);
    }
}
impl<const R: usize, const C: usize> Widget for ArrayEditor<R, C> {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let s = EditorStyle::resolve(&cx.styles(), Default::default());
        SizeHint::new(
            Extent::expanding(s.hit * 4., s.width),
            Extent::fixed(if self.square && R > 0 && C > 0 {
                s.header + s.width * R as f32 / C as f32
            } else {
                s.header + s.pad
            }),
        )
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        let disabled = self.disabled.get() || R == 0 || C == 0;
        if disabled {
            self.stroke = None;
            self.hover = None;
        }
        if r.is_empty() {
            return;
        }
        let styles = cx.styles();
        let state = interaction(cx, disabled, false);
        let s = EditorStyle::resolve(&styles, state);
        let (hover, press) = self.tweens.update(cx, &styles, state);
        let area = self.grid(r, &s);
        cx.list().push_clip(r);
        self.heading.draw(
            cx,
            &s,
            &self.text(if state.focused {
                self.selected
            } else {
                self.hover.unwrap_or(self.selected)
            }),
            None,
        );
        if !area.is_empty() && R > 0 && C > 0 {
            let w = area.width() / C as f32;
            let h = area.height() / R as f32;
            let gap = s.gutter.min(w.min(h) * 0.5);
            let list = cx.list();
            self.value.with(|mask| {
                for (i, row) in mask.iter().enumerate() {
                    for (j, &v) in row.iter().enumerate() {
                        let rect = Rect::from_xywh(
                            area.x() + w * j as f32 + gap * 0.5,
                            area.y() + h * i as f32 + gap * 0.5,
                            w - gap,
                            h - gap,
                        );
                        let value = if v.is_finite() { v.clamp(0., 1.) } else { 0. };
                        let active = state.focused && self.selected == (i, j);
                        let outline = if active {
                            s.strong
                        } else if self.hover == Some((i, j)) {
                            s.stroke * hover + s.stroke * press
                        } else {
                            0.
                        };
                        list.rounded_rect(
                            rect,
                            s.radius.min(w.min(h) * 0.25),
                            s.cell.mix(s.accent, value),
                            (outline > 0.).then_some(Border::new(outline, s.value)),
                        );
                    }
                }
            });
        }
        finish(cx.list(), r, &s, disabled, state.focused);
    }
    fn event(&mut self, cx: &mut EventCx<'_>, e: &Event) -> Propagation {
        if !self.accepts_focus() {
            self.stroke = None;
            return Propagation::Continue;
        }
        if self
            .stroke
            .as_ref()
            .is_some_and(|d| self.value.with(|m| m != &*d.latest))
        {
            self.stroke = None;
        }
        if cancel(e) {
            if let Some(stroke) = self.stroke.take() {
                self.value.set_if_changed(*stroke.original);
                cx.request_paint();
                return Propagation::Stop;
            }
            return Propagation::Continue;
        }
        let s = EditorStyle::resolve(&cx.styles(), Default::default());
        let r = self.grid(cx.rect(), &s);
        if r.is_empty() {
            return Propagation::Continue;
        }
        match e {
            Event::PointerDown {
                position,
                button: button @ (PointerButton::Primary | PointerButton::Secondary),
                ..
            } if self.stroke.is_none() && r.contains(*position) => {
                let ink = if *button == PointerButton::Primary {
                    self.ink()
                } else {
                    0.
                };
                let last = Self::cell(r, *position);
                self.stroke = Some(Stroke {
                    original: Box::new(self.value.get_untracked()),
                    latest: Box::new(self.value.get_untracked()),
                    button: *button,
                    ink,
                    last,
                });
                self.selected = last;
                self.line(last, last, ink);
            }
            Event::PointerMove { position } => {
                let cell = Self::cell(r, *position);
                let hover = r.contains(*position).then_some(cell);
                cx.set_cursor(if hover.is_some() {
                    CursorIcon::Crosshair
                } else {
                    CursorIcon::Default
                });
                if let Some(d) = &mut self.stroke
                    && d.last != cell
                {
                    let last = std::mem::replace(&mut d.last, cell);
                    let ink = d.ink;
                    self.selected = cell;
                    self.line(last, cell, ink);
                } else if hover == self.hover {
                    return Propagation::Continue;
                }
                self.hover = hover;
            }
            Event::PointerLeave => self.hover = None,
            Event::PointerUp { button, .. }
                if self.stroke.as_ref().is_some_and(|d| d.button == *button) =>
            {
                self.stroke = None
            }
            Event::Key(k) if k.pressed && self.stroke.is_none() => {
                let (i, j) = self.selected;
                match k.key {
                    Key::Named(NamedKey::ArrowUp) => self.selected.0 = i.saturating_sub(1),
                    Key::Named(NamedKey::ArrowDown) => self.selected.0 = (i + 1).min(R - 1),
                    Key::Named(NamedKey::ArrowLeft) => self.selected.1 = j.saturating_sub(1),
                    Key::Named(NamedKey::ArrowRight) => self.selected.1 = (j + 1).min(C - 1),
                    Key::Named(NamedKey::Home) => self.selected = (0, 0),
                    Key::Named(NamedKey::End) => self.selected = (R - 1, C - 1),
                    Key::Named(NamedKey::Space | NamedKey::Enter) => {
                        self.line((i, j), (i, j), self.ink())
                    }
                    Key::Named(NamedKey::Delete | NamedKey::Backspace) => {
                        self.line((i, j), (i, j), 0.)
                    }
                    _ => return Propagation::Continue,
                }
            }
            _ => return Propagation::Continue,
        }
        cx.request_paint();
        Propagation::Stop
    }
    fn accepts_focus(&self) -> bool {
        R > 0 && C > 0 && !self.disabled.get_untracked()
    }
    fn role(&self) -> Role {
        Role::Canvas
    }
    fn label(&self) -> Option<String> {
        Some(self.heading.label.get_untracked())
    }
    fn value(&self) -> Option<String> {
        Some(self.text(self.selected))
    }
}
