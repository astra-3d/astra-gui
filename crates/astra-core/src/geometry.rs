//! Geometry in logical pixels.
//!
//! All types are plain `Copy` values in `f32`. The y axis points down, as on screen.

use std::ops::{Add, Mul, Neg, Sub};

/// A position in 2D space.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    /// Horizontal coordinate, growing to the right.
    pub x: f32,
    /// Vertical coordinate, growing downwards.
    pub y: f32,
}

impl Point {
    /// The origin.
    pub const ZERO: Self = Self::new(0.0, 0.0);

    /// Creates a point.
    #[must_use]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// A displacement in 2D space.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2 {
    /// Horizontal component.
    pub x: f32,
    /// Vertical component.
    pub y: f32,
}

impl Vec2 {
    /// The zero displacement.
    pub const ZERO: Self = Self::new(0.0, 0.0);

    /// Creates a displacement.
    #[must_use]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

impl Add<Vec2> for Point {
    type Output = Point;
    fn add(self, v: Vec2) -> Point {
        Point::new(self.x + v.x, self.y + v.y)
    }
}

impl Sub<Vec2> for Point {
    type Output = Point;
    fn sub(self, v: Vec2) -> Point {
        Point::new(self.x - v.x, self.y - v.y)
    }
}

impl Sub for Point {
    type Output = Vec2;
    fn sub(self, other: Point) -> Vec2 {
        Vec2::new(self.x - other.x, self.y - other.y)
    }
}

impl Add for Vec2 {
    type Output = Vec2;
    fn add(self, other: Vec2) -> Vec2 {
        Vec2::new(self.x + other.x, self.y + other.y)
    }
}

impl Neg for Vec2 {
    type Output = Vec2;
    fn neg(self) -> Vec2 {
        Vec2::new(-self.x, -self.y)
    }
}

impl Mul<f32> for Vec2 {
    type Output = Vec2;
    fn mul(self, s: f32) -> Vec2 {
        Vec2::new(self.x * s, self.y * s)
    }
}

/// A width and a height.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    /// Horizontal extent.
    pub width: f32,
    /// Vertical extent.
    pub height: f32,
}

impl Size {
    /// The empty size.
    pub const ZERO: Self = Self::new(0.0, 0.0);

    /// Creates a size.
    #[must_use]
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }

    /// Returns true if either extent is zero, negative or NaN.
    #[must_use]
    pub fn is_empty(self) -> bool {
        !(self.width > 0.0 && self.height > 0.0)
    }
}

/// An axis-aligned rectangle, stored as its minimum and maximum corners.
///
/// A rectangle whose maximum is not strictly greater than its minimum on both axes is
/// empty. Operations that can produce an empty rectangle, such as [`Rect::intersect`],
/// return one instead of failing; check with [`Rect::is_empty`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    /// The top-left corner.
    pub min: Point,
    /// The bottom-right corner.
    pub max: Point,
}

impl Rect {
    /// The empty rectangle at the origin.
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0, 0.0);

    /// A rectangle so large that it contains any coordinate the UI will produce.
    /// Used as "no clip".
    pub const EVERYTHING: Self = Self::new(-1.0e9, -1.0e9, 1.0e9, 1.0e9);

    /// Creates a rectangle from its edges.
    #[must_use]
    pub const fn new(x0: f32, y0: f32, x1: f32, y1: f32) -> Self {
        Self {
            min: Point::new(x0, y0),
            max: Point::new(x1, y1),
        }
    }

    /// Creates a rectangle from its top-left corner and size.
    #[must_use]
    pub const fn from_xywh(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self::new(x, y, x + width, y + height)
    }

    /// Creates a rectangle from its top-left corner and size.
    #[must_use]
    pub const fn from_origin_size(origin: Point, size: Size) -> Self {
        Self::from_xywh(origin.x, origin.y, size.width, size.height)
    }

    /// The left edge.
    #[must_use]
    pub const fn x(self) -> f32 {
        self.min.x
    }

    /// The top edge.
    #[must_use]
    pub const fn y(self) -> f32 {
        self.min.y
    }

    /// The horizontal extent. Negative for an inverted rectangle.
    #[must_use]
    pub fn width(self) -> f32 {
        self.max.x - self.min.x
    }

    /// The vertical extent. Negative for an inverted rectangle.
    #[must_use]
    pub fn height(self) -> f32 {
        self.max.y - self.min.y
    }

    /// The width and height.
    #[must_use]
    pub fn size(self) -> Size {
        Size::new(self.width(), self.height())
    }

    /// The centre point.
    #[must_use]
    pub fn center(self) -> Point {
        Point::new(
            (self.min.x + self.max.x) * 0.5,
            (self.min.y + self.max.y) * 0.5,
        )
    }

    /// Returns true if the rectangle has no area.
    #[must_use]
    pub fn is_empty(self) -> bool {
        self.size().is_empty()
    }

    /// Returns true if `p` lies inside the rectangle. The minimum edges are inclusive and
    /// the maximum edges exclusive, so adjacent rectangles never both contain a point.
    #[must_use]
    pub fn contains(self, p: Point) -> bool {
        p.x >= self.min.x && p.x < self.max.x && p.y >= self.min.y && p.y < self.max.y
    }

    /// Returns true if `other` lies entirely inside this rectangle.
    #[must_use]
    pub fn contains_rect(self, other: Rect) -> bool {
        other.min.x >= self.min.x
            && other.min.y >= self.min.y
            && other.max.x <= self.max.x
            && other.max.y <= self.max.y
    }

    /// The overlap of two rectangles, which is empty if they do not overlap.
    #[must_use]
    pub fn intersect(self, other: Rect) -> Rect {
        Rect::new(
            self.min.x.max(other.min.x),
            self.min.y.max(other.min.y),
            self.max.x.min(other.max.x),
            self.max.y.min(other.max.y),
        )
    }

    /// Returns true if the rectangles share some area.
    #[must_use]
    pub fn overlaps(self, other: Rect) -> bool {
        !self.intersect(other).is_empty()
    }

    /// The smallest rectangle containing both.
    #[must_use]
    pub fn union(self, other: Rect) -> Rect {
        Rect::new(
            self.min.x.min(other.min.x),
            self.min.y.min(other.min.y),
            self.max.x.max(other.max.x),
            self.max.y.max(other.max.y),
        )
    }

    /// Moves the rectangle by `v`.
    #[must_use]
    pub fn translate(self, v: Vec2) -> Rect {
        Rect {
            min: self.min + v,
            max: self.max + v,
        }
    }

    /// Grows the rectangle by `dx` on the left and right and `dy` on the top and bottom.
    /// Negative values shrink it.
    #[must_use]
    pub fn inflate(self, dx: f32, dy: f32) -> Rect {
        Rect::new(
            self.min.x - dx,
            self.min.y - dy,
            self.max.x + dx,
            self.max.y + dy,
        )
    }

    /// Shrinks the rectangle by `insets`.
    #[must_use]
    pub fn inset(self, insets: Insets) -> Rect {
        Rect::new(
            self.min.x + insets.left,
            self.min.y + insets.top,
            self.max.x - insets.right,
            self.max.y - insets.bottom,
        )
    }

    /// Multiplies every coordinate by `s`, for example to convert logical to physical pixels.
    #[must_use]
    pub fn scale(self, s: f32) -> Rect {
        Rect::new(
            self.min.x * s,
            self.min.y * s,
            self.max.x * s,
            self.max.y * s,
        )
    }

    /// Rounds every edge to the nearest whole number. Used to align shapes with the
    /// physical pixel grid.
    #[must_use]
    pub fn round(self) -> Rect {
        Rect::new(
            self.min.x.round(),
            self.min.y.round(),
            self.max.x.round(),
            self.max.y.round(),
        )
    }
}

/// Distances inward from each edge of a rectangle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    /// From the top edge.
    pub top: f32,
    /// From the right edge.
    pub right: f32,
    /// From the bottom edge.
    pub bottom: f32,
    /// From the left edge.
    pub left: f32,
}

impl Insets {
    /// No inset.
    pub const ZERO: Self = Self::uniform(0.0);

    /// The same inset on every edge.
    #[must_use]
    pub const fn uniform(v: f32) -> Self {
        Self {
            top: v,
            right: v,
            bottom: v,
            left: v,
        }
    }

    /// `horizontal` on the left and right, `vertical` on the top and bottom.
    #[must_use]
    pub const fn symmetric(horizontal: f32, vertical: f32) -> Self {
        Self {
            top: vertical,
            right: horizontal,
            bottom: vertical,
            left: horizontal,
        }
    }
}

/// The radius of each corner of a rounded rectangle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CornerRadii {
    /// Top-left corner.
    pub top_left: f32,
    /// Top-right corner.
    pub top_right: f32,
    /// Bottom-right corner.
    pub bottom_right: f32,
    /// Bottom-left corner.
    pub bottom_left: f32,
}

impl CornerRadii {
    /// Square corners.
    pub const ZERO: Self = Self::uniform(0.0);

    /// The same radius on every corner.
    #[must_use]
    pub const fn uniform(r: f32) -> Self {
        Self {
            top_left: r,
            top_right: r,
            bottom_right: r,
            bottom_left: r,
        }
    }

    /// Rounds the top corners only, as for a tab or a card header.
    #[must_use]
    pub const fn top(r: f32) -> Self {
        Self {
            top_left: r,
            top_right: r,
            bottom_right: 0.0,
            bottom_left: 0.0,
        }
    }

    /// Rounds the bottom corners only.
    #[must_use]
    pub const fn bottom(r: f32) -> Self {
        Self {
            top_left: 0.0,
            top_right: 0.0,
            bottom_right: r,
            bottom_left: r,
        }
    }

    /// Returns true if every corner is square.
    #[must_use]
    pub fn is_zero(self) -> bool {
        self.top_left <= 0.0
            && self.top_right <= 0.0
            && self.bottom_right <= 0.0
            && self.bottom_left <= 0.0
    }

    /// Multiplies every radius by `s`.
    #[must_use]
    pub fn scale(self, s: f32) -> Self {
        Self {
            top_left: self.top_left * s,
            top_right: self.top_right * s,
            bottom_right: self.bottom_right * s,
            bottom_left: self.bottom_left * s,
        }
    }

    /// Adds `d` to every non-zero radius, never going below zero. Grows the corners of an
    /// outset shape (such as a spread shadow) so they stay concentric with the original.
    #[must_use]
    pub fn expand(self, d: f32) -> Self {
        let f = |r: f32| if r > 0.0 { (r + d).max(0.0) } else { 0.0 };
        Self {
            top_left: f(self.top_left),
            top_right: f(self.top_right),
            bottom_right: f(self.bottom_right),
            bottom_left: f(self.bottom_left),
        }
    }

    /// Limits every radius to half the shorter side of `size` and to zero from below, so
    /// that the corners of a small rectangle never overlap.
    #[must_use]
    pub fn clamp_to(self, size: Size) -> Self {
        let limit = (size.width.min(size.height) * 0.5).max(0.0);
        let f = |r: f32| r.clamp(0.0, limit);
        Self {
            top_left: f(self.top_left),
            top_right: f(self.top_right),
            bottom_right: f(self.bottom_right),
            bottom_left: f(self.bottom_left),
        }
    }

    /// The radii as `[top_left, top_right, bottom_right, bottom_left]`.
    #[must_use]
    pub const fn to_array(self) -> [f32; 4] {
        [
            self.top_left,
            self.top_right,
            self.bottom_right,
            self.bottom_left,
        ]
    }
}

impl From<f32> for CornerRadii {
    fn from(r: f32) -> Self {
        Self::uniform(r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intersect_of_disjoint_rects_is_empty() {
        let a = Rect::from_xywh(0.0, 0.0, 10.0, 10.0);
        let b = Rect::from_xywh(20.0, 0.0, 10.0, 10.0);
        assert!(a.intersect(b).is_empty());
        assert!(!a.overlaps(b));
    }

    #[test]
    fn intersect_and_union() {
        let a = Rect::from_xywh(0.0, 0.0, 10.0, 10.0);
        let b = Rect::from_xywh(5.0, 5.0, 10.0, 10.0);
        assert_eq!(a.intersect(b), Rect::new(5.0, 5.0, 10.0, 10.0));
        assert_eq!(a.union(b), Rect::new(0.0, 0.0, 15.0, 15.0));
    }

    #[test]
    fn contains_is_half_open() {
        let r = Rect::from_xywh(0.0, 0.0, 10.0, 10.0);
        assert!(r.contains(Point::new(0.0, 0.0)));
        assert!(!r.contains(Point::new(10.0, 5.0)));
    }

    #[test]
    fn nan_size_is_empty() {
        assert!(Size::new(f32::NAN, 4.0).is_empty());
        assert!(Size::new(0.0, 4.0).is_empty());
        assert!(!Size::new(1.0, 4.0).is_empty());
    }

    #[test]
    fn radii_are_clamped_to_half_the_short_side() {
        let r = CornerRadii::uniform(50.0).clamp_to(Size::new(40.0, 10.0));
        assert_eq!(r, CornerRadii::uniform(5.0));
        let r = CornerRadii::uniform(-3.0).clamp_to(Size::new(40.0, 10.0));
        assert_eq!(r, CornerRadii::ZERO);
    }

    #[test]
    fn expanding_radii_keeps_square_corners_square() {
        let r = CornerRadii::top(4.0).expand(2.0);
        assert_eq!(r, CornerRadii::top(6.0));
        let r = CornerRadii::uniform(4.0).expand(-10.0);
        assert_eq!(r, CornerRadii::ZERO);
    }
}
