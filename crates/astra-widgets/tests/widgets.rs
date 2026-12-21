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
                if *fill == Theme::reference_dark().anchors.accent =>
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

/// A scroll area over `rows` buttons, 27 tall and 4 apart, in the 300 × 200 window: the
/// area is 280 × 180 at (10, 10).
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
    // 20 rows of 27 with 19 gaps of 4: 616 tall.
    assert_eq!(
        ui.rect(content).unwrap(),
        Rect::from_xywh(10.0, 10.0, 280.0, 616.0)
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
    // One notch down: three lines of 20 px, eased over several frames, then idle.
    scroll(
        &mut ui,
        inside,
        astra_core::ScrollDelta::Lines { x: 0.0, y: -1.0 },
    );
    let frames = settle(&mut ui);
    assert_eq!(offset.get(), 60.0);
    assert!(frames >= 4, "eased, not a jump: {frames} frames");
    // A trackpad moves by its exact distance at once.
    scroll(
        &mut ui,
        inside,
        astra_core::ScrollDelta::Pixels { x: 0.0, y: -15.5 },
    );
    assert_eq!(offset.get(), 75.5);
    // Past the end it clamps: 616 - 180 = 436.
    scroll(
        &mut ui,
        inside,
        astra_core::ScrollDelta::Pixels { x: 0.0, y: -1000.0 },
    );
    assert_eq!(offset.get(), 436.0);
}

#[test]
fn scroll_area_paints_and_hits_only_what_is_visible() {
    let offset = signal(0.0f32);
    let clicks = Rc::new(Cell::new(0));
    let mut ui = scroll_ui(1000, offset, clicks.clone());
    // 1,000 rows, but only the six that reach into the 180 px area were painted.
    let content = ui.children(child(&ui, 0))[0];
    let painted = ui
        .children(content)
        .iter()
        .filter(|&&row| ui.rect(row).unwrap().max.y > 10.0 && ui.rect(row).unwrap().min.y < 190.0)
        .count();
    assert_eq!(painted, 6);
    let texts = |ui: &Ui| {
        ui.display_list()
            .commands()
            .iter()
            .filter(|c| matches!(c, astra_render::Command::Text { .. }))
            .count()
    };
    assert_eq!(texts(&ui), 6);
    // Scrolling paints the rows that come into view, and only them.
    offset.set(31.0 * 500.0);
    let (_, stats) = ui.frame(Duration::ZERO);
    assert!(stats.painted < 20, "painted {}", stats.painted);
    assert_eq!(texts(&ui), 6);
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
    // 6 wide, 2 in from the right and top edges.
    assert_eq!(
        ui.rect(bar).unwrap(),
        Rect::from_xywh(282.0, 12.0, 6.0, 176.0)
    );
    // Thumb: 176 * 180 / 616 = 51.4, rounded to 51, at the top. Drag it down by the
    // whole travel of 125 px: the end.
    press(&mut ui, Point::new(285.0, 30.0));
    ui.handle_input(InputEvent::PointerMove(Point::new(285.0, 30.0 + 125.0)));
    assert_eq!(offset.get(), 436.0);
    // Escape during a drag puts the offset back.
    key(&mut ui, NamedKey::Escape);
    assert_eq!(offset.get(), 0.0);
    release(&mut ui, Point::new(285.0, 155.0));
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
    assert_eq!(offset.get(), 160.0);
    key(&mut ui, NamedKey::End);
    assert_eq!(offset.get(), 436.0);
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
