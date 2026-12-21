use super::*;
use astra_core::{Modifiers, Size};
use astra_reactive::signal;
use astra_text::FontSystem;
use astra_ui::{InputEvent, Ui};
use std::time::Duration;

#[test]
fn bounded_zoom_keeps_the_cursor_fixed_and_pan_uses_pixels() {
    let viewport = Rect::from_xywh(130., 210., 820., 470.);
    let anchor = Point::new(211., 438.);
    let camera = Camera::new(Point::new(-550., 123.), 1.2);
    let world = camera.world(viewport, anchor);
    for target in [0., 0.55, 1.75, 999.] {
        let zoomed = camera.zoom_at(viewport, anchor, target);
        assert_eq!(zoomed.zoom(), target.clamp(0.15, 3.));
        let d = Vec2::new(32., -57.);
        let diff = zoomed.pan(d).project(viewport, world) - (anchor + d);
        assert!(diff.x.abs() < 0.001 && diff.y.abs() < 0.001);
    }
    assert_eq!(Camera::fit(Rect::ZERO, viewport), Camera::default());
    assert_eq!(Camera::fit(viewport, Rect::ZERO), Camera::default());
}

#[test]
fn spatial_queries_match_a_linear_scan_in_paint_order() {
    let tree = SpatialIndex::new((0..5000).map(|i| {
        (
            i,
            Rect::from_xywh(
                (i % 100) as f32 * 190. - 5000.,
                (i / 100) as f32 * 106. - 2000.,
                205.,
                114.,
            ),
        )
    }));
    let mut result = vec![];
    for i in 0..120 {
        let r = Rect::from_xywh(i as f32 * 130. - 6000., i as f32 * 51. - 2500., 901., 720.);
        tree.query(r, &mut result);
        let expected: Vec<_> = tree
            .items()
            .iter()
            .enumerate()
            .filter(|(_, (_, b))| r.overlaps(*b))
            .map(|(i, _)| i)
            .collect();
        assert_eq!(result, expected);
        assert!(result.len() < 70);
        assert_eq!(
            tree.hit(r.center()),
            tree.items()
                .iter()
                .rev()
                .find(|(_, b)| b.contains(r.center()))
                .map(|(id, _)| *id)
        );
    }
}

struct Test {
    ui: Ui,
    camera: Signal<Option<Camera>>,
    selected: Signal<Selection>,
    moves: Signal<Vec<(Selection, Vec2)>>,
    disabled: Signal<bool>,
}
impl Test {
    fn new() -> Self {
        let scene = signal(Rc::new(SpatialIndex::new([
            (1, Rect::from_xywh(30., 30., 75., 60.)),
            (2, Rect::from_xywh(140., 30., 75., 60.)),
            (3, Rect::from_xywh(1600., 20., 60., 60.)),
        ])));
        let camera = signal(Some(Camera::new(Point::new(160., 100.), 1.)));
        let selected = signal(Selection::new());
        let moves = signal(Vec::new());
        let disabled = signal(false);
        let mut ui = Ui::new(
            FontSystem::without_system_fonts(),
            Canvas::new(scene, camera, selected, |cx, s, f| {
                for &i in f.visible {
                    let (id, r) = s.items()[i];
                    cx.list().fill_rect(f.rect(id, r), astra_core::Color::WHITE);
                }
            })
            .disabled(disabled)
            .on_move(move |ids, d| moves.update(|m| m.push((ids.clone(), d)))),
        );
        ui.set_size(Size::new(320., 200.));
        ui.frame(Duration::ZERO);
        Self {
            ui,
            camera,
            selected,
            moves,
            disabled,
        }
    }
    fn at(&mut self, x: f32, y: f32) {
        self.ui
            .handle_input(InputEvent::PointerMove(Point::new(x, y)));
    }
    fn button(&mut self, button: PointerButton, pressed: bool) {
        self.ui
            .handle_input(InputEvent::PointerButton { button, pressed });
    }
    fn key(&mut self, key: NamedKey, pressed: bool) {
        self.ui.handle_input(InputEvent::Key {
            key: Key::Named(key),
            pressed,
            repeat: false,
            text: None,
        });
    }
    fn drag(&mut self, start: (f32, f32), end: (f32, f32)) {
        self.at(start.0, start.1);
        self.button(PointerButton::Primary, true);
        self.at(end.0, end.1);
        self.button(PointerButton::Primary, false);
    }
}

#[test]
fn reverse_band_shift_toggle_and_drop_are_atomic() {
    let mut t = Test::new();
    assert_eq!(t.ui.frame(Duration::ZERO).1.painted, 0);
    t.drag((250., 130.), (25., 20.));
    assert_eq!(t.selected.get(), Selection::from([1, 2]));
    t.drag((50., 50.), (90., 70.));
    assert_eq!(
        t.moves.get(),
        vec![(Selection::from([1, 2]), Vec2::new(40., 20.))]
    );
    t.ui.handle_input(InputEvent::Modifiers(Modifiers {
        shift: true,
        ..Default::default()
    }));
    t.drag((60., 50.), (60., 50.));
    assert_eq!(t.selected.get(), Selection::from([2]));
    t.ui.handle_input(InputEvent::Modifiers(Modifiers::NONE));
    t.drag((60., 50.), (360., 55.));
    assert_eq!(t.moves.get().len(), 1);
    assert_eq!(t.selected.get(), Selection::from([2]));
    t.at(5., 5.);
    t.button(PointerButton::Primary, true);
    t.at(110., 125.);
    assert_eq!(t.selected.get(), Selection::from([1]));
    t.key(NamedKey::Escape, true);
    assert_eq!(t.selected.get(), Selection::from([2]));
}
#[test]
fn wheel_pan_cancel_and_lost_focus_restore_navigation() {
    let mut t = Test::new();
    t.at(35., 46.);
    t.ui.handle_input(InputEvent::Scroll(ScrollDelta::Lines { x: 0., y: 1. }));
    let original = t.camera.get().unwrap();
    assert!(original.zoom() > 1.);
    t.button(PointerButton::Middle, true);
    t.at(135., 46.);
    assert_ne!(t.camera.get(), Some(original));
    t.ui.handle_input(InputEvent::WindowFocusLost);
    assert_eq!(t.camera.get(), Some(original));
    t.ui.set_focus(Some(t.ui.root()));
    t.key(NamedKey::Space, true);
    t.drag((15., 15.), (35., 75.));
    t.key(NamedKey::Space, false);
    assert_eq!(t.camera.get(), Some(original.pan(Vec2::new(20., 60.))));
    t.key(NamedKey::Home, true);
    assert_eq!(t.camera.get(), None);
}
#[test]
fn disabled_canvas_ignores_input_and_reaches_idle() {
    let mut t = Test::new();
    t.disabled.set(true);
    t.ui.frame(Duration::ZERO);
    t.key(NamedKey::Tab, true);
    t.drag((30., 40.), (60., 45.));
    assert!(t.ui.focus().is_none());
    assert!(t.selected.get().is_empty() && t.moves.get().is_empty());
    for size in [Size::ZERO, Size::new(1., 1.), Size::new(1500., 950.)] {
        t.ui.set_size(size);
        t.ui.frame(Duration::ZERO);
        assert_eq!(t.ui.frame(Duration::ZERO).1.painted, 0);
    }
}
