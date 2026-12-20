//! Glyph rasterisation into 8-bit coverage masks.

use swash::scale::{Render, ScaleContext, Source};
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

/// Rasterises glyphs into coverage masks: one byte per pixel, 0 transparent, 255 opaque.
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
    /// returns where the image goes. Returns `None` if the glyph has no outline (a space,
    /// or a colour glyph, which is not supported yet) or the font cannot be read. A glyph
    /// with an outline but no visible pixels gives a zero-sized placement.
    pub fn rasterize(
        &mut self,
        run: &GlyphRun<'_>,
        key: &GlyphKey,
        out: &mut Vec<u8>,
    ) -> Option<GlyphPlacement> {
        let font = run.font();
        let font_ref = swash::FontRef::from_index(font.data, font.index as usize)?;
        let mut scaler = self
            .context
            .builder(font_ref)
            .size(f32::from_bits(key.ppem_bits))
            .hint(self.hinting)
            .normalized_coords(run.normalized_coords())
            .build();
        let mut render = Render::new(&[Source::Outline]);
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
        Some(GlyphPlacement {
            left: image.placement.left,
            top: image.placement.top,
            width: image.placement.width,
            height: image.placement.height,
        })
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
