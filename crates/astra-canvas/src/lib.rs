//! An infinite, pannable, zoomable 2D scene hosted inside the widget tree.
//!
//! # Owns
//!
//! - The scene-to-view transform, with zoom limits, fit-to-content and pointer-anchored navigation.
//! - Scene items with z-order, selection, dragging and rubber-band selection.
//! - A spatial index for hit-testing and for culling items outside the view.
//! - Level of detail: items are told the current zoom so they can drop expensive detail.
//!
//! # Does not own
//!
//! Any domain concept. Nodes, ports and links are `astra-nodegraph`; this crate must stay
//! usable for other scenes such as diagrams, timelines or map views.

mod scene;
pub use scene::{Camera, Scene, SpatialIndex};

use astra_core::{CursorIcon, Key, NamedKey, Point, PointerButton, Rect, ScrollDelta, Vec2};
use astra_layout::{Extent, SizeHint};
use astra_reactive::Signal;
use astra_render::{Border, DisplayList};
use astra_style::CanvasStyle;
use astra_ui::{AccessState, Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget};
use astra_widgets::Prop;
use std::{collections::BTreeSet, rc::Rc};

/// Stable IDs in the current selection.
pub type Selection = BTreeSet<u64>;

/// A single scene paint. Geometry stays in scene units until projected.
pub struct Frame<'a> {
    /// Current camera.
    pub camera: Camera,
    /// Window rectangle in logical pixels.
    pub viewport: Rect,
    /// Visible indices in paint order, including the overscan margin.
    pub visible: &'a [usize],
    /// Current selection, including a live marquee.
    pub selected: &'a Selection,
    /// Item under the pointer.
    pub hovered: Option<u64>,
    /// Uncommitted displacement of the selected items.
    pub delta: Vec2,
}
impl Frame<'_> {
    /// Map to window coordinates including the current drag preview.
    #[must_use]
    pub fn rect(&self, id: u64, world: Rect) -> Rect {
        let d = if self.selected.contains(&id) {
            self.delta
        } else {
            Vec2::ZERO
        };
        let at = self.camera.project(self.viewport, world.min + d);
        Rect::from_xywh(
            at.x,
            at.y,
            world.width() * self.camera.zoom(),
            world.height() * self.camera.zoom(),
        )
    }
}

enum Gesture {
    Pan {
        button: PointerButton,
        start: Point,
        original: Option<Camera>,
        base: Camera,
    },
    Move {
        start: Point,
        delta: Vec2,
        original: Option<Camera>,
        before: Selection,
    },
    Band {
        start: Point,
        area: Rect,
        before: Selection,
        add: bool,
    },
}

type Draw<S> = Box<dyn FnMut(&mut PaintCx<'_>, &S, &Frame<'_>)>;
type RequestMove = Box<dyn FnMut(&Selection, Vec2)>;

/// A focusable zoomable surface. Supply an immutable snapshot signal and a painter.
/// A camera value of `None` fits the content automatically. Wheel zooms around
/// the pointer, middle drag or Space-drag pans, primary drag selects or moves.
/// Escape cancels a gesture. Move requests fire once, on release inside the canvas.
pub struct Canvas<S: Scene> {
    scene: Signal<Rc<S>>,
    camera: Signal<Option<Camera>>,
    selected: Signal<Selection>,
    draw: Draw<S>,
    on_move: Option<RequestMove>,
    gesture: Option<Gesture>,
    hovered: Option<u64>,
    space: bool,
    hand: Prop<bool>,
    disabled: Prop<bool>,
    visible: Vec<usize>,
    scratch: Vec<usize>,
    label: String,
    fit_margin: f32,
}

impl<S: Scene> Canvas<S> {
    /// Bind a scene, navigation state, selection and drawing callback.
    pub fn new(
        scene: Signal<Rc<S>>,
        camera: Signal<Option<Camera>>,
        selected: Signal<Selection>,
        draw: impl FnMut(&mut PaintCx<'_>, &S, &Frame<'_>) + 'static,
    ) -> Self {
        Self {
            scene,
            camera,
            selected,
            draw: Box::new(draw),
            on_move: None,
            gesture: None,
            hovered: None,
            space: false,
            hand: false.into(),
            disabled: false.into(),
            visible: Vec::new(),
            scratch: Vec::new(),
            label: "Canvas".into(),
            fit_margin: 0.,
        }
    }
    /// Emit an application edit on drop. Without a handler, items can only be selected.
    #[must_use]
    pub fn on_move(mut self, f: impl FnMut(&Selection, Vec2) + 'static) -> Self {
        self.on_move = Some(Box::new(f));
        self
    }
    /// Reserve extra horizontal space for overlay controls when fitting.
    #[must_use]
    pub fn horizontal_margin(mut self, margin: f32) -> Self {
        self.set_horizontal_margin(margin);
        self
    }
    /// Update the reserved horizontal space from a composite widget during layout.
    pub fn set_horizontal_margin(&mut self, margin: f32) {
        self.fit_margin = margin.max(0.);
    }
    /// The accessible name.
    #[must_use]
    pub fn named(mut self, name: impl Into<String>) -> Self {
        self.label = name.into();
        self
    }
    /// Disable input and keyboard focus.
    #[must_use]
    pub fn disabled(mut self, disabled: impl Into<Prop<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }
    /// Whether a pan, move or marquee gesture is ongoing.
    pub fn dragging(&self) -> bool {
        self.gesture.is_some()
    }
    /// Whether Space is held to temporarily switch to panning.
    pub fn pan_mode(&self) -> bool {
        self.space || self.hand.get_untracked()
    }
    /// While on, a primary drag moves the view, as if Space was held.
    pub fn set_hand(&mut self, on: impl Into<Prop<bool>>) {
        self.hand = on.into();
    }
    /// Resolve an automatic camera using the current viewport.
    pub fn view(&self, viewport: Rect, style: CanvasStyle) -> Camera {
        self.camera.get().unwrap_or_else(|| {
            let bounds = self.scene.get().bounds();
            let camera = Camera::fit(
                bounds,
                viewport.inflate(-style.margin - self.fit_margin, -style.margin),
            );
            match style.lines {
                // Content in its full size starts on a line of the grid.
                Some(lines) if camera.zoom() == 1. && !bounds.is_empty() => {
                    let half = viewport.center() - viewport.min;
                    let snap = |v: f32, half: f32| {
                        ((v - half) / lines.spacing).round() * lines.spacing + half
                    };
                    let center =
                        Point::new(snap(camera.center.x, half.x), snap(camera.center.y, half.y));
                    Camera::new(center, 1.)
                }
                _ => camera,
            }
        })
    }
    /// Begin a primary drag from an external handle such as a group header.
    /// The caller must consume the press to receive subsequent pointer events.
    pub fn begin_move(&mut self, start: Point, items: Selection) {
        if self.dragging() || !self.accepts_focus() || self.on_move.is_none() {
            return;
        }
        let before = self.selected.get_untracked();
        self.selected.set_if_changed(items);
        self.gesture = Some(Gesture::Move {
            start,
            delta: Vec2::ZERO,
            original: self.camera.get_untracked(),
            before,
        });
    }
    fn cancel(&mut self) {
        match self.gesture.take() {
            Some(Gesture::Pan { original, .. }) => self.camera.set_if_changed(original),
            Some(Gesture::Move {
                original, before, ..
            }) => {
                self.camera.set_if_changed(original);
                self.selected.set_if_changed(before);
            }
            Some(Gesture::Band { before, .. }) => self.selected.set_if_changed(before),
            None => {}
        }
    }
    fn update(&mut self, pos: Point, camera: Camera, viewport: Rect, index: &SpatialIndex) {
        match &mut self.gesture {
            Some(Gesture::Pan { base, start, .. }) => {
                self.camera.set_if_changed(Some(base.pan(pos - *start)))
            }
            Some(Gesture::Move { start, delta, .. }) => {
                *delta = (pos - *start) * (1. / camera.zoom());
            }
            Some(Gesture::Band {
                start,
                area,
                before,
                add,
            }) => {
                let p = camera.world(viewport, pos);
                *area = Rect::new(
                    start.x.min(p.x),
                    start.y.min(p.y),
                    start.x.max(p.x),
                    start.y.max(p.y),
                );
                index.query(*area, &mut self.scratch);
                let mut set = if *add {
                    before.clone()
                } else {
                    Selection::new()
                };
                set.extend(self.scratch.iter().map(|&i| index.items()[i].0));
                self.selected.set_if_changed(set);
            }
            None => {}
        }
    }
    fn set_hover(&mut self, cx: &mut EventCx<'_>, id: Option<u64>) {
        if self.hovered != id {
            self.hovered = id;
            cx.request_paint();
        }
    }
}

fn lines(list: &mut DisplayList, viewport: Rect, cam: Camera, grid: astra_style::GridLines) {
    // Doubles until the lines are far enough apart to read as a grid.
    let mut step = grid.spacing * cam.zoom();
    while step < grid.spacing * 0.375 {
        step *= 2.;
    }
    let origin = cam.project(viewport, Point::ZERO);
    let first = |from: f32, origin: f32| ((from - origin) / step).ceil() as i32;
    let kinds = [false, true].map(|strong| (strong, grid.colors[usize::from(strong)]));
    // Strong lines last, so that thin ones do not cross them.
    for (strong, color) in kinds {
        let mut draw = |from: f32, to: f32, origin: f32, bar: &dyn Fn(f32) -> Rect| {
            for i in first(from, origin).. {
                let at = (origin + i as f32 * step).round();
                if at >= to {
                    break;
                }
                if (i % grid.every == 0) == strong {
                    list.fill_rect(bar(at), color);
                }
            }
        };
        draw(viewport.x(), viewport.max.x, origin.x, &|x| {
            Rect::new(x, viewport.y(), x + 1., viewport.max.y)
        });
        draw(viewport.y(), viewport.max.y, origin.y, &|y| {
            Rect::new(viewport.x(), y, viewport.max.x, y + 1.)
        });
    }
}

fn grid(list: &mut DisplayList, viewport: Rect, cam: Camera, style: CanvasStyle) {
    if let Some(grid) = style.lines {
        return lines(list, viewport, cam, grid);
    }
    let mut step = style.spacing * cam.zoom();
    while step < style.spacing * 0.7 {
        step *= 2.;
    }
    while step > style.spacing * 1.6 {
        step *= 0.5;
    }
    let origin = cam.project(viewport, Point::ZERO);
    let d = style.diameter;
    let x0 = viewport.x() + (origin.x - viewport.x()).rem_euclid(step);
    let y0 = viewport.y() + (origin.y - viewport.y()).rem_euclid(step);
    for row in 0..(viewport.height() / step).ceil() as usize {
        for col in 0..(viewport.width() / step).ceil() as usize {
            let x = x0 + col as f32 * step;
            let y = y0 + row as f32 * step;
            list.fill_rounded_rect(
                Rect::from_xywh(x.round(), y.round(), d, d),
                d / 2.,
                style.dot,
            );
        }
    }
}

impl<S: Scene> Widget for Canvas<S> {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0., 0.), Extent::expanding(0., 0.))
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let viewport = cx.rect();
        if viewport.is_empty() || !viewport.width().is_finite() || !viewport.height().is_finite() {
            return;
        }
        let disabled = self.disabled.get();
        if disabled {
            self.cancel();
            self.space = false;
            self.hovered = None;
        }
        let s = CanvasStyle::resolve(&cx.styles());
        let camera = self.view(viewport, s);
        let scene = self.scene.get();
        let index = scene.index();
        let focus = cx.shows_focus() && !disabled;
        let edge = if focus { s.accent } else { s.outline };
        cx.list().rounded_rect(
            viewport,
            s.radius,
            s.background,
            Some(Border::new(s.stroke, edge)),
        );
        cx.list()
            .push_rounded_clip(viewport.inflate(-s.stroke, -s.stroke), s.radius);
        grid(cx.list(), viewport, camera, s);
        let area = camera.visible(viewport.inflate(s.overscan, s.overscan));
        index.query(area, &mut self.visible);
        let delta = match self.gesture {
            Some(Gesture::Move { delta, .. }) => delta,
            _ => Vec2::ZERO,
        };
        self.selected.with(|selected| {
            if delta != Vec2::ZERO {
                index.query(area.translate(-delta), &mut self.scratch);
                self.visible
                    .retain(|&i| !selected.contains(&index.items()[i].0));
                self.visible.extend(
                    self.scratch
                        .iter()
                        .copied()
                        .filter(|&i| selected.contains(&index.items()[i].0)),
                );
            }
            (self.draw)(
                cx,
                &scene,
                &Frame {
                    camera,
                    viewport,
                    selected,
                    hovered: self.hovered,
                    visible: &self.visible,
                    delta,
                },
            );
        });
        if let Some(Gesture::Band { area, .. }) = self.gesture
            && !area.is_empty()
        {
            let p = camera.project(viewport, area.min);
            let r = Rect::from_xywh(
                p.x,
                p.y,
                area.width() * camera.zoom(),
                area.height() * camera.zoom(),
            );
            cx.list().rounded_rect(
                r,
                0.,
                s.accent.with_alpha(0.14),
                Some(Border::new(s.stroke, s.accent)),
            );
        }
        if disabled {
            cx.list().fill_rect(viewport, s.dim);
        }
        cx.list().pop_clip();
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        use Propagation::{Continue, Stop};
        if !self.accepts_focus() {
            self.cancel();
            self.space = false;
            return Continue;
        }
        let viewport = cx.rect();
        let style = CanvasStyle::resolve(&cx.styles());
        let cam = self.view(viewport, style);
        let scene = self.scene.get_untracked();
        let index = scene.index();
        match event {
            Event::FocusOut | Event::WindowFocusLost => {
                self.cancel();
                self.space = false;
                self.set_hover(cx, None);
                cx.request_paint();
                return Continue;
            }
            Event::PointerLeave => {
                self.set_hover(cx, None);
                return Continue;
            }
            Event::PointerDown {
                position, button, ..
            } => {
                if self.dragging() {
                    return Stop;
                }
                let start = *position;
                let original = self.camera.get_untracked();
                if *button == PointerButton::Middle
                    || (*button == PointerButton::Primary && self.pan_mode())
                {
                    self.gesture = Some(Gesture::Pan {
                        button: *button,
                        start,
                        original,
                        base: cam,
                    });
                    cx.set_cursor(CursorIcon::Grabbing);
                } else if *button == PointerButton::Primary {
                    let point = cam.world(viewport, start);
                    let before = self.selected.get_untracked();
                    let add = cx.modifiers().shift || cx.modifiers().command();
                    if let Some(id) = index.hit(point) {
                        let mut set = before.clone();
                        if add && set.remove(&id) {
                            self.selected.set(set);
                            return Stop;
                        }
                        if !add && !set.contains(&id) {
                            set.clear();
                        }
                        set.insert(id);
                        self.selected.set_if_changed(set);
                        if self.on_move.is_some() {
                            self.gesture = Some(Gesture::Move {
                                start,
                                delta: Vec2::ZERO,
                                original,
                                before,
                            });
                        }
                    } else {
                        if !add {
                            self.selected.set_if_changed(Selection::new());
                        }
                        self.gesture = Some(Gesture::Band {
                            start: point,
                            area: Rect::ZERO,
                            before,
                            add,
                        });
                    }
                } else {
                    return Continue;
                }
            }
            Event::PointerMove { position } => {
                if self.dragging() {
                    self.update(*position, cam, viewport, index);
                    cx.set_cursor(match self.gesture {
                        Some(Gesture::Pan { .. }) => CursorIcon::Grabbing,
                        Some(Gesture::Move { .. }) => CursorIcon::Move,
                        _ => CursorIcon::Crosshair,
                    });
                } else {
                    let id = index.hit(cam.world(viewport, *position));
                    self.set_hover(cx, id);
                    cx.set_cursor(if self.pan_mode() {
                        CursorIcon::Grab
                    } else if id.is_some() && self.on_move.is_some() {
                        CursorIcon::Move
                    } else {
                        CursorIcon::Default
                    });
                    return Continue;
                }
            }
            Event::PointerUp { position, button } if self.dragging() => {
                let expected = match self.gesture {
                    Some(Gesture::Pan { button, .. }) => button,
                    _ => PointerButton::Primary,
                };
                if *button != expected {
                    return Continue;
                }
                if !viewport.contains(*position)
                    && !matches!(self.gesture, Some(Gesture::Pan { .. }))
                {
                    self.cancel();
                } else {
                    self.update(*position, cam, viewport, index);
                    if let Some(Gesture::Move { delta, .. }) = self.gesture.take()
                        && delta != Vec2::ZERO
                        && let Some(request) = &mut self.on_move
                    {
                        // Moving content must not cause an automatic fit to chase the drag.
                        self.camera.set_if_changed(Some(cam));
                        request(&self.selected.get_untracked(), delta);
                    }
                }
                cx.set_cursor(CursorIcon::Default);
            }
            Event::Scroll { position, delta } => {
                if self.dragging() {
                    return Stop;
                }
                let steps = match delta {
                    ScrollDelta::Lines { y, .. } => *y,
                    ScrollDelta::Pixels { x, y } if cx.modifiers().shift || x.abs() > y.abs() => {
                        self.camera.set(Some(cam.pan(Vec2::new(*x, *y))));
                        self.set_hover(cx, None);
                        return Stop;
                    }
                    ScrollDelta::Pixels { y, .. } => *y / 100.,
                };
                let next = cam.zoom_at(viewport, *position, cam.zoom() * 1.15f32.powf(steps));
                self.camera.set_if_changed(Some(next));
                self.set_hover(cx, index.hit(next.world(viewport, *position)));
            }
            Event::Key(k) if k.key.is(NamedKey::Space) => {
                self.space = k.pressed;
                cx.set_cursor(if k.pressed {
                    CursorIcon::Grab
                } else {
                    CursorIcon::Default
                });
            }
            Event::Key(k) if k.pressed => {
                if k.key.is(NamedKey::Escape) {
                    if self.dragging() {
                        self.cancel();
                    } else {
                        self.selected.set_if_changed(Selection::new());
                    }
                } else if self.dragging() {
                    return Stop;
                } else if k.key.is(NamedKey::Home)
                    || matches!(&k.key,Key::Character(c) if c=="0"||c.eq_ignore_ascii_case("f"))
                {
                    self.camera.set_if_changed(None);
                } else if matches!(&k.key,Key::Character(c) if c.eq_ignore_ascii_case("a")&&k.modifiers.command())
                {
                    self.selected
                        .set_if_changed(index.items().iter().map(|e| e.0).collect());
                } else if let Key::Character(c) = &k.key
                    && matches!(c.as_str(), "+" | "=" | "-")
                {
                    let scale = if c == "-" { 1. / 1.15 } else { 1.15 };
                    self.camera
                        .set_if_changed(Some(Camera::new(cam.center, cam.zoom() * scale)));
                } else {
                    return Continue;
                }
            }
            _ => return Continue,
        }
        cx.request_paint();
        Stop
    }
    fn accepts_focus(&self) -> bool {
        !self.disabled.get_untracked()
    }
    fn role(&self) -> Role {
        Role::Canvas
    }
    fn access_state(&self) -> AccessState {
        AccessState {
            disabled: self.disabled.get_untracked(),
            ..AccessState::default()
        }
    }
    fn label(&self) -> Option<String> {
        Some(self.label.clone())
    }
    fn value(&self) -> Option<String> {
        Some(self.selected.with(|s| format!("{} selected", s.len())))
    }
}

#[cfg(test)]
mod tests;
