//! Layout solvers: pure functions from size hints and available space to rectangles.
//!
//! # Owns
//!
//! - Size hints: minimum, preferred and maximum size and a stretch factor per axis.
//! - Box layout (a row or a column), and stack layout (children on top of each other).
//! - The one-dimensional distribution both are built on, public so that grids and
//!   splitters can share it.
//!
//! Still to come: grid and form layouts, and height-for-width (wrapping text), each in the
//! milestone that first needs it.
//!
//! # Does not own
//!
//! Widgets. `astra-ui` asks widgets for their hints and hands the results back; this crate
//! knows nothing about trees, text or painting.
//!
//! # Model
//!
//! The model is Qt's, not CSS flexbox: every item starts at its preferred size. Spare room
//! goes to items with a stretch factor, in proportion to it, up to their maximum. When
//! room is short, items shrink toward their minimum in proportion to how far they can
//! shrink. Results are whole logical pixels, so neighbouring items never overlap or leave
//! hairline gaps.

use astra_core::{Insets, Rect, Size};

/// A layout direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Axis {
    /// Left to right.
    Horizontal,
    /// Top to bottom.
    Vertical,
}

impl Axis {
    /// The other axis.
    #[must_use]
    pub fn cross(self) -> Self {
        match self {
            Self::Horizontal => Self::Vertical,
            Self::Vertical => Self::Horizontal,
        }
    }
}

/// How an item wants to be sized along one axis, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extent {
    /// Never smaller than this.
    pub min: f32,
    /// The natural size.
    pub preferred: f32,
    /// Never larger than this. `f32::INFINITY` for no limit.
    pub max: f32,
    /// Share of spare room this item takes, relative to its siblings. Zero keeps the item
    /// at its preferred size when there is room to spare.
    pub stretch: f32,
}

impl Extent {
    /// Exactly `size`.
    #[must_use]
    pub const fn fixed(size: f32) -> Self {
        Self {
            min: size,
            preferred: size,
            max: size,
            stretch: 0.0,
        }
    }

    /// Prefers `preferred`, may shrink to `min`, does not grow.
    #[must_use]
    pub const fn new(min: f32, preferred: f32) -> Self {
        Self {
            min,
            preferred,
            max: preferred,
            stretch: 0.0,
        }
    }

    /// Prefers `preferred`, may shrink to `min`, and takes spare room with stretch 1.
    #[must_use]
    pub const fn expanding(min: f32, preferred: f32) -> Self {
        Self {
            min,
            preferred,
            max: f32::INFINITY,
            stretch: 1.0,
        }
    }

    /// The same extent with another stretch factor; a positive factor also lifts `max` to
    /// unlimited if it was equal to `preferred`.
    #[must_use]
    pub fn with_stretch(mut self, stretch: f32) -> Self {
        self.stretch = stretch.max(0.0);
        if self.stretch > 0.0 && self.max <= self.preferred {
            self.max = f32::INFINITY;
        }
        self
    }

    /// The same extent with another maximum.
    #[must_use]
    pub fn with_max(mut self, max: f32) -> Self {
        self.max = max;
        self
    }

    /// Repairs inconsistent values: negative or NaN sizes become 0, and
    /// `min <= preferred <= max` is restored.
    #[must_use]
    pub fn sanitized(self) -> Self {
        let clean = |v: f32| if v.is_nan() || v < 0.0 { 0.0 } else { v };
        let min = clean(self.min);
        let max = clean(self.max).max(min);
        let preferred = clean(self.preferred).clamp(min, max);
        Self {
            min,
            preferred,
            max,
            stretch: clean(self.stretch),
        }
    }

    /// Clamps `size` into `min..=max`.
    #[must_use]
    pub fn clamp(&self, size: f32) -> f32 {
        size.clamp(self.min, self.max.max(self.min))
    }
}

impl Default for Extent {
    /// Nothing: zero size, no growth.
    fn default() -> Self {
        Self::fixed(0.0)
    }
}

/// How an item wants to be sized in both axes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SizeHint {
    /// Horizontal extent.
    pub width: Extent,
    /// Vertical extent.
    pub height: Extent,
}

impl SizeHint {
    /// A hint from two extents.
    #[must_use]
    pub const fn new(width: Extent, height: Extent) -> Self {
        Self { width, height }
    }

    /// Exactly `size`.
    #[must_use]
    pub const fn fixed(size: Size) -> Self {
        Self::new(Extent::fixed(size.width), Extent::fixed(size.height))
    }

    /// The extent along `axis`.
    #[must_use]
    pub fn along(&self, axis: Axis) -> Extent {
        match axis {
            Axis::Horizontal => self.width,
            Axis::Vertical => self.height,
        }
    }

    /// The preferred size.
    #[must_use]
    pub fn preferred(&self) -> Size {
        Size::new(self.width.preferred, self.height.preferred)
    }

    fn from_axes(axis: Axis, main: Extent, cross: Extent) -> Self {
        match axis {
            Axis::Horizontal => Self::new(main, cross),
            Axis::Vertical => Self::new(cross, main),
        }
    }
}

/// Where an item goes when it is smaller than the space it is given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Align {
    /// The start: left or top.
    Start,
    /// Centred.
    Center,
    /// The end: right or bottom.
    End,
    /// Takes the whole space, within its maximum.
    #[default]
    Fill,
}

/// Distributes `available` logical pixels along one axis among `items`, writing each
/// item's size into `sizes`. Sizes are whole pixels and, when the items fit, add up to at
/// most `available`.
///
/// # Panics
///
/// If `sizes` is shorter than `items`.
pub fn distribute(items: &[Extent], available: f32, sizes: &mut [f32]) {
    let sizes = &mut sizes[..items.len()];
    let available = available.max(0.0);
    let items_clean: Vec<Extent> = items.iter().map(|e| e.sanitized()).collect();
    for (size, item) in sizes.iter_mut().zip(&items_clean) {
        *size = item.preferred;
    }
    let total: f32 = sizes.iter().sum();
    if total < available {
        grow(&items_clean, available - total, sizes);
    } else if total > available {
        shrink(&items_clean, total - available, sizes);
    }
    round_preserving_sum(sizes);
}

/// Gives `extra` to items with stretch, in proportion to it, respecting maxima. Items that
/// reach their maximum drop out and the remainder is shared again.
fn grow(items: &[Extent], mut extra: f32, sizes: &mut [f32]) {
    let mut open: Vec<usize> = (0..items.len())
        .filter(|&i| items[i].stretch > 0.0)
        .collect();
    while extra > 0.01 && !open.is_empty() {
        let total_stretch: f32 = open.iter().map(|&i| items[i].stretch).sum();
        let mut given = 0.0;
        open.retain(|&i| {
            let share = extra * items[i].stretch / total_stretch;
            let room = items[i].max - sizes[i];
            let take = share.min(room);
            sizes[i] += take;
            given += take;
            take >= share
        });
        extra -= given;
        if given <= 0.0 {
            break;
        }
    }
}

/// Takes `deficit` from items in proportion to how far each can shrink. If the minimums
/// alone do not fit, every item ends at its minimum.
fn shrink(items: &[Extent], deficit: f32, sizes: &mut [f32]) {
    let shrinkable: f32 = items.iter().map(|e| e.preferred - e.min).sum();
    if shrinkable <= 0.0 {
        return;
    }
    let ratio = (deficit / shrinkable).min(1.0);
    for (size, item) in sizes.iter_mut().zip(items) {
        *size -= (item.preferred - item.min) * ratio;
    }
}

/// Rounds sizes to whole pixels so that running totals round the same way, which keeps
/// the sum and every boundary stable.
fn round_preserving_sum(sizes: &mut [f32]) {
    let mut exact = 0.0f32;
    let mut rounded = 0.0f32;
    for size in sizes.iter_mut() {
        exact += *size;
        let end = exact.round();
        *size = end - rounded;
        rounded = end;
    }
}

/// Places items in a row or a column.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxLayout {
    /// Row (horizontal) or column (vertical).
    pub axis: Axis,
    /// Space between neighbouring items.
    pub spacing: f32,
    /// Space between the layout's edge and its items.
    pub padding: Insets,
    /// Placement of items across the axis.
    pub cross_align: Align,
    /// Placement of the items as a group along the axis when they do not use the whole
    /// length, which happens when no item stretches. `Fill` behaves like `Start`.
    pub main_align: Align,
}

impl BoxLayout {
    /// A row with no spacing or padding, filling its height.
    #[must_use]
    pub fn row() -> Self {
        Self::new(Axis::Horizontal)
    }

    /// A column with no spacing or padding, filling its width.
    #[must_use]
    pub fn column() -> Self {
        Self::new(Axis::Vertical)
    }

    fn new(axis: Axis) -> Self {
        Self {
            axis,
            spacing: 0.0,
            padding: Insets::ZERO,
            cross_align: Align::Fill,
            main_align: Align::Start,
        }
    }

    /// The same layout with `spacing` between items.
    #[must_use]
    pub fn with_spacing(mut self, spacing: f32) -> Self {
        self.spacing = spacing;
        self
    }

    /// The same layout with `padding` inside its edge.
    #[must_use]
    pub fn with_padding(mut self, padding: Insets) -> Self {
        self.padding = padding;
        self
    }

    /// The same layout with another cross-axis alignment.
    #[must_use]
    pub fn with_cross_align(mut self, align: Align) -> Self {
        self.cross_align = align;
        self
    }

    /// The same layout with another main-axis alignment.
    #[must_use]
    pub fn with_main_align(mut self, align: Align) -> Self {
        self.main_align = align;
        self
    }

    fn padding_along(&self, axis: Axis) -> f32 {
        match axis {
            Axis::Horizontal => self.padding.left + self.padding.right,
            Axis::Vertical => self.padding.top + self.padding.bottom,
        }
    }

    /// The hint of the whole layout, from its items' hints.
    #[must_use]
    pub fn measure(&self, items: &[SizeHint]) -> SizeHint {
        let main_pad =
            self.padding_along(self.axis) + self.spacing * items.len().saturating_sub(1) as f32;
        let cross_pad = self.padding_along(self.axis.cross());
        let mut main = Extent {
            min: main_pad,
            preferred: main_pad,
            max: main_pad,
            stretch: 0.0,
        };
        let mut cross = Extent {
            min: cross_pad,
            preferred: cross_pad,
            max: cross_pad,
            stretch: 0.0,
        };
        let mut cross_min = 0.0f32;
        let mut cross_pref = 0.0f32;
        let mut cross_max = 0.0f32;
        for item in items {
            let m = item.along(self.axis).sanitized();
            let c = item.along(self.axis.cross()).sanitized();
            main.min += m.min;
            main.preferred += m.preferred;
            main.max += m.max;
            main.stretch = main.stretch.max(m.stretch);
            cross_min = cross_min.max(c.min);
            cross_pref = cross_pref.max(c.preferred);
            cross_max = cross_max.max(c.max);
            cross.stretch = cross.stretch.max(c.stretch);
        }
        cross.min += cross_min;
        cross.preferred += cross_pref;
        cross.max += cross_max;
        SizeHint::from_axes(self.axis, main, cross)
    }

    /// Places `items` inside `rect`, clearing `out` and writing one rectangle per item.
    pub fn arrange(&self, items: &[SizeHint], rect: Rect, out: &mut Vec<Rect>) {
        out.clear();
        if items.is_empty() {
            return;
        }
        let inner = Rect::new(
            rect.min.x + self.padding.left,
            rect.min.y + self.padding.top,
            (rect.max.x - self.padding.right).max(rect.min.x + self.padding.left),
            (rect.max.y - self.padding.bottom).max(rect.min.y + self.padding.top),
        );
        let (main_start, main_len, cross_start, cross_len) = match self.axis {
            Axis::Horizontal => (inner.min.x, inner.width(), inner.min.y, inner.height()),
            Axis::Vertical => (inner.min.y, inner.height(), inner.min.x, inner.width()),
        };
        let spacing = self.spacing * (items.len() - 1) as f32;
        let extents: Vec<Extent> = items.iter().map(|i| i.along(self.axis)).collect();
        let mut sizes = vec![0.0; items.len()];
        distribute(&extents, main_len - spacing, &mut sizes);

        let used: f32 = sizes.iter().sum::<f32>() + spacing;
        let mut pos = main_start
            + match self.main_align {
                Align::Start | Align::Fill => 0.0,
                Align::Center => ((main_len - used) / 2.0).max(0.0).round(),
                Align::End => (main_len - used).max(0.0),
            };
        for (item, size) in items.iter().zip(sizes) {
            let c = item.along(self.axis.cross()).sanitized();
            let (offset, extent) = place_across(c, cross_len, self.cross_align);
            let r = match self.axis {
                Axis::Horizontal => Rect::from_xywh(pos, cross_start + offset, size, extent),
                Axis::Vertical => Rect::from_xywh(cross_start + offset, pos, extent, size),
            };
            out.push(r);
            pos += size + self.spacing;
        }
    }
}

/// Size and offset of an item across the axis.
fn place_across(c: Extent, available: f32, align: Align) -> (f32, f32) {
    let size = match align {
        Align::Fill => c.clamp(available),
        _ => c.preferred.min(available.max(c.min)),
    }
    .round();
    let offset = match align {
        Align::Start | Align::Fill => 0.0,
        Align::Center => ((available - size) / 2.0).round(),
        Align::End => available - size,
    };
    (offset.max(0.0), size)
}

/// Places every item in the same rectangle, as for stacked pages or overlays.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StackLayout {
    /// Space between the layout's edge and its items.
    pub padding: Insets,
    /// Horizontal placement of items smaller than the space.
    pub align_x: Align,
    /// Vertical placement of items smaller than the space.
    pub align_y: Align,
}

impl StackLayout {
    /// The hint of the whole stack: large enough for its largest item.
    #[must_use]
    pub fn measure(&self, items: &[SizeHint]) -> SizeHint {
        let fold = |axis: Axis, pad: f32| {
            let mut e = Extent::fixed(0.0);
            let mut max = 0.0f32;
            for item in items {
                let x = item.along(axis).sanitized();
                e.min = e.min.max(x.min);
                e.preferred = e.preferred.max(x.preferred);
                max = max.max(x.max);
                e.stretch = e.stretch.max(x.stretch);
            }
            e.max = max.max(e.preferred);
            Extent {
                min: e.min + pad,
                preferred: e.preferred + pad,
                max: e.max + pad,
                stretch: e.stretch,
            }
        };
        SizeHint::new(
            fold(Axis::Horizontal, self.padding.left + self.padding.right),
            fold(Axis::Vertical, self.padding.top + self.padding.bottom),
        )
    }

    /// Places every item inside `rect`, clearing `out` first.
    pub fn arrange(&self, items: &[SizeHint], rect: Rect, out: &mut Vec<Rect>) {
        out.clear();
        let x0 = rect.min.x + self.padding.left;
        let y0 = rect.min.y + self.padding.top;
        let w = (rect.width() - self.padding.left - self.padding.right).max(0.0);
        let h = (rect.height() - self.padding.top - self.padding.bottom).max(0.0);
        for item in items {
            let (ox, iw) = place_across(item.width.sanitized(), w, self.align_x);
            let (oy, ih) = place_across(item.height.sanitized(), h, self.align_y);
            out.push(Rect::from_xywh(x0 + ox, y0 + oy, iw, ih));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sizes(items: &[Extent], available: f32) -> Vec<f32> {
        let mut out = vec![0.0; items.len()];
        distribute(items, available, &mut out);
        out
    }

    #[test]
    fn preferred_sizes_when_there_is_exactly_room() {
        let items = [Extent::new(10.0, 50.0), Extent::new(10.0, 30.0)];
        assert_eq!(sizes(&items, 80.0), [50.0, 30.0]);
    }

    #[test]
    fn spare_room_goes_to_stretch_in_proportion() {
        let items = [
            Extent::new(0.0, 20.0),
            Extent::expanding(0.0, 20.0),
            Extent::expanding(0.0, 20.0).with_stretch(3.0),
        ];
        assert_eq!(sizes(&items, 100.0), [20.0, 30.0, 50.0]);
    }

    #[test]
    fn stretch_respects_maximum_and_redistributes() {
        let items = [
            Extent::expanding(0.0, 10.0).with_max(20.0),
            Extent::expanding(0.0, 10.0),
        ];
        assert_eq!(sizes(&items, 100.0), [20.0, 80.0]);
    }

    #[test]
    fn without_stretch_spare_room_is_left_over() {
        let items = [Extent::new(0.0, 10.0), Extent::new(0.0, 10.0)];
        assert_eq!(sizes(&items, 100.0), [10.0, 10.0]);
    }

    #[test]
    fn short_room_shrinks_in_proportion_to_shrinkability() {
        // Shrinkable: 40 and 10. Deficit 25 is taken 20 and 5.
        let items = [Extent::new(10.0, 50.0), Extent::new(20.0, 30.0)];
        assert_eq!(sizes(&items, 55.0), [30.0, 25.0]);
    }

    #[test]
    fn below_the_minimums_everything_is_at_minimum() {
        let items = [Extent::new(10.0, 50.0), Extent::new(20.0, 30.0)];
        assert_eq!(sizes(&items, 5.0), [10.0, 20.0]);
    }

    #[test]
    fn sizes_are_whole_pixels_and_keep_their_sum() {
        let items = [Extent::expanding(0.0, 0.0); 3];
        let s = sizes(&items, 100.0);
        assert!(s.iter().all(|v| v.fract() == 0.0), "{s:?}");
        assert_eq!(s.iter().sum::<f32>(), 100.0);
    }

    #[test]
    fn bad_input_is_sanitised() {
        let e = Extent {
            min: f32::NAN,
            preferred: -5.0,
            max: 3.0,
            stretch: -1.0,
        }
        .sanitized();
        assert_eq!(e, Extent::new(0.0, 0.0).with_max(3.0));
    }

    #[test]
    fn row_places_items_with_spacing_and_padding() {
        let layout = BoxLayout::row()
            .with_spacing(4.0)
            .with_padding(Insets::uniform(10.0));
        let items = [
            SizeHint::new(Extent::new(0.0, 30.0), Extent::new(0.0, 20.0)),
            SizeHint::new(Extent::expanding(0.0, 30.0), Extent::new(0.0, 20.0)),
        ];
        let mut out = Vec::new();
        layout.arrange(&items, Rect::from_xywh(0.0, 0.0, 200.0, 60.0), &mut out);
        assert_eq!(out[0], Rect::from_xywh(10.0, 10.0, 30.0, 20.0));
        // 180 inner - 4 spacing - 30 = 146 for the stretching item; the cross axis fills
        // only up to the item's maximum (20).
        assert_eq!(out[1], Rect::from_xywh(44.0, 10.0, 146.0, 20.0));
    }

    #[test]
    fn cross_alignment_positions_smaller_items() {
        let items = [SizeHint::fixed(Size::new(10.0, 10.0))];
        let mut out = Vec::new();
        let rect = Rect::from_xywh(0.0, 0.0, 100.0, 50.0);
        BoxLayout::row()
            .with_cross_align(Align::Center)
            .arrange(&items, rect, &mut out);
        assert_eq!(out[0], Rect::from_xywh(0.0, 20.0, 10.0, 10.0));
        BoxLayout::column()
            .with_cross_align(Align::End)
            .with_main_align(Align::Center)
            .arrange(&items, rect, &mut out);
        assert_eq!(out[0], Rect::from_xywh(90.0, 20.0, 10.0, 10.0));
    }

    #[test]
    fn measure_sums_along_and_maxes_across() {
        let layout = BoxLayout::column()
            .with_spacing(5.0)
            .with_padding(Insets::uniform(2.0));
        let items = [
            SizeHint::new(Extent::new(10.0, 40.0), Extent::fixed(20.0)),
            SizeHint::new(Extent::expanding(5.0, 60.0), Extent::fixed(30.0)),
        ];
        let hint = layout.measure(&items);
        assert_eq!(hint.height.preferred, 20.0 + 30.0 + 5.0 + 4.0);
        assert_eq!(hint.width.min, 10.0 + 4.0);
        assert_eq!(hint.width.preferred, 60.0 + 4.0);
        assert_eq!(hint.width.stretch, 1.0);
        assert!(hint.width.max.is_infinite());
    }

    #[test]
    fn stack_overlays_and_aligns() {
        let stack = StackLayout {
            padding: Insets::uniform(5.0),
            align_x: Align::Center,
            align_y: Align::Fill,
        };
        let items = [
            SizeHint::new(Extent::fixed(20.0), Extent::expanding(0.0, 10.0)),
            SizeHint::new(Extent::expanding(0.0, 10.0), Extent::fixed(8.0)),
        ];
        let mut out = Vec::new();
        stack.arrange(&items, Rect::from_xywh(0.0, 0.0, 110.0, 60.0), &mut out);
        assert_eq!(out[0], Rect::from_xywh(45.0, 5.0, 20.0, 50.0));
        assert_eq!(out[1], Rect::from_xywh(50.0, 5.0, 10.0, 8.0));
        let hint = stack.measure(&items);
        assert_eq!(hint.width.preferred, 30.0);
    }
}
