//! Exercise the actual gallery tree. Time input dispatch and UI frames only.
//! Run with cargo bench -p showcase --bench shell.
#[path = "../src/gallery.rs"]
mod gallery;
#[path = "../src/relief.rs"]
mod relief;
// Clippy and tests build this file too, with the modules' own tests left out.
#[allow(dead_code, unused_imports)]
#[path = "../src/studio.rs"]
mod studio;
#[allow(dead_code, unused_imports)]
#[path = "../src/terrain.rs"]
mod terrain;

use astra::{
    Key, NamedKey, Point, PointerButton, Size,
    text::FontSystem,
    ui::{InputEvent, Ui},
};
use std::time::{Duration, Instant};

const SAMPLES: usize = 100;

fn center(ui: &Ui, label: &str) -> Point {
    ui.semantics()
        .into_iter()
        .find(|n| n.label.as_deref() == Some(label) && !n.rect.is_empty())
        .unwrap_or_else(|| panic!("missing visible control {label}"))
        .rect
        .center()
}

fn button(ui: &mut Ui, pressed: bool) {
    ui.handle_input(InputEvent::PointerButton {
        button: PointerButton::Primary,
        pressed,
    });
}

fn click(ui: &mut Ui, at: Point) {
    ui.handle_input(InputEvent::PointerMove(at));
    button(ui, true);
    button(ui, false);
}

fn sample(
    ui: &mut Ui,
    time: &mut Duration,
    name: &str,
    input: impl Fn(&mut Ui, usize),
    reset: impl Fn(&mut Ui, Duration),
) {
    let mut times = Vec::with_capacity(SAMPLES);
    for i in 0..SAMPLES {
        *time += Duration::from_millis(9);
        ui.set_time(*time);
        let start = Instant::now();
        input(ui, i);
        ui.frame(*time);
        times.push(start.elapsed());
        reset(ui, *time);
    }
    times.sort_unstable();
    // The fastest is the one the rest of the machine disturbed least.
    println!(
        "{name:<24} best {:>8.3} ms   median {:>8.3} ms   p95 {:>8.3} ms",
        times[0].as_secs_f64() * 1000.,
        times[SAMPLES / 2].as_secs_f64() * 1000.,
        times[SAMPLES * 95 / 100 - 1].as_secs_f64() * 1000.
    );
}

fn main() {
    let mut ui = Ui::new(FontSystem::new(), gallery::root(false));
    ui.set_size(Size::new(1440., 860.));
    ui.frame(Duration::ZERO);
    let docs = center(&ui, "Documents & shell");
    let controls = center(&ui, "Controls");
    click(&mut ui, docs);
    ui.frame(Duration::ZERO);
    let grip = center(&ui, "Resize panes");
    let menu = center(&ui, "Document");
    let settings = center(&ui, "Settings");
    let mut time = Duration::from_secs(1);
    ui.frame(time);
    ui.frame(time);
    assert!(!ui.needs_frame());
    assert!(ui.next_timer().is_none());
    sample(&mut ui, &mut time, "Idle", |_, _| {}, |_, _| {});
    sample(
        &mut ui,
        &mut time,
        "Switch tab",
        |ui, i| click(ui, if i % 2 == 0 { controls } else { docs }),
        |_, _| {},
    );
    ui.handle_input(InputEvent::PointerMove(grip));
    button(&mut ui, true);
    assert!(ui.pointer_capture().is_some());
    sample(
        &mut ui,
        &mut time,
        "Drag splitter",
        |ui, i| {
            ui.handle_input(InputEvent::PointerMove(Point::new(
                grip.x - (i % 40) as f32,
                grip.y,
            )))
        },
        |_, _| {},
    );
    button(&mut ui, false);
    for (label, at) in [("Open menu", menu), ("Open settings", settings)] {
        sample(
            &mut ui,
            &mut time,
            label,
            |ui, _| click(ui, at),
            |ui, now| {
                assert_eq!(ui.layers().len(), 1);
                ui.handle_input(InputEvent::Key {
                    key: Key::Named(NamedKey::Escape),
                    pressed: true,
                    repeat: false,
                    text: None,
                });
                ui.frame(now);
                assert!(ui.layers().is_empty());
            },
        );
    }
    sample(
        &mut ui,
        &mut time,
        "Resize window",
        |ui, i| ui.set_size(Size::new(1440. - (i % 30) as f32, 860. - (i % 20) as f32)),
        |_, _| {},
    );

    // The studio, whose map changes its width with every frame of a sliding drawer.
    let theme = astra::style::Theme::default();
    let root = studio::root(&theme);
    let mut ui = Ui::with_theme(FontSystem::new(), theme, root);
    ui.set_size(Size::new(1440., 860.));
    ui.frame(time);
    let toggle = center(&ui, "Sidebar");
    let slide = |ui: &mut Ui, i: usize| {
        if i.is_multiple_of(20) {
            click(ui, toggle);
        }
    };
    sample(&mut ui, &mut time, "Slide studio drawer", slide, |_, _| {});
}
