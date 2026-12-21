//! The application owns the camera, terrain model and GPU pipeline.
#[path = "relief_gpu.rs"]
pub(crate) mod gpu;

use crate::terrain::{SUMMIT, Shape};
use astra::{
    Color, CursorIcon, Insets, Key, NamedKey, Point, PointerButton, ScrollDelta, Vec2,
    layout::Axis,
    reactive::{Signal, memo, signal},
    style::TextRole,
    ui::{Element, Event, EventCx, Propagation},
    viewport::Viewport,
    widgets::{
        Button, Flex, Icon, IconButton, Label, Property, PropertyPanel, ScrollArea, Slider,
        Splitter, Stroke, ToolRail, Tooltip,
    },
};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Camera {
    yaw: f32,
    pitch: f32,
    zoom: f32,
    pan: Vec2,
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            yaw: 0.64,
            pitch: 0.61,
            zoom: 1.,
            pan: Vec2::ZERO,
        }
    }
}
impl Camera {
    fn orbit(&mut self, x: f32, y: f32) {
        self.yaw = (self.yaw + x).rem_euclid(std::f32::consts::TAU);
        self.pitch = (self.pitch + y).clamp(0.12, std::f32::consts::FRAC_PI_2);
    }
    fn zoom_by(&mut self, factor: f32) {
        self.zoom = (self.zoom * factor).clamp(0.35, 5.);
    }
}
#[derive(Clone, Copy, PartialEq)]
struct Scene {
    shape: Option<Shape>,
    camera: Camera,
    background: Color,
    grid: Color,
    water: f32,
    interval: f32,
    sun: f32,
    height: f32,
}
#[derive(Clone, Copy)]
pub(crate) struct Tools {
    camera: Signal<Camera>,
    spinning: Signal<bool>,
    contours: Signal<bool>,
    sun: Signal<f64>,
    height: Signal<f64>,
}
impl Tools {
    pub(crate) fn new() -> Self {
        Self {
            camera: signal(Camera::default()),
            spinning: signal(false),
            contours: signal(false),
            sun: signal(248.),
            height: signal(1.),
        }
    }
    fn reset(self) {
        self.spinning.set_if_changed(false);
        self.camera.set_if_changed(Camera::default());
    }
    fn rail(self) -> Element {
        let zoom = |factor| move || self.camera.update(|c| c.zoom_by(factor));
        let toggle = |s: Signal<bool>| move || s.update(|v| *v = !*v);
        let tool = |name: &str, button: IconButton| Tooltip::new(name).with(button);
        const LINES: Icon = Icon::new(&[
            Stroke::Lines(&[(2., 6.), (8., 2.), (14., 6.), (8., 10.), (2., 6.)]),
            Stroke::Lines(&[(2., 10.), (8., 14.), (14., 10.)]),
        ]);
        const PLAY: Icon = Icon::new(&[Stroke::Lines(&[
            (4., 2.5),
            (13., 8.),
            (4., 13.5),
            (4., 2.5),
        ])]);
        ToolRail::with([
            tool(
                "Fit view (Home)",
                IconButton::new(Icon::MAXIMIZE, "Fit view", move || self.reset()),
            ),
            tool(
                "Zoom in (+)",
                IconButton::new(Icon::PLUS, "Zoom in", zoom(1.2)),
            ),
            tool(
                "Zoom out (−)",
                IconButton::new(Icon::MINIMIZE, "Zoom out", zoom(1. / 1.2)),
            ),
            tool(
                "Top view",
                IconButton::new(Icon::ARROW_UP, "Top view", move || {
                    self.reset();
                    self.camera.update(|c| {
                        c.pitch = std::f32::consts::FRAC_PI_2;
                        c.yaw = 0.;
                    });
                }),
            ),
            tool(
                "Contour lines (C)",
                IconButton::new(LINES, "Contour lines", toggle(self.contours))
                    .selected(self.contours),
            ),
            tool(
                "Auto rotate (Space)",
                IconButton::new(PLAY, "Auto rotate", toggle(self.spinning)).selected(self.spinning),
            ),
        ])
    }
}

#[derive(Clone, Copy)]
struct Drag {
    button: PointerButton,
    pan: bool,
    start: Point,
    original: Camera,
}

#[derive(Default)]
struct Navigation {
    drag: Option<Drag>,
    last_tick: Option<std::time::Duration>,
}
impl Navigation {
    fn input(&mut self, tools: Tools, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        let camera = tools.camera;
        match event {
            Event::AnimationFrame { elapsed } => {
                if tools.spinning.get_untracked() {
                    if let Some(prev) = self.last_tick.replace(*elapsed) {
                        let dt = elapsed.saturating_sub(prev).as_secs_f32().min(0.05);
                        camera.update(|c| c.orbit(dt * 0.42, 0.));
                    }
                    cx.request_paint();
                } else {
                    self.last_tick = None;
                }
            }
            Event::PointerDown {
                position,
                button,
                clicks,
            } if self.drag.is_none()
                && matches!(
                    button,
                    PointerButton::Primary | PointerButton::Secondary | PointerButton::Middle
                ) =>
            {
                tools.spinning.set_if_changed(false);
                if *clicks == 2 && *button == PointerButton::Primary {
                    tools.reset();
                } else {
                    self.drag = Some(Drag {
                        button: *button,
                        pan: *button != PointerButton::Primary || cx.modifiers().shift,
                        start: *position,
                        original: camera.get_untracked(),
                    });
                    cx.set_cursor(CursorIcon::Grabbing);
                }
            }
            Event::PointerMove { position } => {
                let Some(drag) = self.drag else {
                    cx.set_cursor(CursorIcon::Grab);
                    return Propagation::Continue;
                };
                let delta = *position - drag.start;
                let mut c = drag.original;
                if drag.pan {
                    let r = cx.rect();
                    c.pan = c.pan
                        + Vec2::new(delta.x / r.width().max(1.), delta.y / r.height().max(1.));
                } else {
                    c.orbit(delta.x * 0.009, delta.y * 0.008);
                }
                camera.set_if_changed(c);
                cx.set_cursor(CursorIcon::Grabbing);
            }
            Event::PointerUp { button, .. } if self.drag.is_some_and(|d| d.button == *button) => {
                self.drag = None;
                cx.set_cursor(CursorIcon::Grab);
            }
            Event::Scroll { delta, .. } if self.drag.is_none() => {
                let steps = match *delta {
                    ScrollDelta::Lines { y, .. } => y,
                    ScrollDelta::Pixels { y, .. } => y / 48.,
                };
                camera.update(|c| c.zoom_by(1.15f32.powf(steps)));
            }
            Event::FocusOut | Event::WindowFocusLost => {
                if let Some(d) = self.drag.take() {
                    camera.set_if_changed(d.original);
                }
                return Propagation::Continue;
            }
            Event::Key(k) if k.pressed => {
                if let Some(d) = self.drag {
                    if !k.key.is(NamedKey::Escape) {
                        return Propagation::Continue;
                    }
                    self.drag = None;
                    camera.set_if_changed(d.original);
                    cx.set_cursor(CursorIcon::Grab);
                    return Propagation::Stop;
                }
                match &k.key {
                    Key::Named(NamedKey::Home) => tools.reset(),
                    Key::Named(NamedKey::Space) if !k.repeat => tools.spinning.update(|v| *v = !*v),
                    Key::Named(NamedKey::ArrowLeft) => camera.update(|c| c.orbit(-0.1, 0.)),
                    Key::Named(NamedKey::ArrowRight) => camera.update(|c| c.orbit(0.1, 0.)),
                    Key::Named(NamedKey::ArrowUp) => camera.update(|c| c.orbit(0., 0.08)),
                    Key::Named(NamedKey::ArrowDown) => camera.update(|c| c.orbit(0., -0.08)),
                    Key::Character(ch) if !k.modifiers.command() => match ch.as_str() {
                        "+" | "=" => camera.update(|c| c.zoom_by(1.2)),
                        "-" => camera.update(|c| c.zoom_by(1. / 1.2)),
                        "c" | "C" if !k.repeat => tools.contours.update(|v| *v = !*v),
                        _ => return Propagation::Continue,
                    },
                    _ => return Propagation::Continue,
                }
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }
}

pub(crate) fn view(
    tools: Tools,
    shape: impl Fn() -> Option<Shape> + 'static,
    water: impl Fn() -> f32 + 'static,
    interval: impl Fn() -> f32 + 'static,
) -> Element {
    let output = memo(shape);
    let empty = memo(move || {
        if output.get().is_none() {
            "Connect a terrain source to a Contour map node".to_owned()
        } else {
            String::new()
        }
    });
    let mut navigation = Navigation::default();
    let mut renderer = None;
    let viewport = Viewport::new(
        "Terrain viewport",
        move |cx| {
            let p = cx.styles().palette;
            let shape = output.get();
            if tools.spinning.get() && shape.is_some() {
                cx.request_animation();
            }
            Scene {
                shape,
                camera: tools.camera.get(),
                background: p.anchors.canvas,
                grid: p.anchors.canvas.mix(p.anchors.text_muted, 0.2),
                water: water() / SUMMIT,
                interval: if tools.contours.get() {
                    interval() / SUMMIT
                } else {
                    0.
                },
                sun: (tools.sun.get() as f32).to_radians(),
                height: tools.height.get() as f32,
            }
        },
        move |scene, frame| gpu::draw(&mut renderer, scene, frame),
    )
    .on_event(move |cx, event| navigation.input(tools, cx, event));
    let message = Flex::column()
        .main_align(astra::layout::Align::Center)
        .cross_align(astra::layout::Align::Center)
        .with([Label::new(empty).role(TextRole::Muted).into()]);
    Flex::row()
        .spacing(8.)
        .with([tools.rail(), Element::new(viewport).child(message)])
}

pub(crate) fn gallery() -> Element {
    let tools = Tools::new();
    let extent = signal(14.);
    let relief = signal(0.86);
    let ridges = signal(0.42);
    let roughness = signal(0.34);
    let seed = signal(18.);
    let water = signal(1230.);
    let interval = signal(100.);
    let panel = PropertyPanel::new()
        .section(
            "Terrain",
            [
                Property::slider("Extent (km)", extent, 4.0..=30.),
                Property::slider("Relief", relief, 0.0..=1.),
                Property::slider("Ridges", ridges, 0.0..=1.),
                Property::slider("Roughness", roughness, 0.0..=1.),
                Property::custom(move |off| {
                    Slider::new("Seed", seed, 0.0..=99.)
                        .precision(0)
                        .step(1.)
                        .disabled(off)
                        .into()
                }),
            ],
        )
        .section(
            "Surface",
            [
                Property::slider("Vertical scale", tools.height, 0.25..=2.),
                Property::slider("Sun angle (°)", tools.sun, 0.0..=360.),
                Property::slider("Water level (m)", water, 0.0..=1800.),
                Property::new("Contour lines", tools.contours),
                Property::slider("Interval (m)", interval, 20.0..=200.),
            ],
        )
        .section(
            "Camera",
            [
                Property::new("Auto rotate", tools.spinning),
                Property::custom(move |off| {
                    Button::new("Reset view", move || tools.reset())
                        .disabled(off)
                        .into()
                }),
            ],
        );
    let sidebar = Flex::column()
        .padding(Insets {
            right: 12.,
            ..Insets::ZERO
        })
        .spacing(12.)
        .with([
            panel.into(),
            Label::new("Drag to orbit · Shift-drag to pan")
                .role(TextRole::Muted)
                .into(),
            Label::new("Scroll to zoom · Home to reset")
                .role(TextRole::Muted)
                .into(),
        ]);
    let viewport = view(
        tools,
        move || {
            Some(Shape {
                extent: extent.get() as f32,
                relief: relief.get() as f32,
                ridges: ridges.get() as f32,
                roughness: roughness.get() as f32,
                seed: seed.get() as u32,
            })
        },
        move || water.get() as f32,
        move || interval.get() as f32,
    );
    Splitter::new(Axis::Horizontal, signal(320.))
        .minimum(185., 160.)
        .auto_hide()
        .with(ScrollArea::new().with(sidebar), viewport)
}

#[test]
fn orbit_pan_zoom_cancel_and_animation() {
    use astra::{
        Size,
        text::FontSystem,
        ui::{InputEvent, Ui},
    };
    use std::time::Duration;
    let tools = Tools::new();
    let terrain = Shape {
        extent: 12.,
        relief: 0.8,
        ridges: 0.45,
        roughness: 0.25,
        seed: 2,
    };
    let content = view(tools, move || Some(terrain), || 900., || 100.);
    let mut u = Ui::new(FontSystem::without_system_fonts(), content);
    u.set_size(Size::new(620., 410.));
    u.frame(Duration::ZERO);
    let node = u
        .semantics()
        .into_iter()
        .find(|n| n.label.as_deref() == Some("Terrain viewport"))
        .unwrap();
    let p = node.rect.center();
    let key = |k| InputEvent::Key {
        key: Key::Named(k),
        pressed: true,
        repeat: false,
        text: None,
    };
    let primary = |pressed| InputEvent::PointerButton {
        button: PointerButton::Primary,
        pressed,
    };
    u.handle_input(InputEvent::PointerMove(p));
    u.handle_input(primary(true));
    assert_eq!(u.focus(), Some(node.id));
    assert_eq!(u.pointer_capture(), Some(node.id));
    u.handle_input(InputEvent::PointerMove(Point::new(750., -200.)));
    assert_ne!(tools.camera.get().yaw, Camera::default().yaw);
    assert_eq!(tools.camera.get().pitch, 0.12);
    u.handle_input(key(NamedKey::Escape));
    u.handle_input(primary(false));
    assert_eq!(tools.camera.get(), Camera::default());
    u.handle_input(InputEvent::PointerMove(p + Vec2::new(20., 0.)));
    u.handle_input(InputEvent::Modifiers(astra::Modifiers {
        shift: true,
        ..Default::default()
    }));
    u.handle_input(primary(true));
    u.handle_input(InputEvent::PointerMove(p));
    assert!(tools.camera.get().pan.x < 0.);
    u.handle_input(InputEvent::WindowFocusLost);
    assert_eq!(tools.camera.get(), Camera::default());
    u.handle_input(InputEvent::Scroll(ScrollDelta::Pixels { x: 0., y: 10000. }));
    assert_eq!(tools.camera.get().zoom, 5.);
    u.handle_input(InputEvent::Scroll(ScrollDelta::Lines { x: 0., y: -120. }));
    assert_eq!(tools.camera.get().zoom, 0.35);
    u.handle_input(key(NamedKey::Home));
    u.handle_input(key(NamedKey::Space));
    for i in 1..=5 {
        u.frame(Duration::from_millis(100 * i));
        assert!(u.is_animating());
    }
    assert_ne!(tools.camera.get(), Camera::default());
    u.handle_input(key(NamedKey::Space));
    u.frame(Duration::from_millis(600));
    assert!(!u.is_animating());
    assert_eq!(u.frame(Duration::from_secs(1)).1.painted, 0);
}

#[test]
fn terrain_redraws_only_for_changed_scene_or_physical_size() {
    use astra::{
        Size,
        render::{GpuContext, Renderer, wgpu},
        style::Theme,
        text::FontSystem,
        ui::{InputEvent, Ui},
    };
    use std::time::Duration;
    let gpu = match GpuContext::new_headless() {
        Ok(gpu) => gpu,
        Err(e) => {
            assert!(
                std::env::var("ASTRA_REQUIRE_GPU").as_deref() != Ok("1"),
                "{e}"
            );
            eprintln!("skipping GPU tests: {e}");
            return;
        }
    };
    let mut renderer = Renderer::new(&gpu, wgpu::TextureFormat::Rgba8Unorm);
    let tools = Tools::new();
    let shape = signal(Some(Shape {
        extent: 14.,
        relief: 0.86,
        ridges: 0.42,
        roughness: 0.34,
        seed: 18,
    }));
    let content = view(tools, move || shape.get(), || 1230., || 100.);
    let mut u = Ui::with_theme(FontSystem::without_system_fonts(), Theme::dark(), content);
    u.set_size(Size::new(420., 300.));
    let mut draw = |u: &mut Ui, scale: u32, expected| {
        let (list, _) = u.frame(Duration::from_secs(1));
        let (image, stats) = renderer
            .render_to_image(
                &gpu,
                list,
                420 * scale,
                300 * scale,
                scale as f32,
                Color::BLACK,
            )
            .unwrap();
        assert_eq!(stats.layers_rendered, expected);
        image
    };
    let initial = draw(&mut u, 1, 1);
    assert!(
        initial
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[1] > 90 && p[2] > 100)
            .count()
            > 500
    );
    u.handle_input(InputEvent::PointerMove(Point::new(225., 140.)));
    let hover = draw(&mut u, 1, 0);
    assert_eq!(initial.pixel(225, 140), hover.pixel(225, 140));
    tools.camera.update(|c| c.orbit(0.8, 0.2));
    let rotated = draw(&mut u, 1, 1);
    assert!(initial.pixels != rotated.pixels);
    tools.contours.set(true);
    let contours = draw(&mut u, 1, 1);
    assert!(contours.pixels != rotated.pixels);
    u.set_theme(Theme::light());
    draw(&mut u, 1, 1);
    draw(&mut u, 2, 1);
    draw(&mut u, 2, 0);
    shape.set(None);
    let empty = draw(&mut u, 1, 1);
    assert_eq!(
        empty.pixel(100, 80),
        Theme::light().anchors.canvas.to_rgba8()
    );
    u.set_size(Size::ZERO);
    draw(&mut u, 1, 0);
}

#[test]
fn disabling_a_view_cancels_a_secondary_drag_without_committing() {
    use astra::{
        Size,
        text::FontSystem,
        ui::{InputEvent, Ui},
    };
    use std::time::Duration;
    let enabled = signal(true);
    let cancelled = signal(false);
    let view = Viewport::new("Preview", |_| (), |_, _| {})
        .enabled(move || enabled.get())
        .on_event(move |_, event| match event {
            Event::PointerDown { .. } => Propagation::Stop,
            Event::PointerUp { .. } => panic!("disabled view received a release"),
            Event::FocusOut => {
                cancelled.set(true);
                Propagation::Continue
            }
            _ => Propagation::Continue,
        });
    let mut ui = Ui::new(FontSystem::without_system_fonts(), Element::new(view));
    ui.set_size(Size::new(420., 300.));
    ui.frame(Duration::ZERO);
    let press = |pressed| InputEvent::PointerButton {
        button: PointerButton::Secondary,
        pressed,
    };
    ui.handle_input(InputEvent::PointerMove(Point::new(40., 40.)));
    ui.handle_input(press(true));
    assert!(ui.focus().is_some());
    assert_eq!(ui.focus(), ui.pointer_capture());
    enabled.set(false);
    ui.frame(Duration::from_millis(10));
    ui.frame(Duration::from_millis(20));
    assert!(cancelled.get());
    assert_eq!(ui.focus(), None);
    assert!(!ui.is_animating());
    ui.handle_input(press(false));
    ui.handle_input(press(true));
    assert_eq!(ui.pointer_capture(), None);
}
