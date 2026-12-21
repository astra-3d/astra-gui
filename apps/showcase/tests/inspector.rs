//! Inspector state snapshots, written beside the renderer's headless tests.
use astra::{
    Insets, Key, NamedKey, Point, PointerButton, Size, Vec2,
    reactive::signal,
    render::{GpuContext, Image, Renderer, wgpu},
    style::{EditorStyle, RangeBarStyle, Styles, Theme},
    text::FontSystem,
    ui::{InputEvent, Ui},
    widgets::{
        ArrayEditor, ColorPicker, Curve, CurveEditor, FilePathField, Flex, Gradient,
        GradientEditor, LinkedSliders, NumberField, PointEditor, Property, PropertyPanel, RangeBar,
        Slider, VectorEditor, XYPad,
    },
};
use std::{path::Path, time::Duration};

#[test]
fn inspector_states_render_in_both_palettes() {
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
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("astra-render-snapshots");
    std::fs::create_dir_all(&dir).unwrap();
    for (name, theme) in [("dark", Theme::dark()), ("light", Theme::light())] {
        let styles = Styles::new(theme.clone());
        let bar = RangeBarStyle::resolve(&styles, Default::default());
        for scale in [1, 2] {
            editor_states(&gpu, &mut renderer, &dir, &theme, name, scale);
            let gradient = signal(Gradient::default());
            let stop = signal(1usize);
            let content = Flex::column()
                .padding(Insets::uniform(12.))
                .spacing(6.)
                .with([
                    NumberField::new("Rotation", signal(-12.), -180.0..=180.).into(),
                    NumberField::new("Loading", signal(5.), 0.0..=10.)
                        .loading(true)
                        .into(),
                    Slider::new("Twist", signal(0.45), 0.0..=1.).into(),
                    LinkedSliders::new(signal(true), 0.0..=1.)
                        .with([("X", signal(0.6)), ("Y", signal(0.6))]),
                    RangeBar::new("Visible lines", signal((0.2, 0.8)), 0.0..=1.).into(),
                    RangeBar::new("Disabled", signal((0.3, 0.7)), 0.0..=1.)
                        .disabled(true)
                        .into(),
                    GradientEditor::new("Gradient", gradient)
                        .selection(stop)
                        .into(),
                    ColorPicker::for_stop("Hex", gradient, stop).into(),
                    CurveEditor::new("Radius", signal(Curve::default().smooth(true))).into(),
                ]);
            let mut u = Ui::with_theme(test_fonts(), theme.clone(), content);
            u.set_size(Size::new(340., 900.));
            u.frame(Duration::ZERO);
            let field = u.children(u.root())[0];
            let track = u.rect(u.children(u.root())[4]).unwrap();
            let ramp = u.rect(u.children(u.root())[6]).unwrap();
            let editor = EditorStyle::resolve(&styles, Default::default());
            let ramp_y = ramp.y() + editor.header + editor.ramp * 0.5;
            let y = track.max.y - bar.baseline;
            let center = Point::new(track.center().x, y);
            let mut last: Option<Vec<u8>> = None;
            for (i, state) in ["rest", "hover", "pressed", "editing"]
                .into_iter()
                .enumerate()
            {
                match state {
                    "hover" => u.handle_input(InputEvent::PointerMove(center)),
                    "pressed" => {
                        u.handle_input(InputEvent::PointerButton {
                            button: PointerButton::Primary,
                            pressed: true,
                        });
                        u.handle_input(InputEvent::PointerMove(Point::new(center.x + 25., y)));
                    }
                    "editing" => {
                        u.handle_input(InputEvent::PointerButton {
                            button: PointerButton::Primary,
                            pressed: false,
                        });
                        u.set_focus(Some(field));
                    }
                    _ => {}
                }
                u.frame(Duration::from_millis(250 * i as u64));
                let (list, _) = u.frame(Duration::from_millis(250 * i as u64 + 210));
                let (image, _) = renderer
                    .render_to_image(
                        &gpu,
                        list,
                        340 * scale,
                        900 * scale,
                        scale as f32,
                        theme.anchors.background,
                    )
                    .unwrap();
                let middle =
                    image.pixel((center.x * scale as f32) as u32, (y * scale as f32) as u32);
                assert!(
                    middle
                        .into_iter()
                        .zip(bar.accent.to_rgba8())
                        .all(|(a, b)| a.abs_diff(b) <= 3),
                    "{name} {state} {middle:?}"
                );
                let color = image.pixel(
                    (ramp.center().x * scale as f32) as u32,
                    (ramp_y * scale as f32) as u32,
                );
                assert!(
                    color
                        .into_iter()
                        .zip(gradient.get().sample(0.5).to_rgba8())
                        .all(|(a, b)| a.abs_diff(b) <= 3),
                    "{name} {state} ramp {color:?}"
                );
                // Compare just the changing control so a spinning loader cannot mask a regression.
                if let Some(pixels) = &last {
                    let rect = if state == "editing" {
                        u.rect(field).unwrap()
                    } else {
                        track
                    };
                    let row = |y: f32| (y * scale as f32) as usize * image.width as usize * 4;
                    let area = row(rect.y())..row(rect.max.y);
                    assert!(
                        pixels[area.clone()] != image.pixels[area],
                        "{name} {state} unchanged"
                    );
                }
                snapshot(&dir, &format!("inspector-{name}-{scale}x-{state}"), &image);
                last = Some(image.pixels);
            }
        }
    }
}

fn test_fonts() -> FontSystem {
    let mut fonts = FontSystem::without_system_fonts();
    fonts.register_font(include_bytes!("../../../assets/fonts/NotoSans-Regular.ttf").to_vec());
    fonts
}

fn snapshot(dir: &Path, name: &str, image: &Image) {
    let file = std::fs::File::create(dir.join(format!("{name}.png"))).unwrap();
    let mut encoder = png::Encoder::new(file, image.width, image.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&image.pixels)
        .unwrap();
}

fn editor_states(
    gpu: &GpuContext,
    renderer: &mut Renderer,
    dir: &Path,
    theme: &Theme,
    name: &str,
    scale: u32,
) {
    let disabled = signal(false);
    let path = signal(std::path::PathBuf::from("palettes/forest.txt"));
    for (control, item) in [
        (
            "path",
            PropertyPanel::new()
                .section(
                    "Source",
                    [Property::custom(move |off| {
                        FilePathField::new("Palette", path).disabled(off).into()
                    })],
                )
                .disabled(disabled)
                .into(),
        ),
        (
            "xy",
            XYPad::new("Center", signal(Point::new(0.3, 0.4)))
                .disabled(disabled)
                .into(),
        ),
        (
            "vector",
            VectorEditor::new("Drift", signal(Vec2::new(-0.4, 0.6)))
                .disabled(disabled)
                .into(),
        ),
        (
            "points",
            PointEditor::new(
                "Points",
                signal(vec![Point::new(0.25, 0.8), Point::new(0.7, 0.6)]),
            )
            .disabled(disabled)
            .into(),
        ),
        (
            "array",
            ArrayEditor::new("Mask", signal([[0.25; 12]; 5]))
                .disabled(disabled)
                .into(),
        ),
    ] {
        disabled.set(false);
        let content = Flex::column().padding(Insets::uniform(12.)).with([item]);
        let mut u = Ui::with_theme(test_fonts(), theme.clone(), content);
        u.set_size(Size::new(340., 166.));
        u.set_file_picker(|_| Some("palettes/ocean.txt".into()));
        let mut last = None;
        for (i, state) in ["rest", "hover", "pressed", "focused", "disabled"]
            .into_iter()
            .enumerate()
        {
            let button = |pressed| InputEvent::PointerButton {
                button: PointerButton::Primary,
                pressed,
            };
            match state {
                "hover" => {
                    let target = if control == "path" {
                        u.semantics()
                            .iter()
                            .find(|n| n.label.as_deref() == Some("Choose file"))
                            .unwrap()
                            .rect
                            .center()
                    } else {
                        Point::new(205., 90.)
                    };
                    u.handle_input(InputEvent::PointerMove(target));
                }
                "pressed" => u.handle_input(button(true)),
                "focused" => {
                    u.handle_input(button(false));
                    if control == "path" {
                        assert_eq!(path.get(), std::path::PathBuf::from("palettes/ocean.txt"));
                    }
                    u.handle_input(InputEvent::PointerLeave);
                    u.handle_input(InputEvent::Key {
                        key: Key::Named(NamedKey::ArrowRight),
                        pressed: true,
                        repeat: false,
                        text: None,
                    });
                }
                "disabled" => disabled.set(true),
                _ => {}
            }
            let t = Duration::from_millis(300 * i as u64);
            u.frame(t);
            let (list, _) = u.frame(t + Duration::from_millis(250));
            let (image, _) = renderer
                .render_to_image(
                    gpu,
                    list,
                    340 * scale,
                    166 * scale,
                    scale as f32,
                    theme.anchors.background,
                )
                .unwrap();
            let file = format!("inspector-{control}-{name}-{scale}x-{state}");
            assert!(last.as_ref() != Some(&image.pixels), "{file} unchanged");
            snapshot(dir, &file, &image);
            last = Some(image.pixels);
        }
    }
}
