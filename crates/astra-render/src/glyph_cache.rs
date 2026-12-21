//! Rasterised glyphs and their places in the atlas texture. CPU-side and tested without a
//! GPU: the renderer applies the uploads and growth this module records.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use astra_text::{GlyphFormat, GlyphKey, GlyphRasterizer, GlyphRun};

/// Atlas width in texels. Fixed, so growing the atlas only adds rows and every existing
/// entry keeps its place.
pub(crate) const ATLAS_WIDTH: u32 = 1024;
/// Height the atlas starts at.
pub(crate) const ATLAS_INITIAL_HEIGHT: u32 = 512;
/// Empty texels kept around each glyph, so neighbours never bleed into each other.
const PADDING: u32 = 1;

/// Where a glyph image is in the atlas and where it goes relative to its origin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AtlasGlyph {
    pub color: bool,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    /// Offset from the glyph origin to the image's left edge.
    pub left: i32,
    /// Offset from the baseline up to the image's top edge.
    pub top: i32,
}

/// The result of looking a glyph up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lookup {
    /// The glyph is in the atlas.
    Ready(AtlasGlyph),
    /// The glyph has nothing to draw, such as a space.
    Empty,
    /// The atlas is full at its maximum size.
    Full,
}

/// A rectangle to fill from the packed upload buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Upload {
    pub color: bool,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub offset: usize,
}

/// Glyph images packed into rows of an atlas.
pub(crate) struct GlyphCache {
    rasterizer: GlyphRasterizer,
    entries: HashMap<GlyphKey, Option<AtlasGlyph>, BuildHasherDefault<FxHasher>>,
    packers: [ShelfPacker; 2],
    max_height: u32,
    /// Uploads recorded since the renderer last took them.
    pub uploads: Vec<Upload>,
    /// Pixel data for `uploads`.
    pub upload_data: Vec<u8>,
    scratch: Vec<u8>,
}

impl GlyphCache {
    /// A cache whose atlas may grow to `max_height` rows.
    pub fn new(max_height: u32) -> Self {
        Self {
            rasterizer: GlyphRasterizer::new(),
            entries: HashMap::default(),
            packers: [
                ShelfPacker::new(ATLAS_WIDTH, ATLAS_INITIAL_HEIGHT.min(max_height)),
                ShelfPacker::new(ATLAS_WIDTH, 1),
            ],
            max_height: max_height.max(ATLAS_INITIAL_HEIGHT),
            uploads: Vec::new(),
            upload_data: Vec::new(),
            scratch: Vec::new(),
        }
    }

    /// The atlas height the entries need. The renderer's texture must be at least this tall.
    pub fn height(&self, color: bool) -> u32 {
        self.packers[usize::from(color)].height
    }

    /// Number of distinct glyph images cached, including empty ones.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Forgets every glyph. The atlas keeps its size; its contents become garbage until
    /// overwritten.
    pub fn clear(&mut self) {
        self.entries.clear();
        for packer in &mut self.packers {
            packer.clear();
        }
        self.uploads.clear();
        self.upload_data.clear();
    }

    /// Switches hinting and forgets every glyph if it changed.
    pub fn set_hinting(&mut self, hinting: bool) {
        if self.rasterizer.hinting() != hinting {
            self.rasterizer.set_hinting(hinting);
            self.clear();
        }
    }

    /// Finds the glyph, rasterising and packing it on first use.
    pub fn get(&mut self, run: &GlyphRun<'_>, key: GlyphKey) -> Lookup {
        if let Some(entry) = self.entries.get(&key) {
            return entry.map_or(Lookup::Empty, Lookup::Ready);
        }
        let Some((placement, format)) =
            self.rasterizer
                .rasterize_image(run, &key, &mut self.scratch)
        else {
            self.entries.insert(key, None);
            return Lookup::Empty;
        };
        if placement.width == 0 || placement.height == 0 {
            self.entries.insert(key, None);
            return Lookup::Empty;
        }
        let (w, h) = (placement.width, placement.height);
        let color = format == GlyphFormat::Color;
        let Some((x, y)) = self.allocate(w, h, color) else {
            return Lookup::Full;
        };
        self.uploads.push(Upload {
            color,
            x,
            y,
            width: w,
            height: h,
            offset: self.upload_data.len(),
        });
        self.upload_data.extend_from_slice(&self.scratch);
        let glyph = AtlasGlyph {
            color,
            x,
            y,
            width: w,
            height: h,
            left: placement.left,
            top: placement.top,
        };
        self.entries.insert(key, Some(glyph));
        Lookup::Ready(glyph)
    }

    /// Finds room for a `w` × `h` image, growing the atlas if needed.
    fn allocate(&mut self, w: u32, h: u32, color: bool) -> Option<(u32, u32)> {
        let packer = &mut self.packers[usize::from(color)];
        loop {
            if let Some(at) = packer.allocate(w + PADDING, h + PADDING) {
                return Some(at);
            }
            if packer.height >= self.max_height {
                return None;
            }
            packer.height = (packer.height * 2).min(self.max_height);
        }
    }
}

/// Packs rectangles into horizontal shelves, top to bottom. Fast, and wastes little space
/// when, as with glyphs of a few sizes, items on a shelf have similar heights.
#[derive(Debug)]
struct ShelfPacker {
    width: u32,
    height: u32,
    shelves: Vec<Shelf>,
    /// Top of the unused space below the last shelf.
    next_y: u32,
}

#[derive(Clone, Copy, Debug)]
struct Shelf {
    y: u32,
    height: u32,
    /// Left edge of the unused space on the shelf.
    next_x: u32,
}

impl ShelfPacker {
    fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            shelves: Vec::new(),
            next_y: 0,
        }
    }

    fn clear(&mut self) {
        self.shelves.clear();
        self.next_y = 0;
    }

    fn allocate(&mut self, w: u32, h: u32) -> Option<(u32, u32)> {
        if w > self.width {
            return None;
        }
        // The tightest shelf that fits, ignoring shelves much taller than the item, which
        // would waste their height.
        let best = self
            .shelves
            .iter_mut()
            .filter(|s| s.height >= h && s.height <= h + h / 2 + 2 && s.next_x + w <= self.width)
            .min_by_key(|s| s.height);
        if let Some(shelf) = best {
            let at = (shelf.next_x, shelf.y);
            shelf.next_x += w;
            return Some(at);
        }
        if self.next_y + h > self.height {
            return None;
        }
        let y = self.next_y;
        self.shelves.push(Shelf {
            y,
            height: h,
            next_x: w,
        });
        self.next_y += h;
        Some((0, y))
    }
}

impl std::fmt::Debug for GlyphCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GlyphCache")
            .field("glyphs", &self.entries.len())
            .field("height", &self.height(false))
            .field("max_height", &self.max_height)
            .field("pending_uploads", &self.uploads.len())
            .finish_non_exhaustive()
    }
}

/// The multiply-rotate hash used by rustc ("FxHash"). Much faster than the default
/// SipHash for small keys, and the keys here are not attacker-controlled.
#[derive(Default, Clone, Copy)]
pub(crate) struct FxHasher {
    hash: u64,
}

impl Hasher for FxHasher {
    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut word = [0u8; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            self.write_u64(u64::from_le_bytes(word));
        }
    }

    fn write_u8(&mut self, i: u8) {
        self.write_u64(u64::from(i));
    }

    fn write_u16(&mut self, i: u16) {
        self.write_u64(u64::from(i));
    }

    fn write_u32(&mut self, i: u32) {
        self.write_u64(u64::from(i));
    }

    fn write_u64(&mut self, i: u64) {
        self.hash = (self.hash.rotate_left(5) ^ i).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }

    fn write_usize(&mut self, i: usize) {
        self.write_u64(i as u64);
    }

    fn finish(&self) -> u64 {
        self.hash
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shelves_pack_left_to_right_then_down() {
        let mut p = ShelfPacker::new(100, 100);
        assert_eq!(p.allocate(40, 10), Some((0, 0)));
        assert_eq!(p.allocate(40, 10), Some((40, 0)));
        // No room left on the first shelf: a new one starts below.
        assert_eq!(p.allocate(40, 10), Some((0, 10)));
        // A much shorter item does not waste a tall shelf.
        assert_eq!(p.allocate(10, 4), Some((0, 20)));
        // Too wide or too tall for the remaining space.
        assert_eq!(p.allocate(101, 1), None);
        assert_eq!(p.allocate(10, 90), None);
    }

    #[test]
    fn packed_rectangles_never_overlap() {
        let mut p = ShelfPacker::new(256, 256);
        let mut placed = Vec::new();
        for i in 0..400u32 {
            let (w, h) = (3 + (i * 7) % 13, 5 + (i * 5) % 11);
            if let Some((x, y)) = p.allocate(w, h) {
                assert!(x + w <= 256 && y + h <= 256);
                placed.push((x, y, w, h));
            }
        }
        assert!(placed.len() > 300);
        for (i, a) in placed.iter().enumerate() {
            for b in &placed[i + 1..] {
                let apart =
                    a.0 + a.2 <= b.0 || b.0 + b.2 <= a.0 || a.1 + a.3 <= b.1 || b.1 + b.3 <= a.1;
                assert!(apart, "{a:?} overlaps {b:?}");
            }
        }
    }

    #[test]
    fn fx_hasher_spreads_nearby_keys() {
        let hash = |v: u64| {
            let mut h = FxHasher::default();
            h.write_u64(v);
            h.finish()
        };
        assert_ne!(hash(1), hash(2));
        assert_ne!(
            hash(1) >> 57,
            hash(2) >> 57,
            "top bits differ, as hashbrown uses them"
        );
    }
}
