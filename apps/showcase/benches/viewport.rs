//! Run with cargo bench -p showcase --bench viewport.
#[path = "../src/relief.rs"]
mod relief;
// Only the elevation sampler is used in this view.
#[allow(dead_code)]
#[path = "../src/terrain.rs"]
mod terrain;

use astra::{
    Color, PointerButton, Size, Vec2,
    render::{GpuContext, RenderTarget, Renderer, wgpu},
    text::FontSystem,
    ui::{InputEvent, Ui},
};
use std::time::{Duration, Instant};

fn main() {
    let gpu = GpuContext::new_headless().expect("GPU for offscreen benchmark");
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let (width, height) = (1440, 860);
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("3D View"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = texture.create_view(&Default::default());
    let target = RenderTarget {
        width,
        height,
        view: &view,
    };
    let mut renderer = Renderer::new(&gpu, format);
    let mut ui = Ui::new(FontSystem::new(), relief::gallery());
    ui.set_size(Size::new(width as f32, height as f32));
    ui.frame(Duration::ZERO);
    let center = ui
        .semantics()
        .into_iter()
        .find(|node| node.label.as_deref() == Some("Terrain viewport"))
        .expect("3D View")
        .rect
        .center();
    println!("{} · {width}×{height} · 3D View", gpu.adapter_summary());
    let mut now = Duration::ZERO;
    for orbit in [false, true] {
        if orbit {
            ui.handle_input(InputEvent::PointerMove(center));
            ui.handle_input(InputEvent::PointerButton {
                button: PointerButton::Primary,
                pressed: true,
            });
            assert!(ui.pointer_capture().is_some());
        }
        let mut totals = Vec::new();
        let mut recording = Vec::new();
        for i in 0..110 {
            now += Duration::from_millis(16);
            let start = Instant::now();
            if orbit {
                ui.handle_input(InputEvent::PointerMove(
                    center + Vec2::new(i as f32 * 5., 0.),
                ));
            }
            let (list, _) = ui.frame(now);
            let cpu = start.elapsed();
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            let stats = renderer.render(&gpu, &mut encoder, target, list, 1., Color::BLACK);
            gpu.queue.submit([encoder.finish()]);
            gpu.device
                .poll(wgpu::PollType::wait_indefinitely())
                .unwrap();
            if i >= 10 {
                totals.push(start.elapsed());
                recording.push(cpu);
                assert_eq!(stats.layers_rendered, usize::from(orbit));
            }
        }
        totals.sort_unstable();
        recording.sort_unstable();
        let mode = if orbit { "orbit" } else { "cached composite" };
        println!(
            "{mode}: UI p95 {:.2?}, total median {:.2?}, p95 {:.2?}",
            recording[94], totals[49], totals[94]
        );
    }
}
