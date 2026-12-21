//! Layout and rasterisation against the bundled Noto Sans, so results do not depend on the
//! fonts installed on the machine.

use astra_core::{FontFamily, FontWeight, TextAlign, TextStyle};
use astra_text::{FontSystem, GlyphKey, GlyphRasterizer, LayoutOptions, SUBPIXEL_STEPS};

fn font(name: &str) -> Vec<u8> {
    let path = format!("{}/../../assets/fonts/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn fonts() -> FontSystem {
    let mut fonts = FontSystem::without_system_fonts();
    assert_eq!(
        fonts.register_font(font("NotoSans-Regular.ttf")),
        ["Noto Sans"]
    );
    assert_eq!(
        fonts.register_font(font("NotoSans-Bold.ttf")),
        ["Noto Sans"]
    );
    fonts
}

fn noto(size: f32) -> TextStyle {
    TextStyle::new(FontFamily::named("Noto Sans"), size)
}

#[test]
fn registering_reports_family_once() {
    let fonts = fonts();
    assert_eq!(fonts.registered_families(), ["Noto Sans"]);
}

#[test]
fn single_line_metrics_follow_the_font() {
    let mut fonts = fonts();
    let layout = fonts.layout("Erosion Strength", &noto(13.0), LayoutOptions::default());
    assert_eq!(layout.line_count(), 1);
    assert_eq!(layout.glyph_count(), "Erosion Strength".len());
    // Noto Sans: ascender 1069, descender 293 per 1000 units, so 13.9 + 3.8 at 13 px.
    // Line metrics are rounded to whole pixels.
    let size = layout.size();
    assert_eq!(size.height, 18.0);
    assert_eq!(layout.first_baseline(), 14.0);
    assert!(
        size.width > 90.0 && size.width < 120.0,
        "width {}",
        size.width
    );
}

#[test]
fn layout_scales_linearly_with_font_size() {
    let mut fonts = fonts();
    let a = fonts.layout("Slope Threshold", &noto(10.0), LayoutOptions::default());
    let b = fonts.layout("Slope Threshold", &noto(20.0), LayoutOptions::default());
    assert!((b.size().width / a.size().width - 2.0).abs() < 0.01);
}

#[test]
fn bold_is_wider_than_regular() {
    let mut fonts = fonts();
    let regular = fonts.layout("Mix Method", &noto(13.0), LayoutOptions::default());
    let bold = fonts.layout(
        "Mix Method",
        &noto(13.0).with_weight(FontWeight::BOLD),
        LayoutOptions::default(),
    );
    assert!(bold.size().width > regular.size().width + 2.0);
    // Real bold face, not synthesised.
    assert!(bold.glyph_runs().all(|r| !r.synthetic_bold()));
}

#[test]
fn wraps_at_max_width() {
    let mut fonts = fonts();
    let text = "Water Saturation Threshold Influence Power Prefilter Radius";
    let options = LayoutOptions {
        max_width: Some(100.0),
        ..LayoutOptions::default()
    };
    let layout = fonts.layout(text, &noto(13.0), options);
    assert!(layout.line_count() >= 3, "{} lines", layout.line_count());
    assert!(layout.size().width <= 100.0 + 0.01);
    for run in layout.glyph_runs() {
        for g in run.glyphs() {
            assert!(g.x >= 0.0 && g.x <= 100.0, "glyph at {}", g.x);
        }
    }
}

#[test]
fn centre_alignment_offsets_short_lines() {
    let mut fonts = fonts();
    let mut first_x = |align| {
        let options = LayoutOptions {
            max_width: Some(300.0),
            align,
        };
        let layout = fonts.layout("Invert Output", &noto(13.0), options);
        layout
            .glyph_runs()
            .next()
            .unwrap()
            .glyphs()
            .next()
            .unwrap()
            .x
    };
    let start = first_x(TextAlign::Start);
    let center = first_x(TextAlign::Center);
    let end = first_x(TextAlign::End);
    assert!(start < 1.0);
    assert!(
        center > 100.0 && end > center + 50.0,
        "{start} {center} {end}"
    );
}

#[test]
fn missing_family_falls_back() {
    let mut fonts = fonts();
    let style = TextStyle::new(FontFamily::named("No Such Family"), 13.0);
    let layout = fonts.layout("Gamma", &style, LayoutOptions::default());
    assert_eq!(layout.glyph_count(), 5);
    assert!(layout.size().width > 20.0);
}

#[test]
fn empty_text_has_a_line_height_but_no_glyphs() {
    let mut fonts = fonts();
    let layout = fonts.layout("", &noto(13.0), LayoutOptions::default());
    assert_eq!(layout.glyph_count(), 0);
    assert_eq!(layout.size().width, 0.0);
}

#[test]
fn rasterised_capital_has_the_cap_height() {
    let mut fonts = fonts();
    let mut raster = GlyphRasterizer::new();
    let layout = fonts.layout("E", &noto(20.0), LayoutOptions::default());
    let run = layout.glyph_runs().next().unwrap();
    let glyph = run.glyphs().next().unwrap();
    let key = GlyphKey::new(&run, glyph.id, 20.0, 0);
    let mut pixels = Vec::new();
    let p = raster
        .rasterize(&run, &key, &mut pixels)
        .expect("E has an outline");
    // Noto Sans cap height is 714 units: 14.3 px at 20 px per em.
    assert!((14..=16).contains(&p.top), "top {}", p.top);
    assert_eq!(pixels.len(), (p.width * p.height) as usize);
    assert!(
        pixels.iter().filter(|&&c| c == 255).count() > 20,
        "solid stems"
    );
}

#[test]
fn space_has_no_image_and_subpixel_steps_differ() {
    let mut fonts = fonts();
    let mut raster = GlyphRasterizer::new();
    let layout = fonts.layout(" l", &noto(13.0), LayoutOptions::default());
    let run = layout.glyph_runs().next().unwrap();
    let ids: Vec<u16> = run.glyphs().map(|g| g.id).collect();
    let mut buf = Vec::new();

    let space = raster.rasterize(&run, &GlyphKey::new(&run, ids[0], 13.0, 0), &mut buf);
    assert!(space.is_none_or(|p| p.width == 0 || p.height == 0));

    let mut images = Vec::new();
    for step in 0..SUBPIXEL_STEPS {
        let key = GlyphKey::new(&run, ids[1], 13.0, step);
        raster
            .rasterize(&run, &key, &mut buf)
            .expect("l has an outline");
        images.push(buf.clone());
    }
    assert_ne!(images[0], images[2], "a half-pixel shift changes the image");
}

#[test]
fn keys_separate_sizes_and_steps() {
    let mut fonts = fonts();
    let layout = fonts.layout("a", &noto(13.0), LayoutOptions::default());
    let run = layout.glyph_runs().next().unwrap();
    let id = run.glyphs().next().unwrap().id;
    let k = GlyphKey::new(&run, id, 13.0, 0);
    assert_eq!(k, GlyphKey::new(&run, id, 13.0, 0));
    assert_ne!(k, GlyphKey::new(&run, id, 26.0, 0));
    assert_ne!(k, GlyphKey::new(&run, id, 13.0, 1));
    assert_eq!(
        GlyphKey::new(&run, id, 13.0, 9).subpixel,
        SUBPIXEL_STEPS - 1
    );
}

#[test]
fn elided_text_fits_and_keeps_as_much_as_it_can() {
    let mut fonts = fonts();
    let style = noto(13.0);
    let text = "Island chain, northern approach";
    let full = fonts.layout(text, &style, LayoutOptions::default());
    let glyphs = full.glyph_count();
    let same = fonts.layout_elided(text, &style, full.size().width);
    assert_eq!(same.glyph_count(), glyphs, "text that fits is left alone");

    let mut last = 0;
    for width in [20.0, 60.0, 100.0, 140.0, 180.0] {
        let cut = fonts.layout_elided(text, &style, width);
        assert!(cut.size().width <= width, "{width}: {:?}", cut.size());
        assert!(cut.size().width > width - 16.0, "{width}: {:?}", cut.size());
        assert!(cut.glyph_count() > last && cut.glyph_count() < glyphs);
        last = cut.glyph_count();
    }
    // Too narrow for anything: the ellipsis alone.
    assert_eq!(fonts.layout_elided(text, &style, 2.0).glyph_count(), 1);
}

#[test]
fn elision_never_cuts_inside_a_character() {
    let mut fonts = fonts();
    // Letters of several bytes, and an accent written as a separate character.
    let text = "\u{11f}\u{15f}\u{131}e\u{301}e\u{301}e\u{301}\u{11f}\u{15f}\u{131}";
    for width in 0..80 {
        let cut = fonts.layout_elided(text, &noto(13.0), width as f32);
        assert!(cut.glyph_count() >= 1);
    }
}
#[test]
fn spans_respect_utf8_boundaries_and_wrap_long_tokens() {
    use astra_text::TextSpan;
    let text = "éabcdefghijklmnopq";
    let ink = astra_core::Color::WHITE;
    let layout = fonts().layout_spans(
        text,
        &noto(14.),
        LayoutOptions {
            max_width: Some(44.),
            ..Default::default()
        },
        &[
            TextSpan {
                range: 1..2,
                color: Some(ink),
                ..Default::default()
            },
            TextSpan {
                range: 2..text.len(),
                color: Some(ink),
                bold: true,
                italic: true,
                ..Default::default()
            },
        ],
    );
    assert!(layout.line_count() > 1);
    assert_eq!(layout.glyph_runs().next().unwrap().color(), None);
    assert!(layout.glyph_runs().any(|r| r.color() == Some(ink)));
}
