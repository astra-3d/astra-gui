//! The editing model: selection, movement by character and word, deletion, undo, input
//! method composition, and the caret and selection geometry it is drawn with.

use astra_core::{FontFamily, Point, TextStyle};
use astra_text::{FontSystem, LayoutOptions, Movement, TextEditor, TextLayout};

fn fonts() -> FontSystem {
    let path = format!(
        "{}/../../assets/fonts/NotoSans-Regular.ttf",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut fonts = FontSystem::without_system_fonts();
    fonts.register_font(std::fs::read(path).expect("bundled font"));
    fonts
}

fn layout(fonts: &mut FontSystem, editor: &TextEditor) -> TextLayout {
    let style = TextStyle::new(FontFamily::named("Noto Sans"), 12.0);
    fonts.layout(&editor.display_text(), &style, LayoutOptions::default())
}

/// Applies `f` with a fresh layout of the editor's text, as a widget does.
fn with_layout(
    fonts: &mut FontSystem,
    editor: &mut TextEditor,
    f: impl FnOnce(&mut TextEditor, &TextLayout),
) {
    let l = layout(fonts, editor);
    f(editor, &l);
}

#[test]
fn typing_replaces_the_selection_and_stays_on_one_line() {
    let mut e = TextEditor::new("Erosion");
    assert_eq!((e.anchor(), e.focus()), (7, 7), "caret at the end");
    e.insert(" strength");
    assert_eq!(e.text(), "Erosion strength");
    e.select(8, 16);
    assert_eq!(e.selected_text(), "strength");
    e.insert("rate");
    assert_eq!(e.text(), "Erosion rate");
    assert_eq!(e.selection(), 12..12);
    // Pasted line breaks become spaces; other control characters go.
    e.select_all();
    e.insert("a\nb\tc\u{7}d");
    assert_eq!(e.text(), "a b cd");
}

#[test]
fn selections_are_clamped_to_character_boundaries() {
    let mut e = TextEditor::new("Café");
    // 'é' is two bytes, 3..5: offset 4 is inside it.
    e.select(4, 100);
    assert_eq!(e.selection(), 3..5);
    assert_eq!(e.selected_text(), "é");
}

#[test]
fn moving_by_character_word_and_line() {
    let mut fonts = fonts();
    let mut e = TextEditor::new("Thermal erosion rate");
    let mv = |e: &mut TextEditor, fonts: &mut FontSystem, m: Movement, extend: bool| {
        with_layout(fonts, e, |e, l| e.move_caret(l, m, extend));
    };
    mv(&mut e, &mut fonts, Movement::LineStart, false);
    assert_eq!(e.focus(), 0);
    mv(&mut e, &mut fonts, Movement::Right, false);
    assert_eq!(e.focus(), 1);
    mv(&mut e, &mut fonts, Movement::WordRight, false);
    assert_eq!(e.focus(), 7, "end of 'Thermal'");
    mv(&mut e, &mut fonts, Movement::WordRight, true);
    assert_eq!(e.selected_text(), " erosion");
    // Left without extending collapses to the selection's start.
    mv(&mut e, &mut fonts, Movement::Left, false);
    assert_eq!(e.selection(), 7..7);
    mv(&mut e, &mut fonts, Movement::LineEnd, true);
    assert_eq!(e.selected_text(), " erosion rate");
    mv(&mut e, &mut fonts, Movement::WordLeft, false);
    assert_eq!(e.focus(), 16, "start of 'rate'");
}

#[test]
fn deleting_by_character_and_word() {
    let mut fonts = fonts();
    let mut e = TextEditor::new("Gain café");
    with_layout(&mut fonts, &mut e, |e, l| e.backspace(l));
    assert_eq!(e.text(), "Gain caf", "one character, two bytes");
    with_layout(&mut fonts, &mut e, |e, l| e.delete_word_backward(l));
    assert_eq!(e.text(), "Gain ");
    e.select(0, 0);
    with_layout(&mut fonts, &mut e, |e, l| e.delete(l));
    assert_eq!(e.text(), "ain ");
    // A word forward takes the spaces after it too, as Ctrl+Delete does on Windows.
    with_layout(&mut fonts, &mut e, |e, l| e.delete_word_forward(l));
    assert_eq!(e.text(), "");
    // Nothing before the caret: nothing happens.
    e.set_text(" ");
    e.select(0, 0);
    with_layout(&mut fonts, &mut e, |e, l| e.backspace(l));
    assert_eq!(e.text(), " ");
}

#[test]
fn undo_takes_back_a_word_at_a_time_and_redo_restores() {
    let mut fonts = fonts();
    let mut e = TextEditor::new("");
    for c in "hello world".chars() {
        e.insert(&c.to_string());
    }
    assert!(e.can_undo());
    assert!(e.undo());
    assert_eq!(e.text(), "hello");
    assert!(e.undo());
    assert_eq!(e.text(), "");
    assert!(!e.undo());
    assert!(e.redo());
    assert!(e.redo());
    assert_eq!(e.text(), "hello world");
    assert_eq!(e.selection(), 11..11);
    // Consecutive backspaces are one step too.
    for _ in 0..3 {
        with_layout(&mut fonts, &mut e, |e, l| e.backspace(l));
    }
    assert_eq!(e.text(), "hello wo");
    e.undo();
    assert_eq!(e.text(), "hello world");
    // A new edit clears what could be redone.
    e.undo();
    e.insert("!");
    assert!(!e.can_redo());
    // Moving the caret breaks typing into a new step.
    let mut e = TextEditor::new("");
    e.insert("a");
    e.insert("b");
    e.select(0, 0);
    e.insert("c");
    assert_eq!(e.text(), "cab");
    e.undo();
    assert_eq!(e.text(), "ab");
}

#[test]
fn composition_shows_at_the_caret_and_commits_as_one_edit() {
    let mut e = TextEditor::new("ab");
    e.select(1, 1);
    e.set_composition("ka", Some(2));
    assert_eq!(e.text(), "ab", "not part of the text until committed");
    assert_eq!(e.display_text(), "akab");
    assert_eq!(e.composition_range(), Some(1..3));
    assert_eq!(e.display_caret(), 3);
    e.set_composition("か", None);
    assert_eq!(e.display_text(), "aかb");
    e.commit_composition("か");
    assert!(!e.is_composing());
    assert_eq!(e.text(), "aかb");
    assert_eq!(e.selection(), 4..4);
    e.undo();
    assert_eq!(e.text(), "ab");
    // Starting a composition over a selection deletes the selection first.
    e.select(0, 2);
    e.set_composition("x", None);
    assert_eq!(e.display_text(), "x");
    e.set_composition("", None);
    assert_eq!(e.display_text(), "");
}

#[test]
fn caret_hit_testing_and_selection_geometry_agree() {
    let mut fonts = fonts();
    let mut e = TextEditor::new("Octaves");
    let l = layout(&mut fonts, &e);
    let width = l.size().width;
    assert_eq!(l.caret_rect(0, 1.0).min.x, 0.0);
    let end = l.caret_rect(7, 1.0);
    assert!((end.min.x - width).abs() < 0.01, "{end:?} vs {width}");
    assert!(end.height() >= 12.0);
    // A click just right of a caret position lands on it.
    let x3 = l.caret_rect(3, 1.0).min.x;
    assert_eq!(l.index_at(Point::new(x3 + 0.5, 5.0)), 3);
    // Past either end clamps.
    assert_eq!(l.index_at(Point::new(-20.0, 5.0)), 0);
    assert_eq!(l.index_at(Point::new(width + 50.0, 5.0)), 7);
    // The selection covers exactly from caret to caret.
    let rects = l.selection_rects(1..3);
    assert_eq!(rects.len(), 1);
    let x1 = l.caret_rect(1, 1.0).min.x;
    assert!((rects[0].min.x - x1).abs() < 0.01 && (rects[0].max.x - x3).abs() < 0.01);
    assert!(l.selection_rects(2..2).is_empty());
    // Clicks place the caret; with extend they select; a double click takes the word.
    e.set_text("Thermal erosion");
    let l = layout(&mut fonts, &e);
    e.click(&l, Point::new(1.0, 5.0), false);
    assert_eq!(e.focus(), 0);
    e.click(&l, Point::new(l.size().width + 5.0, 5.0), true);
    assert_eq!(e.selection(), 0..15);
    let mid = l.caret_rect(10, 1.0).min.x;
    e.select_word_at(&l, Point::new(mid, 5.0));
    assert_eq!(e.selected_text(), "erosion");
}
#[test]
fn caret_can_cross_soft_wraps_in_both_directions() {
    let mut e = TextEditor::multiline("one two three four five");
    let l = fonts().layout(
        e.text(),
        &TextStyle::default(),
        LayoutOptions {
            max_width: Some(42.),
            ..Default::default()
        },
    );
    assert!(l.line_count() > 1);
    for _ in 0..50 {
        e.move_caret(&l, Movement::Left, false);
    }
    assert_eq!(e.focus(), 0);
    for _ in 0..50 {
        e.move_caret(&l, Movement::Right, false);
    }
    assert_eq!(e.focus(), e.text().len());
}
