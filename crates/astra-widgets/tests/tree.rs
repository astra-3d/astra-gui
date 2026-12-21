//! The tree view, content that is rebuilt, and the variants used by dense tool panels.
use astra_core::{Key, NamedKey, Point, PointerButton, Size};
use astra_reactive::signal;
use astra_style::Theme;
use astra_text::FontSystem;
use astra_ui::{Element, InputEvent, Ui, WidgetId};
use astra_widgets::{
    Button, ComboBox, Dynamic, Flex, Label, NumberField, ScrollArea, Slider, TreeItem, TreeView,
};
use std::{collections::BTreeSet, rc::Rc, time::Duration};

fn ui(root: impl Into<Element>) -> Ui {
    let mut fonts = FontSystem::without_system_fonts();
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/fonts/NotoSans-Regular.ttf"
    );
    fonts.register_font(std::fs::read(path).expect("bundled font"));
    let mut ui = Ui::with_theme(fonts, Theme::reference_dark(), root);
    ui.set_size(Size::new(300., 200.));
    ui.frame(Duration::ZERO);
    ui
}
fn button(ui: &mut Ui, pressed: bool) {
    ui.handle_input(InputEvent::PointerButton {
        button: PointerButton::Primary,
        pressed,
    });
}
fn click(ui: &mut Ui, x: f32, y: f32) {
    ui.handle_input(InputEvent::PointerMove(Point::new(x, y)));
    button(ui, true);
    button(ui, false);
    ui.frame(Duration::ZERO);
}
fn key(ui: &mut Ui, named: NamedKey) {
    ui.handle_input(InputEvent::Key {
        key: Key::Named(named),
        pressed: true,
        repeat: false,
        text: None,
    });
    ui.frame(Duration::ZERO);
}
fn child(ui: &Ui, i: usize) -> WidgetId {
    ui.children(ui.root())[i]
}
fn items() -> Rc<Vec<TreeItem>> {
    let leaves = |names: &[&str]| names.iter().map(|n| TreeItem::leaf(*n)).collect();
    Rc::new(vec![
        TreeItem::branch("Noise", leaves(&["Smooth", "Ridged"])),
        TreeItem::branch("Erosion", leaves(&["Water", "Wind"])),
    ])
}

/// Rows are 14 px: Noise 0, Smooth 14, Ridged 28, Erosion 42, Water 56, Wind 70.
#[test]
fn a_tree_folds_filters_and_reports_leaves() {
    let folded = signal(BTreeSet::new());
    let filter = signal(String::new());
    let opened = signal(Vec::new());
    let dropped = signal(None);
    let tree = TreeView::new(items(), folded)
        .filter(filter)
        .on_activate(move |_, path| opened.update(|v| v.push(path.to_vec())))
        .on_drop(move |_, path, at| dropped.set(Some((path.to_vec(), at))));
    let mut ui = ui(ScrollArea::new().with(tree));

    click(&mut ui, 60., 7.);
    assert_eq!(folded.get(), BTreeSet::from([vec![0]]));
    // Erosion moved up to the second row; its first leaf is below it.
    click(&mut ui, 60., 35.);
    key(&mut ui, NamedKey::Enter);
    assert_eq!(opened.get(), [vec![1, 0]]);

    // A filter shows matches inside folded branches without unfolding them.
    filter.set("RIDG".into());
    ui.frame(Duration::ZERO);
    click(&mut ui, 60., 21.);
    key(&mut ui, NamedKey::Enter);
    assert_eq!(opened.get().last(), Some(&vec![0, 1]));
    assert_eq!(folded.get().len(), 1);

    // Branches cannot be dragged out.
    for (y, expected) in [(7., None), (21., Some(vec![0, 1]))] {
        ui.handle_input(InputEvent::PointerMove(Point::new(60., y)));
        button(&mut ui, true);
        ui.handle_input(InputEvent::PointerMove(Point::new(60., 210.)));
        button(&mut ui, false);
        assert_eq!(dropped.get().map(|(path, _)| path), expected);
    }
}

#[test]
fn arrow_keys_walk_and_fold_a_tree() {
    let folded = signal(BTreeSet::new());
    let opened = signal(Vec::new());
    let tree = TreeView::new(items(), folded)
        .on_activate(move |_, path| opened.update(|v| v.push(path.to_vec())));
    let mut ui = ui(ScrollArea::new().with(tree));
    key(&mut ui, NamedKey::Tab);
    for named in [
        NamedKey::ArrowDown,
        NamedKey::ArrowRight,
        NamedKey::ArrowDown,
        NamedKey::Enter,
        NamedKey::ArrowLeft,
        NamedKey::ArrowLeft,
    ] {
        key(&mut ui, named);
    }
    assert_eq!(opened.get(), [vec![0, 1]]);
    assert_eq!(folded.get(), BTreeSet::from([vec![0]]));
    assert_eq!(
        TreeView::branches(&items()),
        BTreeSet::from([vec![0], vec![1]])
    );
}

#[test]
fn dynamic_content_is_rebuilt_only_for_a_new_key() {
    let key = signal(1);
    let built = signal(0);
    let content = Dynamic::new(
        move || key.get(),
        move |key| {
            built.update(|n| *n += 1);
            Label::new(format!("Node {key}")).into()
        },
    );
    let mut ui = ui(Flex::column().with([content.into()]));
    let shown = |ui: &Ui, name: &str| {
        let nodes = ui.access_tree().nodes;
        nodes
            .iter()
            .any(|n| n.label.as_deref() == Some(name) || n.value.as_deref() == Some(name))
    };
    assert!(shown(&ui, "Node 1"));
    key.set(1);
    ui.frame(Duration::ZERO);
    assert_eq!(built.get(), 1);
    key.set(2);
    ui.frame(Duration::ZERO);
    ui.frame(Duration::ZERO);
    assert!(shown(&ui, "Node 2"));
    assert!(!shown(&ui, "Node 1"));
    assert_eq!(built.get(), 2);
}

#[test]
fn stepper_buttons_change_the_value_by_a_step() {
    let seed = signal(0.);
    let field = NumberField::new("Seed", seed, 0.0..=9.)
        .precision(0)
        .step(1.)
        .steppers();
    let mut ui = ui(Flex::column().with([field.into()]));
    let r = ui.rect(child(&ui, 0)).unwrap();
    let y = r.center().y;
    click(&mut ui, r.x() + 8., y);
    assert_eq!(seed.get(), 0., "already at the minimum");
    for _ in 0..2 {
        click(&mut ui, r.max.x - 8., y);
    }
    assert_eq!(seed.get(), 2.);
    click(&mut ui, r.x() + 8., y);
    assert_eq!(seed.get(), 1.);
}

#[test]
fn units_and_placeholders_are_shown_but_are_not_values() {
    let angle = signal(12.);
    let layer = signal(usize::MAX);
    let on = signal(false);
    let mut ui = ui(Flex::column().with([
        Slider::new("Angle", angle, 0.0..=90.)
            .precision(0)
            .unit("°")
            .into(),
        ComboBox::new(["water"], layer)
            .placeholder("Choose…")
            .overlay()
            .into(),
        Button::new("Shadows", move || on.update(|v| *v = !*v))
            .selected(on)
            .into(),
    ]));
    let plain = ui.frame(Duration::ZERO).0.clone();
    layer.set(0);
    ui.frame(Duration::ZERO);
    assert_ne!(ui.frame(Duration::ZERO).0.commands(), plain.commands());
    let r = ui.rect(child(&ui, 2)).unwrap();
    click(&mut ui, r.center().x, r.center().y);
    assert!(on.get());
    let state = ui
        .access_tree()
        .nodes
        .iter()
        .find(|n| n.label.as_deref() == Some("Shadows"))
        .unwrap()
        .state;
    assert_eq!(state.toggled, Some(true));
}

/// Measured in the reference: a framed 13 px bar with a square button at its end.
#[test]
fn the_end_button_of_a_framed_scroll_bar_scrolls() {
    let offset = signal(0.);
    let rows = (0..40).map(|i| Label::new(format!("Row {i}")).into());
    let area = ScrollArea::new()
        .offset(offset)
        .with(Flex::column().with(rows));
    let mut ui = ui(area);
    click(&mut ui, 294., 194.);
    ui.frame(Duration::from_secs(1));
    assert!(offset.get() > 0., "{}", offset.get());
}
