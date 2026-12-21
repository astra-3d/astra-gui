//! The Astra showcase.
//!
//! Four views. The chat demo streams local replies. The studio, a small terrain tool in Astra's own look, whose inspector
//! reshapes the map as it is used. The gallery, every standard widget in its states. And
//! the replica, a working copy of Hesiod's window built from Astra's widgets in the
//! reference look, described in `docs/hesiod-gui-reference.md`.
//!
//! ```text
//! showcase                                   open a window
//! showcase --frames N                        open a window, exit after N frames
//! showcase --idle SECONDS                    open a window, leave it alone, then exit and
//!                                            report how many frames were drawn
//! showcase --screenshot out.png [--size 1918x1031] [--scale 1] [--click X,Y]... [--hover X,Y]
//!                                            render offscreen to a PNG, no window; each
//!                                            --click first clicks at a logical point,
//!                                            then --hover moves the pointer once
//!
//! --chat                                     show the chat demo instead
//! --gallery                                  show the widget gallery instead
//! --replica                                  show the Hesiod replica instead
//! --light                                    use the light theme (the replica is always dark)
//! ```
//!
//! `ASTRA_UI_SCALE` sets the interface scale of the window, for example `1.25`.

mod chat;
mod gallery;
mod relief;
mod replica;
mod studio;
mod terrain;

use std::path::PathBuf;
use std::process::ExitCode;

use astra::app::{AppOptions, WindowOptions};
use astra::render::{GpuContext, Renderer, wgpu};
use astra::style::{Theme, UiScale};
use astra::text::FontSystem;
use astra::ui::{InputEvent, Ui};
use astra::{Color, FontFamily, Point, PointerButton, Size};

/// Hesiod's interface font, bundled so the replica looks the same on every machine.
const FONTS: [&[u8]; 2] = [
    include_bytes!("../../../assets/fonts/NotoSans-Regular.ttf"),
    include_bytes!("../../../assets/fonts/NotoSans-Bold.ttf"),
];

/// What the window shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View {
    Studio,
    Chat,
    Gallery,
    Replica,
}

impl View {
    /// The selected view's palette and typography.
    fn theme(self, light: bool) -> Theme {
        match (self, light) {
            // The captures it is measured against are all dark.
            (View::Replica, _) => {
                Theme::reference_dark().with_font_family(FontFamily::named("Noto Sans"))
            }
            (View::Chat, _) => chat::theme(light),
            (_, false) => Theme::dark(),
            (_, true) => Theme::light(),
        }
    }

    fn fonts(self) -> FontSystem {
        match self {
            View::Replica => bundled_fonts(),
            View::Chat => {
                let mut fonts = FontSystem::new();
                chat::register_font(&mut fonts);
                fonts
            }
            View::Studio | View::Gallery => FontSystem::new(),
        }
    }

    /// The reference was captured on Linux, where Qt hints text; hinted glyphs match its
    /// cap heights and stems exactly (measured with `tools/parity`).
    fn hinting(self) -> bool {
        self == View::Replica
    }

    /// `patient` waits for slow content instead of filling it in later.
    fn root(self, light: bool, patient: bool) -> astra::ui::Element {
        match self {
            View::Studio => studio::root(&self.theme(light)),
            View::Chat => chat::root(),
            View::Gallery => gallery::root(light),
            View::Replica => replica::root(patient),
        }
    }

    /// The clear colour behind the interface.
    fn background(self, light: bool) -> Color {
        let anchors = self.theme(light).anchors;
        if self == View::Replica {
            anchors.surface
        } else {
            anchors.background
        }
    }
}

/// Only the bundled fonts, so the replica does not depend on what is installed.
fn bundled_fonts() -> FontSystem {
    let mut fonts = FontSystem::without_system_fonts();
    for data in FONTS {
        fonts.register_font(data.to_vec());
    }
    fonts
}

struct Args {
    screenshot: Option<PathBuf>,
    size: (u32, u32),
    scale: f32,
    frames: Option<u64>,
    idle: Option<f64>,
    clicks: Vec<Point>,
    hover: Option<Point>,
    view: View,
    light: bool,
    window_buttons: bool,
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args {
        screenshot: None,
        size: (1918, 1031),
        scale: 1.0,
        frames: None,
        idle: None,
        clicks: Vec::new(),
        hover: None,
        view: View::Studio,
        light: false,
        window_buttons: false,
    };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut value = || it.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--screenshot" => args.screenshot = Some(PathBuf::from(value()?)),
            "--size" => {
                let v = value()?;
                let (w, h) = v
                    .split_once('x')
                    .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
                    .ok_or_else(|| format!("--size expects WIDTHxHEIGHT, got {v}"))?;
                args.size = (w, h);
            }
            "--scale" => {
                let v = value()?;
                args.scale = v
                    .parse()
                    .map_err(|_| format!("--scale expects a number, got {v}"))?;
            }
            "--frames" => {
                let v = value()?;
                args.frames = Some(
                    v.parse()
                        .map_err(|_| format!("--frames expects a count, got {v}"))?,
                );
            }
            "--idle" => {
                let v = value()?;
                let secs: f64 = v
                    .parse()
                    .map_err(|_| format!("--idle expects seconds, got {v}"))?;
                if !(secs.is_finite() && secs > 0.0) {
                    return Err(format!(
                        "--idle expects a positive number of seconds, got {v}"
                    ));
                }
                args.idle = Some(secs);
            }
            "--click" | "--hover" => {
                let v = value()?;
                let point = v
                    .split_once(',')
                    .and_then(|(x, y)| Some(Point::new(x.parse().ok()?, y.parse().ok()?)))
                    .ok_or_else(|| format!("{arg} expects X,Y, got {v}"))?;
                if arg == "--hover" {
                    args.hover = Some(point)
                } else {
                    args.clicks.push(point)
                }
            }
            "--chat" => args.view = View::Chat,
            "--gallery" => args.view = View::Gallery,
            "--replica" => args.view = View::Replica,
            "--light" => args.light = true,
            "--window-buttons" => args.window_buttons = true,
            "--help" | "-h" => {
                return Err("usage: showcase [--frames N | --idle SECONDS] \
                            [--screenshot PATH [--size WxH] [--scale S] [--click X,Y]... [--hover X,Y] \
                            [--window-buttons]] \
                            [--chat | --gallery | --replica] [--light]"
                    .into());
            }
            other => return Err(format!("unknown argument {other}")),
        }
    }
    Ok(args)
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(args) => args,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };
    let result = match &args.screenshot {
        Some(path) => screenshot(&args, path),
        None => windowed(&args),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("showcase: {message}");
            ExitCode::FAILURE
        }
    }
}

fn windowed(args: &Args) -> Result<(), String> {
    let (frames, idle, view, light) = (args.frames, args.idle, args.view, args.light);
    let ui_scale = match std::env::var("ASTRA_UI_SCALE") {
        Ok(v) => {
            let parsed = v.parse::<f32>().unwrap_or(f32::NAN);
            let sanitized = UiScale::sanitize(parsed);
            if sanitized.corrected {
                eprintln!(
                    "ASTRA_UI_SCALE={v} is not in {}..={}; using {}",
                    UiScale::MIN,
                    UiScale::MAX,
                    sanitized.scale.get()
                );
            }
            sanitized.scale
        }
        Err(_) => UiScale::DEFAULT,
    };
    let options = AppOptions {
        window: WindowOptions {
            title: format!("Astra showcase {}", astra::VERSION),
            size: Size::new(1440.0, 860.0),
            min_size: Some(Size::new(800.0, 500.0)),
            resizable: true,
            custom_title_bar: matches!(view, View::Studio | View::Chat | View::Gallery),
        },
        ui_scale,
        background: view.background(light),
        text_hinting: view.hinting(),
        exit_after_frames: frames,
        exit_after: idle.map(std::time::Duration::from_secs_f64),
        theme: view.theme(light),
    };
    let report = astra::run_ui(
        options,
        move || view.fonts(),
        move || view.root(light, false),
    )
    .map_err(|e| e.to_string())?;
    println!("adapter: {}", report.adapter);
    println!(
        "frames presented: {}, input events: {}",
        report.frames, report.inputs
    );
    if idle.is_some()
        && let (Some(first), Some(last)) = (report.first_present, report.last_present)
    {
        println!("first presentation {first:.2?}, last presentation {last:.2?} after startup");
        for (step, at) in &report.startup {
            println!("  {:>7.1} ms  {step}", at.as_secs_f64() * 1000.);
        }
    }
    Ok(())
}

fn screenshot(args: &Args, path: &PathBuf) -> Result<(), String> {
    let ((width, height), scale, clicks) = (args.size, args.scale, &args.clicks);
    let gpu = GpuContext::new_headless().map_err(|e| e.to_string())?;
    let mut renderer = Renderer::new(&gpu, wgpu::TextureFormat::Rgba8Unorm);
    renderer.set_text_hinting(args.view.hinting());
    let mut ui = Ui::with_theme(
        args.view.fonts(),
        args.view.theme(args.light),
        args.view.root(args.light, true),
    );
    ui.set_size(Size::new(width as f32 / scale, height as f32 / scale));
    // The title bar as it is on Windows and Linux, which leave the buttons to it.
    ui.set_window_chrome(astra::WindowChrome {
        draws_buttons: args.window_buttons,
        ..Default::default()
    });
    ui.frame(std::time::Duration::ZERO);
    let mut click_frame = None;
    for &position in clicks {
        ui.handle_input(InputEvent::PointerMove(position));
        for pressed in [true, false] {
            ui.handle_input(InputEvent::PointerButton {
                button: PointerButton::Primary,
                pressed,
            });
        }
        let start = std::time::Instant::now();
        ui.frame(std::time::Duration::ZERO);
        click_frame = Some(start.elapsed().as_secs_f64());
    }
    if let Some(point) = args.hover {
        ui.handle_input(InputEvent::PointerMove(point));
        ui.frame(std::time::Duration::ZERO);
    }
    // Late enough for transitions to end, too early for tooltips or a blinking caret.
    let (list, _) = ui.frame(std::time::Duration::from_millis(450));
    if let Some(took) = click_frame {
        println!("frame after the last click: {:.2} ms", took * 1e3);
    }
    let (image, stats) = renderer
        .render_to_image(
            &gpu,
            list,
            width,
            height,
            scale,
            args.view.background(args.light),
        )
        .map_err(|e| e.to_string())?;

    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), image.width, image.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut w| w.write_image_data(&image.pixels))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    println!(
        "wrote {} ({}x{}, {} shapes and glyphs, {} draw call) on {}",
        path.display(),
        image.width,
        image.height,
        stats.instances,
        stats.draw_calls,
        gpu.adapter_summary()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use astra::ui::Role;
    use astra::{AccessAction, AccessRequest};

    fn check(ui: &Ui, view: View, page: &str, unnamed: &mut Vec<String>) {
        let tree = ui.access_tree();
        assert!(tree.nodes.len() > 20, "{view:?}: {}", tree.nodes.len());
        let mut ids: Vec<u64> = tree.nodes.iter().map(|n| n.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), tree.nodes.len(), "{view:?} {page}");
        for n in &tree.nodes {
            // A tab strip is known by its open tab.
            let control = n.focusable && n.role != Role::TabList
                || matches!(n.role, Role::Button | Role::MenuItem);
            if control && n.label.is_none() {
                unnamed.push(format!("{view:?} {page}: {:?} {:?}", n.role, n.value));
            }
        }
    }

    /// Every control of every view has a name for assistive technology and is listed once.
    #[test]
    fn every_control_has_a_name() {
        let mut unnamed = Vec::new();
        for view in [View::Studio, View::Chat, View::Gallery, View::Replica] {
            let mut ui = Ui::with_theme(view.fonts(), view.theme(false), view.root(false, true));
            ui.set_size(Size::new(1440.0, 860.0));
            ui.frame(std::time::Duration::ZERO);
            check(&ui, view, "", &mut unnamed);
            // Every page behind a tab too.
            let tabs = ui.access_tree().nodes;
            for tab in tabs.iter().filter(|n| n.role == Role::Tab) {
                assert!(ui.access(AccessRequest {
                    target: tab.id,
                    action: AccessAction::Press,
                }));
                ui.frame(std::time::Duration::from_secs(1));
                let page = tab.label.as_deref().unwrap_or_default();
                check(&ui, view, page, &mut unnamed);
            }
        }
        assert!(unnamed.is_empty(), "{unnamed:#?}");
    }
}
