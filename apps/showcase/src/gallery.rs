//! The widget gallery: every standard widget in its states, side by side, built only from
//! Astra's public API. The application owns the values; the widgets edit them.

use astra::Insets;
use astra::layout::Align;
use astra::reactive::{memo, signal};
use astra::style::TextRole;
use astra::ui::Element;
use astra::widgets::{
    Button, CheckBox, ComboBox, Flex, Icon, IconButton, Label, NavItem, Panel, PanelKind,
    ScrollArea, Section, Slider, TextField, Toggle, Tooltip,
};

const MIX: [&str; 4] = ["Replace", "Add", "Max", "Min"];

/// The gallery: three columns of sections on the window background.
pub fn root() -> Element {
    let column = |children: Vec<Element>| {
        Flex::column()
            .spacing(12.0)
            .cross_align(Align::Fill)
            .with(children)
    };
    let columns = Flex::row().spacing(16.0).with([
        column(vec![buttons(), checks(), toggles(), icons()]),
        column(vec![combos(), sliders(), fields(), navigation()]),
        column(vec![scrolling()]),
    ]);
    Element::new(Panel::new(PanelKind::Base)).child(
        Flex::column()
            .padding(Insets::uniform(16.0))
            .spacing(12.0)
            .with([
                Label::new("Astra widget gallery")
                    .role(TextRole::Title)
                    .into(),
                columns,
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
        ComboBox::new(["Linear", "Smoothstep", "Cubic"], signal(1)).into(),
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
        TextField::new(signal("Thermal erosion".to_owned())).into(),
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
