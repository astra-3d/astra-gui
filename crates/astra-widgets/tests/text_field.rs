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

#[test]
fn multiline_editing_and_submission() {
    use astra_widgets::TextArea;
    let value = signal(String::new());
    let submitted = signal(String::new());
    let mut u = ui([TextArea::new(value)
        .on_submit(move |s| {
            submitted.set(s.to_owned());
            value.set(String::new())
        })
        .into()]);
    click_in(&mut u, 0);
    type_text(&mut u, "first");
    with_shift(&mut u, |u| key(u, NamedKey::Enter));
    type_text(&mut u, "last");
    key(&mut u, NamedKey::ArrowUp);
    key(&mut u, NamedKey::End);
    type_text(&mut u, "!");
    assert_eq!(value.get(), "first!\nlast");
    shortcut(&mut u, "a", false);
    shortcut(&mut u, "c", false);
    key(&mut u, NamedKey::Enter);
    assert_eq!(submitted.get(), "first!\nlast");
    assert_eq!(value.get(), "");
    shortcut(&mut u, "v", false);
    assert_eq!(value.get(), "first!\nlast");
}
#[test]
fn multiline_plain_enter_and_ime() {
    let value = signal("ç".to_string());
    let mut u = ui([astra_widgets::TextArea::new(value).into()]);
    click_in(&mut u, 0);
    key(&mut u, NamedKey::End);
    key(&mut u, NamedKey::Enter);
    u.handle_input(InputEvent::Ime(ImeEvent::Commit("東京\r\n語".into())));
    assert_eq!(value.get(), "ç\n東京\n語");
}
#[test]
fn edit_menu_preserves_selection_and_focus() {
    let value = signal("hello".to_string());
    let mut u = one(&value);
    key(&mut u, NamedKey::Tab);
    shortcut(&mut u, "a", false);
    let editor = u.focus();
    key(&mut u, NamedKey::ContextMenu);
    u.frame(Duration::ZERO);
    assert_eq!(u.layers().len(), 1);
    key(&mut u, NamedKey::Enter);
    assert_eq!(u.focus(), editor);
    assert_eq!(value.get(), "");
    shortcut(&mut u, "v", false);
    assert_eq!(value.get(), "hello");
}

#[test]
fn multiline_submit_modifier_can_change_while_editing() {
    let value = signal(String::new());
    let command = signal(true);
    let submitted = signal(0);
    let mut ui = ui([astra_widgets::TextArea::new(value)
        .submit_with_modifier(command)
        .on_submit(move |_| submitted.update(|n| *n += 1))
        .into()]);
    click_in(&mut ui, 0);
    key(&mut ui, NamedKey::Enter);
    assert_eq!(value.get(), "\n");
    assert_eq!(submitted.get(), 0);
    ui.handle_input(InputEvent::Modifiers(Modifiers {
        logo: cfg!(target_os = "macos"),
        ctrl: !cfg!(target_os = "macos"),
        ..Default::default()
    }));
    key(&mut ui, NamedKey::Enter);
    assert_eq!(submitted.get(), 1);
    ui.handle_input(InputEvent::Modifiers(Modifiers::default()));
    command.set(false);
    key(&mut ui, NamedKey::Enter);
    assert_eq!(submitted.get(), 2);
}

#[test]
fn loading_fields_block_input_and_restore_the_original_value() {
    let value = signal("Draft".to_string());
    let loading = signal(false);
    let disabled = signal(false);
    let mut u = ui([
        TextField::new(value)
            .loading(loading)
            .disabled(disabled)
            .into(),
        astra_widgets::TextArea::new(value)
            .loading(loading)
            .disabled(disabled)
            .into(),
    ]);
    for i in 0..2 {
        let id = field(&u, i);
        let initial = rect(&u, i);
        u.set_focus(Some(id));
        loading.set(true);
        u.frame(Duration::ZERO);
        u.frame(Duration::ZERO);
        assert_ne!(u.focus(), Some(id));
        assert_eq!(rect(&u, i), initial);
        click_in(&mut u, i);
        type_text(&mut u, "abc");
        u.handle_input(InputEvent::Ime(ImeEvent::Commit("ç".into())));
        assert_eq!(value.get(), "Draft");
        disabled.set(true);
        loading.set(false);
        u.frame(Duration::ZERO);
        click_in(&mut u, i);
        key(&mut u, NamedKey::Backspace);
        assert_eq!(value.get(), "Draft");
        disabled.set(false);
        u.frame(Duration::ZERO);
        u.set_focus(Some(id));
        type_text(&mut u, "ok");
        assert_eq!(value.get(), "ok");
        u.set_focus(None);
        value.set("Draft".into());
        u.frame(Duration::ZERO);
    }
}

#[test]
fn password_masks_graphemes_and_composition_and_hides_the_value() {
    let raw = "a👩‍💻e\u{301}";
    let secret = signal(raw.to_owned());
    let password = TextField::new(secret).password();
    assert!(!format!("{password:?}").contains(raw));
    let mut ui = ui([password.into()]);
    assert!(
        ui.semantics()
            .into_iter()
            .find(|n| n.role == Role::PasswordInput)
            .unwrap()
            .value
            .is_none()
    );
    let check_mask = |ui: &mut Ui, count| {
        let (list, _) = ui.frame(Duration::ZERO);
        let layout = list
            .commands()
            .iter()
            .find_map(|c| match c {
                astra_render::Command::Text { layout, .. } => Some(layout),
                _ => None,
            })
            .expect("masked text");
        let glyphs: Vec<_> = layout
            .glyph_runs()
            .flat_map(|run| run.glyphs().map(|g| g.id).collect::<Vec<_>>())
            .collect();
        assert_eq!(glyphs.len(), count);
        assert!(glyphs.iter().all(|id| *id == glyphs[0]));
    };
    check_mask(&mut ui, 3);
    click_in(&mut ui, 0);
    key(&mut ui, NamedKey::End);
    key(&mut ui, NamedKey::ArrowLeft);
    key(&mut ui, NamedKey::Backspace);
    assert_eq!(secret.get(), "ae\u{301}");
    key(&mut ui, NamedKey::Delete);
    assert_eq!(secret.get(), "a");
    preedit(&mut ui, "abc");
    check_mask(&mut ui, 4);
    assert_eq!(secret.get(), "a");
    ui.handle_input(InputEvent::Ime(ImeEvent::Commit("に".into())));
    check_mask(&mut ui, 2);
    assert_eq!(secret.get(), "aに");
}

#[test]
fn password_cannot_copy_or_cut_but_accepts_paste() {
    let secret = signal("sample".to_string());
    let plain = signal("clipboard".to_string());
    let mut ui = ui([
        TextField::new(secret).password().into(),
        TextField::new(plain).into(),
    ]);
    click_in(&mut ui, 1);
    shortcut(&mut ui, "a", false);
    shortcut(&mut ui, "c", false);
    click_in(&mut ui, 0);
    shortcut(&mut ui, "a", false);
    shortcut(&mut ui, "c", false);
    shortcut(&mut ui, "x", false);
    assert_eq!(secret.get(), "sample");
    shortcut(&mut ui, "v", false);
    assert_eq!(secret.get(), "clipboard");
    shortcut(&mut ui, "z", false);
    assert_eq!(secret.get(), "sample");

    // A secondary click opens Paste as the first command, without Cut or Copy.
    shortcut(&mut ui, "a", false);
    let center = rect(&ui, 0).center();
    ui.handle_input(InputEvent::PointerMove(center));
    for pressed in [true, false] {
        ui.handle_input(InputEvent::PointerButton {
            button: PointerButton::Secondary,
            pressed,
        });
    }
    ui.frame(Duration::ZERO);
    assert_eq!(ui.layers().len(), 1);
    key(&mut ui, NamedKey::Enter);
    assert_eq!(secret.get(), "clipboard");
    assert_eq!(ui.focus(), Some(field(&ui, 0)));
}
