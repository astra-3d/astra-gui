//! The standard widgets, driven headlessly with synthetic input.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use astra_core::{Insets, Key, Modifiers, NamedKey, Point, PointerButton, Rect, Size};
use astra_reactive::signal;
use astra_style::Theme;
use astra_text::FontSystem;
use astra_ui::{Element, InputEvent, Role, Ui, WidgetId};
use astra_widgets::{Button, CheckBox, Flex, Label, Section, Slider};

fn fonts() -> FontSystem {
    let mut fonts = FontSystem::without_system_fonts();
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/fonts/NotoSans-Regular.ttf"
    );
    fonts.register_font(std::fs::read(path).expect("bundled font"));
    fonts
}

/// A 300 × 200 window holding `content` in a padded column.
fn ui(content: impl IntoIterator<Item = Element>) -> Ui {
    let root = Flex::column()
        .spacing(4.0)
        .padding(Insets::uniform(10.0))
        .with(content);
    let mut ui = Ui::new(fonts(), root);
    ui.set_size(Size::new(300.0, 200.0));
    ui.frame(Duration::ZERO);
    ui
}

fn child(ui: &Ui, i: usize) -> WidgetId {
    ui.children(ui.root())[i]
}

fn press(ui: &mut Ui, at: Point) {
    ui.handle_input(InputEvent::PointerMove(at));
    ui.handle_input(InputEvent::PointerButton {
        button: PointerButton::Primary,
        pressed: true,
    });
}

fn release(ui: &mut Ui, at: Point) {
    ui.handle_input(InputEvent::PointerMove(at));
    ui.handle_input(InputEvent::PointerButton {
        button: PointerButton::Primary,
        pressed: false,
    });
}

fn key(ui: &mut Ui, named: NamedKey) {
    ui.handle_input(InputEvent::Key {
        key: Key::Named(named),
        pressed: true,
        repeat: false,
        text: None,
    });
}

fn modifiers(ui: &mut Ui, m: Modifiers) {
    ui.handle_input(InputEvent::Modifiers(m));
}

// ---- Slider -------------------------------------------------------------------------

#[test]
fn slider_pressing_and_dragging_set_the_value() {
    let value = signal(0.0);
    let mut ui = ui([Slider::new("Strength", value, 0.0..=10.0).into()]);
    let rect = ui.rect(child(&ui, 0)).unwrap();
    assert_eq!(rect, Rect::from_xywh(10.0, 10.0, 280.0, 25.0));
    // The track runs inside the 1 px outline: x 11 to 289.
    press(&mut ui, Point::new(11.0 + 278.0 * 0.25, 20.0));
    assert!((value.get() - 2.5).abs() < 1e-9, "{}", value.get());
    // Dragging follows the pointer even outside the row, clamped to the range.
    ui.handle_input(InputEvent::PointerMove(Point::new(400.0, 150.0)));
    assert_eq!(value.get(), 10.0);
    ui.handle_input(InputEvent::PointerMove(Point::new(-50.0, 20.0)));
    assert_eq!(value.get(), 0.0);
    release(&mut ui, Point::new(11.0 + 278.0 * 0.5, 20.0));
    assert_eq!(value.get(), 5.0);
    // After release, moving no longer changes it.
    ui.handle_input(InputEvent::PointerMove(Point::new(20.0, 20.0)));
    assert_eq!(value.get(), 5.0);
}

#[test]
fn slider_escape_cancels_a_drag() {
    let value = signal(3.0);
    let mut ui = ui([Slider::new("Strength", value, 0.0..=10.0).into()]);
    press(&mut ui, Point::new(280.0, 20.0));
    assert!(value.get() > 9.0);
    key(&mut ui, NamedKey::Escape);
    assert_eq!(value.get(), 3.0);
    ui.handle_input(InputEvent::PointerMove(Point::new(100.0, 20.0)));
    assert_eq!(value.get(), 3.0, "the drag is over");
}

#[test]
fn slider_keys_step_with_modifiers_and_snap() {
    let value = signal(5.0);
    let mut ui = ui([Slider::new("Octaves", value, 0.0..=20.0)
        .step(1.0)
        .precision(0)
        .into()]);
    let id = child(&ui, 0);
    ui.set_focus(Some(id));
    key(&mut ui, NamedKey::ArrowRight);
    assert_eq!(value.get(), 6.0);
    key(&mut ui, NamedKey::ArrowDown);
    assert_eq!(value.get(), 5.0);
    modifiers(
        &mut ui,
        Modifiers {
            shift: true,
            ..Modifiers::NONE
        },
    );
    key(&mut ui, NamedKey::ArrowUp);
    assert_eq!(value.get(), 15.0);
    key(&mut ui, NamedKey::ArrowUp);
    assert_eq!(value.get(), 20.0, "clamped");
    modifiers(&mut ui, Modifiers::NONE);
    key(&mut ui, NamedKey::Home);
    assert_eq!(value.get(), 0.0);
    key(&mut ui, NamedKey::PageUp);
    assert_eq!(value.get(), 2.0);
    key(&mut ui, NamedKey::End);
    assert_eq!(value.get(), 20.0);
    // Pressing between steps snaps.
    press(&mut ui, Point::new(11.0 + 278.0 * 0.33, 20.0));
    assert_eq!(value.get(), 7.0);
    assert_eq!(ui.semantics()[1].value.as_deref(), Some("7"));
}

#[test]
fn slider_alt_gives_fine_steps_on_continuous_sliders() {
    let value = signal(0.5);
    let mut ui = ui([Slider::new("Amount", value, 0.0..=1.0).into()]);
    ui.set_focus(Some(child(&ui, 0)));
    modifiers(
        &mut ui,
        Modifiers {
            alt: true,
            ..Modifiers::NONE
        },
    );
    key(&mut ui, NamedKey::ArrowRight);
    assert!((value.get() - 0.501).abs() < 1e-9);
}

#[test]
fn disabled_slider_ignores_input_and_leaves_the_focus_order() {
    let value = signal(5.0);
    let disabled = signal(true);
    let mut ui = ui([
        Slider::new("A", value, 0.0..=10.0)
            .disabled(disabled)
            .into(),
        Button::new("B", || {}).into(),
    ]);
    press(&mut ui, Point::new(20.0, 20.0));
    assert_eq!(value.get(), 5.0);
    release(&mut ui, Point::new(20.0, 20.0));
    key(&mut ui, NamedKey::Tab);
    assert_eq!(
        ui.focus(),
        Some(child(&ui, 1)),
        "Tab skips the disabled slider"
    );
    disabled.set(false);
    assert!(ui.needs_frame(), "enabling repaints");
    press(&mut ui, Point::new(20.0, 20.0));
    assert!(value.get() < 1.0);
}

#[test]
fn slider_fill_sits_inside_the_outline() {
    let value = signal(0.5);
    let mut ui = ui([Slider::new("Strength", value, 0.0..=1.0).into()]);
    let (list, _) = ui.frame(Duration::ZERO);
    let fills: Vec<Rect> = list
        .commands()
        .iter()
        .filter_map(|c| match c {
            astra_render::Command::RoundedRect { rect, fill, .. }
                if *fill == Theme::dark().anchors.accent =>
            {
                Some(*rect)
            }
            _ => None,
        })
        .collect();
    assert_eq!(fills, [Rect::from_xywh(11.0, 11.0, 139.0, 23.0)]);
}

// ---- Button and check box -----------------------------------------------------------

#[test]
fn button_clicks_only_when_released_inside() {
    let clicks = Rc::new(Cell::new(0));
    let c = Rc::clone(&clicks);
    let mut ui = ui([Button::new("Apply", move || c.set(c.get() + 1)).into()]);
    let rect = ui.rect(child(&ui, 0)).unwrap();
    let inside = rect.center();
    press(&mut ui, inside);
    release(&mut ui, inside);
    assert_eq!(clicks.get(), 1);
    press(&mut ui, inside);
    release(&mut ui, Point::new(inside.x, 150.0));
    assert_eq!(clicks.get(), 1, "released outside: cancelled");
    press(&mut ui, inside);
    key(&mut ui, NamedKey::Escape);
    release(&mut ui, inside);
    assert_eq!(clicks.get(), 1, "Escape cancelled");
    key(&mut ui, NamedKey::Space);
    key(&mut ui, NamedKey::Enter);
    assert_eq!(clicks.get(), 3, "keys activate the focused button");
}

#[test]
fn check_box_toggles_by_click_and_space() {
    let checked = signal(false);
    let mut ui = ui([CheckBox::new("Wrap", checked).into()]);
    let at = ui.rect(child(&ui, 0)).unwrap().center();
    press(&mut ui, at);
    release(&mut ui, at);
    assert!(checked.get());
    key(&mut ui, NamedKey::Space);
    assert!(!checked.get());
    assert_eq!(ui.semantics()[1].value.as_deref(), Some("unchecked"));
    assert_eq!(ui.semantics()[1].role, Role::CheckBox);
}

// ---- Layout, repaint and theme ------------------------------------------------------

#[test]
fn sections_place_rows_like_the_reference() {
    let rows = (0..3).map(|i| Slider::new(format!("Row {i}"), signal(0.5), 0.0..=1.0).into());
    let section = Section::new("Erosion").with(rows);
    let mut ui = Ui::new(fonts(), Flex::column().with([section]));
    ui.set_size(Size::new(337.0, 400.0));
    ui.frame(Duration::ZERO);
    let section = child(&ui, 0);
    let rows: Vec<Rect> = ui
        .children(section)
        .iter()
        .map(|&r| ui.rect(r).unwrap())
        .collect();
    // Title band 38, then the card: rows 13 in from the left, 12 from the right, 5 below
    // the card's top edge and 5 above its bottom edge, repeating every 29.
    assert_eq!(rows[0], Rect::from_xywh(13.0, 43.0, 312.0, 25.0));
    assert_eq!(rows[1].min.y - rows[0].min.y, 29.0);
    assert_eq!(
        ui.rect(section).unwrap().height(),
        38.0 + 5.0 + 3.0 * 25.0 + 2.0 * 4.0 + 5.0
    );
}

#[test]
fn unchanged_widgets_record_nothing_and_changes_repaint_one_widget() {
    let value = signal(0.25);
    let text = signal("Hello".to_owned());
    let mut ui = ui([
        Label::new(text).into(),
        Slider::new("Strength", value, 0.0..=1.0).into(),
        CheckBox::new("Wrap", signal(true)).into(),
    ]);
    assert_eq!(ui.frame(Duration::ZERO).1.painted, 0);
    value.set(0.75);
    let stats = ui.frame(Duration::ZERO).1;
    assert_eq!((stats.measured, stats.painted), (0, 1));
    // Changing text relayouts the label (its size may change) and the column above it.
    text.set("Hello, world".to_owned());
    let stats = ui.frame(Duration::ZERO).1;
    assert_eq!(stats.measured, 2);
    assert_eq!(stats.painted, 1);
}

#[test]
fn a_theme_change_repaints_every_widget_and_keeps_the_layout() {
    let mut ui = ui([
        Label::new("Title").into(),
        Slider::new("Strength", signal(0.5), 0.0..=1.0).into(),
        Button::new("Apply", || {}).into(),
    ]);
    let before: Vec<_> = (0..3).map(|i| ui.rect(child(&ui, i))).collect();
    ui.set_theme(Theme::light());
    let stats = ui.frame(Duration::ZERO).1;
    assert_eq!(stats.painted, 3);
    let after: Vec<_> = (0..3).map(|i| ui.rect(child(&ui, i))).collect();
    assert_eq!(before, after);
    let text = ui.display_list().commands().iter().find_map(|c| match c {
        astra_render::Command::Text { color, .. } => Some(*color),
        _ => None,
    });
    assert_eq!(text, Some(Theme::light().anchors.text));
}

#[test]
fn widgets_report_sensible_sizes_when_squeezed() {
    let mut ui = ui([
        Slider::new("A long slider label", signal(0.5), 0.0..=1.0).into(),
        Button::new("A long button label", || {}).into(),
    ]);
    for width in [0.0, 30.0, 2000.0] {
        ui.set_size(Size::new(width, 200.0));
        ui.frame(Duration::ZERO);
        // Slider rows are 25 tall, push buttons 27, whatever the width.
        for (i, height) in [(0, 25.0), (1, 27.0)] {
            let r = ui.rect(child(&ui, i)).unwrap();
            assert!(r.width() >= 0.0 && r.height() == height, "{width}: {r:?}");
        }
    }
}

// ---- Transitions --------------------------------------------------------------------

#[test]
fn hover_eases_in_over_the_theme_duration_then_stops() {
    let mut ui = ui([Button::new("Apply", || {}).into()]);
    let at = ui.rect(child(&ui, 0)).unwrap().center();
    ui.handle_input(InputEvent::PointerMove(at));
    let mut t = Duration::from_millis(1_000);
    let mut frames = 0;
    let mut backgrounds = Vec::new();
    while ui.needs_frame() && frames < 50 {
        let (list, _) = ui.frame(t);
        let bg = list.commands().iter().find_map(|c| match c {
            astra_render::Command::RoundedRect { fill, .. } => Some(*fill),
            _ => None,
        });
        backgrounds.push(bg.unwrap());
        t += Duration::from_millis(16);
        frames += 1;
    }
    // 100 ms at 16 ms a frame: about seven frames, then idle.
    assert!((6..=9).contains(&frames), "{frames} frames");
    let styles = astra_style::Styles::default();
    assert_eq!(*backgrounds.last().unwrap(), styles.palette.field_hover);
    assert_ne!(
        backgrounds[0], styles.palette.field_hover,
        "it starts at rest"
    );
    assert!(!ui.is_animating());
}

#[test]
fn without_motion_state_changes_are_immediate() {
    let mut theme = Theme::dark();
    theme.motion = astra_style::Motion::NONE;
    let root = Flex::column().with([Button::new("Apply", || {}).into()]);
    let mut ui = Ui::with_theme(fonts(), theme, root);
    ui.set_size(Size::new(200.0, 100.0));
    ui.frame(Duration::ZERO);
    let at = ui.rect(child(&ui, 0)).unwrap().center();
    ui.handle_input(InputEvent::PointerMove(at));
    ui.frame(Duration::ZERO);
    assert!(!ui.needs_frame());
}

// ---- Combo box ----------------------------------------------------------------------

fn combo_ui(selected: astra_reactive::Signal<usize>) -> Ui {
    ui([
        astra_widgets::ComboBox::new(["replace", "add", "max", "min"], selected)
            .label("Mix Method")
            .into(),
    ])
}

#[test]
fn combo_opens_below_and_chooses_by_click() {
    let selected = signal(0);
    let mut ui = combo_ui(selected);
    let combo = child(&ui, 0);
    let row = ui.rect(combo).unwrap();
    // The box is the right half, from one pixel right of the middle: 10 + 280 / 2 + 1.
    press(&mut ui, Point::new(200.0, row.center().y));
    release(&mut ui, Point::new(200.0, row.center().y));
    assert_eq!(ui.layers().len(), 1);
    ui.frame(Duration::ZERO);
    let layer = ui.layers()[0];
    let list = ui.children(layer)[0];
    let list_rect = ui.rect(list).unwrap();
    assert!(list_rect.min.y > row.max.y, "below the box: {list_rect:?}");
    assert_eq!(list_rect.min.x, 151.0);
    assert_eq!(ui.focus(), Some(list), "the list takes focus");
    // Item 2 ("max"): border 1 + padding 3 + 2 rows of 22.
    let y = list_rect.min.y + 4.0 + 2.5 * 22.0;
    press(&mut ui, Point::new(200.0, y));
    release(&mut ui, Point::new(200.0, y));
    assert_eq!(selected.get(), 2);
    assert!(ui.layers().is_empty(), "choosing closes the list");
    assert_eq!(ui.focus(), Some(combo), "focus returns to the combo box");
    assert_eq!(ui.semantics()[1].value.as_deref(), Some("max"));
}

#[test]
fn combo_keyboard_open_highlight_choose_and_cancel() {
    let selected = signal(1);
    let mut ui = combo_ui(selected);
    let combo = child(&ui, 0);
    ui.set_focus(Some(combo));
    // Closed: arrows step through the options directly.
    key(&mut ui, NamedKey::ArrowDown);
    assert_eq!(selected.get(), 2);
    key(&mut ui, NamedKey::ArrowUp);
    key(&mut ui, NamedKey::ArrowUp);
    key(&mut ui, NamedKey::ArrowUp);
    assert_eq!(selected.get(), 0, "clamped at the first option");
    // Open, move the highlight, cancel: nothing changes.
    key(&mut ui, NamedKey::Space);
    assert_eq!(ui.layers().len(), 1);
    key(&mut ui, NamedKey::ArrowDown);
    key(&mut ui, NamedKey::Escape);
    assert!(ui.layers().is_empty());
    assert_eq!(selected.get(), 0);
    assert_eq!(ui.focus(), Some(combo));
    // Open, move, choose.
    key(&mut ui, NamedKey::Enter);
    key(&mut ui, NamedKey::End);
    key(&mut ui, NamedKey::Enter);
    assert_eq!(selected.get(), 3);
    assert!(ui.layers().is_empty());
}

#[test]
fn combo_closes_on_an_outside_click_without_choosing() {
    let selected = signal(0);
    let mut ui = combo_ui(selected);
    let row = ui.rect(child(&ui, 0)).unwrap();
    press(&mut ui, Point::new(200.0, row.center().y));
    release(&mut ui, Point::new(200.0, row.center().y));
    ui.frame(Duration::ZERO);
    press(&mut ui, Point::new(20.0, 180.0));
    release(&mut ui, Point::new(20.0, 180.0));
    assert!(ui.layers().is_empty());
    assert_eq!(selected.get(), 0);
}

#[test]
fn combo_list_flips_above_near_the_bottom_edge() {
    let selected = signal(0);
    let root = Flex::column()
        .padding(Insets {
            top: 160.0,
            ..Insets::ZERO
        })
        .with([astra_widgets::ComboBox::new(["a", "b", "c", "d"], selected).into()]);
    let mut ui = Ui::new(fonts(), root);
    ui.set_size(Size::new(300.0, 200.0));
    ui.frame(Duration::ZERO);
    let combo = child(&ui, 0);
    let row = ui.rect(combo).unwrap();
    press(&mut ui, row.center());
    release(&mut ui, row.center());
    ui.frame(Duration::ZERO);
    let list = ui.children(ui.layers()[0])[0];
    let list_rect = ui.rect(list).unwrap();
    assert!(list_rect.max.y < row.min.y, "above the box: {list_rect:?}");
}
