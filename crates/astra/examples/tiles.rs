//! A grid of tiles that respond to hover, press, focus and a shared counter: the UI core
//! end to end, before the standard widgets exist.
//!
//! ```sh
//! cargo run -p astra --example tiles
//! ```
//!
//! Colours are written here because themes arrive with the standard widgets; real
//! widgets take every colour from `astra-style`.

use std::sync::Arc;

use astra::layout::{Align, BoxLayout, Extent, SizeHint};
use astra::reactive::{Signal, signal};
use astra::text::{FontSystem, LayoutOptions, TextLayout};
use astra::ui::{ArrangeCx, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Widget};
use astra::{
    Color, CursorIcon, FontFamily, Insets, Key, NamedKey, Point, PointerButton, TextStyle,
};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/NotoSans-Regular.ttf");

/// A box layout as a widget.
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

/// A tile that counts its clicks into a shared total.
struct Tile {
    clicks: Signal<u32>,
    total: Signal<u32>,
    text: Option<(u32, Arc<TextLayout>)>,
}

impl Widget for Tile {
    fn measure(&mut self, _cx: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(
            Extent::expanding(60.0, 120.0),
            Extent::expanding(40.0, 80.0),
        )
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let rect = cx.rect();
        let fill = if cx.is_pressed() {
            Color::from_hex(0x2B6CB0)
        } else if cx.is_hovered() {
            Color::from_hex(0x3A3A3A)
        } else {
            Color::from_hex(0x2A2A2A)
        };
        let border = if cx.has_focus() {
            Color::from_hex(0x4299E1)
        } else {
            Color::from_hex(0x444444)
        };
        cx.list().rounded_rect(
            rect,
            6.0,
            fill,
            Some(astra::render::Border::new(1.0, border)),
        );
        let clicks = self.clicks.get();
        if self.text.as_ref().is_none_or(|(n, _)| *n != clicks) {
            let layout = cx.fonts().layout(
                &clicks.to_string(),
                &TextStyle::new(FontFamily::named("Noto Sans"), 18.0),
                LayoutOptions::default(),
            );
            self.text = Some((clicks, Arc::new(layout)));
        }
        let (_, layout) = self.text.as_ref().expect("laid out above");
        let size = layout.size();
        let origin = Point::new(
            (rect.center().x - size.width / 2.0).round(),
            (rect.center().y - size.height / 2.0).round(),
        );
        cx.list().text(origin, layout, Color::from_hex(0xF4F4F5));
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        let activate = match event {
            Event::PointerMove { .. } => {
                cx.set_cursor(CursorIcon::Pointer);
                return Propagation::Stop;
            }
            Event::PointerDown {
                button: PointerButton::Primary,
                ..
            } => return Propagation::Stop,
            Event::PointerUp {
                button: PointerButton::Primary,
                position,
            } => cx.rect().contains(*position),
            Event::Key(k)
                if k.pressed && (k.key.is(NamedKey::Space) || k.key.is(NamedKey::Enter)) =>
            {
                true
            }
            _ => false,
        };
        if activate {
            self.clicks.update(|c| *c += 1);
            self.total.update(|t| *t += 1);
            Propagation::Stop
        } else {
            Propagation::Continue
        }
    }

    fn accepts_focus(&self) -> bool {
        true
    }
}

/// Shows the shared total, and resets everything on Escape.
struct Total {
    total: Signal<u32>,
}

impl Widget for Total {
    fn measure(&mut self, _cx: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0.0, 100.0), Extent::fixed(24.0))
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let text = format!(
            "Total clicks: {}  ·  Tab moves focus, Space clicks",
            self.total.get()
        );
        let layout = Arc::new(cx.fonts().layout(
            &text,
            &TextStyle::new(FontFamily::named("Noto Sans"), 13.0),
            LayoutOptions::default(),
        ));
        let rect = cx.rect();
        cx.list().text(
            Point::new(rect.min.x, rect.min.y + 4.0),
            &layout,
            Color::from_hex(0xA1A1AA),
        );
    }

    fn event(&mut self, _cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        if let Event::Key(k) = event
            && k.pressed
            && k.key == Key::Named(NamedKey::Escape)
        {
            self.total.set(0);
            return Propagation::Stop;
        }
        Propagation::Continue
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let options = astra::app::AppOptions {
        window: astra::app::WindowOptions {
            title: "Astra tiles".into(),
            ..Default::default()
        },
        // `--exit-after SECONDS`, for measuring how many frames an idle window draws.
        exit_after: std::env::args()
            .skip_while(|a| a != "--exit-after")
            .nth(1)
            .and_then(|s| s.parse().ok())
            .map(std::time::Duration::from_secs_f32),
        ..Default::default()
    };
    let report = astra::run_ui(
        options,
        || {
            let mut fonts = FontSystem::without_system_fonts();
            fonts.register_font(FONT.to_vec());
            fonts
        },
        || {
            let total = signal(0);
            let rows = (0..3).map(|_| {
                Element::new(Boxed(BoxLayout::row().with_spacing(12.0))).children((0..4).map(
                    |_| {
                        Element::new(Tile {
                            clicks: signal(0),
                            total,
                            text: None,
                        })
                    },
                ))
            });
            Element::new(Boxed(
                BoxLayout::column()
                    .with_spacing(12.0)
                    .with_padding(Insets::uniform(16.0))
                    .with_cross_align(Align::Fill),
            ))
            .child(Total { total })
            .children(rows)
        },
    )?;
    eprintln!("{} frames on {}", report.frames, report.adapter);
    Ok(())
}
