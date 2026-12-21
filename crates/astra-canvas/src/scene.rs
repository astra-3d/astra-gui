//! World coordinates, camera and immutable scene geometry.
use astra_core::{Point, Rect, Vec2};

/// A view centred on a world point. Zoom ranges from 15% to 300%.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// Centre of the view in scene units.
    pub center: Point,
    zoom: f32,
}
impl Default for Camera {
    fn default() -> Self {
        Self::new(Point::ZERO, 1.)
    }
}
impl Camera {
    /// Clamp the scale and reject invalid coordinates.
    #[must_use]
    pub fn new(center: Point, zoom: f32) -> Self {
        let center = if center.x.is_finite() && center.y.is_finite() {
            center
        } else {
            Point::ZERO
        };
        Self {
            center,
            zoom: if zoom.is_nan() {
                1.
            } else {
                zoom.clamp(0.15, 3.)
            },
        }
    }
    /// Logical pixels per scene unit.
    #[must_use]
    pub fn zoom(self) -> f32 {
        self.zoom
    }
    /// Fit content inside a rectangle, without enlarging small scenes.
    #[must_use]
    pub fn fit(bounds: Rect, available: Rect) -> Self {
        if bounds.is_empty() || available.is_empty() {
            return Self::default();
        }
        let scale = (available.width() / bounds.width())
            .min(available.height() / bounds.height())
            .min(1.);
        Self::new(bounds.center(), scale)
    }
    /// Drag the scene by a distance measured in logical pixels.
    #[must_use]
    pub fn pan(self, delta: Vec2) -> Self {
        Self::new(self.center - delta * (1. / self.zoom), self.zoom)
    }
    /// Project a world point into window coordinates.
    #[must_use]
    pub fn project(self, viewport: Rect, point: Point) -> Point {
        viewport.center() + (point - self.center) * self.zoom
    }
    /// Inverse of [Self::project].
    #[must_use]
    pub fn world(self, viewport: Rect, point: Point) -> Point {
        self.center + (point - viewport.center()) * (1. / self.zoom)
    }
    /// Change zoom while keeping the scene point under the pointer stationary.
    #[must_use]
    pub fn zoom_at(self, viewport: Rect, point: Point, zoom: f32) -> Self {
        let next = Self::new(self.center, zoom);
        Self::new(
            self.world(viewport, point) - (point - viewport.center()) * (1. / next.zoom),
            next.zoom,
        )
    }
    /// Scene rectangle visible through this viewport.
    #[must_use]
    pub fn visible(self, viewport: Rect) -> Rect {
        let min = self.world(viewport, viewport.min);
        let max = self.world(viewport, viewport.max);
        Rect::new(min.x, min.y, max.x, max.y)
    }
}

/// A scene provides a spatial index in back-to-front paint order.
pub trait Scene: 'static {
    /// Stable IDs and bounds for hit testing, culling and selection.
    fn index(&self) -> &SpatialIndex;
    /// World bounds used for automatic framing, including non-selectable decorations.
    fn bounds(&self) -> Rect {
        self.index().bounds()
    }
}

#[derive(Debug)]
struct Branch {
    bounds: Rect,
    children: Option<[usize; 2]>,
    range: std::ops::Range<usize>,
}

/// Packed bounding volume tree. Build once when geometry changes, query on navigation.
/// Item indices refer to insertion order, independent of the tree's spatial order.
#[derive(Debug, Default)]
pub struct SpatialIndex {
    items: Vec<(u64, Rect)>,
    order: Vec<usize>,
    branches: Vec<Branch>,
}
impl Scene for SpatialIndex {
    fn index(&self) -> &Self {
        self
    }
}
impl SpatialIndex {
    /// Build from unique application IDs and world-space bounds. Empty entries are ignored.
    pub fn new(items: impl IntoIterator<Item = (u64, Rect)>) -> Self {
        let items: Vec<_> = items.into_iter().collect();
        let order: Vec<_> = items
            .iter()
            .enumerate()
            .filter(|(_, (_, r))| {
                !r.is_empty()
                    && [r.x(), r.y(), r.max.x, r.max.y]
                        .iter()
                        .all(|v| v.is_finite())
            })
            .map(|(i, _)| i)
            .collect();
        let mut tree = Self {
            items,
            order,
            branches: Vec::new(),
        };
        if !tree.order.is_empty() {
            tree.build(0..tree.order.len());
        }
        tree
    }
    fn build(&mut self, range: std::ops::Range<usize>) -> usize {
        let slice = &mut self.order[range.clone()];
        let bounds = slice
            .iter()
            .map(|&i| self.items[i].1)
            .reduce(Rect::union)
            .unwrap();
        let index = self.branches.len();
        self.branches.push(Branch {
            bounds,
            children: None,
            range: range.clone(),
        });
        if slice.len() > 8 {
            let coord = |i: usize| {
                let p = self.items[i].1.center();
                if bounds.width() >= bounds.height() {
                    p.x
                } else {
                    p.y
                }
            };
            let mid = slice.len() / 2;
            slice.select_nth_unstable_by(mid, |&a, &b| coord(a).total_cmp(&coord(b)));
            let pivot = range.start + mid;
            let children = [self.build(range.start..pivot), self.build(pivot..range.end)];
            self.branches[index].children = Some(children);
        }
        index
    }
    /// Complete bounds or the empty rectangle.
    #[must_use]
    pub fn bounds(&self) -> Rect {
        self.branches.first().map_or(Rect::ZERO, |b| b.bounds)
    }
    /// Entries in paint order.
    #[must_use]
    pub fn items(&self) -> &[(u64, Rect)] {
        &self.items
    }
    /// Query overlapping entries, reusing the caller's storage.
    pub fn query(&self, area: Rect, out: &mut Vec<usize>) {
        out.clear();
        if !area.is_empty() && !self.branches.is_empty() {
            self.visit(0, area, out);
            out.sort_unstable();
        }
    }
    fn visit(&self, i: usize, area: Rect, out: &mut Vec<usize>) {
        let branch = &self.branches[i];
        if branch.bounds.intersect(area).is_empty() {
            return;
        }
        if let Some([a, b]) = branch.children {
            self.visit(a, area, out);
            self.visit(b, area, out);
        } else {
            out.extend(
                self.order[branch.range.clone()]
                    .iter()
                    .copied()
                    .filter(|&j| !self.items[j].1.intersect(area).is_empty()),
            );
        }
    }
    /// Topmost item containing a scene point.
    #[must_use]
    pub fn hit(&self, p: Point) -> Option<u64> {
        fn find(index: &SpatialIndex, i: usize, p: Point) -> Option<usize> {
            let b = &index.branches[i];
            if !b.bounds.contains(p) {
                return None;
            }
            if let Some([a, c]) = b.children {
                find(index, a, p).max(find(index, c, p))
            } else {
                index.order[b.range.clone()]
                    .iter()
                    .copied()
                    .filter(|&j| index.items[j].1.contains(p))
                    .max()
            }
        }
        self.branches.first()?;
        find(self, 0, p).map(|j| self.items[j].0)
    }
}
