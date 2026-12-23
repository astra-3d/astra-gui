//! The standard widgets, driven headlessly with synthetic input.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use astra_core::{
    Insets, Key, Modifiers, NamedKey, Point, PointerButton, Rect, Size, WindowAction, WindowChrome,
};
use astra_reactive::signal;
use astra_style::Theme;
use astra_text::FontSystem;
use astra_ui::{Element, InputEvent, Role, Ui, WidgetId};
use astra_widgets::{
    Button, CheckBox, Drawer, Flex, Icon, IconButton, Label, NavItem, Section, Side, Slider,
    TitleBar,
};

fn fonts() -> FontSystem {
    let mut fonts = FontSystem::without_system_fonts();
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/fonts/NotoSans-Regular.ttf"
    );
    fonts.register_font(std::fs::read(path).expect("bundled font"));
    fonts
}

/// A 300 × 200 window holding `content` in a padded column, in the reference look, whose
/// geometry is measured.
fn ui(content: impl IntoIterator<Item = Element>) -> Ui {
    let root = Flex::column()
        .spacing(4.0)
        .padding(Insets::uniform(10.0))
        .with(content);
    let mut ui = Ui::with_theme(fonts(), Theme::reference_dark(), root);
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
    assert_eq!(rect, Rect::from_xywh(10.0, 10.0, 280.0, 22.0));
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
                if *fill == Theme::reference_dark().anchors.accent =>
            {
                Some(*rect)
            }
            _ => None,
        })
        .collect();
    assert_eq!(fills, [Rect::from_xywh(11.0, 11.0, 139.0, 20.0)]);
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
    let theme = Theme::reference_dark();
    let mut ui = Ui::with_theme(fonts(), theme, Flex::column().with([section]));
    ui.set_size(Size::new(337.0, 400.0));
    ui.frame(Duration::ZERO);
    let section = child(&ui, 0);
    let rows: Vec<Rect> = ui
        .children(section)
        .iter()
        .map(|&r| ui.rect(r).unwrap())
        .collect();
    // Title band 38, then the card: rows 13 in from the left, 12 from the right, 5 below
    // the card's top edge and 5 above its bottom edge, repeating every 26.
    assert_eq!(rows[0], Rect::from_xywh(13.0, 43.0, 312.0, 22.0));
    assert_eq!(rows[1].min.y - rows[0].min.y, 26.0);
    assert_eq!(
        ui.rect(section).unwrap().height(),
        38.0 + 5.0 + 3.0 * 22.0 + 2.0 * 4.0 + 5.0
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
    ui.set_theme(Theme::reference_light());
    let stats = ui.frame(Duration::ZERO).1;
    assert_eq!(stats.painted, 3);
    let after: Vec<_> = (0..3).map(|i| ui.rect(child(&ui, i))).collect();
    assert_eq!(before, after);
    let text = ui.display_list().commands().iter().find_map(|c| match c {
        astra_render::Command::Text { color, .. } => Some(*color),
        _ => None,
    });
    assert_eq!(text, Some(Theme::reference_light().anchors.text));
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
        // Slider rows are 22 tall, push buttons 24, whatever the width.
        for (i, height) in [(0, 22.0), (1, 24.0)] {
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
    let styles = astra_style::Styles::new(Theme::reference_dark());
    assert_eq!(*backgrounds.last().unwrap(), styles.palette.field_hover);
    assert_ne!(
        backgrounds[0], styles.palette.field_hover,
        "it starts at rest"
    );
    assert!(!ui.is_animating());
}

#[test]
fn without_motion_state_changes_are_immediate() {
    let mut theme = Theme::reference_dark();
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
    let mut ui = Ui::with_theme(fonts(), Theme::reference_dark(), root);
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

// ---- Toggle -------------------------------------------------------------------------

#[test]
fn toggle_flips_on_click_space_and_enter_and_cancels_outside() {
    let on = signal(false);
    let mut ui = ui([astra_widgets::Toggle::new(on).label("Snap to grid").into()]);
    let id = child(&ui, 0);
    let rect = ui.rect(id).unwrap();
    // Track 28 wide, then the label; the row is as tall as the text.
    assert!(
        rect.width() > 28.0 + 8.0 && rect.height() >= 14.0,
        "{rect:?}"
    );
    press(&mut ui, rect.center());
    release(&mut ui, rect.center());
    assert!(on.get());
    press(&mut ui, rect.center());
    release(&mut ui, Point::new(150.0, 180.0));
    assert!(on.get(), "releasing outside cancels");
    ui.set_focus(Some(id));
    key(&mut ui, NamedKey::Space);
    assert!(!on.get());
    key(&mut ui, NamedKey::Enter);
    assert!(on.get());
    let node = ui.semantics().into_iter().find(|n| n.role == Role::Switch);
    let node = node.expect("a switch in the semantics");
    assert_eq!(node.label.as_deref(), Some("Snap to grid"));
    assert_eq!(node.value.as_deref(), Some("on"));
}

#[test]
fn disabled_toggle_ignores_input_and_leaves_the_focus_order() {
    let on = signal(false);
    let mut ui = ui([astra_widgets::Toggle::new(on).disabled(true).into()]);
    let rect = ui.rect(child(&ui, 0)).unwrap();
    press(&mut ui, rect.center());
    release(&mut ui, rect.center());
    assert!(!on.get());
    key(&mut ui, NamedKey::Tab);
    assert_eq!(ui.focus(), None);
}

#[test]
fn toggle_thumb_slides_and_then_stops_asking_for_frames() {
    let on = signal(false);
    let mut ui = ui([astra_widgets::Toggle::new(on).into()]);
    let thumb_x = |ui: &Ui| {
        // The thumb is the last shape painted: a 10 px circle.
        ui.display_list()
            .commands()
            .iter()
            .rev()
            .find_map(|c| match c {
                astra_render::Command::RoundedRect { rect, .. }
                    if (rect.width() - 10.0).abs() < 1e-3 =>
                {
                    Some(rect.min.x)
                }
                _ => None,
            })
            .expect("a thumb")
    };
    let start = thumb_x(&ui);
    assert_eq!(start, 12.0, "2 px inside the track at x = 10");
    on.set(true);
    let mut t = Duration::ZERO;
    let mut frames = 0;
    let mut last = start;
    while ui.needs_frame() {
        t += Duration::from_millis(16);
        ui.frame(t);
        let x = thumb_x(&ui);
        assert!(x >= last, "moves one way only");
        last = x;
        frames += 1;
        assert!(frames < 60, "settles");
    }
    // Travel: 28 - 2 * 2 - 10 = 14.
    assert_eq!(last, 26.0);
    assert!(
        frames >= 10,
        "eased over the normal duration, not a jump: {frames}"
    );
}

// ---- Scroll area --------------------------------------------------------------------

/// A scroll area over `rows` buttons, 24 tall and 4 apart, in the 300 × 200 window: the
/// area is 280 × 180 at (10, 10) and its bar takes 13 of the width.
fn scroll_ui(rows: usize, offset: astra_reactive::Signal<f32>, clicks: Rc<Cell<usize>>) -> Ui {
    let buttons = (0..rows).map(|i| {
        let clicks = clicks.clone();
        let on_click = move || {
            if i == 0 {
                clicks.set(clicks.get() + 1);
            }
        };
        Button::new(format!("Row {i}"), on_click).into()
    });
    ui([astra_widgets::ScrollArea::new()
        .offset(offset)
        .with(Flex::column().spacing(4.0).with(buttons))])
}

fn scroll(ui: &mut Ui, at: Point, delta: astra_core::ScrollDelta) {
    ui.handle_input(InputEvent::PointerMove(at));
    ui.handle_input(InputEvent::Scroll(delta));
}

fn settle(ui: &mut Ui) -> usize {
    let mut t = Duration::from_secs(1);
    let mut frames = 0;
    while ui.needs_frame() {
        t += Duration::from_millis(16);
        ui.frame(t);
        frames += 1;
        assert!(frames < 100, "settles");
    }
    frames
}

#[test]
fn scroll_area_places_content_at_the_offset_and_clamps_it() {
    let offset = signal(0.0f32);
    let mut ui = scroll_ui(20, offset, Rc::default());
    let area = child(&ui, 0);
    assert_eq!(
        ui.rect(area).unwrap(),
        Rect::from_xywh(10.0, 10.0, 280.0, 180.0)
    );
    let content = ui.children(area)[0];
    // 20 rows of 24 with 19 gaps of 4: 556 tall, beside the bar.
    assert_eq!(
        ui.rect(content).unwrap(),
        Rect::from_xywh(10.0, 10.0, 267.0, 556.0)
    );
    offset.set(100.0);
    ui.frame(Duration::ZERO);
    assert_eq!(ui.rect(content).unwrap().min.y, -90.0);
    offset.set(10_000.0);
    ui.frame(Duration::ZERO);
    // Shown clamped: the content's bottom meets the area's.
    assert_eq!(ui.rect(content).unwrap().max.y, 190.0);
}

#[test]
fn scroll_area_wheel_eases_trackpad_follows_and_ends_pass_on() {
    let offset = signal(0.0f32);
    let mut ui = scroll_ui(20, offset, Rc::default());
    let inside = Point::new(150.0, 100.0);
    // Already at the top: scrolling up is not used, so it can reach an outer area.
    scroll(
        &mut ui,
        inside,
        astra_core::ScrollDelta::Lines { x: 0.0, y: 1.0 },
    );
    assert_eq!(offset.get(), 0.0);
    assert!(!ui.is_animating(), "nothing to ease toward");
    // One notch down: three lines of 17 px, eased over several frames, then idle.
    scroll(
        &mut ui,
        inside,
        astra_core::ScrollDelta::Lines { x: 0.0, y: -1.0 },
    );
    let frames = settle(&mut ui);
    assert_eq!(offset.get(), 51.0);
    assert!(frames >= 4, "eased, not a jump: {frames} frames");
    // A trackpad moves by its exact distance at once.
    scroll(
        &mut ui,
        inside,
        astra_core::ScrollDelta::Pixels { x: 0.0, y: -15.5 },
    );
    assert_eq!(offset.get(), 66.5);
    // Past the end it clamps: 556 - 180 = 376.
    scroll(
        &mut ui,
        inside,
        astra_core::ScrollDelta::Pixels { x: 0.0, y: -1000.0 },
    );
    assert_eq!(offset.get(), 376.0);
}

#[test]
fn scroll_area_paints_and_hits_only_what_is_visible() {
    let offset = signal(0.0f32);
    let clicks = Rc::new(Cell::new(0));
    let mut ui = scroll_ui(1000, offset, clicks.clone());
    // 1,000 rows, but only the seven that reach into the 180 px area were painted.
    let content = ui.children(child(&ui, 0))[0];
    let painted = ui
        .children(content)
        .iter()
        .filter(|&&row| ui.rect(row).unwrap().max.y > 10.0 && ui.rect(row).unwrap().min.y < 190.0)
        .count();
    assert_eq!(painted, 7);
    let texts = |ui: &Ui| {
        ui.display_list()
            .commands()
            .iter()
            .filter(|c| matches!(c, astra_render::Command::Text { .. }))
            .count()
    };
    assert_eq!(texts(&ui), 7);
    // Scrolling paints the rows that come into view, and only them.
    offset.set(28.0 * 500.0);
    let (_, stats) = ui.frame(Duration::ZERO);
    assert!(stats.painted < 20, "painted {}", stats.painted);
    assert_eq!(texts(&ui), 7);
    // Row 0 is now far above the area: its old place is outside, so nothing gets it.
    press(&mut ui, Point::new(150.0, 5.0));
    release(&mut ui, Point::new(150.0, 5.0));
    offset.set(0.0);
    ui.frame(Duration::ZERO);
    press(&mut ui, Point::new(100.0, 20.0));
    release(&mut ui, Point::new(100.0, 20.0));
    assert_eq!(clicks.get(), 1);
}

#[test]
fn scroll_bar_drags_pages_and_keys_scroll_from_a_focused_child() {
    let offset = signal(0.0f32);
    let mut ui = scroll_ui(20, offset, Rc::default());
    let area = child(&ui, 0);
    let bar = ui.children(area)[1];
    // 13 wide, along the right edge.
    assert_eq!(
        ui.rect(bar).unwrap(),
        Rect::from_xywh(277.0, 10.0, 13.0, 180.0)
    );
    // Thumb: 180 * 180 / 556 = 58.3, rounded to 58, at the top. Drag it down by the
    // whole travel of 122 px: the end.
    press(&mut ui, Point::new(285.0, 30.0));
    ui.handle_input(InputEvent::PointerMove(Point::new(285.0, 30.0 + 122.0)));
    assert_eq!(offset.get(), 376.0);
    // Escape during a drag puts the offset back.
    key(&mut ui, NamedKey::Escape);
    assert_eq!(offset.get(), 0.0);
    release(&mut ui, Point::new(285.0, 152.0));
    // Pressing below the thumb moves one viewport.
    press(&mut ui, Point::new(285.0, 150.0));
    release(&mut ui, Point::new(285.0, 150.0));
    assert_eq!(offset.get(), 180.0);
    // Keys a focused button does not use bubble to the area.
    let content = ui.children(area)[0];
    ui.set_focus(Some(ui.children(content)[7]));
    key(&mut ui, NamedKey::Home);
    assert_eq!(offset.get(), 0.0);
    key(&mut ui, NamedKey::PageDown);
    assert_eq!(offset.get(), 163.0);
    key(&mut ui, NamedKey::End);
    assert_eq!(offset.get(), 376.0);
}

// ---- Tooltip ------------------------------------------------------------------------

fn tooltip_ui(clicks: Rc<Cell<usize>>) -> Ui {
    let button = Button::new("Export", move || clicks.set(clicks.get() + 1));
    ui([astra_widgets::Tooltip::new("Write the heightmap to a file").with(button)])
}

fn tip(ui: &Ui) -> Option<Rect> {
    let layer = *ui.layers().first()?;
    ui.rect(ui.children(layer)[0])
}

/// Advances the clock to `t` and draws if anything is due, as the runner would.
fn at(ui: &mut Ui, t: Duration) {
    ui.set_time(t);
    if ui.needs_frame() {
        ui.frame(t);
    }
}

#[test]
fn tooltip_shows_after_resting_without_frames_while_waiting() {
    let mut ui = tooltip_ui(Rc::default());
    let over = Point::new(100.0, 20.0);
    ui.set_time(Duration::from_secs(1));
    ui.handle_input(InputEvent::PointerMove(over));
    ui.frame(Duration::from_secs(1));
    // Waiting is free: nothing to draw until the delay of 700 ms is over.
    at(&mut ui, Duration::from_millis(1699));
    assert!(!ui.needs_frame() && tip(&ui).is_none());
    at(&mut ui, Duration::from_millis(1700));
    let card = tip(&ui).expect("shown after the delay");
    // Below the pointer, clearing the cursor, starting at its x.
    assert_eq!((card.min.x, card.min.y), (100.0, 40.0));
    let node = ui.semantics().into_iter().find(|n| n.role == Role::ToolTip);
    assert_eq!(
        node.and_then(|n| n.label).as_deref(),
        Some("Write the heightmap to a file")
    );
    // It takes no pointer: the button below is still what the pointer finds.
    assert_ne!(
        ui.hit_test(card.center()),
        Some(ui.children(ui.layers()[0])[0])
    );
    assert!(!ui.needs_frame(), "idle again once shown");
}

#[test]
fn tooltip_closes_on_leave_and_press_and_waits_again_after_moving() {
    let clicks = Rc::new(Cell::new(0));
    let mut ui = tooltip_ui(clicks.clone());
    let over = Point::new(100.0, 20.0);
    ui.handle_input(InputEvent::PointerMove(over));
    at(&mut ui, Duration::from_millis(700));
    assert!(tip(&ui).is_some());
    // Leaving closes it.
    ui.set_time(Duration::from_millis(800));
    ui.handle_input(InputEvent::PointerMove(Point::new(100.0, 150.0)));
    at(&mut ui, Duration::from_millis(800));
    assert!(tip(&ui).is_none());
    // Back over the button, moving at 1.0 s and again at 1.5 s: shown 700 ms after the
    // last move, not after the first.
    ui.set_time(Duration::from_millis(1000));
    ui.handle_input(InputEvent::PointerMove(over));
    ui.set_time(Duration::from_millis(1500));
    ui.handle_input(InputEvent::PointerMove(Point::new(110.0, 20.0)));
    at(&mut ui, Duration::from_millis(1700));
    assert!(tip(&ui).is_none());
    at(&mut ui, Duration::from_millis(2200));
    assert!(tip(&ui).is_some());
    // A press closes it and still reaches the button.
    press(&mut ui, Point::new(110.0, 20.0));
    release(&mut ui, Point::new(110.0, 20.0));
    assert!(tip(&ui).is_none());
    assert_eq!(clicks.get(), 1);
}

#[test]
fn tooltip_stays_inside_the_window() {
    let mut ui = tooltip_ui(Rc::default());
    // The button spans the row; rest the pointer near its right end and move the row to
    // the bottom by making the window just tall enough.
    ui.set_size(Size::new(300.0, 50.0));
    ui.frame(Duration::ZERO);
    ui.handle_input(InputEvent::PointerMove(Point::new(285.0, 30.0)));
    at(&mut ui, Duration::from_millis(700));
    let card = tip(&ui).expect("shown");
    // Shifted left to end 4 px inside the right edge, and above the pointer, since below
    // there is no room.
    assert_eq!(card.max.x, 296.0);
    assert!(card.max.y <= 30.0 && card.min.y >= 4.0, "{card:?}");
}

#[test]
fn slider_text_over_the_fill_stays_readable_in_both_presets() {
    let colors = |theme: Theme| {
        let root = Flex::column()
            .padding(Insets::uniform(10.0))
            .with([Slider::new("Strength", signal(0.5), 0.0..=1.0).into()]);
        let mut ui = Ui::with_theme(fonts(), theme, root);
        ui.set_size(Size::new(300.0, 100.0));
        ui.frame(Duration::ZERO);
        ui.display_list()
            .commands()
            .iter()
            .filter_map(|c| match c {
                astra_render::Command::Text { color, .. } => Some(*color),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    // Dark: the text already reaches 3:1 on the accent, so it is drawn once per string,
    // in its own colour, as in the reference.
    let dark = Theme::reference_dark();
    assert_eq!(colors(dark.clone()), vec![dark.anchors.text; 2]);
    // Light: dark text on the accent would be 2.9:1, so the part over the fill is drawn
    // in the on-accent colour and the rest in the text colour.
    let light = Theme::reference_light();
    let palette = light.palette();
    let drawn = colors(light.clone());
    assert_eq!(drawn.len(), 4);
    assert_eq!(&drawn[..2], &[palette.on_accent; 2]);
    assert_eq!(&drawn[2..], &[light.anchors.text; 2]);
    assert!(palette.on_accent.contrast(light.anchors.accent) >= 4.5);
}

// ---- Astra's own look ----------------------------------------------------------------

/// The accent-coloured shapes of a slider row at `value`, in the default look.
fn slider_marker(value: f64) -> Vec<Rect> {
    let root = Flex::column().with([Slider::new("Water level", signal(value), 0.0..=1.0).into()]);
    let theme = Theme::dark();
    let accent = theme.anchors.accent;
    let mut ui = Ui::with_theme(fonts(), theme, root);
    ui.set_size(Size::new(300.0, 100.0));
    let (list, _) = ui.frame(Duration::ZERO);
    list.commands()
        .iter()
        .filter_map(|c| match c {
            astra_render::Command::RoundedRect { rect, fill, .. } if *fill == accent => Some(*rect),
            _ => None,
        })
        .collect()
}

#[test]
fn slider_marker_follows_the_value_and_parts_around_text() {
    let middle = slider_marker(0.6);
    assert_eq!(middle.len(), 1);
    assert!((middle[0].max.x - 180.0).abs() <= 1.5, "{middle:?}");
    // Over the label only its ends show, above and below the text.
    let parted = slider_marker(0.15);
    assert_eq!(parted.len(), 2);
    assert!(parted[1].min.y - parted[0].max.y > 16.0, "{parted:?}");
    // At both ends of the range it stays inside the box.
    for value in [0.0, 1.0] {
        for r in slider_marker(value) {
            assert!(r.min.x >= 3.0 && r.max.x <= 297.0, "{r:?}");
        }
    }
}

#[test]
fn section_titles_sit_inside_the_card_in_astras_look() {
    let section = Section::new("Terrain").with([Button::new("Go", || {}).into()]);
    let mut ui = Ui::with_theme(fonts(), Theme::dark(), Flex::column().with([section]));
    ui.set_size(Size::new(300.0, 200.0));
    let surface = Theme::dark().anchors.surface;
    let (list, _) = ui.frame(Duration::ZERO);
    let card = list.commands().iter().find_map(|c| match c {
        astra_render::Command::RoundedRect { rect, fill, .. } if *fill == surface => Some(*rect),
        _ => None,
    });
    let section = child(&ui, 0);
    assert_eq!(card, ui.rect(section), "the card covers title and rows");
    let button = ui.rect(ui.children(section)[0]).expect("laid out");
    let metrics = Theme::dark().metrics;
    assert_eq!(button.min.y, metrics.section_title_height);
    assert_eq!(button.min.x, metrics.card_padding.left);
}

// ---- Application frame ---------------------------------------------------------------

/// A 600 px wide window with a title bar holding one icon button that counts its clicks.
fn title_bar_ui(chrome: WindowChrome) -> (Ui, Rc<Cell<u32>>) {
    let clicks = Rc::new(Cell::new(0));
    let counter = Rc::clone(&clicks);
    let button = IconButton::new(Icon::PLUS, "Add", move || counter.set(counter.get() + 1));
    let root = Flex::column().with([TitleBar::new().with([button.into()])]);
    let mut ui = Ui::with_theme(fonts(), Theme::dark(), root);
    ui.set_window_chrome(chrome);
    ui.set_size(Size::new(600.0, 300.0));
    ui.frame(Duration::ZERO);
    (ui, clicks)
}

fn named(ui: &Ui, label: &str) -> Rect {
    let node = ui
        .semantics()
        .into_iter()
        .find(|n| n.label.as_deref() == Some(label));
    node.unwrap_or_else(|| panic!("no {label}")).rect
}

#[test]
fn title_bar_drags_and_maximizes_the_window_but_its_controls_do_not() {
    let (mut ui, clicks) = title_bar_ui(WindowChrome::default());
    let empty = Point::new(300.0, 20.0);
    press(&mut ui, empty);
    assert_eq!(ui.take_window_actions(), [WindowAction::StartDrag]);
    // The system takes over the drag and may never report the release.
    assert_eq!(ui.pointer_capture(), None);
    press(&mut ui, empty);
    assert_eq!(ui.take_window_actions(), [WindowAction::ToggleMaximize]);

    let button = named(&ui, "Add").center();
    press(&mut ui, button);
    release(&mut ui, button);
    assert_eq!(clicks.get(), 1);
    assert_eq!(ui.take_window_actions(), []);
}

#[test]
fn title_bar_makes_room_for_native_window_buttons() {
    let (mut ui, _) = title_bar_ui(WindowChrome {
        native_buttons_width: 98.0,
        native_height: 52.0,
        ..WindowChrome::default()
    });
    assert_eq!(named(&ui, "Title bar").height(), 52.0);
    assert_eq!(named(&ui, "Add").min.x, 98.0);
    assert!(named(&ui, "Close").is_empty());
    // In full screen the system's buttons are gone and the controls move over.
    ui.set_window_chrome(WindowChrome {
        fullscreen: true,
        ..WindowChrome::default()
    });
    assert!(ui.needs_frame());
    ui.frame(Duration::ZERO);
    assert!(named(&ui, "Add").min.x < 20.0);
}

#[test]
fn title_bar_draws_window_buttons_where_the_system_has_none() {
    let (mut ui, _) = title_bar_ui(WindowChrome {
        draws_buttons: true,
        ..WindowChrome::default()
    });
    assert_eq!(named(&ui, "Close").max.x, 600.0);
    for (label, action) in [
        ("Minimize", WindowAction::Minimize),
        ("Maximize", WindowAction::ToggleMaximize),
        ("Close", WindowAction::Close),
    ] {
        let at = named(&ui, label).center();
        press(&mut ui, at);
        assert_eq!(
            ui.take_window_actions(),
            [],
            "{label} waits for the release"
        );
        release(&mut ui, at);
        assert_eq!(ui.take_window_actions(), [action]);
    }
    // Letting go elsewhere cancels.
    let close = named(&ui, "Close").center();
    press(&mut ui, close);
    release(&mut ui, Point::new(300.0, 200.0));
    assert_eq!(ui.take_window_actions(), []);
}

#[test]
fn nav_item_selects_and_cuts_a_long_name_before_its_note() {
    let chosen = signal(0);
    let long = "A name that is far too long for the row it is in";
    let row = |i: usize, name: &str| -> Element {
        NavItem::new(name, move || chosen.set(i))
            .note("14 km")
            .selected(astra_reactive::memo(move || chosen.get() == i))
            .into()
    };
    let root = Flex::column().with([row(0, "Short"), row(1, long)]);
    let mut ui = Ui::with_theme(fonts(), Theme::dark(), root);
    ui.set_size(Size::new(200.0, 100.0));
    ui.frame(Duration::ZERO);
    let second = child(&ui, 1);
    let at = ui.rect(second).expect("laid out").center();
    press(&mut ui, at);
    release(&mut ui, at);
    assert_eq!(chosen.get_untracked(), 1);
    assert_eq!(ui.semantics()[2].value.as_deref(), Some("selected"));
    // The full name stays for assistive technology; the drawing is cut.
    assert_eq!(ui.semantics()[2].label.as_deref(), Some(long));
    let (list, _) = ui.frame(Duration::from_secs(1));
    let texts: Vec<(f32, f32)> = list
        .commands()
        .iter()
        .filter_map(|c| match c {
            astra_render::Command::Text { origin, layout, .. } => {
                Some((origin.x, origin.x + layout.size().width))
            }
            _ => None,
        })
        .collect();
    let (note, name) = (texts[2], texts[3]);
    assert!(name.1 < note.0, "name {name:?} runs into note {note:?}");
    assert!(name.1 > note.0 - 30.0, "cut too early: {name:?}, {note:?}");
}

#[test]
fn drawer_slides_shut_and_gives_up_its_room_and_input() {
    let open = signal(true);
    let clicks = Rc::new(Cell::new(0));
    let counter = Rc::clone(&clicks);
    let content = Button::new("Inside", move || counter.set(counter.get() + 1));
    let root = Flex::row().with([
        Drawer::new(Side::Left, 120.0, open).with(content),
        Button::new("Beside", || {}).into(),
    ]);
    let mut ui = Ui::with_theme(fonts(), Theme::dark(), root);
    ui.set_size(Size::new(400.0, 40.0));
    ui.frame(Duration::ZERO);
    assert_eq!(named(&ui, "Beside").min.x, 120.0);
    assert!(!ui.is_animating(), "it opens the window in place");

    open.set(false);
    ui.frame(Duration::ZERO);
    ui.frame(Duration::from_millis(60));
    let halfway = named(&ui, "Beside").min.x;
    assert!(halfway > 0.0 && halfway < 120.0, "{halfway}");
    // The content slides; it is not squeezed.
    assert_eq!(named(&ui, "Inside").width(), 120.0);
    assert!(ui.is_animating());

    ui.frame(Duration::from_secs(1));
    ui.frame(Duration::from_secs(1));
    assert_eq!(named(&ui, "Beside").min.x, 0.0);
    assert!(!ui.needs_frame(), "settled drawers draw nothing");
    let at = Point::new(2.0, 20.0);
    press(&mut ui, at);
    release(&mut ui, at);
    assert_eq!(clicks.get(), 0);
}

#[test]
fn focus_shows_for_the_keyboard_and_not_for_clicks() {
    let root = Flex::column().with([Button::new("One", || {}).into()]);
    let mut ui = Ui::with_theme(fonts(), Theme::dark(), root);
    ui.set_size(Size::new(200.0, 60.0));
    ui.frame(Duration::ZERO);
    let accent = Theme::dark().anchors.accent;
    let outlined = |ui: &mut Ui| {
        let (list, _) = ui.frame(Duration::from_secs(1));
        list.commands().iter().any(|c| {
            matches!(c, astra_render::Command::RoundedRect { border: Some(b), .. }
                if b.color == accent)
        })
    };
    let at = Point::new(50.0, 15.0);
    press(&mut ui, at);
    release(&mut ui, at);
    assert!(ui.focus().is_some());
    assert!(!outlined(&mut ui));
    key(&mut ui, NamedKey::Tab);
    assert!(outlined(&mut ui));
    press(&mut ui, at);
    release(&mut ui, at);
    assert!(!outlined(&mut ui));
}
#[test]
fn splitter_drag_cancel_collapse_and_keyboard() {
    use astra_widgets::Splitter;
    let size = signal(90.);
    let collapsed = signal(false);
    let root = Splitter::new(astra_layout::Axis::Horizontal, size)
        .minimum(40., 80.)
        .collapsed(collapsed)
        .with(Label::new("left"), Label::new("right"));
    let mut u = Ui::new(fonts(), root);
    u.set_size(Size::new(300., 200.));
    u.frame(Duration::ZERO);
    let grip = child(&u, 1);
    let at = u.rect(grip).unwrap().center();
    press(&mut u, at);
    u.handle_input(InputEvent::PointerMove(Point::new(800., 10.)));
    assert!(size.get() <= 220. && size.get() > 90.);
    key(&mut u, NamedKey::Escape);
    release(&mut u, at);
    assert_eq!(size.get(), 90.);
    key(&mut u, NamedKey::ArrowLeft);
    assert!(size.get() < 90.);
    collapsed.set(true);
    u.frame(Duration::ZERO);
    assert!(u.rect(grip).unwrap().is_empty());
    assert_eq!(u.rect(child(&u, 2)).unwrap().width(), 300.);
}

#[test]
fn a_long_message_makes_its_dialog_taller() {
    use astra_widgets::Dialog;
    let height = |text: String| {
        let show = move |cx: &mut astra_ui::EventCx<'_>| Dialog::message(cx, "Title", &text);
        let mut u = ui([Button::with_context("Show", show).into()]);
        u.set_size(Size::new(600., 600.));
        let owner = child(&u, 0);
        u.set_focus(Some(owner));
        key(&mut u, NamedKey::Enter);
        u.frame(Duration::ZERO);
        let modal = u.layers()[0];
        let panel = u.children(modal)[0];
        u.rect(panel).unwrap().height()
    };
    let short = height("One line.".into());
    let long = height("A line of a longer message.\n\n".repeat(6));
    assert!(long > short + 60., "{short} {long}");
}

#[test]
fn dialogs_restore_focus_and_only_commit_confirmed_edits() {
    use astra_widgets::Dialog;
    let value = signal("Old".to_string());
    let mut u =
        ui([Button::with_context("Rename", move |cx| Dialog::input(cx, "Name", value)).into()]);
    let owner = child(&u, 0);
    u.set_focus(Some(owner));
    for confirm in [false, true] {
        key(&mut u, NamedKey::Enter);
        u.frame(Duration::ZERO);
        assert_eq!(u.layers().len(), 1);
        u.handle_input(InputEvent::Key {
            key: Key::Character("a".into()),
            pressed: true,
            repeat: false,
            text: Some("a".into()),
        });
        key(
            &mut u,
            if confirm {
                NamedKey::Enter
            } else {
                NamedKey::Escape
            },
        );
        assert_eq!(u.focus(), Some(owner));
        assert!(u.layers().is_empty());
        assert_eq!(value.get(), if confirm { "a" } else { "Old" });
    }
}

#[test]
fn search_filters_by_subsequence_and_returns_original_index() {
    use astra_widgets::SearchPalette;
    let index = signal(None);
    let mut u = ui([Button::with_context("Search", move |cx| {
        SearchPalette::open(
            cx,
            vec![("A".into(), "First".into()), ("B".into(), "Second".into())],
            move |i| index.set(Some(i)),
        )
    })
    .into()]);
    u.set_focus(Some(child(&u, 0)));
    key(&mut u, NamedKey::Enter);
    u.frame(Duration::ZERO);
    for c in ["S", "c", "d"] {
        u.handle_input(InputEvent::Key {
            key: Key::Character(c.into()),
            pressed: true,
            repeat: false,
            text: Some(c.into()),
        });
    }
    key(&mut u, NamedKey::Enter);
    assert_eq!(index.get(), Some(1));
    assert!(u.layers().is_empty());
}

#[test]
fn long_popup_is_bounded_and_reveals_last_command() {
    use astra_widgets::{Menu, MenuBar};
    let choice = signal(None);
    let mut u = ui([MenuBar::with([Menu::new(
        "Window",
        (0..200).map(|i| i.to_string()).collect::<Vec<_>>(),
        move |i| choice.set(Some(i)),
    )])]);
    key(&mut u, NamedKey::Tab);
    key(&mut u, NamedKey::Enter);
    u.frame(Duration::ZERO);
    let popup = u.focus().unwrap();
    assert!(
        u.rect(u.root())
            .unwrap()
            .contains_rect(u.rect(popup).unwrap())
    );
    key(&mut u, NamedKey::End);
    assert!(u.frame(Duration::ZERO).0.commands().len() < 80);
    key(&mut u, NamedKey::Enter);
    assert_eq!(choice.get(), Some(199));
    assert!(u.layers().is_empty());
}
#[test]
fn tabs_hide_inactive_pages_and_toasts_expire() {
    use astra_widgets::{Tabs, Toast};
    let page = signal(0);
    let mut u = ui([Tabs::with_pages(
        [
            ("First", Label::new("Note").into()),
            (
                "Second",
                Button::with_context("Notify", |cx| {
                    Toast::show(cx, "Saved", Duration::from_secs(1))
                })
                .into(),
            ),
        ],
        page,
    )]);
    key(&mut u, NamedKey::Tab);
    key(&mut u, NamedKey::ArrowRight);
    assert_eq!(page.get(), 1);
    u.frame(Duration::ZERO);
    key(&mut u, NamedKey::Tab);
    key(&mut u, NamedKey::Enter);
    assert_eq!(u.layers().len(), 1);
    u.frame(Duration::from_secs(1));
    assert!(u.layers().is_empty());
}

#[test]
fn loading_and_disabled_buttons_block_clicks_and_keep_their_size() {
    let loading = signal(false);
    let disabled = signal(false);
    let count = signal(0);
    let activate = move || count.update(|n| *n += 1);
    let mut u = ui([
        Button::new("Download Updates", activate)
            .primary()
            .pill()
            .trailing_icon(Icon::ARROW_RIGHT)
            .loading(loading)
            .disabled(disabled)
            .into(),
        IconButton::new(Icon::PLUS, "Add", activate)
            .loading(loading)
            .disabled(disabled)
            .into(),
    ]);
    let rects = [0, 1].map(|i| u.rect(child(&u, i)).unwrap());
    for (busy, off) in [(true, false), (true, true), (false, true), (false, false)] {
        loading.set(busy);
        disabled.set(off);
        u.frame(Duration::ZERO);
        for (i, r) in rects.into_iter().enumerate() {
            assert_eq!(u.rect(child(&u, i)), Some(r));
            let node = u
                .semantics()
                .into_iter()
                .find(|n| n.id == child(&u, i))
                .unwrap();
            assert_eq!(node.focusable, !busy && !off);
            press(&mut u, r.center());
            release(&mut u, r.center());
        }
        assert_eq!(count.get(), if busy || off { 0 } else { 2 });
    }
    loading.set(true);
    key(&mut u, NamedKey::Enter);
    assert_eq!(count.get(), 2);
    for rect in rects {
        loading.set(false);
        press(&mut u, rect.center());
        loading.set(true);
        u.frame(Duration::ZERO);
        loading.set(false);
        u.frame(Duration::ZERO);
        release(&mut u, rect.center());
    }
    assert_eq!(count.get(), 2, "a stale release must not activate a button");
}

#[test]
fn spinner_sleeps_when_hidden_or_motion_is_disabled() {
    use astra_widgets::Spinner;
    let active = signal(true);
    let mut u = Ui::new(fonts(), Spinner::new().running(active));
    u.set_size(Size::new(30., 30.));
    let frame = |u: &mut Ui, t| u.frame(Duration::from_millis(t)).0.commands().to_vec();
    let first = frame(&mut u, 0);
    assert!(!first.is_empty());
    assert!(u.needs_frame());
    assert_ne!(first, frame(&mut u, 125));
    active.set(false);
    assert!(frame(&mut u, 150).is_empty());
    assert!(!u.needs_frame());
    assert_eq!(u.frame(Duration::from_secs(1)).1.painted, 0);
    let mut theme = Theme::light();
    theme.motion = astra_style::Motion::NONE;
    let mut u = Ui::with_theme(fonts(), theme, Spinner::new());
    u.set_size(Size::new(12., 12.));
    assert!(!frame(&mut u, 0).is_empty());
    assert!(!u.needs_frame());
}

#[test]
fn nested_dropdown_skips_disabled_rows_and_returns_focus() {
    use astra_widgets::{Dropdown, MenuEntry};
    let open = signal(false);
    let picked = signal(None);
    let mut u = ui([Button::with_context("Options", move |cx| {
        let choices = (0..100)
            .map(|i| {
                MenuEntry::item(i.to_string(), None, move |_| picked.set(Some(i))).disabled(i == 99)
            })
            .collect();
        Dropdown::new(vec![
            MenuEntry::heading("Choices"),
            MenuEntry::item("Unavailable", None, |_| panic!()).disabled(true),
            MenuEntry::separator(),
            MenuEntry::submenu(
                "More",
                Icon::PLUS,
                vec![MenuEntry::submenu("Numbers", None, choices)],
            ),
        ])
        .open_signal(open)
        .open(cx);
    })
    .into()]);
    key(&mut u, NamedKey::Tab);
    let owner = u.focus();
    key(&mut u, NamedKey::Enter);
    u.frame(Duration::ZERO);
    assert!(open.get());
    for nav in [
        NamedKey::ArrowDown,
        NamedKey::ArrowRight,
        NamedKey::ArrowRight,
        NamedKey::Escape,
        NamedKey::ArrowRight,
        NamedKey::End,
    ] {
        key(&mut u, nav);
        u.frame(Duration::ZERO);
        assert!(open.get());
    }
    assert!(
        u.semantics()
            .iter()
            .any(|n| n.role == Role::Menu && n.value.as_deref() == Some("98"))
    );
    key(&mut u, NamedKey::Enter);
    assert_eq!(picked.get(), Some(98));
    assert!(!open.get());
    assert_eq!(u.focus(), owner);
}

#[test]
fn searchable_dropdown_filters_details_and_handles_empty_results() {
    use astra_widgets::{Dropdown, MenuEntry};
    let picked = signal(false);
    let mut u = ui([Button::with_context("Pick", move |cx| {
        Dropdown::new(vec![
            MenuEntry::item("Other", None, |_| panic!()),
            MenuEntry::item("Local", Icon::FOLDER, move |_| picked.set(true))
                .detail("This machine"),
        ])
        .searchable("Find", "Empty")
        .open(cx)
    })
    .into()]);
    key(&mut u, NamedKey::Tab);
    key(&mut u, NamedKey::Enter);
    u.frame(Duration::ZERO);
    u.handle_input(InputEvent::Key {
        key: Key::Character("MACHINEX".into()),
        text: Some("MACHINEX".into()),
        pressed: true,
        repeat: false,
    });
    u.frame(Duration::ZERO);
    key(&mut u, NamedKey::Enter);
    assert!(!picked.get() && !u.layers().is_empty());
    key(&mut u, NamedKey::Backspace);
    u.frame(Duration::ZERO);
    key(&mut u, NamedKey::Enter);
    assert!(picked.get() && u.layers().is_empty());
}

#[test]
fn a_dropdown_appears_as_a_whole_and_lines_up_with_its_anchor() {
    use astra_core::Rect;
    use astra_render::Command;
    use astra_widgets::{Dropdown, MenuEntry};
    let anchor = signal(Rect::from_xywh(300., 20., 60., 20.));
    let centered = signal(false);
    let mut u = ui([Button::with_context("Pick", move |cx| {
        let entries = vec![MenuEntry::item("Local", None, |_| {})];
        let menu = Dropdown::new(entries)
            .width(120.)
            .searchable("Find", "None");
        let menu = if centered.get() {
            menu.centered()
        } else {
            menu
        };
        menu.open_at(cx, anchor.get());
    })
    .into()]);
    u.set_size(Size::new(400., 300.));
    key(&mut u, NamedKey::Tab);
    // Every text of the menu, also the one of the search field, is faint at first.
    let open = |u: &mut Ui, at: u64| {
        let before = u.frame(Duration::from_secs(at)).0.len();
        key(u, NamedKey::Enter);
        let mut texts = |millis: u64| {
            let (list, _) = u.frame(Duration::from_secs(at) + Duration::from_millis(millis));
            let texts = list.commands()[before..].iter().filter_map(|c| match c {
                Command::Text { color, .. } => Some(color.a),
                _ => None,
            });
            texts.collect::<Vec<_>>()
        };
        let faint = texts(1);
        assert!(
            faint.len() >= 2 && faint.iter().all(|a| *a < 0.3),
            "{faint:?}"
        );
        texts(500);
        let shown = texts(501);
        assert!(shown.iter().all(|a| *a > 0.3), "{shown:?}");
        let tree = u.access_tree();
        let item = tree
            .nodes
            .iter()
            .find(|n| n.label.as_deref() == Some("Local"));
        let rect = item.unwrap().rect;
        key(u, NamedKey::Escape);
        rect
    };
    // There is no room to the right, so it ends where its anchor does.
    let r = open(&mut u, 1);
    assert!((r.center().x - 300.).abs() <= 1., "{r:?}");
    anchor.set(Rect::from_xywh(200., 20., 60., 20.));
    centered.set(true);
    let r = open(&mut u, 3);
    assert!((r.center().x - 230.).abs() <= 1., "{r:?}");
}

#[test]
fn text_is_found_whatever_the_size_of_its_letters() {
    use astra_widgets::find_text;
    assert_eq!(find_text("Light a light", "light"), [0..5, 8..13]);
    assert_eq!(find_text("Größe ÖLÖL", "ölö").first(), Some(&(8..13)));
    assert!(find_text("Light", "").is_empty() && find_text("Lig", "light").is_empty());
}

#[test]
fn searchable_submenu_dialog_returns_focus_to_the_trigger() {
    use astra_widgets::{Dialog, Dropdown, MenuEntry};
    let mut u = ui([Button::with_context("Options", |cx| {
        Dropdown::new(vec![MenuEntry::submenu(
            "Help",
            None,
            vec![MenuEntry::item("About", None, |cx| {
                Dialog::about(cx, "Test", "Details")
            })],
        )])
        .searchable("Find", "Empty")
        .open(cx);
    })
    .into()]);
    key(&mut u, NamedKey::Tab);
    let owner = u.focus().unwrap();
    for nav in [
        NamedKey::Enter,
        NamedKey::ArrowDown,
        NamedKey::ArrowRight,
        NamedKey::Enter,
    ] {
        key(&mut u, nav);
        u.frame(Duration::ZERO);
    }
    assert!(u.semantics().iter().any(|n| n.role == Role::Dialog));
    key(&mut u, NamedKey::Escape);
    assert!(u.layers().is_empty());
    assert_eq!(u.focus(), Some(owner));
}

#[test]
fn keyboard_focus_reveals_the_nearest_edge_and_wraps_back() {
    let offset = signal(0.);
    let mut u = scroll_ui(20, offset, Rc::default());
    let viewport = u.rect(child(&u, 0)).unwrap();
    for i in 0..20 {
        key(&mut u, NamedKey::Tab);
        u.frame(Duration::ZERO);
        let row = u.rect(u.focus().unwrap()).unwrap();
        assert_eq!(row.intersect(viewport), row, "row {i}");
        assert_eq!(offset.get(), (i as f32 * 28. + 24. - 180.).max(0.));
    }
    key(&mut u, NamedKey::Tab);
    u.frame(Duration::ZERO);
    assert_eq!(offset.get(), 0.);
}

#[test]
fn settings_filter_navigate_and_keep_live_changes() {
    use astra_widgets::{SettingsDialog, SettingsGroup};
    let applied = signal(false);
    let mut u = ui([Button::with_context("Preferences", move |cx| {
        SettingsDialog::open(cx, "Apply instantly", |settings| {
            settings.section(
                "General options",
                "document format",
                SettingsGroup::new("Editing").row(
                    "Format",
                    "Set language",
                    Button::new("Markdown", || {}),
                ),
            );
            settings.section(
                "View",
                "workspace appearance",
                SettingsGroup::new("Workspace").row(
                    "Layout",
                    "Panel size",
                    Button::new("Apply", move || applied.set(true)),
                ),
            );
        })
    })
    .into()]);
    u.set_size(Size::new(900., 650.));
    let owner = child(&u, 0);
    u.set_focus(Some(owner));
    let lookup = |u: &Ui, label: &str| {
        u.semantics()
            .into_iter()
            .find(|n| n.label.as_deref() == Some(label) && !n.rect.is_empty())
            .map(|n| n.rect)
    };
    let activate = |u: &mut Ui, label: &str| {
        let r = lookup(u, label).unwrap_or_else(|| panic!("missing {label}"));
        press(u, r.center());
        release(u, r.center());
        u.frame(Duration::ZERO);
    };
    let type_query = |u: &mut Ui, query: &str| {
        u.handle_input(InputEvent::Key {
            key: Key::Character(query.into()),
            pressed: true,
            repeat: false,
            text: Some(query.into()),
        });
        u.frame(Duration::ZERO);
    };
    key(&mut u, NamedKey::Enter);
    u.frame(Duration::ZERO);
    assert_eq!(u.rect(u.focus().unwrap()), lookup(&u, "Search settings"));
    type_query(&mut u, "APPEAR view");
    assert!(lookup(&u, "Apply").is_some());
    assert!(lookup(&u, "Markdown").is_none());
    type_query(&mut u, "abc");
    assert!(lookup(&u, "No matching settings").is_some());
    activate(&mut u, "View");
    assert!(lookup(&u, "No matching settings").is_none());
    activate(&mut u, "Apply");
    assert!(applied.get());
    activate(&mut u, "General");
    assert!(lookup(&u, "Markdown").is_some());
    activate(&mut u, "Close settings");
    assert_eq!(u.focus(), Some(owner));
    assert!(u.layers().is_empty());
    key(&mut u, NamedKey::Enter);
    u.frame(Duration::ZERO);
    assert!(applied.get() && lookup(&u, "Markdown").is_some());
    key(&mut u, NamedKey::Escape);
    assert_eq!(u.focus(), Some(owner));
    key(&mut u, NamedKey::Enter);
    for size in [
        Size::new(0., 0.),
        Size::new(300., 200.),
        Size::new(1440., 860.),
    ] {
        u.set_size(size);
        u.frame(Duration::ZERO);
        assert!(
            u.semantics()
                .iter()
                .all(|node| node.rect.width().is_finite() && node.rect.height().is_finite())
        );
    }
    press(&mut u, Point::new(2., 2.));
    assert!(u.layers().is_empty());
    assert_eq!(u.focus(), Some(owner));
}

#[test]
fn explicit_reveal_follows_nested_scroll_areas() {
    use astra_widgets::ScrollArea;
    let outer = signal(0.);
    let inner = signal(0.);
    struct ShortViewport;
    impl astra_ui::Widget for ShortViewport {
        fn measure(&mut self, _: &mut astra_ui::MeasureCx<'_>) -> astra_layout::SizeHint {
            astra_layout::SizeHint::fixed(Size::new(200., 90.))
        }
    }
    let rows = (0..12).map(|i| Button::new(format!("Nested {i}"), || {}).into());
    let nested = Element::new(ShortViewport).child(
        ScrollArea::new()
            .offset(inner)
            .with(Flex::column().with(rows)),
    );
    let before = (0..8).map(|_| Button::new("Before", || {}).into());
    let mut u = ui([ScrollArea::new()
        .offset(outer)
        .with(Flex::column().with(before.chain(std::iter::once(nested))))]);
    let target = u
        .semantics()
        .into_iter()
        .find(|n| n.label.as_deref() == Some("Nested 11"))
        .unwrap()
        .id;
    u.scroll_into_view(target);
    u.frame(Duration::ZERO);
    assert!(outer.get() > 0. && inner.get() > 0.);
    let r = u.rect(target).unwrap();
    assert_eq!(r.intersect(u.rect(child(&u, 0)).unwrap()), r);
    let previous = (outer.get(), inner.get());
    u.scroll_into_view(target);
    assert_eq!(previous, (outer.get(), inner.get()));
}

#[test]
fn horizontal_area_scrolls_drags_and_reveals_focus() {
    use astra_core::ScrollDelta;
    let offset = signal(0.);
    let row = Flex::row()
        .spacing(4.)
        .with((0..20).map(|i| Button::new(format!("Column {i}"), || {}).into()));
    let mut u = ui([astra_widgets::ScrollArea::horizontal()
        .offset(offset)
        .with(row)]);
    let area = child(&u, 0);
    let content = u.children(area)[0];
    let bar = u.rect(u.children(area)[1]).unwrap();
    assert_eq!(bar.height(), 13.);
    assert_eq!(bar.width(), 280.);
    let pos = Point::new(bar.x() + 3., bar.center().y);
    press(&mut u, pos);
    u.handle_input(InputEvent::PointerMove(bar.center()));
    assert!(offset.get() > 280.);
    key(&mut u, NamedKey::Escape);
    assert_eq!(offset.get(), 0.);
    release(&mut u, pos);
    let at = u.rect(area).unwrap().center();
    scroll(&mut u, at, ScrollDelta::Pixels { x: -32., y: 0. });
    u.frame(Duration::ZERO);
    assert_eq!(u.rect(content).unwrap().x(), -22.);
    scroll(&mut u, at, ScrollDelta::Lines { x: 0., y: -1. });
    settle(&mut u);
    assert!(offset.get() > 32.);
    let last = u.children(content)[19];
    u.set_focus(Some(last));
    u.frame(Duration::from_secs(2));
    assert!(u.rect(last).unwrap().max.x <= u.rect(area).unwrap().max.x + 0.5);
    let end = offset.get();
    key(&mut u, NamedKey::ArrowLeft);
    assert_eq!(offset.get(), end - 17.);
    key(&mut u, NamedKey::Home);
    assert_eq!(offset.get(), 0.);
}

#[test]
fn tooltips_wrap_and_only_skip_the_delay_during_grace() {
    use astra_widgets::Tooltip;
    let mut u = ui([
        Tooltip::new(
            "First line\nThis second line is long enough to wrap again inside the narrow window.",
        )
        .with(Button::new("First", || {})),
        Tooltip::new("Short").with(Button::new("Next", || {})),
    ]);
    u.set_size(Size::new(176., 240.));
    u.frame(Duration::ZERO);
    let first = u.rect(child(&u, 0)).unwrap().center();
    let second = u.rect(child(&u, 1)).unwrap().center();
    u.handle_input(InputEvent::PointerMove(first));
    at(&mut u, Duration::from_millis(700));
    let large = tip(&u).unwrap();
    assert!(large.max.x <= 172. && large.min.x >= 4.);
    assert!(
        u.display_list().commands().iter().any(
            |cmd| matches!(cmd,astra_render::Command::Text{layout,..} if layout.line_count()>=3)
        )
    );
    u.set_time(Duration::from_millis(750));
    u.handle_input(InputEvent::PointerMove(second));
    at(&mut u, Duration::from_millis(750));
    assert!(tip(&u).unwrap().height() < large.height());
    u.handle_input(InputEvent::PointerMove(Point::new(2., 222.)));
    u.set_time(Duration::from_millis(1500));
    u.handle_input(InputEvent::PointerMove(first));
    at(&mut u, Duration::from_millis(1500));
    assert!(tip(&u).is_none());
}

#[test]
fn a_long_combo_selects_the_scrolled_row() {
    let selected = signal(0);
    let mut u = ui([astra_widgets::ComboBox::new(
        (0..100).map(|i| format!("Item {i}")).collect::<Vec<_>>(),
        selected,
    )
    .into()]);
    let center = u.rect(child(&u, 0)).unwrap().center();
    press(&mut u, center);
    release(&mut u, center);
    u.frame(Duration::ZERO);
    let r = u.rect(u.children(u.layers()[0])[0]).unwrap();
    let at = Point::new(r.center().x, r.y() + 15.);
    scroll(
        &mut u,
        at,
        astra_core::ScrollDelta::Lines { x: 0., y: -30. },
    );
    for _ in 0..22 {
        scroll(
            &mut u,
            at,
            astra_core::ScrollDelta::Pixels { x: 0., y: -1. },
        );
    }
    u.frame(Duration::ZERO);
    press(&mut u, at);
    release(&mut u, at);
    assert_eq!(selected.get(), 31);
    press(&mut u, center);
    release(&mut u, center);
    u.frame(Duration::ZERO);
    key(&mut u, NamedKey::PageDown);
    u.frame(Duration::ZERO);
    key(&mut u, NamedKey::Enter);
    assert!(selected.get() > 31);
}

#[test]
fn narrow_check_labels_fit_but_keep_their_full_semantics() {
    let name = "Keep the original resolution of imported textures";
    let mut u = ui([
        CheckBox::new(name, signal(false)).into(),
        astra_widgets::Toggle::new(signal(true)).label(name).into(),
    ]);
    u.set_size(Size::new(150., 140.));
    u.frame(Duration::ZERO);
    assert_eq!(
        u.semantics()
            .iter()
            .filter(|n| n.label.as_deref() == Some(name))
            .count(),
        2
    );
    let mut labels = 0;
    for c in u.display_list().commands() {
        if let astra_render::Command::Text { origin, layout, .. } = c {
            assert!(origin.x + layout.size().width <= 140.5);
            assert!(layout.glyph_count() < name.len());
            labels += 1;
        }
    }
    assert_eq!(labels, 2);
}

#[test]
fn form_fields_align_after_resize_and_follow_row_order() {
    use astra_widgets::{Form, TextField};
    let mut u = ui([Form::new().spacing(12., 8.).with([
        ("Name", TextField::new(signal(String::new())).into()),
        (
            "Access code",
            TextField::new(signal(String::new())).password().into(),
        ),
    ])]);
    let form = child(&u, 0);
    let fields = [u.children(form)[1], u.children(form)[3]];
    for width in [300., 520., 220.] {
        u.set_size(Size::new(width, 200.));
        u.frame(Duration::ZERO);
        let [first, second] = fields.map(|id| u.rect(id).unwrap());
        assert_eq!(first.x(), second.x());
        assert_eq!(first.max.x, width - 10.);
        assert_eq!(second.y() - first.max.y, 8.);
    }
    for id in fields {
        key(&mut u, NamedKey::Tab);
        assert_eq!(u.focus(), Some(id));
    }
}

#[test]
fn long_combo_limits_popup_height_and_drags_to_the_last_row() {
    let selected = signal(0);
    let options = (0..120)
        .map(|i| format!("Revision {i}"))
        .collect::<Vec<_>>();
    let mut u = ui([astra_widgets::ComboBox::new(options, selected).into()]);
    u.set_size(Size::new(350., 600.));
    u.frame(Duration::ZERO);
    let anchor = u.rect(child(&u, 0)).unwrap();
    press(&mut u, anchor.center());
    release(&mut u, anchor.center());
    u.frame(Duration::ZERO);
    let rect = u.rect(u.children(u.layers()[0])[0]).unwrap();
    assert!(rect.y() > anchor.max.y);
    assert_eq!(rect.height(), 8. * 19. + 8.);
    let x = rect.max.x - 7.;
    press(&mut u, Point::new(x, rect.min.y + 10.));
    release(&mut u, Point::new(x, rect.max.y - 8.));
    u.frame(Duration::ZERO);
    assert_eq!(selected.get(), 0);
    assert_eq!(u.layers().len(), 1);
    let last = Point::new(rect.center().x, rect.max.y - 15.);
    press(&mut u, last);
    release(&mut u, last);
    assert_eq!(selected.get(), 119);
}

// ---- Numeric inspector --------------------------------------------------------------
fn type_number(u: &mut Ui, text: &str) {
    u.handle_input(InputEvent::Key {
        key: Key::Character(text.into()),
        pressed: true,
        repeat: false,
        text: Some(text.into()),
    });
}

#[test]
fn number_commits_finite_text_or_discards_invalid_drafts() {
    use astra_widgets::NumberField;
    let value = signal(1.125);
    let mut u = ui([
        NumberField::new("Height", value, -5.0..=5.)
            .step(0.25)
            .into(),
        Button::new("Next", || {}).into(),
    ]);
    key(&mut u, NamedKey::Tab);
    assert!(u.text_input_area().is_some());
    key(&mut u, NamedKey::Enter);
    assert_eq!(value.get(), 1.125, "focus alone must not round a value");
    key(&mut u, NamedKey::F2);
    type_number(&mut u, "-2,32");
    assert_eq!(value.get(), 1.125);
    key(&mut u, NamedKey::Enter);
    assert_eq!(value.get(), -2.25);
    assert!(u.text_input_area().is_none());
    key(&mut u, NamedKey::Enter);
    type_number(&mut u, "NaN");
    key(&mut u, NamedKey::Enter);
    u.frame(Duration::ZERO);
    assert!(u.text_input_area().is_some());
    assert_eq!(value.get(), -2.25);
    type_number(&mut u, "20");
    key(&mut u, NamedKey::Tab);
    assert_eq!(value.get(), 5.);
    assert_eq!(u.focus(), Some(child(&u, 1)));
    key(&mut u, NamedKey::Tab);
    type_number(&mut u, "1e900");
    key(&mut u, NamedKey::Tab);
    assert_eq!(value.get(), 5.);
}

#[test]
fn number_cancel_loading_and_external_changes_do_not_write_back_old_text() {
    use astra_widgets::NumberField;
    let value = signal(4.);
    let loading = signal(false);
    let disabled = signal(false);
    let mut u = ui([NumberField::new("Iterations", value, 0.0..=10.)
        .loading(loading)
        .disabled(disabled)
        .into()]);
    let first = child(&u, 0);
    u.set_focus(Some(first));
    type_number(&mut u, "8");
    key(&mut u, NamedKey::Escape);
    assert_eq!(value.get(), 4.);
    type_number(&mut u, "9");
    value.set(3.);
    u.set_focus(None);
    assert_eq!(value.get(), 3.);
    for blocked in [loading, disabled] {
        u.set_focus(Some(first));
        type_number(&mut u, "7");
        blocked.set(true);
        u.frame(Duration::ZERO);
        u.frame(Duration::from_millis(20));
        key(&mut u, NamedKey::Enter);
        assert!(u.focus().is_none());
        assert_eq!(value.get(), 3.);
        blocked.set(false);
    }
}

#[test]
fn double_click_slider_restores_the_pre_click_value_and_supports_text_shortcuts() {
    let value = signal(4.);
    let mut u = ui([Slider::new("Width", value, 0.0..=20.).step(1.).into()]);
    for _ in 0..2 {
        let p = Point::new(247., 22.);
        press(&mut u, p);
        release(&mut u, p);
    }
    assert_eq!(value.get(), 4.);
    assert!(u.text_input_area().is_some());
    type_number(&mut u, "7.8");
    key(&mut u, NamedKey::Escape);
    assert_eq!(value.get(), 4.);
    type_number(&mut u, "7.8");
    key(&mut u, NamedKey::Enter);
    assert_eq!(value.get(), 8.);
    key(&mut u, NamedKey::F2);
    let cmd = Modifiers {
        ctrl: true,
        logo: true,
        ..Modifiers::NONE
    };
    modifiers(&mut u, cmd);
    type_number(&mut u, "c");
    modifiers(&mut u, Modifiers::NONE);
    type_number(&mut u, "11");
    modifiers(&mut u, cmd);
    type_number(&mut u, "a");
    type_number(&mut u, "v");
    modifiers(&mut u, Modifiers::NONE);
    key(&mut u, NamedKey::Enter);
    assert_eq!(value.get(), 8.);
    key(&mut u, NamedKey::ArrowUp);
    assert_eq!(value.get(), 9.);
}

#[test]
fn linked_sliders_follow_edits_from_any_axis_and_detach_on_removal() {
    use astra_widgets::LinkedSliders;
    let (x, y, z, linked) = (signal(2.), signal(3.), signal(4.), signal(true));
    let mut u =
        ui([LinkedSliders::new(linked, 0.0..=10.)
            .step(1.)
            .with([("X", x), ("Y", y), ("Z", z)])]);
    assert_eq!((x.get(), y.get(), z.get()), (2., 2., 2.));
    let rows = u.children(child(&u, 0)).to_vec();
    u.set_focus(Some(rows[1]));
    key(&mut u, NamedKey::ArrowUp);
    assert_eq!((x.get(), y.get(), z.get()), (3., 3., 3.));
    type_number(&mut u, "7");
    key(&mut u, NamedKey::Enter);
    assert_eq!((x.get(), y.get(), z.get()), (7., 7., 7.));
    u.set_focus(Some(rows[3]));
    key(&mut u, NamedKey::Space);
    assert!(!linked.get());
    z.set(4.);
    assert_eq!(x.get(), 7.);
    linked.set(true);
    assert_eq!(z.get(), 7.);
    z.set(13.);
    assert_eq!((x.get(), y.get(), z.get()), (10., 10., 10.));
    drop(u);
    y.set(0.);
    assert_eq!(x.get(), 10.);
}

#[test]
fn range_bar_preserves_order_and_width_and_can_cancel() {
    use astra_widgets::RangeBar;
    let pair = signal((2., 7.));
    let mut u = ui([RangeBar::new("Layer", pair, 0.0..=10.)
        .step(1.)
        .precision(0)
        .into()]);
    press(&mut u, Point::new(150., 40.));
    u.handle_input(InputEvent::PointerMove(Point::new(540., 40.)));
    assert_eq!(pair.get(), (5., 10.));
    key(&mut u, NamedKey::Escape);
    release(&mut u, Point::new(540., 40.));
    assert_eq!(pair.get(), (2., 7.));
    press(&mut u, Point::new(72., 40.));
    release(&mut u, Point::new(400., 40.));
    assert_eq!(pair.get(), (7., 7.));
    // When the handles coincide, dragging left must open the lower end.
    press(&mut u, Point::new(205., 40.));
    assert_eq!(pair.get(), (7., 7.));
    release(&mut u, Point::new(152., 40.));
    assert_eq!(pair.get(), (5., 7.));
    key(&mut u, NamedKey::Home);
    assert_eq!(pair.get(), (0., 7.));
    key(&mut u, NamedKey::Space);
    key(&mut u, NamedKey::End);
    assert_eq!(pair.get(), (0., 10.));
    key(&mut u, NamedKey::ArrowLeft);
    assert_eq!(pair.get(), (0., 9.));
    assert_eq!(u.semantics()[1].value.as_deref(), Some("0 – 9"));
}

#[test]
fn inspector_widgets_settle_at_narrow_and_wide_sizes_in_both_themes() {
    use astra_widgets::{LinkedSliders, NumberField, RangeBar};
    let mut u = ui([
        NumberField::new("A long number caption", signal(3.), 3.0..=3.).into(),
        RangeBar::new("Minimum and maximum", signal((1., 1.)), 1.0..=1.)
            .disabled(true)
            .into(),
        LinkedSliders::new(signal(false), 0.0..=1.)
            .disabled(true)
            .with([("X", signal(0.5)), ("Y", signal(0.75))]),
    ]);
    for theme in [Theme::light(), Theme::dark()] {
        u.set_theme(theme);
        for width in [0., 40., 300., 1200.] {
            u.set_size(Size::new(width, 280.));
            u.frame(Duration::ZERO);
            assert_eq!(u.frame(Duration::from_secs(1)).1.painted, 0);
        }
    }
    key(&mut u, NamedKey::Tab);
    key(&mut u, NamedKey::Tab);
    assert_eq!(u.focus(), Some(child(&u, 0)));
}

// ---- Colour, gradient and curve editors --------------------------------------------
mod editors {
    use super::*;
    use astra_core::Color;
    use astra_style::EditorStyle;
    use astra_widgets::{
        ColorPicker, Curve, CurveEditor, GRADIENT_PRESETS, Gradient, GradientEditor,
    };

    fn gallery(items: impl IntoIterator<Item = Element>) -> Ui {
        let mut u = ui(items);
        u.set_theme(Theme::dark());
        u.set_size(Size::new(400., 680.));
        u.frame(Duration::ZERO);
        u
    }
    fn click(u: &mut Ui, p: Point) {
        press(u, p);
        release(u, p);
    }
    fn command(u: &mut Ui, ch: &str) {
        modifiers(
            u,
            Modifiers {
                ctrl: true,
                logo: true,
                ..Default::default()
            },
        );
        type_number(u, ch);
        modifiers(u, Modifiers::NONE);
    }

    #[test]
    fn gradient_domain_and_straight_alpha() {
        let a = Color::TRANSPARENT;
        let b = Color::WHITE;
        assert!(Gradient::new([]).is_none());
        assert!(Gradient::new([(0., a), (0., b), (1., b)]).is_none());
        assert!(Gradient::new([(0., a), (f32::NAN, b), (1., b)]).is_none());
        assert!(Gradient::new([(0., a), (1., b.with_alpha(2.))]).is_none());
        let g = Gradient::new([(0., a), (1., b)]).unwrap();
        assert_eq!(g.sample(-1.), a);
        assert_eq!(g.sample(0.5), Color::rgba(0.5, 0.5, 0.5, 0.5));
        assert_eq!(g.sample(2.), b);
        for preset in GRADIENT_PRESETS {
            let g = preset.gradient();
            for &(x, c) in g.stops() {
                assert_eq!(g.sample(x), c);
            }
        }
    }
    #[test]
    fn curve_interpolates_uneven_knots_without_overshoot() {
        assert!(Curve::new([]).is_none());
        assert!(Curve::new([Point::ZERO, Point::new(1., f32::NAN)]).is_none());
        assert!(Curve::new([Point::ZERO, Point::new(0., 1.), Point::new(1., 0.)]).is_none());
        let points = [
            Point::ZERO,
            Point::new(0.15, 0.8),
            Point::new(0.16, 0.1),
            Point::new(0.6, 0.3),
            Point::new(1., 0.3),
        ];
        for smooth in [true, false] {
            let curve = Curve::new(points).unwrap().smooth(smooth);
            for p in points {
                assert_eq!(curve.sample(p.x), p.y);
            }
            for segment in points.windows(2) {
                let (a, b) = (segment[0], segment[1]);
                let mut previous = a.y;
                for j in 1..=100 {
                    let t = j as f32 / 100.;
                    let y = curve.sample(a.x + (b.x - a.x) * t);
                    assert!((y - previous) * (b.y - a.y) >= -0.000001);
                    assert!(y >= a.y.min(b.y) - 0.000001 && y <= a.y.max(b.y) + 0.000001);
                    if !smooth {
                        assert!((y - (a.y + (b.y - a.y) * t)).abs() < 0.00001);
                    }
                    previous = y;
                }
            }
        }
    }
    #[test]
    fn hue_survives_black_alpha_is_independent_and_escape_cancels() {
        let color = signal(Color::BLACK);
        let mut u = gallery([ColorPicker::new("Ink", color).into()]);
        let s = EditorStyle::resolve(&u.styles(), Default::default());
        let r = u.rect(child(&u, 0)).unwrap();
        let top = r.y() + s.header;
        let hue = top + s.plane + s.gap + s.strip * 0.5;
        let pad = s.handle + s.stroke;
        click(
            &mut u,
            Point::new(r.x() + pad + (r.width() - 2. * pad) / 3., hue),
        );
        assert_eq!(color.get(), Color::BLACK);
        let corner = Point::new(r.max.x - pad - 1., top + 1.);
        click(&mut u, corner);
        let green = color.get();
        assert!(green.g > 0.98 && green.r < 0.01 && green.b < 0.01);
        let middle = Point::new(r.center().x, hue + s.strip + s.gap);
        click(&mut u, middle);
        assert_eq!(color.get(), green.with_alpha(0.5));
        press(&mut u, corner);
        u.handle_input(InputEvent::PointerMove(Point::new(-10., 900.)));
        assert_eq!(color.get(), Color::BLACK.with_alpha(0.5));
        key(&mut u, NamedKey::Escape);
        release(&mut u, corner);
        assert_eq!(color.get(), green.with_alpha(0.5));
        key(&mut u, NamedKey::Space);
        key(&mut u, NamedKey::ArrowRight);
        assert_ne!(color.get(), green.with_alpha(0.5));
    }
    #[test]
    fn hex_validation_and_clipboard_preserve_alpha() {
        let color = signal(Color::BLACK);
        let mut u = gallery([ColorPicker::new("Ink", color).into()]);
        u.set_focus(Some(child(&u, 0)));
        key(&mut u, NamedKey::Enter);
        u.frame(Duration::ZERO);
        type_number(&mut u, "#12");
        key(&mut u, NamedKey::Enter);
        assert_eq!(u.layers().len(), 1);
        assert_eq!(color.get(), Color::BLACK);
        command(&mut u, "a");
        type_number(&mut u, "#5caeed80");
        key(&mut u, NamedKey::Enter);
        assert!(u.layers().is_empty());
        assert_eq!(color.get(), Color::from_rgba8(92, 174, 237, 128));
        command(&mut u, "c");
        color.set(Color::WHITE);
        command(&mut u, "v");
        assert_eq!(color.get(), Color::from_rgba8(92, 174, 237, 128));
    }
    #[test]
    fn a_tooltip_stays_away_from_a_popup_that_opened_meanwhile() {
        use astra_widgets::{ColorPopup, Tooltip};
        let button = Button::with_context("Pick", |cx| {
            ColorPopup::new("Ink", Color::BLACK).open(cx);
        });
        let mut u = gallery([Tooltip::new("Chooses").with(button)]);
        let at = u.rect(child(&u, 0)).unwrap().center();
        let tips = |u: &Ui| u.semantics().iter().any(|n| n.role == Role::ToolTip);
        u.handle_input(InputEvent::PointerMove(at));
        u.frame(Duration::from_secs(5));
        assert!(tips(&u));
        u.handle_input(InputEvent::PointerMove(Point::new(at.x + 1., at.y)));
        for pressed in [true, false] {
            let button = PointerButton::Primary;
            u.handle_input(InputEvent::PointerButton { button, pressed });
        }
        u.frame(Duration::from_secs(6));
        u.frame(Duration::from_secs(12));
        assert!(!u.layers().is_empty() && !tips(&u));
    }
    #[test]
    fn a_colour_popup_tells_every_change_and_escape_brings_the_first_one_back() {
        use astra_widgets::ColorPopup;
        let first = Color::from_hex(0x9E4533);
        let (now, rests, done) = (signal(first), signal(0), signal(None));
        let mut u = gallery([Button::with_context("Pick", move |cx| {
            ColorPopup::new("Ink", now.get_untracked())
                .opaque()
                .swatches("Used", vec![Color::from_hex(0x204060)])
                .on_change(move |c| now.set(c))
                .on_rest(move |_| rests.update(|n| *n += 1))
                .on_done(move |c| done.set(Some(c)))
                .open(cx);
        })
        .into()]);
        u.set_size(Size::new(600., 500.));
        u.set_focus(Some(child(&u, 0)));
        let open = |u: &mut Ui| {
            key(u, NamedKey::Enter);
            u.frame(Duration::ZERO);
            u.frame(Duration::ZERO);
        };
        let rect = |u: &Ui, name: &str| {
            let tree = u.access_tree();
            let found = tree.nodes.iter().find(|n| n.label.as_deref() == Some(name));
            found.unwrap_or_else(|| panic!("no {name}")).clone()
        };
        let click = |u: &mut Ui, p: Point| {
            u.handle_input(InputEvent::PointerMove(p));
            for pressed in [true, false] {
                let button = PointerButton::Primary;
                u.handle_input(InputEvent::PointerButton { button, pressed });
            }
            u.frame(Duration::ZERO);
            u.frame(Duration::ZERO);
        };
        open(&mut u);
        // Opening it rounds nothing, although its numbers are whole.
        assert_eq!(now.get(), first);
        assert!(rect(&u, "R").value.unwrap().starts_with("158"));
        let swatch = rect(&u, "#204060").rect.center();
        click(&mut u, swatch);
        assert_eq!(now.get().to_rgba8(), [0x20, 0x40, 0x60, 255]);
        assert_eq!(rect(&u, "Hex").value.as_deref(), Some("#204060"));
        let hsv = rect(&u, "HSV").rect.center();
        click(&mut u, hsv);
        assert!(rect(&u, "H").value.unwrap().starts_with("210"));
        assert!(rests.get() >= 1 && done.get().is_none());
        key(&mut u, NamedKey::Escape);
        assert!(u.layers().is_empty() && done.get().is_none());
        assert_eq!(now.get(), first);
        // Typed values, and a press outside keeps them.
        open(&mut u);
        let hex = rect(&u, "Hex").rect.center();
        click(&mut u, hex);
        command(&mut u, "a");
        for letter in ["#", "1", "2", "3", "4", "5", "6"] {
            type_number(&mut u, letter);
            u.frame(Duration::ZERO);
        }
        assert_eq!(now.get().to_rgba8(), [0x12, 0x34, 0x56, 255]);
        click(&mut u, Point::new(590., 490.));
        assert!(u.layers().is_empty());
        assert_eq!(
            done.get().map(Color::to_rgba8),
            Some([0x12, 0x34, 0x56, 255])
        );
    }
    #[test]
    fn gradient_edits_are_shared_ordered_and_cancellable() {
        let gradient = signal(Gradient::default());
        let index = signal(1);
        let mut u = gallery([
            GradientEditor::new("Ramp", gradient)
                .selection(index)
                .into(),
            ColorPicker::for_stop("Color", gradient, index).into(),
        ]);
        let r = u.rect(child(&u, 0)).unwrap();
        let s = EditorStyle::resolve(&u.styles(), Default::default());
        let middle = Point::new(r.center().x, r.y() + s.header + s.ramp / 2.);
        let add = Point::new(r.x() + r.width() / 4., middle.y);
        press(&mut u, add);
        let (t, c) = gradient.get().stops()[1];
        assert_eq!(c, Gradient::default().sample(t));
        assert_eq!(gradient.get().stops().len(), 4);
        u.handle_input(InputEvent::PointerMove(Point::new(500., middle.y)));
        assert!(gradient.get().stops()[1].0 < 0.5);
        u.handle_input(InputEvent::WindowFocusLost);
        assert_eq!(gradient.get(), Gradient::default());
        click(&mut u, middle);
        key(&mut u, NamedKey::Insert);
        assert_eq!(index.get(), 2);
        assert_eq!(gradient.get().stops().len(), 4);
        let before = gradient.get();
        let picker = u.rect(child(&u, 1)).unwrap();
        click(
            &mut u,
            Point::new(picker.center().x, picker.y() + s.header + s.plane / 2.),
        );
        assert_ne!(gradient.get().stops()[2].1, before.stops()[2].1);
        assert_eq!(gradient.get().stops()[1], before.stops()[1]);
        u.set_focus(Some(child(&u, 0)));
        key(&mut u, NamedKey::Delete);
        assert_eq!(gradient.get(), Gradient::default());
        key(&mut u, NamedKey::End);
        key(&mut u, NamedKey::Delete);
        assert_eq!(gradient.get(), Gradient::default());
        type_number(&mut u, "3");
        assert_eq!(gradient.get(), GRADIENT_PRESETS[2].gradient());
        assert_eq!(index.get(), 1);
        click(&mut u, Point::new(r.x() + s.gap, r.max.y - s.preset / 2.));
        assert_eq!(gradient.get(), Gradient::default());
    }
    #[test]
    fn choosing_a_stop_colour_only_commits_on_accept() {
        let gradient = signal(Gradient::default());
        let mut u = gallery([GradientEditor::new("Ramp", gradient).into()]);
        let editor = child(&u, 0);
        u.set_focus(Some(editor));
        for accept in [false, true] {
            key(&mut u, NamedKey::Enter);
            u.frame(Duration::ZERO);
            u.frame(Duration::ZERO);
            let popup = u.semantics().into_iter();
            let mut popup = popup.filter(|n| n.label.as_deref() == Some("Stop color"));
            assert!(popup.next().is_some());
            // The field for saturation has the focus.
            key(&mut u, NamedKey::ArrowRight);
            key(&mut u, NamedKey::ArrowDown);
            assert_eq!(gradient.get(), Gradient::default());
            let end = if accept {
                NamedKey::Enter
            } else {
                NamedKey::Escape
            };
            key(&mut u, end);
            u.frame(Duration::ZERO);
            assert!(u.layers().is_empty());
            assert_eq!(u.focus(), Some(editor));
            assert_eq!(gradient.get() != Gradient::default(), accept);
        }
    }
    #[test]
    fn curve_mouse_keyboard_and_cancellation() {
        let curve = signal(Curve::default());
        let mut u = gallery([CurveEditor::new("Radius", curve).into()]);
        let r = u.rect(child(&u, 0)).unwrap();
        press(&mut u, r.center());
        u.handle_input(InputEvent::PointerMove(Point::new(500., -40.)));
        let point = curve.get().points()[1];
        assert!(point.x < 1. && point.y == 1.);
        key(&mut u, NamedKey::Escape);
        release(&mut u, r.center());
        assert_eq!(curve.get(), Curve::default());
        key(&mut u, NamedKey::Insert);
        assert_eq!(curve.get().points()[1], Point::new(0.5, 0.5));
        key(&mut u, NamedKey::ArrowUp);
        key(&mut u, NamedKey::ArrowRight);
        assert_eq!(curve.get().points()[1], Point::new(0.51, 0.51));
        key(&mut u, NamedKey::Enter);
        assert!(curve.get().is_smooth());
        key(&mut u, NamedKey::Delete);
        key(&mut u, NamedKey::Delete);
        assert_eq!(curve.get(), Curve::default().smooth(true));
        click(&mut u, Point::new(r.center().x, r.y() + 5.));
        assert_eq!(curve.get(), Curve::default());
    }
    #[test]
    fn editors_can_shrink_and_disabled_editors_ignore_input_and_settle() {
        let curve = signal(Curve::default());
        let g = signal(Gradient::default());
        let c = signal(Color::WHITE);
        let mut u = gallery([
            ColorPicker::new("Ink", c).disabled(true).into(),
            CurveEditor::new("Radius", curve).disabled(true).into(),
            GradientEditor::new("Ramp", g).disabled(true).into(),
        ]);
        for i in 0..3 {
            let r = u.rect(child(&u, i)).unwrap();
            click(&mut u, r.center());
        }
        key(&mut u, NamedKey::Tab);
        assert!(u.focus().is_none());
        assert_eq!(c.get(), Color::WHITE);
        assert_eq!(curve.get(), Curve::default());
        assert_eq!(g.get(), Gradient::default());
        for width in [0., 24., 300., 980.] {
            u.set_size(Size::new(width, 680.));
            u.frame(Duration::ZERO);
            assert_eq!(u.frame(Duration::from_secs(1)).1.painted, 0);
        }
    }
}

mod spatial {
    use super::*;
    use astra_core::Vec2;
    use astra_style::{EditorStyle, Styles};
    use astra_widgets::{ArrayEditor, PointEditor, VectorEditor, XYPad};

    fn surface(u: &Ui) -> Rect {
        let r = u.rect(child(u, 0)).unwrap();
        let style = EditorStyle::resolve(&Styles::new(Theme::reference_dark()), Default::default());
        Rect::new(r.x(), r.y() + style.header, r.max.x, r.max.y)
    }
    fn secondary(u: &mut Ui, p: Point, pressed: bool) {
        u.handle_input(InputEvent::PointerMove(p));
        u.handle_input(InputEvent::PointerButton {
            button: PointerButton::Secondary,
            pressed,
        });
    }

    #[test]
    fn points_allow_unordered_edits_removal_and_empty_sets() {
        let points = signal(Vec::new());
        let mut u = ui([PointEditor::new("Anchors", points).into()]);
        let r = surface(&u);
        let a = Point::new(r.max.x - 12., r.y() + 12.);
        let b = Point::new(r.x() + 15., r.max.y - 14.);
        for p in [a, b] {
            press(&mut u, p);
            release(&mut u, p);
        }
        let two = points.get();
        assert_eq!(two.len(), 2);
        assert!(two[0].x > two[1].x && two[0].y > two[1].y);
        key(&mut u, NamedKey::Space);
        key(&mut u, NamedKey::ArrowLeft);
        assert!(points.get()[0].x < two[0].x);
        assert_eq!(points.get()[1], two[1]);
        secondary(&mut u, b, true);
        secondary(&mut u, b, false);
        assert_eq!(points.get().len(), 1);
        key(&mut u, NamedKey::Delete);
        key(&mut u, NamedKey::Delete);
        assert!(points.get().is_empty());
        key(&mut u, NamedKey::Insert);
        assert_eq!(points.get(), [Point::new(0.5, 0.5)]);
        press(&mut u, r.center());
        release(&mut u, Point::new(-100., -120.));
        assert_eq!(points.get(), [Point::new(0., 1.)]);
        press(&mut u, b);
        key(&mut u, NamedKey::Escape);
        release(&mut u, b);
        assert_eq!(points.get(), [Point::new(0., 1.)]);
    }

    #[test]
    fn xy_pad_uses_upward_y_and_preserves_external_changes() {
        let xy = signal(Point::ZERO);
        let mut u = ui([XYPad::new("Center", xy).into()]);
        let r = surface(&u);
        press(&mut u, r.center());
        assert_eq!(xy.get(), Point::new(0.5, 0.5));
        release(&mut u, Point::new(1000., -500.));
        assert_eq!(xy.get(), Point::new(1., 1.));
        key(&mut u, NamedKey::Home);
        modifiers(
            &mut u,
            Modifiers {
                shift: true,
                ..Default::default()
            },
        );
        key(&mut u, NamedKey::ArrowDown);
        assert_eq!(xy.get(), Point::new(0.5, 0.4));
        press(&mut u, r.center());
        u.handle_input(InputEvent::PointerMove(r.min));
        u.handle_input(InputEvent::WindowFocusLost);
        assert_eq!(xy.get(), Point::new(0.5, 0.4));
        press(&mut u, r.center());
        xy.set(Point::ZERO);
        key(&mut u, NamedKey::Escape);
        release(&mut u, r.min);
        assert_eq!(xy.get(), Point::ZERO);
    }

    #[test]
    fn vector_is_radially_clamped_and_keeps_direction() {
        let vector = signal(Vec2::ZERO);
        let mut u = ui([VectorEditor::new("Drift", vector).into()]);
        let r = surface(&u);
        let p = r.center() + Vec2::new(48., -36.);
        press(&mut u, p);
        release(&mut u, p);
        let v = vector.get();
        assert!((v.x - 0.8).abs() < 1e-5 && (v.y - 0.6).abs() < 1e-5);
        key(&mut u, NamedKey::Home);
        assert_eq!(vector.get(), Vec2::ZERO);
        key(&mut u, NamedKey::ArrowUp);
        assert!(vector.get().y > 0.);
        let old = vector.get();
        press(&mut u, p);
        key(&mut u, NamedKey::Escape);
        release(&mut u, p);
        assert_eq!(vector.get(), old);
    }

    #[test]
    fn brush_interpolates_fast_strokes_and_cancels_as_a_unit() {
        let mask = signal([[0.; 7]; 3]);
        let ink = signal(0.4);
        let mut u = ui([ArrayEditor::new("Mask", mask).brush(ink).into()]);
        let r = surface(&u);
        let left = Point::new(r.x() + 1., r.center().y);
        let right = Point::new(r.max.x - 1., r.center().y);
        press(&mut u, left);
        ink.set(0.6);
        release(&mut u, right);
        assert_eq!(mask.get(), [[0.; 7], [0.4; 7], [0.; 7]]);
        secondary(&mut u, right, true);
        secondary(&mut u, left, false);
        assert_eq!(mask.get(), [[0.; 7]; 3]);
        press(&mut u, r.min + Vec2::new(1., 1.));
        u.handle_input(InputEvent::PointerMove(r.max));
        assert_eq!(mask.get()[0][0], 0.6);
        assert_eq!(mask.get()[1][3], 0.6);
        assert_eq!(mask.get()[2][6], 0.6);
        key(&mut u, NamedKey::Escape);
        release(&mut u, right);
        assert_eq!(mask.get(), [[0.; 7]; 3]);
        press(&mut u, right);
        mask.set([[0.2; 7]; 3]);
        release(&mut u, left);
        assert_eq!(mask.get(), [[0.2; 7]; 3]);
    }

    #[test]
    fn a_wide_brush_is_round_and_square_cells_stay_square() {
        let mask = signal([[0.; 9]; 9]);
        let size = signal(3.);
        let editor = ArrayEditor::new("Map", mask).square().brush_size(size);
        let mut u = ui([editor.into()]);
        let r = surface(&u);
        // The whole grid fits, in the middle of the space.
        let side = r.width().min(r.height());
        let corner = r.center() - Vec2::new(side / 2., side / 2.);
        let cell = |x: f32, y: f32| corner + Vec2::new(x + 0.5, y + 0.5) * (side / 9.);
        press(&mut u, cell(4., 4.));
        release(&mut u, cell(4., 4.));
        let on = |m: &[[f32; 9]; 9]| m.as_flattened().iter().filter(|v| **v == 1.).count();
        assert_eq!(on(&mask.get()), 9);
        assert_eq!((mask.get()[3][3], mask.get()[4][6]), (1., 0.));
        size.set(5.);
        secondary(&mut u, cell(4., 4.), true);
        secondary(&mut u, cell(4., 4.), false);
        assert_eq!(on(&mask.get()), 0);
        // At a corner only a part of the brush is on the grid.
        press(&mut u, cell(0., 0.));
        release(&mut u, cell(0., 0.));
        assert_eq!(on(&mask.get()), 8);
        size.set(f64::NAN);
        press(&mut u, cell(8., 8.));
        release(&mut u, cell(8., 8.));
        assert_eq!(on(&mask.get()), 9);
    }

    #[test]
    fn brush_keyboard_edges_and_empty_masks() {
        let mask = signal([[0.; 3]; 2]);
        let mut u = ui([
            ArrayEditor::new("Empty", signal([[0.; 0]; 1])).into(),
            ArrayEditor::new("Empty", signal([[0.; 2]; 0])).into(),
            ArrayEditor::new("Grid", mask).brush(1.5).into(),
        ]);
        u.set_size(Size::new(300., 600.));
        u.frame(Duration::ZERO);
        key(&mut u, NamedKey::Tab);
        assert_eq!(u.focus(), Some(child(&u, 2)));
        for k in [
            NamedKey::ArrowLeft,
            NamedKey::ArrowRight,
            NamedKey::ArrowDown,
            NamedKey::Space,
            NamedKey::End,
            NamedKey::Enter,
        ] {
            key(&mut u, k);
        }
        assert_eq!(mask.get(), [[0.; 3], [0., 1., 1.]]);
        key(&mut u, NamedKey::Delete);
        assert_eq!(mask.get()[1], [0., 1., 0.]);
    }

    #[test]
    fn disabled_spatial_controls_skip_input_and_reach_idle() {
        let xy = signal(Point::ZERO);
        let vector = signal(Vec2::ZERO);
        let points = signal(Vec::new());
        let mask = signal([[0.; 4]; 2]);
        let disabled = signal(true);
        let mut u = ui([
            XYPad::new("Position", xy).disabled(disabled).into(),
            VectorEditor::new("Direction", vector)
                .disabled(disabled)
                .into(),
            PointEditor::new("Points", points).disabled(disabled).into(),
            ArrayEditor::new("Mask", mask).disabled(disabled).into(),
        ]);
        u.set_size(Size::new(320., 650.));
        u.frame(Duration::ZERO);
        for i in 0..4 {
            let p = u.rect(child(&u, i)).unwrap().center();
            press(&mut u, p);
            release(&mut u, p);
        }
        key(&mut u, NamedKey::Tab);
        assert!(u.focus().is_none());
        assert_eq!(xy.get(), Point::ZERO);
        assert_eq!(vector.get(), Vec2::ZERO);
        assert!(points.get().is_empty());
        assert_eq!(mask.get(), [[0.; 4]; 2]);
        disabled.set(false);
        let mut now = Duration::ZERO;
        for theme in [Theme::light(), Theme::dark()] {
            u.set_theme(theme);
            for w in [0., 27., 360., 1050.] {
                u.set_size(Size::new(w, 650.));
                u.frame(now);
                now += Duration::from_millis(250);
                u.frame(now);
                assert!(!u.is_animating());
                assert_eq!(u.frame(now).1.painted, 0);
            }
        }
    }
}

mod properties {
    use super::*;
    use astra_core::{Color, FileDialogMode, FileDialogRequest, Vec2};
    use astra_widgets::{Curve, FilePathField, Gradient, Property, PropertyPanel};
    use std::path::PathBuf;

    #[test]
    fn picker_receives_the_typed_path_and_only_commits_an_accepted_selection() {
        let path = signal(PathBuf::new());
        let mut u = ui([FilePathField::new("Palette", path)
            .filter("Colors", &[".hex", "txt", ""])
            .filter("Empty", &[])
            .into()]);
        let request = Rc::new(std::cell::RefCell::new(Vec::new()));
        let calls = request.clone();
        u.set_file_picker(move |r| {
            calls.borrow_mut().push(r.clone());
            (calls.borrow().len() == 2).then(|| PathBuf::from("ölçek/深い 青.hex"))
        });
        key(&mut u, NamedKey::Tab);
        type_number(&mut u, "samples/input.txt");
        assert_eq!(path.get(), PathBuf::from("samples/input.txt"));
        key(&mut u, NamedKey::Tab);
        key(&mut u, NamedKey::Space);
        assert_eq!(path.get(), PathBuf::from("samples/input.txt"));
        assert_eq!(
            request.borrow()[0],
            FileDialogRequest {
                title: "Palette".into(),
                mode: FileDialogMode::Open,
                current: path.get(),
                filters: vec![(
                    "Colors".to_owned(),
                    vec!["hex".to_owned(), "txt".to_owned()]
                )]
            }
        );
        let button = named(&u, "Choose file").center();
        press(&mut u, button);
        release(&mut u, Point::ZERO);
        assert_eq!(request.borrow().len(), 1);
        press(&mut u, button);
        release(&mut u, button);
        u.frame(Duration::from_millis(50));
        assert_eq!(path.get(), PathBuf::from("ölçek/深い 青.hex"));
        let input = u
            .semantics()
            .into_iter()
            .find(|s| s.role == Role::TextInput)
            .unwrap();
        assert_eq!(input.value.as_deref(), Some("ölçek/深い 青.hex"));
        path.set(PathBuf::from("external.hex"));
        u.frame(Duration::from_millis(100));
        key(&mut u, NamedKey::Enter);
        assert_eq!(request.borrow().last().unwrap().current, path.get());
    }

    #[test]
    fn save_and_folder_modes_skip_both_controls_while_blocked() {
        for (mode, button) in [
            (FileDialogMode::Save, "Choose destination"),
            (FileDialogMode::Folder, "Choose folder"),
        ] {
            let path = signal(PathBuf::from("old"));
            let disabled = signal(true);
            let busy = signal(false);
            let mut u = ui([FilePathField::new("Location", path)
                .mode(mode)
                .filter("Text", &["txt"])
                .disabled(disabled)
                .loading(busy)
                .into()]);
            u.set_file_picker(move |r| {
                assert_eq!(r.mode, mode);
                assert_eq!(r.filters.is_empty(), mode == FileDialogMode::Folder);
                Some("new".into())
            });
            for (i, (off, loading)) in [(true, false), (false, true), (true, true)]
                .into_iter()
                .enumerate()
            {
                disabled.set(off);
                busy.set(loading);
                u.frame(Duration::from_millis(i as u64 * 150));
                key(&mut u, NamedKey::Tab);
                assert!(u.focus().is_none());
                let at = named(&u, button).center();
                press(&mut u, at);
                release(&mut u, at);
                assert_eq!(path.get(), PathBuf::from("old"));
            }
            disabled.set(false);
            busy.set(false);
            u.frame(Duration::from_secs(1));
            let at = named(&u, button).center();
            press(&mut u, at);
            release(&mut u, at);
            assert_eq!(path.get(), PathBuf::from("new"));
        }
    }

    #[cfg(unix)]
    #[test]
    fn displaying_and_selecting_a_native_path_does_not_reencode_it() {
        use std::os::unix::ffi::OsStringExt;
        let raw = PathBuf::from(std::ffi::OsString::from_vec(vec![b'x', 0xff, b'y']));
        let path = signal(raw.clone());
        let mut u = ui([FilePathField::new("Input", path).into()]);
        for k in [
            NamedKey::Tab,
            NamedKey::Home,
            NamedKey::ArrowRight,
            NamedKey::End,
            NamedKey::Tab,
            NamedKey::Space,
        ] {
            key(&mut u, k);
        }
        assert_eq!(path.get().as_os_str(), raw.as_os_str());
    }

    #[test]
    fn property_panel_resolves_editors_in_order_and_updates_the_original_signals() {
        let name = signal(String::new());
        let enabled = signal(false);
        let number = signal(0.);
        let choice = signal(0usize);
        let stop = signal(false);
        let mut u = ui([PropertyPanel::new()
            .section("Empty", [])
            .section(
                "General",
                [
                    Property::new("Enabled", enabled),
                    Property::new("Name", name),
                    Property::choice("Shape", choice, ["Circle", "Star"]),
                ],
            )
            .section(
                "Parameters",
                [
                    Property::number("Size", number, 0.0..=10.),
                    Property::slider("Opacity", signal(0.5), 0.0..=1.),
                    Property::range("Bounds", signal((0.2, 0.7)), 0.0..=1.),
                ],
            )
            .disabled(stop)
            .into()]);
        u.set_size(Size::new(350., 600.));
        u.frame(Duration::ZERO);
        assert!(
            !u.semantics()
                .iter()
                .any(|n| n.label.as_deref() == Some("Empty"))
        );
        let names: Vec<_> = u
            .semantics()
            .into_iter()
            .filter(|n| n.focusable)
            .map(|n| n.label.unwrap())
            .collect();
        assert_eq!(
            names,
            ["Enabled", "Name", "Shape", "Size", "Opacity", "Bounds"]
        );
        key(&mut u, NamedKey::Tab);
        key(&mut u, NamedKey::Space);
        assert!(enabled.get());
        key(&mut u, NamedKey::Tab);
        type_number(&mut u, "Astra");
        assert_eq!(name.get(), "Astra");
        key(&mut u, NamedKey::Tab);
        key(&mut u, NamedKey::ArrowDown);
        assert_eq!(choice.get(), 1);
        key(&mut u, NamedKey::Tab);
        type_number(&mut u, "12");
        key(&mut u, NamedKey::Enter);
        assert_eq!(number.get(), 10.);
        stop.set(true);
        u.frame(Duration::from_millis(250));
        assert!(u.semantics().iter().all(|n| !n.focusable));
        let p = named(&u, "Enabled").center();
        press(&mut u, p);
        release(&mut u, p);
        assert!(enabled.get());
    }

    #[test]
    fn property_panel_binds_typed_editors_and_settles_at_each_width() {
        let mut u = ui([PropertyPanel::new()
            .section(
                "Tools",
                [
                    Property::new("Path", signal(PathBuf::from("sample.txt"))),
                    Property::new("Location", signal(Point::ZERO)),
                    Property::new("Direction", signal(Vec2::ZERO)),
                    Property::new("Points", signal(Vec::<Point>::new())),
                    Property::new("Ramp", signal(Gradient::default())),
                    Property::new("Curve", signal(Curve::default())),
                    Property::new("Ink", signal(Color::WHITE)),
                    Property::new("Mask", signal([[0.; 4]; 3])),
                ],
            )
            .into()]);
        let mut now = Duration::ZERO;
        for theme in [Theme::dark(), Theme::light()] {
            u.set_theme(theme);
            for width in [0., 24., 320., 900.] {
                u.set_size(Size::new(width, 1400.));
                u.frame(now);
                now += Duration::from_secs(1);
                assert_eq!(u.frame(now).1.painted, 0);
            }
        }
        assert_eq!(u.semantics().iter().filter(|n| n.focusable).count(), 9);
    }
}
