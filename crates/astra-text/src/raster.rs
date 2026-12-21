//! Glyph rasterisation into coverage masks and premultiplied colour images.

use swash::scale::{Render, ScaleContext, Source, StrikeWith, image::Content};
use swash::zeno::{Angle, Format, Transform, Vector};

use crate::GlyphRun;

/// Horizontal subpixel positions a glyph is rasterised at. A glyph placed at a fractional
/// x is drawn from the nearest of these, so text keeps its designed spacing without a
/// cache entry per position.
pub const SUBPIXEL_STEPS: u8 = 4;

/// Identifies one rasterised glyph image. Equal keys give identical images.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GlyphKey {
    /// The font file, as [`RunFont::id`](crate::RunFont::id).
    pub font: u64,
    /// The face within the file.
    pub index: u32,
    /// The glyph.
    pub glyph: u16,
    /// Size in physical pixels per em, as `f32` bits.
    pub ppem_bits: u32,
    /// Horizontal subpixel step, `0..SUBPIXEL_STEPS`.
    pub subpixel: u8,
    /// A hash of the variation coordinates and synthesis flags; 0 for a plain static font.
    pub variant: u64,
}

impl GlyphKey {
    /// The key of glyph `glyph` from `run` at `ppem` physical pixels per em and subpixel
    /// step `subpixel`.
    #[must_use]
    pub fn new(run: &GlyphRun<'_>, glyph: u16, ppem: f32, subpixel: u8) -> Self {
        let font = run.font();
        let mut variant = 0u64;
        let coords = run.normalized_coords();
        if coords.len() != 0 || run.synthetic_bold() || run.synthetic_skew().is_some() {
            // FNV-1a over the inputs that change the outline.
            variant = 0xcbf2_9ce4_8422_2325;
            let mut mix = |v: u64| {
                variant ^= v;
                variant = variant.wrapping_mul(0x0100_0000_01b3);
            };
            for c in coords {
                mix(c as u16 as u64);
            }
            mix(u64::from(run.synthetic_bold()));
            mix(u64::from(run.synthetic_skew().unwrap_or(0.0).to_bits()));
        }
        Self {
            font: font.id,
            index: font.index,
            glyph,
            ppem_bits: ppem.to_bits(),
            subpixel: subpixel.min(SUBPIXEL_STEPS - 1),
            variant,
        }
    }
}

/// Where a glyph image goes relative to the glyph's baseline origin, in physical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GlyphPlacement {
    /// Offset from the origin to the image's left edge.
    pub left: i32,
    /// Offset from the baseline up to the image's top edge.
    pub top: i32,
    /// Image width.
    pub width: u32,
    /// Image height.
    pub height: u32,
}

/// Format of a rasterised glyph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlyphFormat {
    /// One byte of coverage per pixel.
    Mask,
    /// Four premultiplied sRGB bytes per pixel, in RGBA order.
    Color,
}

/// Rasterises both traditional outlines and embedded colour glyphs.
pub struct GlyphRasterizer {
    context: ScaleContext,
    hinting: bool,
}

impl GlyphRasterizer {
    /// A rasteriser without hinting: outlines keep their designed shapes at every size.
    #[must_use]
    pub fn new() -> Self {
        Self {
            context: ScaleContext::new(),
            hinting: false,
        }
    }

    /// Whether to apply the font's hinting, which fits outlines to the pixel grid.
    pub fn set_hinting(&mut self, hinting: bool) {
        self.hinting = hinting;
    }

    /// Whether hinting is on.
    #[must_use]
    pub fn hinting(&self) -> bool {
        self.hinting
    }

    /// Rasterises `key`'s glyph from `run` into `out`, replacing its contents, and
    /// returns where the image goes. This mask-only API extracts the alpha
    /// channel of colour glyphs. Use [Self::rasterize_image] to keep their colours.
    pub fn rasterize(
        &mut self,
        run: &GlyphRun<'_>,
        key: &GlyphKey,
        out: &mut Vec<u8>,
    ) -> Option<GlyphPlacement> {
        let (placement, format) = self.rasterize_image(run, key, out)?;
        if format == GlyphFormat::Color {
            for i in 0..out.len() / 4 {
                out[i] = out[4 * i + 3];
            }
            out.truncate(out.len() / 4);
        }
        Some(placement)
    }

    /// Prefer colour layers or a bitmap strike when present, falling back to an
    /// ordinary outline. Missing glyph images return `None`.
    pub fn rasterize_image(
        &mut self,
        run: &GlyphRun<'_>,
        key: &GlyphKey,
        out: &mut Vec<u8>,
    ) -> Option<(GlyphPlacement, GlyphFormat)> {
        let font = run.font();
        let font_ref = swash::FontRef::from_index(font.data, font.index as usize)?;
        let mut scaler = self
            .context
            .builder(font_ref)
            .size(f32::from_bits(key.ppem_bits))
            .hint(self.hinting)
            .normalized_coords(run.normalized_coords())
            .build();
        let mut render = Render::new(&[
            Source::ColorOutline(0),
            Source::ColorBitmap(StrikeWith::BestFit),
            Source::Outline,
        ]);
        render
            .format(Format::Alpha)
            .offset(Vector::new(
                f32::from(key.subpixel) / f32::from(SUBPIXEL_STEPS),
                0.0,
            ))
            .embolden(if run.synthetic_bold() { 1.0 } else { 0.0 })
            .transform(
                run.synthetic_skew()
                    .map(|deg| Transform::skew(Angle::from_degrees(deg), Angle::ZERO)),
            );
        let image = render.render(&mut scaler, key.glyph)?;
        out.clear();
        out.extend_from_slice(&image.data);
        let format = if image.content == Content::Color {
            // Swash composites COLR layers with premultiplied alpha. PNG strikes
            // contain straight colour and need the same conversion before blending.
            if matches!(image.source, Source::ColorBitmap(_)) {
                for pixel in out.as_chunks_mut::<4>().0 {
                    let alpha = u16::from(pixel[3]);
                    for channel in &mut pixel[..3] {
                        *channel = ((u16::from(*channel) * alpha + 127) / 255) as u8;
                    }
                }
            }
            GlyphFormat::Color
        } else {
            GlyphFormat::Mask
        };
        Some((
            GlyphPlacement {
                left: image.placement.left,
                top: image.placement.top,
                width: image.placement.width,
                height: image.placement.height,
            },
            format,
        ))
    }
}

impl Default for GlyphRasterizer {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for GlyphRasterizer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GlyphRasterizer")
            .field("hinting", &self.hinting)
            .finish_non_exhaustive()
    }
}
