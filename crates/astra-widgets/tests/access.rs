//! What assistive technology sees of the widgets, and what it can do with them.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use astra_core::{AccessAction, AccessNode, AccessRequest, Size};
use astra_reactive::signal;
use astra_style::Theme;
use astra_text::FontSystem;
use astra_ui::{Element, Role, Ui};
use astra_widgets::{
    Button, CheckBox, ComboBox, Dropdown, Flex, Form, IconButton, Label, MenuEntry, MessageList,
    Slider, Tabs, TextField, Toggle,
};

fn ui(content: impl IntoIterator<Item = Element>) -> Ui {
    let mut fonts = FontSystem::without_system_fonts();
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/fonts/NotoSans-Regular.ttf"
    );
    fonts.register_font(std::fs::read(path).expect("bundled font"));
    let mut ui = Ui::with_theme(fonts, Theme::default(), Flex::column().with(content));
    ui.set_size(Size::new(400.0, 400.0));
    ui.frame(Duration::ZERO);
    ui
}

fn find(ui: &Ui, role: Role, label: &str) -> AccessNode {
    let tree = ui.access_tree();
    let found = tree
        .nodes
        .iter()
        .find(|n| n.role == role && n.label.as_deref() == Some(label));
    found
        .unwrap_or_else(|| panic!("no {role:?} {label:?} in {:#?}", tree.nodes))
        .clone()
}

fn ask(ui: &mut Ui, target: u64, action: AccessAction) -> bool {
    let reached = ui.access(AccessRequest { target, action });
    ui.frame(Duration::from_secs(1));
    reached
}

#[test]
fn pressing_works_like_a_click_and_state_is_reported() {
    let clicks = Rc::new(Cell::new(0));
    let count = Rc::clone(&clicks);
    let (checked, on) = (signal(false), signal(true));
    let mut ui = ui([
        Button::new("Save", move || count.set(count.get() + 1)).into(),
        Button::new("Off", || panic!("disabled"))
            .disabled(true)
            .into(),
        CheckBox::new("Snap", checked).into(),
        Toggle::new(on).label("Depth").into(),
    ]);
    let save = find(&ui, Role::Button, "Save");
    assert!(ask(&mut ui, save.id, AccessAction::Press));
    assert_eq!(clicks.get(), 1);
    assert_eq!(ui.access_tree().focus, Some(save.id));

    let off = find(&ui, Role::Button, "Off");
    assert!(off.state.disabled);
    ask(&mut ui, off.id, AccessAction::Press);

    let snap = find(&ui, Role::CheckBox, "Snap");
    assert_eq!((snap.state.toggled, snap.value), (Some(false), None));
    ask(&mut ui, snap.id, AccessAction::Press);
    assert!(checked.get());
    assert_eq!(find(&ui, Role::CheckBox, "Snap").state.toggled, Some(true));
    assert_eq!(find(&ui, Role::Switch, "Depth").state.toggled, Some(true));
}

#[test]
fn a_slider_reports_its_range_and_takes_steps_and_values() {
    let value = signal(5.0);
    let mut ui = ui([Slider::new("Relief", value, 0.0..=10.0).step(1.0).into()]);
    let slider = find(&ui, Role::Slider, "Relief");
    let range = slider.state.range.expect("a range");
    assert_eq!(
        (range.value, range.min, range.max, range.step),
        (5.0, 0.0, 10.0, 1.0)
    );
    ask(&mut ui, slider.id, AccessAction::Increment);
    assert_eq!(value.get(), 6.0);
    ask(&mut ui, slider.id, AccessAction::Decrement);
    ask(&mut ui, slider.id, AccessAction::Decrement);
    assert_eq!(value.get(), 4.0);
    ask(&mut ui, slider.id, AccessAction::SetValue("7,2".into()));
    assert_eq!(value.get(), 7.0);
    ask(&mut ui, slider.id, AccessAction::SetValue("much".into()));
    assert_eq!(value.get(), 7.0);
}

#[test]
fn text_can_be_set_and_a_password_is_never_told() {
    let (name, secret) = (signal("Alpine".to_owned()), signal("hunter2".to_owned()));
    let mut ui = ui([
        TextField::new(name).placeholder("Name").into(),
        TextField::new(secret).password().placeholder("Key").into(),
    ]);
    let field = find(&ui, Role::TextInput, "Name");
    assert_eq!(field.value.as_deref(), Some("Alpine"));
    ask(&mut ui, field.id, AccessAction::SetValue("Fjord".into()));
    assert_eq!(name.get(), "Fjord");
    assert_eq!(find(&ui, Role::PasswordInput, "Key").value, None);
    assert!(!format!("{:?}", ui.access_tree()).contains("hunter2"));
}

#[test]
fn a_combo_box_opens_and_its_options_can_be_chosen() {
    let selected = signal(0);
    let options = vec![
        "Elevation".to_owned(),
        "Slope".to_owned(),
        "Plain".to_owned(),
    ];
    let mut ui = ui([
        ComboBox::new(options, selected).label("Coloring").into(),
        Button::new("Behind", || panic!("below an open list")).into(),
    ]);
    let combo = find(&ui, Role::ComboBox, "Coloring");
    assert_eq!(combo.state.expanded, Some(false));
    ask(&mut ui, combo.id, AccessAction::Press);
    assert_eq!(
        find(&ui, Role::ComboBox, "Coloring").state.expanded,
        Some(true)
    );
    let first = find(&ui, Role::ListItem, "Elevation");
    assert_eq!(first.state.selected, Some(true));
    let list = ui.access_tree();
    let list = list.nodes.iter().find(|n| n.role == Role::List).unwrap();
    assert_eq!(list.active_child, Some(first.id));

    let behind = find(&ui, Role::Button, "Behind");
    assert!(!ask(&mut ui, behind.id, AccessAction::Press));

    let slope = find(&ui, Role::ListItem, "Slope");
    ask(&mut ui, slope.id, AccessAction::Press);
    assert_eq!(selected.get(), 1);
    let combo = find(&ui, Role::ComboBox, "Coloring");
    assert_eq!(combo.state.expanded, Some(false));
    assert_eq!(combo.value.as_deref(), Some("Slope"));
    assert!(!ask(&mut ui, slope.id, AccessAction::Press), "it is gone");
}

#[test]
fn menu_rows_are_items_and_can_be_picked() {
    let picked = Rc::new(Cell::new(false));
    let flag = Rc::clone(&picked);
    let mut ui = ui([
        IconButton::with_context(astra_widgets::Icon::PLUS, "Add", move |cx| {
            let flag = Rc::clone(&flag);
            let entries = vec![
                MenuEntry::heading("New"),
                MenuEntry::item("Map", None, move |_| flag.set(true)),
                MenuEntry::item("Folder", None, |_| {}).disabled(true),
            ];
            Dropdown::new(entries).open(cx);
        })
        .into(),
    ]);
    let add = find(&ui, Role::Button, "Add");
    ask(&mut ui, add.id, AccessAction::Press);
    assert!(find(&ui, Role::MenuItem, "Folder").state.disabled);
    find(&ui, Role::Label, "New");
    let map = find(&ui, Role::MenuItem, "Map");
    ask(&mut ui, map.id, AccessAction::Press);
    assert!(picked.get());
}

#[test]
fn only_the_open_page_is_in_the_tree() {
    let page = signal(0);
    let mut ui = ui([Tabs::with_pages(
        [
            ("One", Label::new("first page").into()),
            ("Two", Label::new("second page").into()),
        ],
        page,
    )]);
    let names = |ui: &Ui| format!("{:?}", ui.access_tree());
    assert!(names(&ui).contains("first page") && !names(&ui).contains("second page"));
    let two = find(&ui, Role::Tab, "Two");
    assert_eq!(two.state.selected, Some(false));
    ask(&mut ui, two.id, AccessAction::Press);
    assert_eq!(page.get(), 1);
    assert!(names(&ui).contains("second page") && !names(&ui).contains("first page"));
}

#[test]
fn messages_are_read_one_by_one() {
    use astra_widgets::Message;
    let history = signal(vec![
        Message::User("How high is it?".into()),
        Message::Assistant("**1160** metres.".into()),
    ]);
    let ui = ui([MessageList::new(history).into()]);
    let reply = find(&ui, Role::Group, "Reply");
    assert_eq!(reply.value.as_deref(), Some("**1160** metres."));
    let you = find(&ui, Role::Group, "You");
    assert!(you.rect.max.y <= reply.rect.min.y);
}

#[test]
fn a_form_names_its_fields() {
    let name = signal("Alpine ridge".to_owned());
    let mut ui = ui([Form::new().with([("Name", TextField::new(name).into())])]);
    let field = find(&ui, Role::TextInput, "Name");
    ask(&mut ui, field.id, AccessAction::SetValue("Fjord".into()));
    assert_eq!(name.get(), "Fjord");
}
