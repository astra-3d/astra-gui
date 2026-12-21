//! A small procedural terrain and its contour lines: the content the studio shows.

use astra::Point;
use std::sync::LazyLock;

/// The highest possible elevation, in metres.
pub const SUMMIT: f32 = 2400.0;

/// What shapes the terrain.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// Width of the area shown, in kilometres.
    pub extent: f32,
    /// Difference between valleys and peaks, 0 to 1.
    pub relief: f32,
    /// How strongly the ground folds into ridges, 0 to 1.
    pub ridges: f32,
    /// How rough the ground is up close, 0 to 1.
    pub roughness: f32,
    pub seed: u32,
}

impl Shape {
    /// Elevation in metres at `x`, `y`, in kilometres from the area's centre.
    pub fn elevation(&self, x: f32, y: f32) -> f32 {
        // Bending the plane first gives valleys that wander instead of round hills.
        let bend = 0.55;
        let wx = x + bend * noise(x * 0.45 + 7.1, y * 0.45, self.seed ^ 0x51);
        let wy = y + bend * noise(x * 0.45, y * 0.45 + 3.7, self.seed ^ 0xA7);
        let (mut sum, mut amplitude, mut frequency, mut total) = (0.0, 1.0, 0.34, 0.0);
        for octave in 0..5 {
            let n = noise(
                wx * frequency,
                wy * frequency,
                self.seed.wrapping_add(octave),
            );
            let ridge = 1.0 - 2.4 * n.abs();
            sum += amplitude * (1.5 * n * (1.0 - self.ridges) + ridge * self.ridges * 0.8);
            total += amplitude;
            amplitude *= 0.22 + 0.34 * self.roughness;
            frequency *= 2.05;
        }
        let level = 0.46 + 0.95 * self.relief * sum / total;
        level.clamp(0.0, 1.0) * SUMMIT
    }
}

/// Unit vectors all around: finding a sine and a cosine for each corner of each cell would
/// take most of the time.
static DIRECTIONS: LazyLock<Vec<[f32; 2]>> = LazyLock::new(|| {
    let turn = |i: usize| i as f32 / 1024.0 * std::f32::consts::TAU;
    (0..1024).map(|i| [turn(i).cos(), turn(i).sin()]).collect()
});

/// Gradient noise in about -0.7 to 0.7, smooth, zero on average.
fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let directions = &**DIRECTIONS;
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let corner = |ix: f32, iy: f32| {
        let mut h = (ix as i32 as u32).wrapping_mul(0x9E37_79B1)
            ^ (iy as i32 as u32).wrapping_mul(0x85EB_CA77)
            ^ seed.wrapping_mul(0xC2B2_AE3D);
        h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
        h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
        h ^= h >> 15;
        let [cos, sin] = directions[(h >> 22) as usize];
        cos * (x - ix) + sin * (y - iy)
    };
    let fade = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let top = lerp(corner(x0, y0), corner(x0 + 1.0, y0), fade(fx));
    let bottom = lerp(corner(x0, y0 + 1.0), corner(x0 + 1.0, y0 + 1.0), fade(fx));
    lerp(top, bottom, fade(fy))
}

/// Elevations sampled on a grid.
pub struct Grid {
    columns: usize,
    step: f32,
    heights: Vec<f32>,
}

impl Grid {
    /// Samples `shape` over a `width` by `height` pixel area, every `step` pixels.
    pub fn sample(shape: &Shape, width: f32, height: f32, step: f32) -> Self {
        let columns = (width / step).ceil() as usize + 1;
        let rows = (height / step).ceil() as usize + 1;
        let km = shape.extent / width;
        let heights = (0..rows * columns)
            .map(|i| {
                let (x, y) = ((i % columns) as f32 * step, (i / columns) as f32 * step);
                shape.elevation((x - width / 2.0) * km, (y - height / 2.0) * km)
            })
            .collect();
        Self {
            columns,
            step,
            heights,
        }
    }

    /// Calls `segment` with each piece of the contour lines that are multiples of
    /// `interval`: the line's number and the piece's ends, in pixels.
    pub fn contours(&self, interval: f32, mut segment: impl FnMut(u32, Point, Point)) {
        let rows = self.heights.len() / self.columns;
        for row in 0..rows - 1 {
            for column in 0..self.columns - 1 {
                let i = row * self.columns + column;
                let corners = [
                    self.heights[i],
                    self.heights[i + 1],
                    self.heights[i + self.columns + 1],
                    self.heights[i + self.columns],
                ];
                let low = corners.iter().copied().fold(f32::INFINITY, f32::min);
                let high = corners.iter().copied().fold(0.0, f32::max);
                let first = (low / interval).floor() as u32 + 1;
                let last = (high / interval).ceil() as u32;
                for line in first..last {
                    self.cell(row, column, &corners, line as f32 * interval, |a, b| {
                        segment(line, a, b);
                    });
                }
            }
        }
    }

    /// The pieces of the line at `level` through one cell, whose corners go clockwise
    /// from the top left.
    fn cell(
        &self,
        row: usize,
        column: usize,
        corners: &[f32; 4],
        level: f32,
        mut segment: impl FnMut(Point, Point),
    ) {
        const OFFSETS: [(f32, f32); 4] = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        let mut crossings = [Point::new(0.0, 0.0); 4];
        let mut count = 0;
        for side in 0..4 {
            let next = (side + 1) % 4;
            let (a, b) = (corners[side], corners[next]);
            if (a >= level) == (b >= level) {
                continue;
            }
            let t = (level - a) / (b - a);
            let ((ax, ay), (bx, by)) = (OFFSETS[side], OFFSETS[next]);
            crossings[count] = Point::new(
                (column as f32 + ax + (bx - ax) * t) * self.step,
                (row as f32 + ay + (by - ay) * t) * self.step,
            );
            count += 1;
        }
        if count >= 2 {
            segment(crossings[0], crossings[1]);
        }
        if count == 4 {
            segment(crossings[2], crossings[3]);
        }
    }
}

/// A piece of a contour line: the line's number and the ends.
pub type Piece = (u32, Point, Point);

/// The contour lines of a map, in units of its width. A map that changes size, as it does
/// while a drawer slides, is then drawn again without computing them again.
#[derive(Default)]
pub struct Lines {
    /// The shape sampled, the columns, and the height in eighths of the width.
    key: Option<(Shape, usize, usize)>,
    grid: Option<Grid>,
    /// The pieces last asked for, per slot, with their interval.
    pieces: [(f32, Vec<Piece>); 2],
    /// How often the shape was sampled.
    #[cfg(test)]
    samples: usize,
}

impl Lines {
    /// Gets ready for a map of `width` by `height` pixels with a sample at least every
    /// `step` pixels. The sizes go in stages, so most changes of size sample nothing.
    pub fn prepare(&mut self, shape: &Shape, width: f32, height: f32, step: f32) {
        let columns = ((width / step).ceil().max(1.0) as usize).next_multiple_of(64);
        let eighths = (height / width * 8.0).ceil().max(1.0) as usize;
        let key = (*shape, columns, eighths);
        if self.key != Some(key) {
            self.key = Some(key);
            let height = eighths as f32 / 8.0;
            self.grid = Some(Grid::sample(shape, 1.0, height, 1.0 / columns as f32));
            self.pieces = Default::default();
            #[cfg(test)]
            {
                self.samples += 1;
            }
        }
    }

    /// The lines at the multiples of `interval`. They run from 0 to 1 across, and down
    /// from the middle of the map in both directions. Each slot keeps one interval.
    pub fn at(&mut self, slot: usize, interval: f32) -> &[Piece] {
        let (kept, pieces) = &mut self.pieces[slot];
        if let (Some(grid), Some((_, _, eighths))) = (&self.grid, self.key)
            && *kept != interval
        {
            *kept = interval;
            pieces.clear();
            let middle = eighths as f32 / 16.0;
            grid.contours(interval, |line, a, b| {
                let centred = |p: Point| Point::new(p.x, p.y - middle);
                pieces.push((line, centred(a), centred(b)));
            });
        }
        pieces
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHAPE: Shape = Shape {
        extent: 12.0,
        relief: 0.8,
        ridges: 0.5,
        roughness: 0.5,
        seed: 3,
    };

    #[test]
    fn contour_ends_lie_at_their_elevation() {
        let grid = Grid::sample(&SHAPE, 300.0, 200.0, 2.0);
        let (mut pieces, mut error) = (0, 0.0);
        grid.contours(100.0, |line, a, b| {
            pieces += 1;
            let km = SHAPE.extent / 300.0;
            let middle = Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
            let h = SHAPE.elevation((middle.x - 150.0) * km, (middle.y - 100.0) * km);
            error += (h - line as f32 * 100.0).abs();
        });
        assert!(pieces > 200, "{pieces}");
        // Off by a little where the ground creases inside a cell, but not on average.
        let mean = error / pieces as f32;
        assert!(mean < 6.0, "{mean} m");
    }

    #[test]
    fn a_map_that_changes_size_keeps_its_lines() {
        let mut lines = Lines::default();
        // A drawer of 300 pixels slides out over 30 frames.
        for i in 0..30 {
            lines.prepare(&SHAPE, 1000.0 - i as f32 * 10.0, 600.0, 4.0);
            assert!(lines.at(0, 100.0).len() > 200);
        }
        assert!(lines.samples <= 4, "{}", lines.samples);
        // Where the lines are does not depend on the size.
        let (_, a, b) = lines.at(0, 100.0)[50];
        let line = lines.at(0, 100.0)[50].0;
        let km = SHAPE.extent;
        let (x, y) = ((a.x + b.x) / 2.0 - 0.5, (a.y + b.y) / 2.0);
        let h = SHAPE.elevation(x * km, y * km);
        assert!((h - line as f32 * 100.0).abs() < 20.0, "{h} {line}");
    }

    #[test]
    fn elevations_stay_in_range_and_follow_the_seed() {
        let other = Shape { seed: 4, ..SHAPE };
        let mut differs = false;
        for i in 0..400 {
            let (x, y) = ((i % 20) as f32 * 0.7 - 7.0, (i / 20) as f32 * 0.7 - 7.0);
            let h = SHAPE.elevation(x, y);
            assert!((0.0..=SUMMIT).contains(&h));
            differs |= (h - other.elevation(x, y)).abs() > 50.0;
        }
        assert!(differs);
    }
}
