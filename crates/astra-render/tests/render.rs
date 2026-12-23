//! Headless GPU tests: render display lists offscreen and check pixels.
//!
//! Each test renders on a real adapter, falling back to a software one. When no adapter
//! exists at all the tests skip with a message, unless `ASTRA_REQUIRE_GPU=1` is set, in
//! which case they fail. CI sets it where a software adapter is installed.
//!
//! Every rendered image is also written as a PNG under Cargo's per-target temporary
//! directory (`target/tmp/astra-render-snapshots/`), so a change in appearance can be
//! inspected by eye.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use astra_core::{Color, CornerRadii, Rect, Vec2};
use astra_render::{
    Border, BoxShadow, DisplayList, GpuContext, GpuLayer, Image, RenderTarget, Renderer, wgpu,
};

const BG: Color = Color::from_hex(0x191919);
const FILL: Color = Color::from_hex(0x5E81AC);
const BORDER: Color = Color::from_hex(0xF4F4F5);

struct Gpu {
    context: GpuContext,
    renderer: Renderer,
}

/// One context for the whole test binary; tests take turns using it.
fn gpu() -> Option<&'static Mutex<Gpu>> {
    static GPU: OnceLock<Option<Mutex<Gpu>>> = OnceLock::new();
    GPU.get_or_init(|| match GpuContext::new_headless() {
        Ok(context) => {
            eprintln!("rendering on {}", context.adapter_summary());
            let renderer = Renderer::new(&context, wgpu::TextureFormat::Rgba8Unorm);
            Some(Mutex::new(Gpu { context, renderer }))
        }
        Err(e) => {
            assert!(
                std::env::var("ASTRA_REQUIRE_GPU").as_deref() != Ok("1"),
                "ASTRA_REQUIRE_GPU=1 but no adapter is available: {e}"
            );
            eprintln!("skipping GPU tests: {e}");
            None
        }
    })
    .as_ref()
}

fn render(name: &str, list: &DisplayList, width: u32, height: u32, scale: f32) -> Option<Image> {
    let gpu = gpu()?;
    let mut gpu = gpu.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let Gpu { context, renderer } = &mut *gpu;
    let (image, _) = renderer
        .render_to_image(context, list, width, height, scale, BG)
        .expect("offscreen render");
    save_png(name, &image);
    Some(image)
}

fn save_png(name: &str, image: &Image) {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("astra-render-snapshots");
    std::fs::create_dir_all(&dir).expect("snapshot directory");
    let file = std::fs::File::create(dir.join(format!("{name}.png"))).expect("snapshot file");
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), image.width, image.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("png header");
    writer.write_image_data(&image.pixels).expect("png data");
}

#[track_caller]
fn assert_close(actual: [u8; 4], expected: Color, tolerance: u8, what: &str) {
    let expected = expected.to_rgba8();
    let ok = actual
        .iter()
        .zip(expected)
        .all(|(a, e)| a.abs_diff(e) <= tolerance);
    assert!(
        ok,
        "{what}: got {actual:?}, expected {expected:?} ± {tolerance}"
    );
}

fn luminance(px: [u8; 4]) -> u32 {
    u32::from(px[0]) + u32::from(px[1]) + u32::from(px[2])
}

#[test]
fn clear_colour_fills_the_target() {
    let Some(img) = render("clear", &DisplayList::new(), 16, 8, 1.0) else {
        return;
    };
    assert_close(img.pixel(0, 0), BG, 0, "top-left");
    assert_close(img.pixel(15, 7), BG, 0, "bottom-right");
}

#[test]
fn snapped_rect_has_crisp_edges() {
    let mut list = DisplayList::new();
    list.fill_rect(Rect::from_xywh(10.0, 10.0, 20.0, 10.0), FILL);
    let Some(img) = render("rect", &list, 40, 30, 1.0) else {
        return;
    };
    assert_close(img.pixel(10, 10), FILL, 1, "first covered pixel");
    assert_close(img.pixel(29, 19), FILL, 1, "last covered pixel");
    assert_close(img.pixel(9, 10), BG, 1, "pixel left of the edge");
    assert_close(img.pixel(30, 19), BG, 1, "pixel right of the edge");
    assert_close(img.pixel(15, 20), BG, 1, "pixel below the edge");
}

#[test]
fn scale_factor_converts_logical_to_physical_pixels() {
    let mut list = DisplayList::new();
    list.fill_rect(Rect::from_xywh(10.0, 5.0, 10.0, 5.0), FILL);
    let Some(img) = render("scale-2x", &list, 60, 30, 2.0) else {
        return;
    };
    assert_close(img.pixel(20, 10), FILL, 1, "physical (20, 10)");
    assert_close(img.pixel(39, 19), FILL, 1, "physical (39, 19)");
    assert_close(img.pixel(19, 10), BG, 1, "physical (19, 10)");
    assert_close(img.pixel(40, 10), BG, 1, "physical (40, 10)");
}

#[test]
fn rounded_corners_are_cut_and_antialiased() {
    let mut list = DisplayList::new();
    list.fill_rounded_rect(Rect::from_xywh(4.0, 4.0, 40.0, 40.0), 12.0, FILL);
    let Some(img) = render("rounded", &list, 48, 48, 1.0) else {
        return;
    };
    assert_close(img.pixel(4, 4), BG, 1, "outside the corner arc");
    assert_close(img.pixel(24, 24), FILL, 1, "centre");
    assert_close(img.pixel(24, 4), FILL, 1, "middle of the top edge");
    // On the arc, a pixel is partially covered: strictly between the two colours.
    let arc = (0..20).map(|i| img.pixel(4 + i, 4 + i)).find(|px| {
        luminance(*px) > luminance(BG.to_rgba8()) + 30
            && luminance(*px) + 30 < luminance(FILL.to_rgba8())
    });
    assert!(
        arc.is_some(),
        "no antialiased pixel along the corner diagonal"
    );
}

#[test]
fn border_is_drawn_inside_the_shape() {
    let mut list = DisplayList::new();
    list.rounded_rect(
        Rect::from_xywh(5.0, 5.0, 30.0, 30.0),
        CornerRadii::ZERO,
        FILL,
        Some(Border::new(2.0, BORDER)),
    );
    let Some(img) = render("border", &list, 40, 40, 1.0) else {
        return;
    };
    assert_close(img.pixel(4, 20), BG, 1, "outside");
    assert_close(img.pixel(5, 20), BORDER, 1, "first border pixel");
    assert_close(img.pixel(6, 20), BORDER, 1, "second border pixel");
    assert_close(img.pixel(7, 20), FILL, 1, "first fill pixel");
    assert_close(img.pixel(34, 20), BORDER, 1, "border on the right edge");
}

#[test]
fn shadow_is_soft_and_fades_with_distance() {
    let mut list = DisplayList::new();
    let rect = Rect::from_xywh(30.0, 20.0, 40.0, 30.0);
    list.box_shadow(
        rect,
        6.0,
        BoxShadow {
            offset: Vec2::new(0.0, 6.0),
            blur: 16.0,
            spread: 0.0,
            color: Color::BLACK.with_alpha(0.8),
        },
    );
    // Draw on a light card so the shadow is visible.
    let mut on_light = DisplayList::new();
    on_light.fill_rect(
        Rect::from_xywh(0.0, 0.0, 100.0, 90.0),
        Color::from_hex(0xE1E2E4),
    );
    on_light.extend_from(&list);
    on_light.fill_rounded_rect(rect, 6.0, Color::WHITE);
    let Some(img) = render("shadow", &on_light, 100, 90, 1.0) else {
        return;
    };
    let below: Vec<u32> = (51..80).map(|y| luminance(img.pixel(50, y))).collect();
    assert!(
        below.windows(2).all(|w| w[0] <= w[1]),
        "shadow must lighten monotonically away from the shape: {below:?}"
    );
    assert!(
        below[0] + 60 < below[below.len() - 1],
        "shadow too faint: {below:?}"
    );
    assert_close(
        img.pixel(50, 35),
        Color::WHITE,
        1,
        "card on top of its shadow",
    );
    assert_close(
        img.pixel(2, 2),
        Color::from_hex(0xE1E2E4),
        1,
        "far from the shadow",
    );
}

#[test]
fn later_commands_paint_over_earlier_ones() {
    let mut list = DisplayList::new();
    list.fill_rect(Rect::from_xywh(0.0, 0.0, 20.0, 20.0), FILL);
    list.fill_rect(Rect::from_xywh(10.0, 0.0, 20.0, 20.0), BORDER);
    list.fill_rect(Rect::from_xywh(20.0, 0.0, 20.0, 20.0), FILL.with_alpha(0.5));
    let Some(img) = render("order", &list, 40, 20, 1.0) else {
        return;
    };
    assert_close(img.pixel(5, 10), FILL, 1, "first rect alone");
    assert_close(img.pixel(15, 10), BORDER, 1, "second rect covers the first");
    // Half-transparent over BORDER, blended in sRGB-encoded space.
    assert_close(
        img.pixel(25, 10),
        BORDER.mix(FILL, 0.5),
        2,
        "translucent third rect",
    );
    assert_close(
        img.pixel(35, 10),
        BG.mix(FILL, 0.5),
        2,
        "translucent over background",
    );
}

#[test]
fn clips_limit_drawing_and_nest() {
    let mut list = DisplayList::new();
    list.push_clip(Rect::from_xywh(10.0, 10.0, 20.0, 20.0));
    list.fill_rect(Rect::from_xywh(0.0, 0.0, 60.0, 60.0), FILL);
    list.pop_clip();
    list.push_rounded_clip(Rect::from_xywh(34.0, 10.0, 20.0, 20.0), 10.0);
    list.fill_rect(Rect::from_xywh(0.0, 0.0, 60.0, 60.0), BORDER);
    list.pop_clip();
    let Some(img) = render("clip", &list, 60, 40, 1.0) else {
        return;
    };
    assert_close(img.pixel(10, 10), FILL, 1, "inside the square clip");
    assert_close(img.pixel(29, 29), FILL, 1, "inside the square clip");
    assert_close(img.pixel(9, 15), BG, 1, "left of the square clip");
    assert_close(img.pixel(15, 30), BG, 1, "below the square clip");
    assert_close(img.pixel(44, 20), BORDER, 1, "centre of the round clip");
    assert_close(img.pixel(34, 10), BG, 1, "corner cut by the round clip");
}

/// A larger scene exercising everything at once, at a fractional scale. Not compared with
/// a reference image yet: it is written out for review, and it must render without error.
#[test]
fn gallery_scene_renders_at_fractional_scale() {
    let mut list = DisplayList::new();
    list.fill_rect(
        Rect::from_xywh(0.0, 0.0, 400.0, 240.0),
        Color::from_hex(0x191919),
    );
    for (i, radius) in [0.0, 4.0, 8.0, 16.0].into_iter().enumerate() {
        let rect = Rect::from_xywh(20.0 + i as f32 * 92.0, 30.0, 72.0, 90.0);
        for layer in 0..4 {
            let l = layer as f32;
            list.box_shadow(
                rect,
                radius,
                BoxShadow {
                    offset: Vec2::new(0.0, 2.4 + 0.9 * l),
                    blur: 2.0 + 3.2 * l,
                    spread: 1.6 * l,
                    color: Color::BLACK.with_alpha(0.09 * (1.0 - 0.21 * l)),
                },
            );
        }
        list.rounded_rect(
            rect,
            radius,
            Color::from_hex(0x2B2B2B),
            Some(Border::new(1.0, Color::from_hex(0x5B5B5B))),
        );
        list.push_rounded_clip(rect, CornerRadii::top(radius));
        list.fill_rect(
            Rect::from_xywh(rect.x(), rect.y(), rect.width(), 18.0),
            Color::from_hex(0x5E81AC),
        );
        list.pop_clip();
    }
    let Some(img) = render("gallery-1.25x", &list, 500, 300, 1.25) else {
        return;
    };
    assert_eq!((img.width, img.height), (500, 300));
}

#[test]
fn gradient_clipping_keeps_original_span_and_interpolates_before_blending() {
    let mut list = DisplayList::new();
    let area = Rect::from_xywh(0., 0., 101., 21.);
    list.push_clip(Rect::from_xywh(40., 0., 50., 21.));
    list.horizontal_gradient(area, Color::BLACK, Color::WHITE);
    list.pop_clip();
    list.vertical_gradient(
        Rect::from_xywh(0., 21., 101., 21.),
        Color::TRANSPARENT,
        Color::WHITE,
    );
    let Some(image) = render("gradients", &list, 101, 42, 1.) else {
        return;
    };
    assert_close(image.pixel(39, 10), BG, 1, "clipped");
    assert_close(
        image.pixel(50, 10),
        Color::BLACK.mix(Color::WHITE, 0.5),
        1,
        "horizontal midpoint",
    );
    assert_close(
        image.pixel(50, 31),
        BG.mix(Color::BLACK.mix(Color::WHITE, 0.5), 0.5),
        2,
        "vertical midpoint",
    );
}

#[test]
fn gpu_layers_preserve_order_clips_and_cached_pixels() {
    use astra_render::GpuLayer;
    let Some(gpu) = gpu() else {
        return;
    };
    let mut guard = gpu.lock().unwrap_or_else(|e| e.into_inner());
    let Gpu { context, renderer } = &mut *guard;
    let layer = |red| {
        GpuLayer::new(move |frame| {
            let _pass = frame
                .encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: frame.target.view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color {
                                r: red,
                                g: 0.,
                                b: 1. - red,
                                a: 1.,
                            }),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                });
        })
    };
    let a = layer(1.);
    let mut list = DisplayList::new();
    list.fill_rect(Rect::new(0., 0., 30., 30.), Color::WHITE);
    list.push_rounded_clip(Rect::new(3., 3., 27., 27.), 8.);
    list.layer(Rect::new(0., 0., 30., 30.), a.clone());
    list.layer(Rect::new(15., 0., 30., 30.), layer(0.));
    list.pop_clip();
    list.fill_rect(Rect::new(12., 12., 18., 18.), Color::BLACK);
    list.layer(Rect::new(32., 32., 64., 64.), layer(0.));
    let mut render = |list: &DisplayList, scale: f32| {
        renderer
            .render_to_image(
                context,
                list,
                (30. * scale) as u32,
                (30. * scale) as u32,
                scale,
                BG,
            )
            .unwrap()
    };
    let (image, stats) = render(&list, 1.);
    assert_eq!(stats.layers_rendered, 2);
    assert_eq!(stats.draw_calls, 4);
    assert_eq!(image.pixel(3, 3), [255; 4]);
    assert_eq!(image.pixel(6, 15), [255, 0, 0, 255]);
    assert_eq!(image.pixel(20, 15), [0, 0, 255, 255]);
    assert_eq!(image.pixel(15, 15), [0, 0, 0, 255]);
    let (again, stats) = render(&list.clone(), 1.);
    assert_eq!(again.pixels, image.pixels);
    assert_eq!(stats.layers_rendered, 0);
    assert_eq!(render(&list, 2.).1.layers_rendered, 2);
    assert_eq!(render(&DisplayList::new(), 2.).1.layers_rendered, 0);
    assert_eq!(render(&list, 2.).1.layers_rendered, 2);
}

#[test]
fn a_bitmap_layer_is_scaled_smoothly_and_uploaded_once() {
    let picture = GpuLayer::from_pixels(
        2,
        1,
        &[Color::from_hex(0xFF0000), Color::from_hex(0x0000FF)],
    );
    let mut list = DisplayList::new();
    list.layer(Rect::from_xywh(10.0, 5.0, 40.0, 10.0), picture);
    let Some(image) = render("bitmap", &list, 60, 20, 1.0) else {
        return;
    };
    assert_eq!(image.pixel(12, 10), [255, 0, 0, 255]);
    assert_eq!(image.pixel(47, 10), [0, 0, 255, 255]);
    let [r, _, b, _] = image.pixel(30, 10);
    assert!(r > 100 && b > 100, "blended in the middle: {r} {b}");
    assert_eq!(image.pixel(5, 10), [0x19, 0x19, 0x19, 255]);
}

#[test]
fn drawing_over_a_picture_keeps_it() {
    let Some(gpu) = gpu() else { return };
    let mut gpu = gpu.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let Gpu { context, renderer } = &mut *gpu;
    let device = &context.device;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("picture"),
        size: wgpu::Extent3d {
            width: 64,
            height: 8,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = texture.create_view(&Default::default());
    let target = RenderTarget {
        view: &view,
        width: 64,
        height: 8,
    };
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("picture"),
        size: 256 * 8,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut list = DisplayList::new();
    list.fill_rect(Rect::from_xywh(0., 0., 32., 8.), BORDER);
    // Each has its own submission, as both write the same buffers.
    let mut encoder = device.create_command_encoder(&Default::default());
    renderer.render(context, &mut encoder, target, &DisplayList::new(), 1., FILL);
    context.queue.submit([encoder.finish()]);
    let mut encoder = device.create_command_encoder(&Default::default());
    renderer.render_over(context, &mut encoder, target, &list, 1.);
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(256),
                rows_per_image: None,
            },
        },
        texture.size(),
    );
    context.queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |result| result.expect("readable"));
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the GPU finishes");
    let bytes = slice.get_mapped_range().expect("mapped");
    let pixel = |x: usize| [0, 1, 2, 3].map(|i| bytes[x * 4 + i]);
    assert_close(pixel(10), BORDER, 1, "what is drawn over it");
    assert_close(pixel(50), FILL, 1, "the picture beside it");
}
