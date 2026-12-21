//! The widget gallery: every standard widget in its states, side by side, built only from
//! Astra's public API. The application owns the values; the widgets edit them.

use astra::layout::{Align, Axis};
use astra::reactive::{memo, signal};
use astra::style::TextRole;
use astra::ui::Element;
use astra::widgets::{
    Button, CheckBox, ComboBox, Flex, Icon, IconButton, Label, NavItem, NumberField, Panel,
    PanelKind, ScrollArea, Section, Slider, Tabs, TextField, TitleBar, Toggle, Tooltip, TreeItem,
    TreeView,
};
use astra::{Color, Insets};

const MIX: [&str; 4] = ["Replace", "Add", "Max", "Min"];

/// The gallery: three columns of sections on the window background.
pub fn root(light: bool) -> Element {
    let column = |children: Vec<Element>| {
        Flex::column()
            .spacing(12.0)
            .cross_align(Align::Fill)
            .with(children)
    };
    let columns = Flex::row().spacing(16.0).with([
        column(vec![buttons(), checks(), toggles(), icons()]),
        column(vec![combos(), sliders(), fields(), navigation()]),
        column(vec![activity(), library(), scrolling()]),
    ]);
    Element::new(Panel::new(PanelKind::Base)).child(
        Flex::column().with([
            TitleBar::new().with([Label::new("Astra widget gallery")
                .role(TextRole::Title)
                .into()]),
            Flex::column()
                .padding(Insets {
                    top: 0.,
                    ..Insets::uniform(16.)
                })
                .with([Tabs::with_pages(
                    [
                        ("Controls", columns),
                        ("Documents & shell", documents()),
                        ("Layout & input", layout_and_input()),
                        ("Inspector", inspector(light)),
                        ("3D View", crate::relief::gallery()),
                    ],
                    signal(0),
                )]),
        ]),
    )
}

fn buttons() -> Element {
    Section::new("Buttons").with([
        Tooltip::new("Buttons click on release inside; Escape cancels")
            .with(Button::new("Generate", || {})),
        Button::new("Apply", || {}).primary().into(),
        Button::new("Disabled", || {}).disabled(true).into(),
    ])
}

fn checks() -> Element {
    Section::new("Check boxes").with([
        CheckBox::new("Checked", signal(true)).into(),
        CheckBox::new("Unchecked", signal(false)).into(),
        CheckBox::new("Disabled", signal(true))
            .disabled(true)
            .into(),
    ])
}

fn toggles() -> Element {
    Section::new("Toggles").with([
        Toggle::new(signal(true)).label("Snap to grid").into(),
        Toggle::new(signal(false)).label("Show links").into(),
        Toggle::new(signal(true))
            .label("Disabled")
            .disabled(true)
            .into(),
    ])
}

fn combos() -> Element {
    Section::new("Combo boxes").with([
        ComboBox::new(MIX, signal(0)).label("Mix Method").into(),
        ComboBox::new(MIX, signal(2))
            .label("Disabled")
            .disabled(true)
            .into(),
        ComboBox::new(["Linear", "Smoothstep", "Cubic"], signal(1))
            .named("Interpolation")
            .into(),
    ])
}

fn sliders() -> Element {
    Section::new("Sliders").with([
        Slider::new("Strength", signal(0.35), 0.0..=1.0)
            .precision(3)
            .into(),
        Slider::new("Octaves", signal(8.0), 1.0..=16.0)
            .step(1.0)
            .precision(0)
            .into(),
        Slider::new("Disabled", signal(0.5), 0.0..=1.0)
            .disabled(true)
            .into(),
    ])
}

fn fields() -> Element {
    Section::new("Text fields").with([
        TextField::new(signal("Thermal erosion".to_owned()))
            .named("Process")
            .into(),
        TextField::new(signal(String::new()))
            .placeholder("Search nodes")
            .into(),
        TextField::new(signal("Disabled".to_owned()))
            .disabled(true)
            .into(),
    ])
}

fn icons() -> Element {
    let rows: Vec<Element> = Icon::ALL
        .chunks(8)
        .map(|row| {
            Flex::row().spacing(4.0).with(
                row.iter().map(|&(name, icon)| {
                    Tooltip::new(name).with(IconButton::new(icon, name, || {}))
                }),
            )
        })
        .collect();
    Section::new("Icons").with(rows)
}

fn navigation() -> Element {
    let open = signal(0);
    let row = move |i: usize, icon, name: &str, note: &str| -> Element {
        NavItem::new(name, move || open.set(i))
            .icon(icon)
            .note(note)
            .selected(memo(move || open.get() == i))
            .into()
    };
    Section::new("Navigation").with([
        row(0, Icon::CHAT, "Renderer notes", "2d"),
        row(
            1,
            Icon::FOLDER,
            "A name too long for its row ends early, before the note at its right side",
            "14d",
        ),
        row(2, Icon::CLOCK, "History", "1mo"),
    ])
}

fn activity() -> Element {
    use astra::widgets::{Spinner, TextArea};
    let loading = signal(false);
    let disabled = signal(false);
    let text = signal("Example query".to_string());
    let start = move || loading.set(true);
    Section::new("Control states").with([
        Flex::row().spacing(12.).cross_align(Align::Center).with([
            Toggle::new(loading).label("Loading").into(),
            Toggle::new(disabled).label("Disabled").into(),
            Spinner::new().running(loading).into(),
        ]),
        Flex::row().spacing(8.).with([
            Button::new("Search", start)
                .primary()
                .loading(loading)
                .disabled(disabled)
                .into(),
            IconButton::new(Icon::SEARCH, "Run query", start)
                .loading(loading)
                .disabled(disabled)
                .into(),
        ]),
        TextField::new(text)
            .named("Search")
            .disabled(disabled)
            .loading(loading)
            .into(),
        TextArea::new(signal(String::new()))
            .placeholder("Additional instructions")
            .loading(loading)
            .disabled(disabled)
            .into(),
    ])
}

/// A foldable tree that a text field filters, and the denser variants of other controls.
fn library() -> Element {
    let filter = signal(String::new());
    let chosen = signal(usize::MAX);
    let snap = signal(true);
    let group = |name: &str, color, leaves: &[&str]| {
        TreeItem::branch(name, leaves.iter().map(|n| TreeItem::leaf(*n)).collect()).tint(color)
    };
    let items = std::rc::Rc::new(vec![
        group(
            "Noise",
            Color::from_hex(0x2F9E8F),
            &["Smooth", "Ridged", "Cells"],
        ),
        group("Erosion", Color::from_hex(0xC8642C), &["Water", "Wind"]),
        group("Export", Color::from_hex(0x7D7D88), &["Image", "Mesh"]),
    ]);
    let folded = signal(std::collections::BTreeSet::from([vec![2]]));
    Section::new("Tree and dense controls").with([
        TextField::new(filter)
            .placeholder("Filter the tree…")
            .into(),
        TreeView::new(items, folded)
            .named("Nodes")
            .filter(filter)
            .into(),
        NumberField::new("Seed", signal(3.), 0.0..=99.)
            .precision(0)
            .step(1.)
            .steppers()
            .into(),
        Slider::new("Angle", signal(45.), 0.0..=360.)
            .precision(0)
            .unit("°")
            .into(),
        ComboBox::new(["Height", "Water"], chosen)
            .named("Layer")
            .placeholder("Choose a layer…")
            .into(),
        Button::new("Snap to grid", move || snap.update(|s| *s = !*s))
            .selected(snap)
            .into(),
    ])
}

fn scrolling() -> Element {
    let rows = (1..=40).map(|i| {
        Slider::new(format!("Layer {i}"), signal(f64::from(i) / 40.0), 0.0..=1.0)
            .precision(2)
            .into()
    });
    Section::new("Scroll area").with([ScrollArea::new().with(
        Flex::column()
            .spacing(4.0)
            .padding(Insets {
                top: 0.0,
                right: 12.0,
                bottom: 0.0,
                left: 0.0,
            })
            .with(rows),
    )])
}
fn documents() -> Element {
    use astra::widgets::{
        CodeBlock, ContextMenu, Dialog, Dropdown, MarkdownView, Menu, MenuBar, MenuEntry, Message,
        MessageList, ProgressBar, RichText, SearchPalette, SettingsDialog, SettingsGroup,
        SplashScreen, Splitter, StatusBar, TextArea, Toast, ToolRail,
    };
    let title = signal("Example document".to_owned());
    let notice = signal("Ready".to_owned());
    let selected = signal(0);
    let fraction = signal(0.64f32);
    let locked = signal(false);
    let notifications = signal(true);
    let pane = signal(820.);
    let formats = ["Markdown", "Plain text"];
    let actions = Menu::dropdown("Document", move || {
        Dropdown::new(vec![
            MenuEntry::item("New", Icon::PLUS, move |_| {
                notice.set("New document".into())
            }),
            MenuEntry::item("Rename", Icon::FOLDER, move |cx| {
                Dialog::input(cx, "Rename", title)
            })
            .detail(title.get_untracked())
            .disabled(locked.get_untracked()),
            MenuEntry::item("Save", Icon::CHECK, move |_| {
                notice.set("Document saved".into())
            }),
            MenuEntry::submenu(
                "File format",
                Icon::SLIDERS,
                vec![
                    MenuEntry::item("Markdown", None, move |_| selected.set(0))
                        .selected(selected.get_untracked() == 0),
                    MenuEntry::item("Plain text", None, move |_| selected.set(1))
                        .selected(selected.get_untracked() == 1),
                    MenuEntry::item("PDF", None, |_| {}).disabled(true),
                ],
            ),
            MenuEntry::separator(),
            MenuEntry::item("Close", Icon::CLOSE, move |_| {
                notice.set("Document closed".into())
            }),
        ])
        .searchable("Search commands", "No matching commands")
    });
    let tools = ToolRail::with([
        Tooltip::new("Find command").with(IconButton::with_context(
            Icon::SEARCH,
            "Find command",
            move |cx| {
                SearchPalette::open(
                    cx,
                    vec![
                        ("Format".into(), "Markdown".into()),
                        ("Format".into(), "Plain text".into()),
                        ("Layout".into(), "Reset divider".into()),
                        ("Progress".into(), "Reset progress".into()),
                    ],
                    move |index| match index {
                        0 | 1 => selected.set(index),
                        2 => pane.set(820.),
                        _ => fraction.set(0.),
                    },
                )
            },
        )),
        Tooltip::new("Notify").with(
            Button::with_context("!", |cx| {
                Toast::show(cx, "Notification", std::time::Duration::from_secs(2))
            })
            .disabled(memo(move || !notifications.get())),
        ),
        IconButton::new(Icon::PLUS, "Increase progress", move || {
            fraction.update(|f| *f = (*f + 0.1).min(1.))
        })
        .into(),
        IconButton::new(Icon::UNDO, "Reset progress", move || fraction.set(0.)).into(),
    ]);
    let text = Flex::column().spacing(12.).with([
        Section::new("Rich text").with([RichText::new("Wrap ")
            .bold("bold")
            .plain(" and ")
            .italic("italic")
            .plain(" text. ")
            .link("Open example", "Astra")
            .on_link(move |url| notice.set(url.into()))
            .into()]),
        Section::new("Markdown").with([MarkdownView::new(
            "**Document preview**\n\n- An *emphasized* phrase\n- A short `code` span",
        )
        .into()]),
        Section::new("Code block").with([CodeBlock::new(
            "rust",
            "fn main() {\n    println!(\"Hello, Astra!\");\n}",
        )
        .into()]),
        Section::new("Message list").with([MessageList::new(signal(vec![
            Message::User("Hello".into()),
            Message::Assistant("Welcome to **Astra**.".into()),
        ]))
        .into()]),
    ]);
    let dialogs = Section::new("Dialogs").with([
        Button::with_context("Message", |cx| {
            Dialog::message(cx, "Message", "The document is ready.")
        })
        .into(),
        Button::with_context("Error", |cx| Dialog::error(cx, "This is an example error.")).into(),
        Button::with_context("Rename", move |cx| Dialog::input(cx, "Rename", title))
            .disabled(locked)
            .into(),
        Button::with_context("Choose", move |cx| {
            Dialog::choice(
                cx,
                "File format",
                vec!["Markdown".into(), "Plain text".into()],
                selected,
            )
        })
        .into(),
        Button::with_context("Settings", move |cx| {
            SettingsDialog::open(
                cx,
                "Changes apply immediately to the current document and workspace.",
                |panel| {
                    panel.section(
                        "Document",
                        "name title edit rename lock file format markdown plain text",
                        SettingsGroup::new("File details")
                            .row(
                                "Title",
                                "Shown in the document menu.",
                                TextField::new(title).disabled(locked),
                            )
                            .row(
                                "Lock title",
                                "Prevent edits and renaming.",
                                Toggle::new(locked),
                            )
                            .row(
                                "File format",
                                "Choose the default format for this document.",
                                ComboBox::new(formats, selected),
                            ),
                    );
                    panel.section(
                        "Workspace",
                        "notification toast divider reset layout",
                        SettingsGroup::new("Tools and layout")
                            .row(
                                "Notifications",
                                "Enable the notification button in the tool rail.",
                                Toggle::new(notifications),
                            )
                            .row(
                                "Panel layout",
                                "Restore the default divider position.",
                                Button::new("Reset layout", move || pane.set(820.)),
                            ),
                    );
                    panel.footer(Label::new("Astra widget gallery").role(TextRole::Muted));
                },
            )
        })
        .into(),
        Button::with_context("About", |cx| Dialog::about(cx, "Astra", astra::VERSION)).into(),
    ]);
    let controls = Flex::column().spacing(12.).with([
        dialogs,
        Section::new("Multiline input").with([
            TextArea::new(title)
                .named("Document")
                .disabled(locked)
                .into(),
            TextArea::new(signal(String::new()))
                .placeholder("Disabled")
                .disabled(true)
                .into(),
        ]),
        Section::new("Splash screen").with([SplashScreen::view("Loading workspace", fraction)]),
    ]);
    Flex::column().spacing(8.).with([
        MenuBar::with([
            actions.clone(),
            Menu::new("View", ["Preview", "Source"], move |i| {
                notice.set(["Preview", "Source"][i].into())
            }),
        ]),
        Flex::row().spacing(16.).with([
            tools,
            Splitter::new(Axis::Horizontal, pane)
                .minimum(300., 320.)
                .with(
                    ScrollArea::new()
                        .auto_hide()
                        .with(ContextMenu::wrap(actions, text)),
                    ScrollArea::new().auto_hide().with(controls),
                ),
        ]),
        StatusBar::with([
            Flex::row()
                .padding(Insets {
                    right: 12.,
                    ..Default::default()
                })
                .with([Label::new(notice).into()]),
            Flex::row()
                .padding(Insets {
                    right: 12.,
                    ..Default::default()
                })
                .with([
                    Label::new(memo(move || formats[selected.get()].to_string()))
                        .role(TextRole::Muted)
                        .into(),
                ]),
            ProgressBar::new(fraction).into(),
        ]),
    ])
}

fn layout_and_input() -> Element {
    use astra::widgets::{Form, Grid};
    let name = signal("Alpine ridge".to_owned());
    let revision = signal(0usize);
    let draft = signal("example".to_owned());
    let versions = (1..=120)
        .map(|i| format!("Revision {i:03}"))
        .collect::<Vec<_>>();
    let form = Section::new("Project settings").with([
        Form::new().spacing(16., 10.).with([
            ("Name", TextField::new(name).into()),
            ("Version", ComboBox::new(versions, revision).into()),
            (
                "Password",
                TextField::new(draft)
                    .password()
                    .placeholder("Enter a sample value")
                    .into(),
            ),
        ]),
        Label::new("Each dot represents one character.")
            .role(TextRole::Muted)
            .into(),
    ]);
    let channels = Section::new("Export layers").with([
        Grid::new(2).spacing(14., 10.).with(
            [
                "Height",
                "Surface normals",
                "Flow",
                "Ambient occlusion",
                "Slope",
                "Vegetation density",
            ]
            .into_iter()
            .enumerate()
            .map(|(i, label)| CheckBox::new(label, signal(i < 3)).into()),
        ),
        Toggle::new(signal(true))
            .label("Preserve the source resolution when exporting individual layers")
            .into(),
    ]);
    let header = Grid::new(2).spacing(16., 16.).with([form, channels]);
    let toolbar = Section::new("Revision history").with([
        Label::new(memo(move || {
            format!("{}   /   Revision {:03}", name.get(), revision.get() + 1)
        }))
        .role(TextRole::Title)
        .into(),
        ScrollArea::horizontal().with(
            Flex::row()
                .spacing(6.)
                .padding(Insets {
                    bottom: 12.,
                    ..Insets::default()
                })
                .with((0..120).map(|i| {
                    Button::new(format!("Rev {:03}", i + 1), move || revision.set(i)).into()
                })),
        ),
        Label::new("Scroll horizontally or press Tab to move between revisions.")
            .role(TextRole::Muted)
            .into(),
    ]);
    let status = signal("🌲  Forest".to_owned());
    let tags = Section::new("Colour glyphs and tooltips").with([
        Label::new(memo(move || format!("Selected biome     {}", status.get())))
            .role(TextRole::Title)
            .into(),
        Grid::new(3).spacing(10., 8.).with(
            [
                ("🌲  Forest", "Forest\nDense canopy and mossy ground cover."),
                (
                    "🏔️  Alpine",
                    "Alpine\nHigh slopes with exposed rock above the tree line.",
                ),
                (
                    "🌊  Coast",
                    "Coast\nCliffs, sandy beaches and shallow water.",
                ),
                (
                    "🌵  Desert",
                    "Desert\nDry terrain with dunes and sparse vegetation.",
                ),
                (
                    "🌋  Volcanic",
                    "Volcanic\nLava channels and dark basalt ridges.",
                ),
                ("❄️  Tundra", "Tundra\nFrozen ground and low shrubs."),
            ]
            .into_iter()
            .map(|(name, hint)| {
                Tooltip::new(hint).with(Button::new(name, move || status.set(name.to_owned())))
            }),
        ),
        Label::new("Hover over a biome and move to the next one to compare descriptions.")
            .role(TextRole::Muted)
            .into(),
    ]);
    ScrollArea::new().with(Flex::column().spacing(14.).with([header, toolbar, tags]))
}

fn load_palette(path: &std::path::Path) -> Result<astra::widgets::Gradient, String> {
    use std::io::Read;
    const LIMIT: u64 = 8192;
    let error = |e: std::io::Error| format!("Could not read the palette. {e}");
    if !path.metadata().map_err(error)?.is_file() {
        return Err("Choose a palette text file.".into());
    }
    let mut text = String::new();
    std::fs::File::open(path)
        .map_err(error)?
        .take(LIMIT + 1)
        .read_to_string(&mut text)
        .map_err(error)?;
    if text.len() as u64 > LIMIT {
        return Err("Choose a palette up to 8 KiB.".into());
    }
    parse_palette(&text)
}

fn parse_palette(text: &str) -> Result<astra::widgets::Gradient, String> {
    let mut colors = Vec::new();
    for (line, s) in text.lines().enumerate() {
        let s = s.trim();
        if !s.is_empty() {
            colors.push(
                astra::Color::parse_hex(s)
                    .ok_or_else(|| format!("Line {} needs a HEX color.", line + 1))?,
            );
        }
    }
    if !(2..=64).contains(&colors.len()) {
        return Err("Use 2 to 64 HEX colors, one per line.".into());
    }
    let last = (colors.len() - 1) as f32;
    let stops: Vec<_> = colors
        .into_iter()
        .enumerate()
        .map(|(i, c)| (i as f32 / last, c))
        .collect();
    astra::widgets::Gradient::new(stops).ok_or_else(|| "Invalid palette.".into())
}

#[test]
fn palette_import_reads_the_sample_and_rejects_invalid_entries() {
    let sample =
        load_palette(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("palette.txt"))
            .unwrap();
    assert_eq!(sample.stops().len(), 5);
    assert_eq!(sample.sample(0.5), astra::Color::from_hex(0x7bbd67));
    let alpha = parse_palette(" #000\r\n\n#ff00aa80 ").unwrap();
    assert_eq!(alpha.sample(1.).to_rgba8(), [255, 0, 170, 128]);
    assert!(parse_palette("#fff").is_err());
    assert!(parse_palette(&"#fff\n".repeat(65)).is_err());
    assert!(parse_palette("#fff\nwrong").unwrap_err().contains("Line 2"));
}

/// A live print study driven entirely by the inspector controls.
fn inspector(light: bool) -> Element {
    use astra::widgets::{
        ArrayEditor, ColorPicker, Curve, CurveEditor, Dialog, FilePathField, Gradient,
        GradientEditor, LinkedSliders, NumberField, PointEditor, Property, PropertyPanel, RangeBar,
        Splitter, Toast, VectorEditor, XYPad,
    };
    let initial_curve = || {
        Curve::new([
            astra::Point::ZERO,
            astra::Point::new(0.28, 0.22),
            astra::Point::new(0.72, 0.8),
            astra::Point::new(1., 1.),
        ])
        .unwrap()
        .smooth(true)
    };
    let initial_gradient = move || {
        if light {
            Gradient::new([
                (0., astra::Color::from_hex(0xad5706)),
                (0.5, astra::Color::from_hex(0xb42568)),
                (1., astra::Color::from_hex(0x147298)),
            ])
            .unwrap()
        } else {
            Gradient::default()
        }
    };
    let sample = || std::path::PathBuf::from("apps/showcase/palette.txt");
    let path = signal(sample());
    let show_grid = signal(true);
    let grid_size = signal(48.);
    let weight = signal(1usize);
    let opacity = signal(1.);
    let initial_points = || vec![astra::Point::new(0.36, 0.67), astra::Point::new(0.64, 0.33)];
    let initial_mask = || {
        std::array::from_fn(|row| {
            std::array::from_fn(|col| {
                let x = (col as f32 - 8.5) / 9.;
                let y = (row as f32 - 3.) / 3.5;
                (2. - x * x - y * y).clamp(0.25, 1.)
            })
        })
    };
    let origin = astra::Point::new(0.5, 0.5);
    let drift = astra::Vec2::new(0.36, 0.24);
    let position = signal(origin);
    let direction = signal(drift);
    let points = signal(initial_points());
    let mask = signal(initial_mask());
    let ink = signal(0.25);
    let width = signal(1.);
    let gradient = signal(initial_gradient());
    let stop = signal(1usize);
    let curve = signal(initial_curve());
    let petals = signal(9.);
    let rotation = signal(-12.);
    let twist = signal(38.);
    let horizontal = signal(100.);
    let vertical = signal(100.);
    let linked = signal(true);
    let layers = signal((8., 84.));
    let disabled = signal(false);
    let busy = signal(false);
    let reset = move || {
        astra::reactive::batch(|| {
            path.set(sample());
            show_grid.set(true);
            grid_size.set(48.);
            weight.set(1);
            opacity.set(1.);
            position.set(origin);
            direction.set(drift);
            points.set(initial_points());
            mask.set(initial_mask());
            ink.set(0.25);
            gradient.set(initial_gradient());
            stop.set(1);
            curve.set(initial_curve());
            petals.set(9.);
            rotation.set(-12.);
            twist.set(38.);
            horizontal.set(100.);
            vertical.set(100.);
            linked.set(true);
            layers.set((8., 84.));
            busy.set(false);
            disabled.set(false);
        })
    };
    let controls = Flex::column()
        .spacing(12.)
        .padding(Insets {
            right: 12.,
            ..Insets::ZERO
        })
        .with([
            Section::new("Radial pattern").with([
                NumberField::new("Petals", petals, 3.0..=24.)
                    .precision(0)
                    .step(1.)
                    .disabled(disabled)
                    .loading(busy)
                    .into(),
                NumberField::new("Rotation (°)", rotation, -180.0..=180.)
                    .precision(1)
                    .step(0.5)
                    .disabled(disabled)
                    .loading(busy)
                    .into(),
                Slider::new("Twist (°)", twist, -90.0..=90.)
                    .precision(1)
                    .step(0.5)
                    .disabled(disabled)
                    .loading(busy)
                    .into(),
                Label::new("Double-click a slider to type a value.")
                    .role(TextRole::Muted)
                    .into(),
            ]),
            Section::new("Scale").with([LinkedSliders::new(linked, 20.0..=120.)
                .step(1.)
                .precision(0)
                .label("Link axes")
                .disabled(disabled)
                .with([("Horizontal (%)", horizontal), ("Vertical (%)", vertical)])]),
            Section::new("Layers").with([
                RangeBar::new("Visible lines", layers, 1.0..=96.)
                    .step(1.)
                    .precision(0)
                    .disabled(disabled)
                    .into(),
                Label::new("Drag the interval or either end.")
                    .role(TextRole::Muted)
                    .into(),
            ]),
            Section::new("Control states").with([
                Toggle::new(busy).label("Loading numeric fields").into(),
                Toggle::new(disabled).label("Disable controls").into(),
            ]),
            Button::new("Reset pattern", reset).into(),
        ]);
    let appearance = Flex::column()
        .spacing(12.)
        .padding(Insets {
            right: 12.,
            ..Insets::ZERO
        })
        .with([
            Section::new("Gradient").with([GradientEditor::new("Color stops", gradient)
                .selection(stop)
                .disabled(disabled)
                .into()]),
            Section::new("Stop color").with([ColorPicker::for_stop("Hex", gradient, stop)
                .disabled(disabled)
                .into()]),
            Section::new("Radius curve").with([CurveEditor::new("Layer radius", curve)
                .disabled(disabled)
                .into()]),
            Toggle::new(disabled).label("Disable controls").into(),
            Button::new("Reset pattern", reset).into(),
        ]);
    let spatial = Flex::column()
        .spacing(12.)
        .padding(Insets {
            right: 12.,
            ..Insets::ZERO
        })
        .with([
            Section::new("Placement").with([
                Flex::row().spacing(10.).with([
                    XYPad::new("Center", position).disabled(disabled).into(),
                    VectorEditor::new("Drift", direction)
                        .disabled(disabled)
                        .into(),
                ]),
                PointEditor::new("Attractors", points)
                    .disabled(disabled)
                    .into(),
                Label::new("Click to add, right-click to remove.")
                    .role(TextRole::Muted)
                    .into(),
            ]),
            Section::new("Opacity mask").with([
                ArrayEditor::new("Brush grid", mask)
                    .brush(ink)
                    .brush_size(width)
                    .square()
                    .disabled(disabled)
                    .into(),
                Slider::new("Brush size", width, 1.0..=6.)
                    .precision(0)
                    .step(1.)
                    .disabled(disabled)
                    .into(),
                Slider::new("Brush opacity", ink, 0.0..=1.)
                    .step(0.01)
                    .disabled(disabled)
                    .into(),
                Label::new("Drag to paint, right-drag to erase.")
                    .role(TextRole::Muted)
                    .into(),
            ]),
            Flex::row().spacing(12.).cross_align(Align::Center).with([
                Toggle::new(disabled).label("Disable controls").into(),
                Button::new("Reset pattern", reset).into(),
            ]),
        ]);
    let panel = PropertyPanel::new()
        .section(
            "Line style",
            [
                Property::choice("Stroke", weight, ["Fine", "Regular", "Bold"]),
                Property::slider("Opacity", opacity, 0.0..=1.),
            ],
        )
        .section(
            "Canvas",
            [
                Property::new("Show grid", show_grid),
                Property::number("Grid spacing", grid_size, 16.0..=96.),
            ],
        )
        .section(
            "Palette",
            [
                Property::custom(move |off| {
                    FilePathField::new("Palette file", path)
                        .filter("HEX palette", &["txt", "hex"])
                        .disabled(off)
                        .into()
                }),
                Property::custom(|off| {
                    Label::new("One HEX color per line, 2 to 64 colors.")
                        .role(TextRole::Muted)
                        .disabled(off)
                        .into()
                }),
                Property::custom(move |off| {
                    Button::with_context("Load palette", move |cx| {
                        match load_palette(&path.get_untracked()) {
                            Ok(colors) => {
                                astra::reactive::batch(|| {
                                    gradient.set(colors);
                                    stop.set(0);
                                });
                                Toast::show(
                                    cx,
                                    "Palette loaded",
                                    std::time::Duration::from_secs(2),
                                );
                            }
                            Err(error) => Dialog::error(cx, &error),
                        }
                    })
                    .disabled(off)
                    .primary()
                    .into()
                }),
                Property::custom(move |off| {
                    GradientEditor::new("Color stops", gradient)
                        .selection(stop)
                        .disabled(off)
                        .into()
                }),
            ],
        )
        .disabled(disabled);
    let properties = Flex::column()
        .spacing(12.)
        .padding(Insets {
            right: 12.,
            ..Insets::ZERO
        })
        .with([
            panel.into(),
            Flex::row().spacing(12.).cross_align(Align::Center).with([
                Toggle::new(disabled).label("Disable controls").into(),
                Button::new("Reset pattern", reset).into(),
            ]),
        ]);
    let tabs = Tabs::with_pages(
        [
            ("Shape", ScrollArea::new().with(controls)),
            ("Color & curve", ScrollArea::new().with(appearance)),
            ("Spatial", ScrollArea::new().with(spatial)),
            ("Properties", ScrollArea::new().with(properties)),
        ],
        signal(3),
    );
    let preview = Flex::column()
        .padding(Insets {
            left: 12.,
            ..Insets::ZERO
        })
        .with([Element::new(Pattern {
            show_grid,
            grid_size,
            weight,
            opacity,
            position,
            direction,
            points,
            mask,
            gradient,
            curve,
            petals,
            rotation,
            twist,
            horizontal,
            vertical,
            layers,
        })]);
    Splitter::new(Axis::Horizontal, signal(340.))
        .minimum(200., 160.)
        .auto_hide()
        .with(tabs, preview)
}

struct Pattern {
    show_grid: astra::reactive::Signal<bool>,
    grid_size: astra::reactive::Signal<f64>,
    weight: astra::reactive::Signal<usize>,
    opacity: astra::reactive::Signal<f64>,
    position: astra::reactive::Signal<astra::Point>,
    direction: astra::reactive::Signal<astra::Vec2>,
    points: astra::reactive::Signal<Vec<astra::Point>>,
    mask: astra::reactive::Signal<[[f32; 18]; 7]>,
    gradient: astra::reactive::Signal<astra::widgets::Gradient>,
    curve: astra::reactive::Signal<astra::widgets::Curve>,
    petals: astra::reactive::Signal<f64>,
    rotation: astra::reactive::Signal<f64>,
    twist: astra::reactive::Signal<f64>,
    horizontal: astra::reactive::Signal<f64>,
    vertical: astra::reactive::Signal<f64>,
    layers: astra::reactive::Signal<(f64, f64)>,
}
impl astra::ui::Widget for Pattern {
    fn measure(&mut self, _: &mut astra::ui::MeasureCx<'_>) -> astra::layout::SizeHint {
        use astra::layout::{Extent, SizeHint};
        SizeHint::new(Extent::expanding(0., 420.), Extent::expanding(0., 400.))
    }
    fn paint(&mut self, cx: &mut astra::ui::PaintCx<'_>) {
        use astra::Point;
        let styles = cx.styles();
        let r = cx.rect();
        if r.is_empty() {
            return;
        }
        let center = r.center();
        let radius = r.width().min(r.height()) * 0.45;
        let x = radius * self.horizontal.get() as f32 / 100.;
        let y = radius * self.vertical.get() as f32 / 100.;
        let petals = self.petals.get() as f32;
        let rotation = self.rotation.get().to_radians() as f32;
        let twist = self.twist.get().to_radians() as f32;
        let (low, high) = self.layers.get();
        let palette = styles.palette;
        let bg = palette.anchors.canvas;
        let list = cx.list();
        let corner = styles.theme.metrics.card_radius;
        list.fill_rounded_rect(r, corner, bg);
        list.push_rounded_clip(r, corner);
        let stroke = [0.65, 1., 1.7][self.weight.get()];
        let alpha = self.opacity.get() as f32;
        if self.show_grid.get() {
            let grid = bg.mix(palette.anchors.text_muted, 0.12);
            let spacing = self.grid_size.get() as f32;
            let nx = (r.width() / (spacing * 2.)).floor() as i32;
            let ny = (r.height() / (spacing * 2.)).floor() as i32;
            for i in -nx..=nx {
                let px = center.x + i as f32 * spacing;
                list.line(Point::new(px, r.y()), Point::new(px, r.max.y), 1., grid);
            }
            for i in -ny..=ny {
                let py = center.y + i as f32 * spacing;
                list.line(Point::new(r.x(), py), Point::new(r.max.x, py), 1., grid);
            }
        }
        let pos = self.position.get();
        let origin = Point::new(r.x() + pos.x * r.width(), r.max.y - pos.y * r.height());
        let drift = self.direction.get();
        let drift = astra::Vec2::new(drift.x, -drift.y) * (radius * 0.35);
        let mask = self.mask.get();
        let steps = (petals as usize * 36).max(360);
        self.points.with(|points| {
            self.gradient.with(|gradient| {
                self.curve.with(|curve| {
                    for layer in low as usize..=high as usize {
                        let t = layer as f32 / 96.;
                        let angle = rotation + twist * t;
                        let center = origin + drift * (t - 0.5);
                        let color = gradient.sample(t);
                        let color = color.with_alpha(color.a * alpha);
                        let layer_radius = 0.18 + 0.82 * curve.sample(t);
                        let mut previous = None;
                        for j in 0..=steps {
                            let a = std::f32::consts::TAU * j as f32 / steps as f32;
                            let wave = (a * petals).cos();
                            let rad = layer_radius * (0.815 + 0.185 * wave);
                            let (sin, cos) = (a + angle).sin_cos();
                            let mut p =
                                Point::new(center.x + x * rad * cos, center.y + y * rad * sin);
                            for point in points {
                                let target = Point::new(
                                    r.x() + point.x * r.width(),
                                    r.max.y - point.y * r.height(),
                                );
                                let delta = target - p;
                                let distance =
                                    (delta.x * delta.x + delta.y * delta.y) / (radius * radius);
                                p = p + delta * (0.76 / (1. + distance * 18.));
                            }
                            if let Some(q) = previous {
                                let col = (((p.x - r.x()) / r.width() * 18.) as usize).min(17);
                                let row = (((p.y - r.y()) / r.height() * 7.) as usize).min(6);
                                let opacity = mask[row][col];
                                if opacity > 0. {
                                    list.line(q, p, stroke, color.with_alpha(color.a * opacity));
                                }
                            }
                            previous = Some(p);
                        }
                    }
                })
            });
        });
        list.pop_clip();
    }
}
