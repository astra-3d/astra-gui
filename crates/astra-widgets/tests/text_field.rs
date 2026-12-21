//! The text field, driven with synthetic input: typing, the pointer, shortcuts, the
//! clipboard, undo, focus, the caret blink, scrolling and input method composition.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use astra_core::{ImeEvent, Insets, Key, Modifiers, NamedKey, Point, PointerButton, Rect, Size};
use astra_reactive::{Signal, signal};
use astra_style::{Motion, Theme};
use astra_text::FontSystem;
use astra_ui::{Element, InputEvent, Role, Ui, WidgetId};
use astra_widgets::{Flex, TextField};

fn fonts() -> FontSystem {
    let mut fonts = FontSystem::without_system_fonts();
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/fonts/NotoSans-Regular.ttf"
    );
    fonts.register_font(std::fs::read(path).expect("bundled font"));
    fonts
}

/// A 300 × 200 window with `fields` in a padded column.
fn ui_with(theme: Theme, fields: impl IntoIterator<Item = Element>) -> Ui {
    let root = Flex::column()
        .spacing(4.0)
        .padding(Insets::uniform(10.0))
        .with(fields);
    let mut ui = Ui::with_theme(fonts(), theme, root);
    ui.set_size(Size::new(300.0, 200.0));
    ui.frame(Duration::ZERO);
    ui
}

fn ui(fields: impl IntoIterator<Item = Element>) -> Ui {
    let theme = Theme {
        motion: Motion::NONE,
        ..Theme::default()
    };
    ui_with(theme, fields)
}

fn field(ui: &Ui, i: usize) -> WidgetId {
    ui.children(ui.root())[i]
}

fn rect(ui: &Ui, i: usize) -> Rect {
    ui.rect(field(ui, i)).expect("laid out")
}

fn click(ui: &mut Ui, at: Point) {
    ui.handle_input(InputEvent::PointerMove(at));
    for pressed in [true, false] {
        ui.handle_input(InputEvent::PointerButton {
            button: PointerButton::Primary,
            pressed,
        });
    }
}

fn click_in(ui: &mut Ui, i: usize) {
    let at = rect(ui, i).center();
    click(ui, at);
}

fn type_text(ui: &mut Ui, text: &str) {
    for c in text.chars() {
        ui.handle_input(InputEvent::Key {
            key: Key::Character(c.to_string()),
            pressed: true,
            repeat: false,
            text: Some(c.to_string()),
        });
    }
}

fn key(ui: &mut Ui, named: NamedKey) {
    let text = (named == NamedKey::Tab).then(|| "\t".to_owned());
    ui.handle_input(InputEvent::Key {
        key: Key::Named(named),
        pressed: true,
        repeat: false,
        text,
    });
}

/// Presses `c` with the platform's shortcut modifier (Command on macOS, Control
/// elsewhere), and Shift if asked.
fn shortcut(ui: &mut Ui, c: &str, shift: bool) {
    let mut m = Modifiers {
        shift,
        ..Modifiers::default()
    };
    if cfg!(target_os = "macos") {
        m.logo = true;
    } else {
        m.ctrl = true;
    }
    ui.handle_input(InputEvent::Modifiers(m));
    ui.handle_input(InputEvent::Key {
        key: Key::Character(c.to_owned()),
        pressed: true,
        repeat: false,
        text: None,
    });
    ui.handle_input(InputEvent::Modifiers(Modifiers::default()));
}

fn with_shift(ui: &mut Ui, f: impl FnOnce(&mut Ui)) {
    ui.handle_input(InputEvent::Modifiers(Modifiers {
        shift: true,
        ..Modifiers::default()
    }));
    f(ui);
    ui.handle_input(InputEvent::Modifiers(Modifiers::default()));
}

fn one(text: &Signal<String>) -> Ui {
    ui([TextField::new(*text).placeholder("Name").into()])
}

#[test]
fn typing_edits_the_signal_and_tab_moves_on() {
    let a = signal(String::new());
    let b = signal(String::from("b"));
    let mut ui = ui([TextField::new(a).into(), TextField::new(b).into()]);
    click_in(&mut ui, 0);
    assert_eq!(ui.focus(), Some(field(&ui, 0)));
    type_text(&mut ui, "Erosion rate");
    assert_eq!(a.get_untracked(), "Erosion rate");
    key(&mut ui, NamedKey::Backspace);
    assert_eq!(a.get_untracked(), "Erosion rat");
    // Tab is not text: it moves focus, and the next field selects its text to replace.
    key(&mut ui, NamedKey::Tab);
    assert_eq!(a.get_untracked(), "Erosion rat");
    assert_eq!(ui.focus(), Some(field(&ui, 1)));
    type_text(&mut ui, "x");
    assert_eq!(b.get_untracked(), "x");
}

#[test]
fn setting_the_signal_replaces_the_text() {
    let text = signal(String::from("old"));
    let mut ui = one(&text);
    text.set("new value".to_owned());
    ui.frame(Duration::ZERO);
    let node = ui
        .semantics()
        .into_iter()
        .find(|n| n.role == Role::TextInput)
        .expect("a text input");
    assert_eq!(node.value.as_deref(), Some("new value"));
    assert_eq!(node.label.as_deref(), Some("Name"));
    // Typing continues from the end of the new text.
    let r = rect(&ui, 0);
    click(&mut ui, Point::new(r.max.x - 3.0, r.center().y));
    type_text(&mut ui, "!");
    assert_eq!(text.get_untracked(), "new value!");
}

#[test]
fn clicks_place_the_caret_and_select_words_and_everything() {
    let text = signal(String::from("thermal erosion"));
    let mut ui = one(&text);
    let r = rect(&ui, 0);
    let y = r.center().y;
    // Left of the text: the caret goes to the start.
    click(&mut ui, Point::new(r.min.x + 2.0, y));
    type_text(&mut ui, ">");
    assert_eq!(text.get_untracked(), ">thermal erosion");
    // A double click on "thermal" selects it; typing replaces it.
    ui.set_time(Duration::from_secs(5));
    let on_word = Point::new(r.min.x + 25.0, y);
    click(&mut ui, on_word);
    click(&mut ui, on_word);
    type_text(&mut ui, "hydraulic");
    assert_eq!(text.get_untracked(), ">hydraulic erosion");
    // A triple click selects everything.
    ui.set_time(Duration::from_secs(10));
    for _ in 0..3 {
        click(&mut ui, on_word);
    }
    type_text(&mut ui, "z");
    assert_eq!(text.get_untracked(), "z");
}

#[test]
fn dragging_and_shift_select() {
    let text = signal(String::from("abcdefgh"));
    let mut ui = one(&text);
    let r = rect(&ui, 0);
    let y = r.center().y;
    // Press at the start, drag past the end: everything is selected.
    ui.handle_input(InputEvent::PointerMove(Point::new(r.min.x + 1.0, y)));
    ui.handle_input(InputEvent::PointerButton {
        button: PointerButton::Primary,
        pressed: true,
    });
    ui.handle_input(InputEvent::PointerMove(Point::new(r.max.x + 40.0, y)));
    ui.handle_input(InputEvent::PointerButton {
        button: PointerButton::Primary,
        pressed: false,
    });
    type_text(&mut ui, "1");
    assert_eq!(text.get_untracked(), "1");
    // Shift with arrows selects; typing replaces the selection.
    type_text(&mut ui, "234");
    with_shift(&mut ui, |ui| {
        key(ui, NamedKey::ArrowLeft);
        key(ui, NamedKey::ArrowLeft);
    });
    type_text(&mut ui, "x");
    assert_eq!(text.get_untracked(), "12x");
    // Home, then Shift+End selects all of it.
    key(&mut ui, NamedKey::Home);
    with_shift(&mut ui, |ui| key(ui, NamedKey::End));
    key(&mut ui, NamedKey::Delete);
    assert_eq!(text.get_untracked(), "");
}

#[test]
fn clipboard_shortcuts_and_undo() {
    let a = signal(String::from("ridge"));
    let b = signal(String::new());
    let mut ui = ui([TextField::new(a).into(), TextField::new(b).into()]);
    click_in(&mut ui, 0);
    shortcut(&mut ui, "a", false);
    shortcut(&mut ui, "c", false);
    click_in(&mut ui, 1);
    shortcut(&mut ui, "v", false);
    shortcut(&mut ui, "v", false);
    assert_eq!(b.get_untracked(), "ridgeridge");
    shortcut(&mut ui, "z", false);
    assert_eq!(b.get_untracked(), "ridge");
    shortcut(&mut ui, "z", true);
    assert_eq!(b.get_untracked(), "ridgeridge");
    // Cut removes the selection and keeps it on the clipboard.
    shortcut(&mut ui, "a", false);
    shortcut(&mut ui, "x", false);
    assert_eq!(b.get_untracked(), "");
    click_in(&mut ui, 0);
    key(&mut ui, NamedKey::End);
    shortcut(&mut ui, "v", false);
    assert_eq!(a.get_untracked(), "ridgeridgeridge");
    // A shortcut never types its letter.
    shortcut(&mut ui, "q", false);
    assert_eq!(a.get_untracked(), "ridgeridgeridge");
}

#[test]
fn enter_submits() {
    let text = signal(String::from("42"));
    let submitted = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&submitted);
    let mut ui = ui([TextField::new(text)
        .on_submit(move |t| log.borrow_mut().push(t.to_owned()))
        .into()]);
    click_in(&mut ui, 0);
    key(&mut ui, NamedKey::Enter);
    assert_eq!(*submitted.borrow(), ["42"]);
}

#[test]
fn long_text_scrolls_to_keep_the_caret_in_view() {
    let text = signal(String::new());
    let mut ui = one(&text);
    let r = rect(&ui, 0);
    click(&mut ui, r.center());
    type_text(&mut ui, &"wide text that does not fit ".repeat(4));
    ui.frame(Duration::ZERO);
    let caret = ui.text_input_area().expect("focused field takes text");
    assert!(r.contains(caret.center()), "{caret:?} in {r:?}");
    assert!(
        caret.min.x > r.center().x,
        "at the right, past the scrolled-out start"
    );
    key(&mut ui, NamedKey::Home);
    let caret = ui.text_input_area().expect("still focused");
    let styles = astra_style::Styles::default();
    let inset = astra_style::TextFieldStyle::resolve(&styles, Default::default()).text_inset;
    assert!((caret.min.x - (r.min.x + inset)).abs() <= 1.0, "{caret:?}");
}

#[test]
fn input_method_composes_then_commits_once() {
    let text = signal(String::from("ab"));
    let mut ui = ui([
        TextField::new(text).into(),
        astra_widgets::Button::new("Apply", || {}).into(),
    ]);
    click_in(&mut ui, 0);
    key(&mut ui, NamedKey::ArrowLeft);
    ui.handle_input(InputEvent::Ime(ImeEvent::Preedit {
        text: "に".to_owned(),
        cursor: Some((3, 3)),
    }));
    // Keys typed while composing belong to the input method.
    type_text(&mut ui, "n");
    assert_eq!(
        text.get_untracked(),
        "ab",
        "composition is not the value yet"
    );
    ui.handle_input(InputEvent::Ime(ImeEvent::Commit("日".to_owned())));
    assert_eq!(text.get_untracked(), "a日b");
    // Losing focus takes the input method away.
    assert!(ui.text_input_area().is_some());
    click_in(&mut ui, 1);
    assert!(ui.text_input_area().is_none());
}

#[test]
fn disabled_field_ignores_input_and_leaves_the_focus_order() {
    let text = signal(String::from("fixed"));
    let mut ui = ui([TextField::new(text).disabled(true).into()]);
    click_in(&mut ui, 0);
    type_text(&mut ui, "x");
    key(&mut ui, NamedKey::Tab);
    assert_eq!(ui.focus(), None);
    assert_eq!(text.get_untracked(), "fixed");
}

#[test]
fn caret_blinks_on_timers_and_stops_when_idle() {
    let text = signal(String::new());
    let mut ui = ui_with(Theme::default(), [TextField::new(text).into()]);
    let blink = Theme::default().motion.caret_blink;
    ui.set_time(Duration::from_secs(1));
    click_in(&mut ui, 0);
    // Let the hover transition finish.
    let mut t = Duration::from_secs(1);
    while ui.is_animating() || t == Duration::from_secs(1) {
        ui.frame(t);
        t += Duration::from_millis(16);
        ui.set_time(t);
    }
    let mut frames = 0;
    // Nothing to draw between blinks; one frame per blink; none once it stops.
    for _ in 0..40 {
        let due = ui.next_timer();
        let Some(due) = due else { break };
        assert!(due > t);
        ui.set_time(due - Duration::from_millis(1));
        assert!(!ui.needs_frame(), "free while waiting");
        t = due;
        ui.set_time(t);
        if ui.needs_frame() {
            ui.frame(t);
            frames += 1;
        }
    }
    assert!(ui.next_timer().is_none(), "the blink stops");
    let timeout = Theme::default().motion.caret_blink_timeout;
    let expected = u32::try_from(timeout.as_millis() / blink.as_millis()).unwrap();
    assert!(
        (expected..=expected + 1).contains(&frames),
        "{frames} frames for {expected} blinks"
    );
    // Typing starts it again.
    type_text(&mut ui, "a");
    assert!(ui.next_timer().is_some());
}

fn preedit(ui: &mut Ui, text: &str) {
    ui.handle_input(InputEvent::Ime(ImeEvent::Preedit {
        text: text.to_owned(),
        cursor: Some((text.len(), text.len())),
    }));
}

#[test]
fn composing_over_a_selection_replaces_it() {
    let text = signal(String::from("abc"));
    let mut ui = one(&text);
    click_in(&mut ui, 0);
    shortcut(&mut ui, "a", false);
    preedit(&mut ui, "に");
    preedit(&mut ui, "にほ");
    ui.handle_input(InputEvent::Ime(ImeEvent::Commit("日本".to_owned())));
    assert_eq!(text.get_untracked(), "日本");
}

#[test]
fn keys_leave_the_text_alone_while_composing() {
    let text = signal(String::from("abc"));
    let mut ui = one(&text);
    click_in(&mut ui, 0);
    preedit(&mut ui, "に");
    for named in [NamedKey::Space, NamedKey::Backspace, NamedKey::Home] {
        key(&mut ui, named);
        assert_eq!(text.get_untracked(), "abc", "{named:?}");
    }
}

#[test]
fn losing_focus_keeps_what_was_composed() {
    let text = signal(String::new());
    let mut ui = ui([
        TextField::new(text).into(),
        astra_widgets::Button::new("Apply", || {}).into(),
    ]);
    click_in(&mut ui, 0);
    preedit(&mut ui, "に");
    click_in(&mut ui, 1);
    assert_eq!(text.get_untracked(), "に");
}

#[test]
fn a_slow_second_click_is_not_a_double_click() {
    let text = signal(String::from("thermal"));
    let mut ui = one(&text);
    let r = rect(&ui, 0);
    let start = Point::new(r.min.x + 2.0, r.center().y);
    ui.set_time(Duration::from_secs(1));
    click(&mut ui, start);
    ui.set_time(Duration::from_millis(1501));
    click(&mut ui, start);
    type_text(&mut ui, ">");
    assert_eq!(text.get_untracked(), ">thermal");
}

/// AltGr arrives as Control and Alt on Windows; it types characters such as the `@` of
/// a Turkish keyboard.
#[cfg(not(target_os = "macos"))]
#[test]
fn alt_gr_types_text() {
    let text = signal(String::new());
    let mut ui = one(&text);
    click_in(&mut ui, 0);
    ui.handle_input(InputEvent::Modifiers(Modifiers {
        ctrl: true,
        alt: true,
        ..Modifiers::default()
    }));
    type_text(&mut ui, "@");
    assert_eq!(text.get_untracked(), "@");
}
