//! Renderer throughput: recording, preparing and drawing many shapes.
//!
//! Run with `cargo bench -p astra-render --bench shapes`. Prints the median and minimum of
//! repeated runs for each stage, plus the adapter, so results can be compared across
//! machines. Uses no benchmarking framework, to keep the dependency list short; the
//! numbers are wall-clock times of release builds.
//!
//! Stages:
//! - record: building the display list.
//! - encode: `Renderer::render`, which prepares instances (scale, snap, clip, cull),
//!   uploads them and records the draw. This is the per-frame CPU cost of the renderer.
//! - gpu: submitting and waiting for the GPU to finish drawing.

use std::time::{Duration, Instant};

use astra_core::{Color, Rect, Vec2};
use astra_render::{Border, BoxShadow, DisplayList, GpuContext, RenderTarget, Renderer, wgpu};

const WIDTH: u32 = 2560;
const HEIGHT: u32 = 1600;
const SCALE: f32 = 2.0;
const WARMUP: usize = 5;
const RUNS: usize = 40;

fn main() {
    let gpu = match GpuContext::new_headless() {
        Ok(gpu) => gpu,
        Err(e) => {
            eprintln!("skipping: {e}");
            return;
        }
    };
    println!("adapter: {}", gpu.adapter_summary());
    println!("target:  {WIDTH}x{HEIGHT} physical px at scale {SCALE}");
    println!();

    let mut renderer = Renderer::new(&gpu, wgpu::TextureFormat::Rgba8Unorm);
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

    for &(cards, shadow_layers) in &[(1_000, 1), (10_000, 1), (10_000, 4)] {
        let mut list = DisplayList::with_capacity(cards * (shadow_layers + 1));
        let mut record = Vec::with_capacity(RUNS);
        let mut encode = Vec::with_capacity(RUNS);
        let mut gpu_time = Vec::with_capacity(RUNS);
        let mut instances = 0;

        for i in 0..WARMUP + RUNS {
            let t0 = Instant::now();
            list.clear();
            build_cards(&mut list, cards, shadow_layers);
            let t1 = Instant::now();

            let mut encoder = gpu
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            let stats = renderer.render(
                &gpu,
                &mut encoder,
                target,
                &list,
                SCALE,
                Color::from_hex(0x191919),
            );
            let t2 = Instant::now();

            gpu.queue.submit([encoder.finish()]);
            gpu.device
                .poll(wgpu::PollType::wait_indefinitely())
                .expect("GPU finished");
            let t3 = Instant::now();

            instances = stats.instances;
            if i >= WARMUP {
                record.push(t1 - t0);
                encode.push(t2 - t1);
                gpu_time.push(t3 - t2);
            }
        }

        println!(
            "{cards} cards, {shadow_layers} shadow layer(s): {instances} instances, 1 draw call"
        );
        report("record", &mut record);
        report("encode", &mut encode);
        report("gpu", &mut gpu_time);
        println!();
    }
}

/// A grid of cards: shadow layers, a filled rounded body with a border, as in a node graph.
fn build_cards(list: &mut DisplayList, cards: usize, shadow_layers: usize) {
    let columns = 100;
    let logical_w = WIDTH as f32 / SCALE;
    let pitch_x = logical_w / columns as f32;
    for i in 0..cards {
        let col = (i % columns) as f32;
        let row = (i / columns) as f32;
        let rect = Rect::from_xywh(col * pitch_x + 1.0, row * 8.0 + 1.0, pitch_x - 3.0, 6.0);
        for layer in 0..shadow_layers {
            let l = layer as f32;
            list.box_shadow(
                rect,
                2.0,
                BoxShadow {
                    offset: Vec2::new(0.0, 1.0 + l),
                    blur: 2.0 + 2.0 * l,
                    spread: l,
                    color: Color::BLACK.with_alpha(0.1),
                },
            );
        }
        list.rounded_rect(
            rect,
            2.0,
            Color::from_hex(0x2B2B2B),
            Some(Border::new(0.5, Color::from_hex(0x5B5B5B))),
        );
    }
}

fn report(stage: &str, samples: &mut [Duration]) {
    samples.sort();
    let median = samples[samples.len() / 2];
    let min = samples[0];
    println!(
        "  {stage:<7} median {:>8.3} ms   min {:>8.3} ms",
        median.as_secs_f64() * 1e3,
        min.as_secs_f64() * 1e3
    );
}
