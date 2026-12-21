//! cargo bench -p astra-nodegraph --bench navigation
//! Offscreen graph navigation, including display-list assembly and GPU completion.
//! No presentation, application previews or time spent building the initial index.
use astra_canvas::{Camera, Selection};
use astra_core::{Color, Point, Rect, Size};
use astra_nodegraph::{Graph, GraphEditor, Link, Node, Port, Socket};
use astra_reactive::signal;
use astra_render::{GpuContext, RenderTarget, Renderer, wgpu};
use astra_text::FontSystem;
use astra_ui::Ui;
use std::{
    rc::Rc,
    time::{Duration, Instant},
};

fn main() {
    let mut nodes = Vec::new();
    let mut links = Vec::new();
    for id in 0..5000 {
        let x = id % 100;
        let y = id / 100;
        nodes.push(Node {
            id,
            title: format!("Layer {id}"),
            category: "Mix".into(),
            rect: Rect::from_xywh(x as f32 * 208., y as f32 * 132., 132., 96.),
            inputs: vec![Port::new("Height"); 2],
            outputs: vec![Port::new("Height")],
            folded: false,
        });
        for (port, node) in [
            if x == 0 { id + 1 } else { id - 1 },
            if y == 0 { id + 100 } else { id - 100 },
        ]
        .into_iter()
        .enumerate()
        {
            links.push(Link {
                from: Socket { node, port: 0 },
                to: Socket { node: id, port },
            });
        }
    }
    let graph = signal(Rc::new(Graph::new(nodes, links).unwrap()));
    let camera = signal(None);
    let editor = GraphEditor::new(
        graph,
        camera,
        signal(Selection::new()),
        |_, _, _| {},
        |_| {},
    );
    let mut fonts = FontSystem::without_system_fonts();
    fonts.register_font(
        std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/fonts/NotoSans-Regular.ttf"
        ))
        .unwrap(),
    );
    let mut ui = Ui::new(fonts, editor);
    let (width, height) = (1440, 860);
    ui.set_size(Size::new(width as f32, height as f32));
    let gpu = GpuContext::new_headless().expect("GPU for offscreen benchmark");
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Graph navigation"),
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
    println!(
        "{} · {width}×{height} · 5000 nodes / 10000 links",
        gpu.adapter_summary()
    );
    for (name, zoom) in [("pan", 1.), ("zoom", 0.), ("overview", 0.15)] {
        let mut times = vec![];
        let mut recording = vec![];
        for i in 0..110 {
            let z = if zoom == 0. {
                0.15 + 1.85 * (i as f32 * 0.047).sin().abs()
            } else {
                zoom
            };
            let start = Instant::now();
            camera.set(Some(Camera::new(
                Point::new(8500. + i as f32 * 12., 3300.),
                z,
            )));
            let (list, _) = ui.frame(Duration::from_millis(i * 16));
            let cpu = start.elapsed();
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            let stats = renderer.render(&gpu, &mut encoder, target, list, 1., Color::BLACK);
            assert_eq!(stats.draw_calls, 1);
            gpu.queue.submit([encoder.finish()]);
            gpu.device
                .poll(wgpu::PollType::wait_indefinitely())
                .unwrap();
            if i >= 10 {
                times.push(start.elapsed());
                recording.push(cpu);
            }
        }
        times.sort_unstable();
        recording.sort_unstable();
        println!(
            "{name}: UI median {:.2?}, total median {:.2?}, p95 {:.2?}",
            recording[50], times[50], times[94]
        );
    }
}
