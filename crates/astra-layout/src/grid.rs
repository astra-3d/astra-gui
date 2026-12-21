//! Shared tracks for row-major grids and two-column forms.
use super::{Align, Extent, SizeHint, distribute, place_across};
use astra_core::{Insets, Rect};

/// Row-major layout with a shared width per column and height per row.
/// The strongest stretch factor in a track controls its share of spare room.
#[derive(Clone, Copy, Debug)]
pub struct GridLayout {
    columns: usize,
    form: bool,
    /// Horizontal gap between cells.
    pub column_gap: f32,
    /// Vertical gap between cells.
    pub row_gap: f32,
    /// Blank space around all cells.
    pub padding: Insets,
    /// Vertical placement of a child shorter than its row.
    pub vertical_align: Align,
}

impl GridLayout {
    /// A grid with at least one column. Incomplete final rows are left aligned.
    #[must_use]
    pub fn new(columns: usize) -> Self {
        Self {
            columns: columns.max(1),
            form: false,
            column_gap: 0.,
            row_gap: 0.,
            padding: Insets::default(),
            vertical_align: Align::Fill,
        }
    }

    /// Label and field pairs. Only the field column receives spare width.
    #[must_use]
    pub fn form() -> Self {
        Self {
            form: true,
            vertical_align: Align::Center,
            ..Self::new(2)
        }
    }

    fn tracks(&self, items: &[SizeHint]) -> (Vec<Extent>, Vec<Extent>) {
        let mut cols = vec![Extent::default(); self.columns.min(items.len())];
        let mut rows = vec![Extent::default(); items.len().div_ceil(self.columns)];
        for (i, item) in items.iter().enumerate() {
            merge(&mut cols[i % self.columns], item.width.sanitized());
            merge(&mut rows[i / self.columns], item.height.sanitized());
        }
        if self.form && cols.len() == 2 {
            cols[0].stretch = 0.;
            cols[1] = cols[1].with_stretch(1.);
        }
        (cols, rows)
    }

    /// Combined size including gaps and outer padding.
    #[must_use]
    pub fn measure(&self, items: &[SizeHint]) -> SizeHint {
        let (cols, rows) = self.tracks(items);
        let p = self.padding;
        SizeHint::new(
            total(&cols, self.column_gap, p.left + p.right),
            total(&rows, self.row_gap, p.top + p.bottom),
        )
    }

    /// Write one rectangle per child in input order.
    pub fn arrange(&self, items: &[SizeHint], rect: Rect, out: &mut Vec<Rect>) {
        out.clear();
        let (mut cols, rows) = self.tracks(items);
        let inner = rect.inset(self.padding);
        // Protect short labels when the field can shrink. A long label still
        // yields at least half of the available width to the field.
        if self.form && cols.len() == 2 {
            let room = inner.width() - self.column_gap.max(0.);
            let budget = (room * 0.5).min(room - cols[1].min);
            cols[0].min = cols[0].min.max(cols[0].preferred.min(budget));
        }
        let xs = tracks(&cols, inner.x(), inner.width(), self.column_gap);
        let ys = tracks(&rows, inner.y(), inner.height(), self.row_gap);
        for (i, item) in items.iter().enumerate() {
            let (x, w) = xs[i % self.columns];
            let (y, h) = ys[i / self.columns];
            let (_, width) = place_across(item.width.sanitized(), w, Align::Fill);
            let (dy, height) = place_across(item.height.sanitized(), h, self.vertical_align);
            out.push(Rect::from_xywh(x, y + dy, width, height));
        }
    }
}

fn merge(track: &mut Extent, cell: Extent) {
    track.min = track.min.max(cell.min);
    track.preferred = track.preferred.max(cell.preferred);
    track.max = track.max.max(cell.max);
    track.stretch = track.stretch.max(cell.stretch);
}

fn total(items: &[Extent], gap: f32, padding: f32) -> Extent {
    let mut e = Extent::fixed(padding + gap.max(0.) * items.len().saturating_sub(1) as f32);
    for item in items {
        e.min += item.min;
        e.preferred += item.preferred;
        e.max += item.max;
        e.stretch = e.stretch.max(item.stretch);
    }
    e
}

fn tracks(items: &[Extent], start: f32, length: f32, gap: f32) -> Vec<(f32, f32)> {
    let gap = gap.max(0.);
    let mut sizes = vec![0.; items.len()];
    let available = length - gap * items.len().saturating_sub(1) as f32;
    let available = if available.is_finite() {
        available
    } else {
        items.iter().map(|e| e.preferred).sum()
    };
    distribute(items, available, &mut sizes);
    let mut pos = start;
    sizes
        .into_iter()
        .map(|size| {
            let pair = (pos, size);
            pos += size + gap;
            pair
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use astra_core::Size;
    #[test]
    fn shared_tracks_respect_padding_gaps_and_partial_rows() {
        let grid = GridLayout {
            column_gap: 6.,
            row_gap: 3.,
            padding: Insets::uniform(4.),
            ..GridLayout::new(2)
        };
        let items = [
            SizeHint::fixed(Size::new(8., 10.)),
            SizeHint::new(Extent::expanding(5., 20.), Extent::fixed(16.)),
            SizeHint::fixed(Size::new(30., 15.)),
        ];
        assert_eq!(grid.measure(&items).preferred(), Size::new(64., 42.));
        let mut rects = vec![];
        grid.arrange(&items, Rect::from_xywh(0., 0., 104., 50.), &mut rects);
        assert_eq!(rects[1], Rect::from_xywh(40., 4., 60., 16.));
        assert_eq!(rects[2], Rect::from_xywh(4., 23., 30., 15.));
        grid.arrange(&[], Rect::ZERO, &mut rects);
        assert!(rects.is_empty());
    }
    #[test]
    fn forms_align_both_controls_even_when_constrained() {
        let grid = GridLayout::form();
        let items = [
            SizeHint::fixed(Size::new(25., 10.)),
            SizeHint::new(Extent::expanding(8., 16.), Extent::fixed(20.)),
            SizeHint::fixed(Size::new(30., 10.)),
            SizeHint::fixed(Size::new(12., 14.)),
        ];
        for w in [0., 45., 120., f32::INFINITY] {
            let mut rects = vec![];
            grid.arrange(&items, Rect::from_xywh(0., 0., w, 100.), &mut rects);
            assert_eq!(rects[0].y(), 5.);
            assert_eq!(rects[1].x(), 30.);
            assert_eq!(rects[3].x(), 30.);
            assert!(rects[1].width().is_finite() && rects[1].width() >= 8.);
        }
    }
}
