//! Text throughput: font loading, layout, and drawing glyphs with a cold and a warm cache.
//!
//! Run with `cargo bench -p astra-render --bench text`. Like `shapes`, it prints medians
//! of wall-clock times from a release build, with no benchmarking framework.
//!
//! Stages:
//! - fonts: building a font system, with and without scanning the installed fonts.
//! - layout: shaping and laying out short interface labels.
//! - first frame: drawing text whose glyphs are not cached yet (rasterisation and upload).
//! - warm frame: drawing the same text again, every glyph cached.

use std::sync::Arc;
use std::time::{Duration, Instant};

use astra_core::{Color, FontFamily, Point, TextStyle};
use astra_render::{DisplayList, GpuContext, RenderTarget, Renderer, wgpu};
use astra_text::{FontSystem, LayoutOptions, TextLayout};

const WIDTH: u32 = 2560;
const HEIGHT: u32 = 1600;
const SCALE: f32 = 2.0;
const RUNS: usize = 30;

const LABELS: &[&str] = &[
    "Erosion Strength",
    "Slope Threshold",
    "Water Saturation Threshold",
    "Influence Power",
    "Prefilter Radius",
    "Deposition Radius",
    "Sediment Amount Scale",
    "Smoothing Radius",
];

fn bundled_fonts() -> FontSystem {
    let mut fonts = FontSystem::without_system_fonts();
    for file in ["NotoSans-Regular.ttf", "NotoSans-Bold.ttf"] {
        let path = format!("{}/../../assets/fonts/{file}", env!("CARGO_MANIFEST_DIR"));
        fonts.register_font(std::fs::read(path).expect("bundled font"));
    }
    fonts
}

fn main() {
    // Fonts.
    let t = Instant::now();
    let system = FontSystem::new();
    let system_time = t.elapsed();
    drop(system);
    let t = Instant::now();
    let mut fonts = bundled_fonts();
    let bundled_time = t.elapsed();
    println!("fonts");
    println!("  system scan          {:>8.1} ms", ms(system_time));
    println!("  two bundled fonts    {:>8.1} ms", ms(bundled_time));
    println!();

    // Layout.
    let style = TextStyle::new(FontFamily::named("Noto Sans"), 12.0);
    let texts: Vec<String> = (0..1000)
        .map(|i| format!("{} {i}", LABELS[i % LABELS.len()]))
        .collect();
    let mut layouts: Vec<Arc<TextLayout>> = Vec::new();
    let mut samples = Vec::new();
    for _ in 0..RUNS {
        let t = Instant::now();
        layouts = texts
            .iter()
            .map(|s| Arc::new(fonts.layout(s, &style, LayoutOptions::default())))
            .collect();
        samples.push(t.elapsed());
    }
    let glyphs: usize = layouts.iter().map(|l| l.glyph_count()).sum();
    println!("layout: 1000 labels, {glyphs} glyphs");
    report("per 1000", &mut samples);
    println!();

    // Drawing.
    let gpu = match GpuContext::new_headless() {
        Ok(gpu) => gpu,
        Err(e) => {
            eprintln!("skipping the drawing stages: {e}");
            return;
        }
    };
    println!("adapter: {}", gpu.adapter_summary());
    println!("target:  {WIDTH}x{HEIGHT} physical px at scale {SCALE}");
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("bench target"),
        size: wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let target = RenderTarget {
        view: &view,
        width: WIDTH,
        height: HEIGHT,
    };

    // Every label on screen, in overlapping columns: denser than any real panel.
    let mut list = DisplayList::new();
    let rows = (HEIGHT as f32 / SCALE / 16.0) as usize;
    let columns = layouts.len().div_ceil(rows);
    let pitch = (WIDTH as f32 / SCALE - 200.0) / columns as f32;
    for (i, layout) in layouts.iter().enumerate() {
        let col = (i / rows) as f32;
        let row = (i % rows) as f32;
        list.text(Point::new(col * pitch, row * 16.0), layout, Color::WHITE);
    }

    let draw = |renderer: &mut Renderer| {
        let t = Instant::now();
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let stats = renderer.render(&gpu, &mut encoder, target, &list, SCALE, Color::BLACK);
        let encode = t.elapsed();
        gpu.queue.submit([encoder.finish()]);
        gpu.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("GPU finished");
        (encode, t.elapsed(), stats)
    };

    let mut cold_encode = Vec::new();
    let mut cold_total = Vec::new();
    let mut warm_encode = Vec::new();
    let mut warm_total = Vec::new();
    let mut stats = None;
    for _ in 0..RUNS / 3 {
        let mut renderer = Renderer::new(&gpu, wgpu::TextureFormat::Rgba8Unorm);
        let (encode, total, first) = draw(&mut renderer);
        cold_encode.push(encode);
        cold_total.push(total);
        for _ in 0..3 {
            let (encode, total, warm) = draw(&mut renderer);
            warm_encode.push(encode);
            warm_total.push(total);
            stats = Some((first, warm));
        }
    }
    let (first, warm) = stats.expect("ran");
    println!(
        "draw: {} glyphs visible, {} rasterised in the first frame, {} draw call",
        warm.glyphs, first.glyphs_rasterized, warm.draw_calls
    );
    report("first frame CPU", &mut cold_encode);
    report("first frame total", &mut cold_total);
    report("warm frame CPU", &mut warm_encode);
    report("warm frame total", &mut warm_total);
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1e3
}

fn report(stage: &str, samples: &mut [Duration]) {
    samples.sort();
    println!(
        "  {stage:<19}  median {:>8.3} ms   min {:>8.3} ms",
        ms(samples[samples.len() / 2]),
        ms(samples[0])
    );
}
