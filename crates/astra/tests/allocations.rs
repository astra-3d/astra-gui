//! What frames cost in heap allocations. Counts do not depend on how busy the machine is,
//! so they guard the budget where a stopwatch cannot.
//!
//! One test only: the counter sees every thread of the process.
#![cfg(feature = "widgets")]

use astra::render::{GpuContext, RenderTarget, Renderer, wgpu};
use astra::style::Theme;
use astra::text::FontSystem;
use astra::ui::{InputEvent, Ui};
use astra::widgets::{Button, CheckBox, Flex, Label, Slider};
use astra::{Color, Point, Size, reactive::signal};
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
use std::alloc::System;
use std::time::Duration;

#[global_allocator]
static HEAP: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

fn count(work: impl FnOnce()) -> usize {
    let region = Region::new(HEAP);
    work();
    let change = region.change();
    change.allocations + change.reallocations
}

/// `rows` rows of controls, all of them inside the window, and the value they show.
fn tree(rows: usize) -> (Ui, astra::reactive::Signal<f64>) {
    let mut fonts = FontSystem::without_system_fonts();
    fonts.register_font(include_bytes!("../../../assets/fonts/NotoSans-Regular.ttf").into());
    let value = signal(0.5);
    let row = |i: usize| {
        Flex::row().with([
            Label::new(format!("Row {i}")).into(),
            CheckBox::new("On", signal(i.is_multiple_of(2))).into(),
            Button::new("Apply", || {}).into(),
        ])
    };
    let mut content = vec![Slider::new("Value", value, 0.0..=1.0).into()];
    content.extend((0..rows).map(row));
    let mut ui = Ui::with_theme(fonts, Theme::default(), Flex::column().with(content));
    ui.set_size(Size::new(800., 60. * (rows + 1) as f32));
    ui.frame(Duration::ZERO);
    (ui, value)
}

#[test]
fn frames_do_not_allocate_for_what_stays_the_same() {
    // Nothing to do: nothing allocated.
    let (mut ui, _) = tree(100);
    let mut time = Duration::from_secs(1);
    ui.frame(time);
    assert_eq!(
        count(|| {
            ui.frame(time);
        }),
        0,
        "an unchanged tree"
    );

    // One slider moves. The cost must not grow with the widgets around it.
    let mut change = |rows| {
        let (mut ui, value) = tree(rows);
        let mut counts = Vec::new();
        for i in 0..20 {
            time += Duration::from_millis(16);
            counts.push(count(|| {
                value.set(0.2 + f64::from(i) * 0.03);
                ui.frame(time);
            }));
        }
        *counts[10..].iter().min().unwrap()
    };
    let (few, many) = (change(10), change(400));
    assert_eq!(few, many, "one change must not cost more in a larger tree");
    assert!(few <= 40, "{few} allocations for one change");

    // The pointer moves within one widget.
    let (mut ui, _) = tree(100);
    ui.handle_input(InputEvent::PointerMove(Point::new(30., 300.)));
    for i in 0..60 {
        ui.frame(time + Duration::from_millis(16 * i));
    }
    let still = count(|| {
        ui.handle_input(InputEvent::PointerMove(Point::new(31., 300.)));
        ui.frame(time + Duration::from_secs(2));
    });
    assert!(
        still <= 10,
        "{still} allocations for a move within a widget"
    );

    // Drawing the same list again.
    let Ok(gpu) = GpuContext::new_headless() else {
        return;
    };
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: 800,
            height: 1024,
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
    let view = target.create_view(&Default::default());
    let draw = |rows| {
        let (ui, _) = tree(rows);
        let mut renderer = Renderer::new(&gpu, format);
        let mut counts = Vec::new();
        for _ in 0..20 {
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            counts.push(count(|| {
                let target = RenderTarget {
                    view: &view,
                    width: 800,
                    height: 1024,
                };
                let list = ui.display_list();
                renderer.render(&gpu, &mut encoder, target, list, 1., Color::BLACK);
            }));
            gpu.queue.submit([encoder.finish()]);
            gpu.device
                .poll(wgpu::PollType::wait_indefinitely())
                .unwrap();
        }
        *counts[10..].iter().min().unwrap()
    };
    let (few, many) = (draw(10), draw(400));
    // What is left belongs to wgpu, which allocates for each command encoder.
    assert_eq!(
        few, many,
        "drawing again must not cost more for a longer list"
    );
}
