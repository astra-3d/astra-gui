//! Icons: small line drawings, defined as strokes on a 16 × 16 grid.
//!
//! They are drawn by the renderer's line and rectangle primitives at the display's own
//! resolution, so they are sharp at every scale and take any colour. All of them are
//! drawn for Astra. An application defines its own the same way:
//!
//! ```
//! use astra_widgets::{Icon, Stroke};
//!
//! const PIN: Icon = Icon::new(&[
//!     Stroke::Circle((8.0, 6.0), 3.5),
//!     Stroke::Lines(&[(8.0, 9.5), (8.0, 14.0)]),
//! ]);
//! ```

use astra_core::{Color, Point, Rect};
use astra_render::{Border, DisplayList};

/// One part of an [`Icon`], in units of a 16 × 16 grid with its origin at the top left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stroke {
    /// Straight lines through the points, with round ends and corners.
    Lines(&'static [(f32, f32)]),
    /// A cubic Bézier curve: start, two control points, end.
    Curve([(f32, f32); 4]),
    /// A circle's outline: centre and radius.
    Circle((f32, f32), f32),
    /// A filled circle: centre and radius.
    Dot((f32, f32), f32),
    /// A rectangle's outline: top left corner, size and corner radius.
    Rect((f32, f32), (f32, f32), f32),
}

/// A small line drawing. The constants are Astra's own set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Icon {
    strokes: &'static [Stroke],
}

/// Thickness of the strokes, in grid units.
const WIDTH: f32 = 1.3;

use Stroke::{Circle, Curve, Dot, Lines, Rect as Box};

#[allow(missing_docs)]
impl Icon {
    pub const PLUS: Icon = Icon::new(&[
        Lines(&[(8.0, 3.0), (8.0, 13.0)]),
        Lines(&[(3.0, 8.0), (13.0, 8.0)]),
    ]);
    pub const CLOSE: Icon = Icon::new(&[
        Lines(&[(4.0, 4.0), (12.0, 12.0)]),
        Lines(&[(12.0, 4.0), (4.0, 12.0)]),
    ]);
    pub const CHECK: Icon = Icon::new(&[Lines(&[(3.5, 8.5), (6.5, 11.5), (12.5, 4.5)])]);
    pub const SEARCH: Icon = Icon::new(&[
        Circle((7.0, 7.0), 4.25),
        Lines(&[(10.1, 10.1), (13.5, 13.5)]),
    ]);
    pub const MENU: Icon = Icon::new(&[
        Lines(&[(2.5, 4.5), (13.5, 4.5)]),
        Lines(&[(2.5, 8.0), (13.5, 8.0)]),
        Lines(&[(2.5, 11.5), (13.5, 11.5)]),
    ]);
    pub const MORE: Icon = Icon::new(&[
        Dot((3.5, 8.0), 1.1),
        Dot((8.0, 8.0), 1.1),
        Dot((12.5, 8.0), 1.1),
    ]);
    pub const CHEVRON_LEFT: Icon = Icon::new(&[Lines(&[(9.75, 4.0), (5.75, 8.0), (9.75, 12.0)])]);
    pub const CHEVRON_RIGHT: Icon = Icon::new(&[Lines(&[(6.25, 4.0), (10.25, 8.0), (6.25, 12.0)])]);
    pub const CHEVRON_UP: Icon = Icon::new(&[Lines(&[(4.0, 9.75), (8.0, 5.75), (12.0, 9.75)])]);
    pub const CHEVRON_DOWN: Icon = Icon::new(&[Lines(&[(4.0, 6.25), (8.0, 10.25), (12.0, 6.25)])]);
    pub const ARROW_LEFT: Icon = Icon::new(&[
        Lines(&[(13.0, 8.0), (3.0, 8.0)]),
        Lines(&[(7.0, 4.0), (3.0, 8.0), (7.0, 12.0)]),
    ]);
    pub const ARROW_RIGHT: Icon = Icon::new(&[
        Lines(&[(3.0, 8.0), (13.0, 8.0)]),
        Lines(&[(9.0, 4.0), (13.0, 8.0), (9.0, 12.0)]),
    ]);
    pub const ARROW_UP: Icon = Icon::new(&[
        Lines(&[(8.0, 13.0), (8.0, 3.0)]),
        Lines(&[(4.0, 7.0), (8.0, 3.0), (12.0, 7.0)]),
    ]);
    pub const PANEL_LEFT: Icon = Icon::new(&[
        Box((2.0, 3.0), (12.0, 10.0), 2.5),
        Lines(&[(6.25, 3.2), (6.25, 12.8)]),
    ]);
    pub const PANEL_RIGHT: Icon = Icon::new(&[
        Box((2.0, 3.0), (12.0, 10.0), 2.5),
        Lines(&[(9.75, 3.2), (9.75, 12.8)]),
    ]);
    pub const PANEL_BOTTOM: Icon = Icon::new(&[
        Box((2.0, 3.0), (12.0, 10.0), 2.5),
        Lines(&[(2.2, 9.0), (13.8, 9.0)]),
    ]);
    pub const SLIDERS: Icon = Icon::new(&[
        Lines(&[(2.5, 5.0), (8.0, 5.0)]),
        Circle((10.0, 5.0), 1.75),
        Lines(&[(12.0, 5.0), (13.5, 5.0)]),
        Lines(&[(2.5, 11.0), (4.0, 11.0)]),
        Circle((6.0, 11.0), 1.75),
        Lines(&[(8.0, 11.0), (13.5, 11.0)]),
    ]);
    pub const FOLDER: Icon = Icon::new(&[Lines(&[
        (2.0, 12.25),
        (2.0, 4.0),
        (6.0, 4.0),
        (7.5, 5.75),
        (14.0, 5.75),
        (14.0, 12.25),
        (2.0, 12.25),
    ])]);
    pub const CLOCK: Icon = Icon::new(&[
        Circle((8.0, 8.0), 5.75),
        Lines(&[(8.0, 4.75), (8.0, 8.0), (10.25, 9.5)]),
    ]);
    pub const SUN: Icon = Icon::new(&[
        Circle((8.0, 8.0), 2.75),
        Lines(&[(8.0, 1.75), (8.0, 2.75)]),
        Lines(&[(8.0, 13.25), (8.0, 14.25)]),
        Lines(&[(1.75, 8.0), (2.75, 8.0)]),
        Lines(&[(13.25, 8.0), (14.25, 8.0)]),
        Lines(&[(3.6, 3.6), (4.3, 4.3)]),
        Lines(&[(11.7, 11.7), (12.4, 12.4)]),
        Lines(&[(3.6, 12.4), (4.3, 11.7)]),
        Lines(&[(11.7, 4.3), (12.4, 3.6)]),
    ]);
    pub const MOON: Icon = Icon::new(&[
        Curve([(7.0, 2.5), (1.0, 3.5), (1.0, 13.5), (8.0, 13.5)]),
        Curve([(8.0, 13.5), (11.0, 13.5), (13.0, 11.5), (13.5, 9.5)]),
        Curve([(7.0, 2.5), (5.0, 7.0), (9.0, 11.0), (13.5, 9.5)]),
    ]);
    pub const UNDO: Icon = Icon::new(&[
        Lines(&[(5.5, 3.0), (2.5, 6.0), (5.5, 9.0)]),
        Lines(&[(2.5, 6.0), (9.5, 6.0)]),
        Curve([(9.5, 6.0), (14.5, 6.0), (14.5, 13.0), (9.5, 13.0)]),
        Lines(&[(9.5, 13.0), (6.5, 13.0)]),
    ]);
    pub const REDO: Icon = Icon::new(&[
        Lines(&[(10.5, 3.0), (13.5, 6.0), (10.5, 9.0)]),
        Lines(&[(13.5, 6.0), (6.5, 6.0)]),
        Curve([(6.5, 6.0), (1.5, 6.0), (1.5, 13.0), (6.5, 13.0)]),
        Lines(&[(6.5, 13.0), (9.5, 13.0)]),
    ]);
    pub const DICE: Icon = Icon::new(&[
        Box((2.5, 2.5), (11.0, 11.0), 2.5),
        Dot((5.6, 5.6), 0.95),
        Dot((8.0, 8.0), 0.95),
        Dot((10.4, 10.4), 0.95),
    ]);
    pub const PEAKS: Icon = Icon::new(&[
        Lines(&[(1.5, 12.5), (6.0, 4.5), (10.5, 12.5), (1.5, 12.5)]),
        Lines(&[(9.0, 8.5), (10.75, 6.0), (14.5, 12.5), (10.5, 12.5)]),
    ]);
    pub const GRAPH: Icon = Icon::new(&[
        Circle((3.75, 4.0), 1.75),
        Circle((3.75, 12.0), 1.75),
        Circle((12.25, 8.0), 1.75),
        Curve([(5.5, 4.0), (8.5, 4.0), (7.5, 8.0), (10.5, 8.0)]),
        Curve([(5.5, 12.0), (8.5, 12.0), (7.5, 8.0), (10.5, 8.0)]),
    ]);
    pub const CHAT: Icon = Icon::new(&[Lines(&[
        (2.5, 3.0),
        (13.5, 3.0),
        (13.5, 11.0),
        (7.5, 11.0),
        (4.5, 13.75),
        (4.5, 11.0),
        (2.5, 11.0),
        (2.5, 3.0),
    ])]);
    pub const MINIMIZE: Icon = Icon::new(&[Lines(&[(3.5, 8.0), (12.5, 8.0)])]);
    pub const MAXIMIZE: Icon = Icon::new(&[Box((3.5, 3.5), (9.0, 9.0), 1.5)]);
    pub const RESTORE: Icon = Icon::new(&[
        Box((3.0, 5.5), (7.5, 7.5), 1.5),
        Lines(&[(5.75, 3.0), (13.0, 3.0), (13.0, 10.25)]),
    ]);
}

impl Icon {
    /// Every icon of the set with its name, for galleries and pickers.
    pub const ALL: [(&'static str, Icon); 30] = [
        ("Plus", Self::PLUS),
        ("Close", Self::CLOSE),
        ("Check", Self::CHECK),
        ("Search", Self::SEARCH),
        ("Menu", Self::MENU),
        ("More", Self::MORE),
        ("Chevron left", Self::CHEVRON_LEFT),
        ("Chevron right", Self::CHEVRON_RIGHT),
        ("Chevron up", Self::CHEVRON_UP),
        ("Chevron down", Self::CHEVRON_DOWN),
        ("Arrow left", Self::ARROW_LEFT),
        ("Arrow right", Self::ARROW_RIGHT),
        ("Arrow up", Self::ARROW_UP),
        ("Panel left", Self::PANEL_LEFT),
        ("Panel right", Self::PANEL_RIGHT),
        ("Panel bottom", Self::PANEL_BOTTOM),
        ("Sliders", Self::SLIDERS),
        ("Folder", Self::FOLDER),
        ("Clock", Self::CLOCK),
        ("Sun", Self::SUN),
        ("Moon", Self::MOON),
        ("Undo", Self::UNDO),
        ("Redo", Self::REDO),
        ("Dice", Self::DICE),
        ("Peaks", Self::PEAKS),
        ("Graph", Self::GRAPH),
        ("Chat", Self::CHAT),
        ("Minimize", Self::MINIMIZE),
        ("Maximize", Self::MAXIMIZE),
        ("Restore", Self::RESTORE),
    ];

    /// An icon made of `strokes`.
    #[must_use]
    pub const fn new(strokes: &'static [Stroke]) -> Self {
        Self { strokes }
    }

    /// Draws the icon in `area`, a square, in `color`, which should be opaque: strokes
    /// overlap where they meet.
    pub fn paint(&self, list: &mut DisplayList, area: Rect, color: Color) {
        let k = area.width() / 16.0;
        let width = WIDTH * k;
        let at = |(x, y): (f32, f32)| Point::new(area.min.x + x * k, area.min.y + y * k);
        let square = |c: (f32, f32), r: f32| {
            let c = at(c);
            Rect::new(c.x - r, c.y - r, c.x + r, c.y + r)
        };
        for stroke in self.strokes {
            match *stroke {
                Lines(points) => {
                    for pair in points.windows(2) {
                        list.line(at(pair[0]), at(pair[1]), width, color);
                    }
                }
                Curve([a, b, c, d]) => list.cubic(at(a), at(b), at(c), at(d), width, color),
                Circle(center, r) => {
                    // Outlines are drawn inside their rectangle; the stroke is centred.
                    let r = r * k + width / 2.0;
                    list.stroke_rounded_rect(square(center, r), r, Border::new(width, color));
                }
                Dot(center, r) => list.fill_rounded_rect(square(center, r * k), r * k, color),
                Box((x, y), (w, h), r) => {
                    let (a, b) = (at((x, y)), at((x + w, y + h)));
                    let half = width / 2.0;
                    list.stroke_rounded_rect(
                        Rect::new(a.x - half, a.y - half, b.x + half, b.y + half),
                        r * k + half,
                        Border::new(width, color),
                    );
                }
            }
        }
    }
}

/// The square of side `size` centred in `rect`, on whole pixels so that horizontal and
/// vertical strokes look alike.
pub(crate) fn icon_area(rect: Rect, size: f32) -> Rect {
    let c = rect.center();
    Rect::from_xywh(
        (c.x - size / 2.0).round(),
        (c.y - size / 2.0).round(),
        size,
        size,
    )
}
