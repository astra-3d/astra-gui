//! Headless GPU tests for text: glyphs reach the right pixels, follow the clip and paint
//! order, are cached across frames, and survive atlas growth and overflow.
//!
//! Uses the bundled Noto Sans so results do not depend on installed fonts. Skips without
//! an adapter, like `render.rs`; images go to `target/tmp/astra-render-snapshots/`.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use astra_core::{Color, FontFamily, Point, Rect, TextStyle};
use astra_render::{DisplayList, GpuContext, Image, RenderStats, Renderer, wgpu};
use astra_text::{FontSystem, LayoutOptions, TextLayout};

const BG: Color = Color::from_hex(0x191919);
const TEXT: Color = Color::from_hex(0xF4F4F5);

fn gpu() -> Option<&'static Mutex<GpuContext>> {
    static GPU: OnceLock<Option<Mutex<GpuContext>>> = OnceLock::new();
    GPU.get_or_init(|| match GpuContext::new_headless() {
        Ok(context) => Some(Mutex::new(context)),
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

fn fonts() -> FontSystem {
    let mut fonts = FontSystem::without_system_fonts();
    for file in ["NotoSans-Regular.ttf", "NotoSans-Bold.ttf"] {
        let path = format!("{}/../../assets/fonts/{file}", env!("CARGO_MANIFEST_DIR"));
        fonts.register_font(std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}")));
    }
    fonts
}

fn label(fonts: &mut FontSystem, text: &str, size: f32) -> Arc<TextLayout> {
    let style = TextStyle::new(FontFamily::named("Noto Sans"), size);
    Arc::new(fonts.layout(text, &style, LayoutOptions::default()))
}

/// Renders with `renderer`, or a fresh one, and saves the image.
fn render_with(
    renderer: &mut Option<Renderer>,
    name: &str,
    list: &DisplayList,
    size: (u32, u32),
    scale: f32,
) -> Option<(Image, RenderStats)> {
    let gpu = gpu()?.lock().unwrap_or_else(|p| p.into_inner());
    let renderer =
        renderer.get_or_insert_with(|| Renderer::new(&gpu, wgpu::TextureFormat::Rgba8Unorm));
    let result = renderer
        .render_to_image(&gpu, list, size.0, size.1, scale, BG)
        .expect("offscreen render");
    save_png(name, &result.0);
    Some(result)
}

fn render(name: &str, list: &DisplayList, size: (u32, u32), scale: f32) -> Option<Image> {
    render_with(&mut None, name, list, size, scale).map(|(image, _)| image)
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

/// The bounding box of pixels noticeably brighter than the background, as
/// `(x0, y0, x1, y1)` with exclusive maxima, within `area`.
fn ink_box(image: &Image, area: (u32, u32, u32, u32)) -> Option<(u32, u32, u32, u32)> {
    let mut found: Option<(u32, u32, u32, u32)> = None;
    for y in area.1..area.3 {
        for x in area.0..area.2 {
            if image.pixel(x, y)[1] > 0x19 + 40 {
                let b = found.get_or_insert((x, y, x + 1, y + 1));
                b.0 = b.0.min(x);
                b.1 = b.1.min(y);
                b.2 = b.2.max(x + 1);
                b.3 = b.3.max(y + 1);
            }
        }
    }
    found
}

#[test]
fn glyphs_land_on_the_baseline_with_the_cap_height() {
    let mut fonts = fonts();
    let text = label(&mut fonts, "HHHH", 20.0);
    let mut list = DisplayList::new();
    list.text(Point::new(10.0, 10.0), &text, TEXT);
    let Some(image) = render("text-baseline", &list, (120, 50), 1.0) else {
        return;
    };
    let (x0, y0, x1, y1) = ink_box(&image, (0, 0, 120, 50)).expect("text is drawn");
    // Baseline at 10 + round(20 * 1.069) = 31; cap height 714/1000 * 20 = 14.3 px.
    assert_eq!(y1, 31, "ink ends on the baseline");
    assert!((16..=18).contains(&y0), "cap top at {y0}");
    assert!(
        (11..=13).contains(&x0),
        "left side bearing, ink starts at {x0}"
    );
    assert!(x1 > 60 && x1 < 70, "ink ends at {x1}");
    // Stems are fully covered: solid text colour somewhere.
    let solid = (y0..y1).any(|y| (x0..x1).any(|x| image.pixel(x, y)[..3] == TEXT.to_rgba8()[..3]));
    assert!(solid, "solid stem pixels");
}

#[test]
fn text_scales_with_the_display() {
    let mut fonts = fonts();
    let text = label(&mut fonts, "Erosion Strength", 13.0);
    let mut list = DisplayList::new();
    list.text(Point::new(4.0, 2.0), &text, TEXT);
    let (Some(one), Some(two)) = (
        render("text-scale-1x", &list, (130, 24), 1.0),
        render("text-scale-2x", &list, (260, 48), 2.0),
    ) else {
        return;
    };
    let a = ink_box(&one, (0, 0, 130, 24)).unwrap();
    let b = ink_box(&two, (0, 0, 260, 48)).unwrap();
    let (wa, wb) = (a.2 - a.0, b.2 - b.0);
    let (ha, hb) = (a.3 - a.1, b.3 - b.1);
    assert!(wb.abs_diff(2 * wa) <= 2, "width {wa} → {wb}");
    assert!(hb.abs_diff(2 * ha) <= 2, "height {ha} → {hb}");
}

#[test]
fn text_stays_crisp_at_fractional_scales() {
    let mut fonts = fonts();
    let text = label(&mut fonts, "HHHH Illl", 12.0);
    let mut list = DisplayList::new();
    // A fractional logical origin too: neither the scale nor the position is whole.
    list.text(Point::new(3.3, 2.7), &text, TEXT);
    for scale in [1.25f32, 1.5, 1.75] {
        let (w, h) = ((90.0 * scale) as u32, (22.0 * scale) as u32);
        let Some(image) = render(&format!("text-crisp-{scale}x"), &list, (w, h), scale) else {
            return;
        };
        let (_, y0, _, y1) = ink_box(&image, (0, 0, w, h)).expect("text is drawn");
        // The baseline is snapped to a whole pixel, so the bottom of the H stems is a hard
        // edge: the last ink row is fully covered somewhere, the row below is empty.
        let last = y1 - 1;
        let solid = (0..w).any(|x| image.pixel(x, last)[..3] == TEXT.to_rgba8()[..3]);
        assert!(solid, "{scale}x: stem bottoms are solid on row {last}");
        // Cap height scales with the display.
        let cap = (y1 - y0) as f32;
        assert!(
            (cap - 12.0 * 0.714 * scale).abs() <= 1.5,
            "{scale}x: cap height {cap}"
        );
    }
}

#[test]
fn text_is_clipped_and_painted_in_order() {
    let mut fonts = fonts();
    let text = label(&mut fonts, "Water Saturation", 16.0);
    let mut list = DisplayList::new();
    list.push_clip(Rect::from_xywh(0.0, 0.0, 60.0, 40.0));
    list.text(Point::new(4.0, 8.0), &text, TEXT);
    list.pop_clip();
    // A later rectangle covers part of the visible text.
    list.fill_rect(Rect::from_xywh(0.0, 0.0, 20.0, 40.0), BG);
    let Some(image) = render("text-clip-order", &list, (160, 40), 1.0) else {
        return;
    };
    let (x0, _, x1, _) = ink_box(&image, (0, 0, 160, 40)).expect("some text visible");
    assert!(
        x0 >= 20,
        "covered by the later rectangle, ink starts at {x0}"
    );
    assert!(x1 <= 60, "clipped at 60, ink ends at {x1}");
}

#[test]
fn glyphs_are_cached_across_frames() {
    let mut fonts = fonts();
    let text = label(&mut fonts, "Influence Power 0.581", 13.0);
    let mut list = DisplayList::new();
    list.text(Point::new(2.0, 2.0), &text, TEXT);
    let mut renderer = None;
    let Some((_, first)) = render_with(&mut renderer, "text-cache-1", &list, (200, 24), 1.0) else {
        return;
    };
    let (_, second) = render_with(&mut renderer, "text-cache-2", &list, (200, 24), 1.0).unwrap();
    assert!(first.glyphs_rasterized > 10, "{first:?}");
    assert_eq!(second.glyphs_rasterized, 0, "{second:?}");
    assert_eq!(first.glyphs, second.glyphs);
    assert_eq!(second.draw_calls, 1, "text shares the single draw call");
}

#[test]
fn atlas_grows_and_recovers_from_overflow() {
    let mut fonts = fonts();
    let alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    let mut renderer = None;

    // Many sizes: more than the initial atlas holds, so it must grow.
    let mut list = DisplayList::new();
    for (i, size) in (10..60).step_by(2).enumerate() {
        let layout = label(&mut fonts, alphabet, size as f32);
        list.text(Point::new(0.0, i as f32 * 4.0), &layout, TEXT);
    }
    let Some((_, stats)) = render_with(&mut renderer, "text-atlas-grow", &list, (400, 200), 1.0)
    else {
        return;
    };
    let (cached, height) = renderer.as_ref().unwrap().glyph_cache_stats();
    assert!(height > 512, "atlas grew to {height}");
    assert_eq!(cached, stats.glyphs_rasterized);

    // Then far more than the largest atlas holds: the renderer starts over, draws what fits
    // and keeps working.
    let mut huge = DisplayList::new();
    for size in [300.0, 320.0, 340.0, 360.0] {
        let layout = label(&mut fonts, alphabet, size);
        huge.text(Point::new(0.0, 0.0), &layout, TEXT);
    }
    let (_, overflow) =
        render_with(&mut renderer, "text-atlas-overflow", &huge, (400, 400), 1.0).unwrap();
    assert!(overflow.glyphs > 0, "{overflow:?}");

    // Small text still renders correctly afterwards.
    let small = label(&mut fonts, "HHHH", 20.0);
    let mut list = DisplayList::new();
    list.text(Point::new(10.0, 10.0), &small, TEXT);
    let (image, _) =
        render_with(&mut renderer, "text-after-overflow", &list, (120, 50), 1.0).unwrap();
    let (_, _, _, y1) = ink_box(&image, (0, 0, 120, 50)).expect("text after overflow");
    assert_eq!(y1, 31);
}

// Uses the installed colour font. The font itself never ships with Astra.
#[cfg(target_os = "macos")]
#[test]
fn emoji_keep_their_colours_and_share_one_draw_with_text() {
    let mut fonts = FontSystem::new();
    let layout = Arc::new(fonts.layout(
        "A 🚀 🌈 😀",
        &TextStyle::new(FontFamily::SystemUi, 32.),
        LayoutOptions::default(),
    ));
    let mut list = DisplayList::new();
    list.text(Point::new(5., 5.), &layout, Color::WHITE);
    let mut renderer = None;
    let Some((image, stats)) = render_with(&mut renderer, "color-emoji", &list, (256, 72), 1.)
    else {
        return;
    };
    assert_eq!(stats.draw_calls, 1);
    assert!(
        image
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[0].abs_diff(p[2]) > 60)
            .count()
            > 80
    );
    let (again, stats) =
        render_with(&mut renderer, "color-emoji-again", &list, (256, 72), 1.).unwrap();
    assert_eq!(stats.glyphs_rasterized, 0);
    assert_eq!(image.pixels, again.pixels);
}

#[test]
fn upward_text_is_the_same_text_turned_a_quarter_left() {
    let mut fonts = fonts();
    let text = label(&mut fonts, "graph", 12.0);
    let (w, h) = (48u32, 24u32);
    let mut flat = DisplayList::new();
    flat.text(Point::new(4.0, 3.0), &text, TEXT);
    let mut turned = DisplayList::new();
    turned.text_upward(Point::new(3.0, w as f32 - 4.0), &text, TEXT);
    let (Some(flat), Some(turned)) = (
        render("upward-flat", &flat, (w, h), 1.0),
        render("upward-turned", &turned, (h, w), 1.0),
    ) else {
        return;
    };
    let mut inked = 0;
    for y in 0..h {
        for x in 0..w {
            let pixel = flat.pixel(x, y);
            assert_eq!(pixel, turned.pixel(y, w - 1 - x), "at {x},{y}");
            inked += usize::from(pixel[0] > 128);
        }
    }
    assert!(inked > 20, "the text was drawn");
}
