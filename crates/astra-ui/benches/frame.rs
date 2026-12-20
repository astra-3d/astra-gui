//! UI frame cost: building a tree, the first frame, and the frames that follow a change.
//!
//! Run with `cargo bench -p astra-ui --bench frame`. Prints medians of wall-clock times
//! from a release build, with no benchmarking framework, like the renderer benchmarks.
//! Only the UI thread's work is measured: drawing the display list is the renderer's
//! benchmark.
//!
//! The tree is a property-panel-like grid: 100 columns of 100 rows, each row a widget
//! whose height and colour are signals, 10,101 widgets in all.

use std::time::{Duration, Instant};

use astra_core::{Color, Point, Size};
use astra_layout::{BoxLayout, Extent, SizeHint};
use astra_reactive::{Signal, signal};
use astra_text::FontSystem;
use astra_ui::{ArrangeCx, Element, InputEvent, MeasureCx, PaintCx, Ui, Widget};

const COLUMNS: usize = 100;
const ROWS: usize = 100;
const RUNS: usize = 40;

struct Boxed(BoxLayout);

impl Widget for Boxed {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        self.0.measure(cx.child_hints())
    }

    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let mut rects = Vec::new();
        self.0.arrange(cx.child_hints(), cx.rect(), &mut rects);
        for (i, r) in rects.into_iter().enumerate() {
            cx.place_child(i, r);
        }
    }
}

struct Row {
    height: Signal<f32>,
    color: Signal<Color>,
}

impl Widget for Row {
    fn measure(&mut self, _cx: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(
            Extent::expanding(4.0, 10.0),
            Extent::fixed(self.height.get()),
        )
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let rect = cx.rect();
        let color = if cx.is_hovered() {
            Color::WHITE
        } else {
            self.color.get()
        };
        cx.list().fill_rounded_rect(rect, 2.0, color);
    }
}

struct Tree {
    ui: Ui,
    heights: Vec<Signal<f32>>,
    colors: Vec<Signal<Color>>,
}

fn build() -> Tree {
    let mut heights = Vec::new();
    let mut colors = Vec::new();
    let columns = (0..COLUMNS).map(|_| {
        Element::new(Boxed(BoxLayout::column().with_spacing(1.0))).children((0..ROWS).map(|_| {
            let (height, color) = (signal(14.0), signal(Color::from_hex(0x303030)));
            heights.push(height);
            colors.push(color);
            Element::new(Row { height, color })
        }))
    });
    let root = Element::new(Boxed(BoxLayout::row().with_spacing(1.0))).children(columns);
    let mut ui = Ui::new(FontSystem::without_system_fonts(), root);
    ui.set_size(Size::new(1600.0, 1500.0));
    Tree {
        ui,
        heights,
        colors,
    }
}

fn median(mut samples: Vec<Duration>) -> Duration {
    samples.sort();
    samples[samples.len() / 2]
}

fn ms(d: Duration) -> String {
    format!("{:.3} ms", d.as_secs_f64() * 1000.0)
}

fn main() {
    let mut build_times = Vec::new();
    let mut first_frames = Vec::new();
    for _ in 0..RUNS / 4 {
        let start = Instant::now();
        let mut tree = build();
        build_times.push(start.elapsed());
        let start = Instant::now();
        tree.ui.frame(Duration::ZERO);
        first_frames.push(start.elapsed());
    }

    let mut tree = build();
    let (_, stats) = tree.ui.frame(Duration::ZERO);
    let widgets = stats.measured;
    let commands = tree.ui.display_list().len();

    let mut sample = |name: &str, change: &mut dyn FnMut(&mut Tree, usize)| {
        let mut times = Vec::new();
        let mut last = Default::default();
        for i in 0..RUNS {
            let start = Instant::now();
            change(&mut tree, i);
            let (_, stats) = tree.ui.frame(Duration::ZERO);
            times.push(start.elapsed());
            last = stats;
        }
        println!(
            "{name:<44} {:>10}   measured {:>5}, arranged {:>5}, painted {:>5}",
            ms(median(times)),
            last.measured,
            last.arranged,
            last.painted
        );
    };

    println!("{widgets} widgets, {commands} display-list commands\n");
    println!("{:<44} {:>10}", "build the tree", ms(median(build_times)));
    println!("{:<44} {:>10}", "first frame", ms(median(first_frames)));
    sample("idle frame", &mut |_, _| {});
    sample("one colour signal changes", &mut |t, i| {
        let c = if i % 2 == 0 {
            Color::BLACK
        } else {
            Color::WHITE
        };
        t.colors[5_050].set(c);
    });
    sample("100 colour signals change", &mut |t, i| {
        let c = if i % 2 == 0 {
            Color::BLACK
        } else {
            Color::WHITE
        };
        for k in 0..100 {
            t.colors[k * 101].set(c);
        }
    });
    sample(
        "one height signal changes (column relayout)",
        &mut |t, i| {
            t.heights[5_050].set(if i % 2 == 0 { 20.0 } else { 14.0 });
        },
    );
    sample("pointer moves to another row (hover)", &mut |t, i| {
        let y = if i % 2 == 0 { 100.0 } else { 130.0 };
        t.ui.handle_input(InputEvent::PointerMove(Point::new(805.0, y)));
    });
    sample("window resized (full relayout)", &mut |t, i| {
        let w = if i % 2 == 0 { 1700.0 } else { 1600.0 };
        t.ui.set_size(Size::new(w, 1500.0));
    });
}
