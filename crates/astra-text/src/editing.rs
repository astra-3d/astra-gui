//! The editing model behind text fields: text, a selection, undo history and input-method
//! composition, plus the caret, hit-testing and selection geometry of a [`TextLayout`].
//!
//! Positions are byte offsets into the text, always on character boundaries. Moving and
//! deleting go by what a reader sees as one character (a grapheme cluster) or one word,
//! which needs the shaped text, so those operations take the [`TextLayout`] of the
//! editor's current text. The widget lays the text out again after every change.

use std::ops::Range;

use astra_core::{Point, Rect};
use parley::editing::{Cursor, Selection};
use parley::layout::Affinity;

use crate::TextLayout;

/// Where a caret movement goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Movement {
    /// One character to the left, as displayed.
    Left,
    /// One character to the right, as displayed.
    Right,
    /// To the start of the word on the left.
    WordLeft,
    /// To the end of the word on the right.
    WordRight,
    /// To the start of the line.
    LineStart,
    /// To the end of the line.
    LineEnd,
    /// One visual line up.
    Up,
    /// One visual line down.
    Down,
}

/// What an edit did, for merging consecutive edits into one undo step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EditKind {
    Typing,
    Deleting,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Snapshot {
    text: String,
    anchor: usize,
    focus: usize,
}

/// Text an input method is composing, shown at the caret but not yet part of the text.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Composition {
    text: String,
    /// The input method's caret within `text`, if it gave one.
    cursor: Option<usize>,
}

/// Plain text being edited: the text, a selection, undo and redo, and an input
/// method's composition.
///
/// ```
/// use astra_text::TextEditor;
///
/// let mut editor = TextEditor::new("Heightmap");
/// editor.select(0, 6);
/// editor.insert("Normal");
/// assert_eq!(editor.text(), "Normalmap");
/// editor.undo();
/// assert_eq!(editor.text(), "Heightmap");
/// ```
#[derive(Clone, Debug, Default)]
pub struct TextEditor {
    multiline: bool,
    // A soft wrap gives the same byte offset two visual positions.
    upstream: bool,
    text: String,
    anchor: usize,
    focus: usize,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    last_edit: Option<EditKind>,
    composition: Option<Composition>,
}

impl TextEditor {
    /// An editor holding `text`, with the caret at the end.
    pub fn new(text: impl Into<String>) -> Self {
        Self::build(text.into(), false)
    }

    /// An editor that preserves line breaks and normalizes CRLF to LF.
    pub fn multiline(text: impl Into<String>) -> Self {
        Self::build(text.into(), true)
    }

    fn build(text: String, multiline: bool) -> Self {
        let text = sanitize(text, multiline);
        let end = text.len();
        Self {
            text,
            multiline,
            anchor: end,
            focus: end,
            ..Self::default()
        }
    }

    /// The text, without any composition in progress.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Replaces the whole text, as when the application sets it. Clears the history and
    /// any composition and puts the caret at the end.
    pub fn set_text(&mut self, text: impl Into<String>) {
        *self = Self::build(text.into(), self.multiline);
    }

    /// The selected range, start before end; empty when it is just a caret.
    #[must_use]
    pub fn selection(&self) -> Range<usize> {
        self.anchor.min(self.focus)..self.anchor.max(self.focus)
    }

    /// Where the selection started; it stays put when the selection is extended.
    #[must_use]
    pub fn anchor(&self) -> usize {
        self.anchor
    }

    /// The end of the selection that moves: where the caret is drawn.
    #[must_use]
    pub fn focus(&self) -> usize {
        self.focus
    }

    /// The selected text.
    #[must_use]
    pub fn selected_text(&self) -> &str {
        &self.text[self.selection()]
    }

    /// Selects from `anchor` to `focus`, each clamped to the text and moved back to a
    /// character boundary.
    pub fn select(&mut self, anchor: usize, focus: usize) {
        self.anchor = self.boundary(anchor);
        self.focus = self.boundary(focus);
        self.upstream = false;
        self.last_edit = None;
    }

    /// Selects all the text.
    pub fn select_all(&mut self) {
        self.select(0, self.text.len());
    }

    /// Types `text` over the selection. Single-line editors replace line breaks with spaces. Consecutive typing is one undo step, broken where a space follows a
    /// word, so undo takes back a word at a time.
    pub fn insert(&mut self, text: &str) {
        let text = sanitize(text.to_owned(), self.multiline);
        if text.is_empty() && self.selection().is_empty() {
            return;
        }
        let typing = text.chars().count() == 1 && self.selection().is_empty();
        let word_start = text.starts_with(char::is_whitespace)
            && !self.text[..self.focus].ends_with(char::is_whitespace);
        let kind = if typing {
            EditKind::Typing
        } else {
            EditKind::Other
        };
        let merge = typing && self.last_edit == Some(EditKind::Typing) && !word_start;
        self.replace(self.selection(), &text, kind, merge);
    }

    /// Deletes the selection, or the character before the caret.
    pub fn backspace(&mut self, layout: &TextLayout) {
        self.delete_toward(layout, |cursor, layout| {
            cursor
                .upstream_cluster(layout)
                .map_or(cursor.index(), |c| c.text_range().start)
        });
    }

    /// Deletes the selection, or the character after the caret.
    pub fn delete(&mut self, layout: &TextLayout) {
        self.delete_toward(layout, |cursor, layout| {
            cursor
                .downstream_cluster(layout)
                .map_or(cursor.index(), |c| c.text_range().end)
        });
    }

    /// Deletes the selection, or back to the start of the word before the caret.
    pub fn delete_word_backward(&mut self, layout: &TextLayout) {
        self.delete_toward(layout, |cursor, layout| {
            cursor.previous_logical_word(layout).index()
        });
    }

    /// Deletes the selection, or forward to the end of the word after the caret.
    pub fn delete_word_forward(&mut self, layout: &TextLayout) {
        self.delete_toward(layout, |cursor, layout| {
            cursor.next_logical_word(layout).index()
        });
    }

    /// Moves the caret, or with `extend` the selection's focus. Moving left or right
    /// without `extend` from a selection collapses it to that side, as editors do.
    pub fn move_caret(&mut self, layout: &TextLayout, movement: Movement, extend: bool) {
        let l = &layout.inner;
        let range = self.selection();
        if !extend && !range.is_empty() {
            match movement {
                Movement::Left => return self.select(range.start, range.start),
                Movement::Right => return self.select(range.end, range.end),
                _ => {}
            }
        }
        let selection = self.parley_selection(layout);
        let moved = match movement {
            Movement::Left => selection.previous_visual(l, extend),
            Movement::Right => selection.next_visual(l, extend),
            Movement::WordLeft => selection.previous_visual_word(l, extend),
            Movement::WordRight => selection.next_visual_word(l, extend),
            Movement::LineStart => selection.line_start(l, extend),
            Movement::LineEnd => selection.line_end(l, extend),
            Movement::Up => selection.previous_line(l, extend),
            Movement::Down => selection.next_line(l, extend),
        };
        let anchor = if extend {
            self.anchor
        } else {
            moved.focus().index()
        };
        self.select(anchor, moved.focus().index());
        self.upstream = moved.focus().affinity() == Affinity::Upstream;
    }

    /// Puts the caret at `point`, relative to the layout's top-left corner, or with
    /// `extend` moves the selection's focus there.
    pub fn click(&mut self, layout: &TextLayout, point: Point, extend: bool) {
        let cursor = Cursor::from_point(&layout.inner, point.x, point.y);
        let index = cursor.index();
        let anchor = if extend { self.anchor } else { index };
        self.select(anchor, index);
        self.upstream = cursor.affinity() == Affinity::Upstream;
    }

    /// Selects the word at `point`, as a double click does.
    pub fn select_word_at(&mut self, layout: &TextLayout, point: Point) {
        let word = Selection::word_from_point(&layout.inner, point.x, point.y);
        let range = word.text_range();
        self.select(range.start, range.end);
    }

    /// Whether there is anything to undo.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Whether there is anything to redo.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Undoes the last edit, restoring its text and selection. Returns false if there was
    /// nothing to undo.
    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.undo.pop() else {
            return false;
        };
        let current = self.snapshot();
        self.restore(previous);
        self.redo.push(current);
        true
    }

    /// Redoes the last undone edit. Returns false if there was nothing to redo.
    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        let current = self.snapshot();
        self.restore(next);
        self.undo.push(current);
        true
    }

    // ---- Input method ----------------------------------------------------------------

    /// Shows `text` as an input method's composition at the caret, replacing any earlier
    /// one, with the method's caret at byte `cursor` within it. The selection is deleted
    /// when composition starts. An empty `text` ends the composition.
    pub fn set_composition(&mut self, text: &str, cursor: Option<usize>) {
        if text.is_empty() {
            self.composition = None;
            return;
        }
        if self.composition.is_none() && !self.selection().is_empty() {
            self.replace(self.selection(), "", EditKind::Other, false);
        }
        let cursor = cursor.filter(|&c| c <= text.len() && text.is_char_boundary(c));
        self.composition = Some(Composition {
            text: text.to_owned(),
            cursor,
        });
    }

    /// Ends the composition and inserts `text`, the input method's result.
    pub fn commit_composition(&mut self, text: &str) {
        self.composition = None;
        self.last_edit = None;
        self.insert(text);
        self.last_edit = None;
    }

    /// Ends the composition, entering what was composed so far, as when the field loses
    /// focus. Does nothing if there is none.
    pub fn finish_composition(&mut self) {
        if let Some(composition) = self.composition.take() {
            self.commit_composition(&composition.text);
        }
    }

    /// Whether an input method is composing.
    #[must_use]
    pub fn is_composing(&self) -> bool {
        self.composition.is_some()
    }

    /// The text to display: the text with any composition spliced in at the caret.
    #[must_use]
    pub fn display_text(&self) -> std::borrow::Cow<'_, str> {
        match &self.composition {
            None => std::borrow::Cow::Borrowed(&self.text),
            Some(c) => {
                let mut s = String::with_capacity(self.text.len() + c.text.len());
                s.push_str(&self.text[..self.focus]);
                s.push_str(&c.text);
                s.push_str(&self.text[self.focus..]);
                std::borrow::Cow::Owned(s)
            }
        }
    }

    /// The composition's range in the display text, to underline.
    #[must_use]
    pub fn composition_range(&self) -> Option<Range<usize>> {
        self.composition
            .as_ref()
            .map(|c| self.focus..self.focus + c.text.len())
    }

    /// Where the caret is drawn, as an offset into the display text.
    #[must_use]
    pub fn display_caret(&self) -> usize {
        match &self.composition {
            None => self.focus,
            Some(c) => self.focus + c.cursor.unwrap_or(c.text.len()),
        }
    }

    /// The selection to draw, as a range of the display text; empty while composing.
    #[must_use]
    pub fn display_selection(&self) -> Range<usize> {
        if self.composition.is_some() {
            let caret = self.display_caret();
            caret..caret
        } else {
            self.selection()
        }
    }

    // ---- Internals -------------------------------------------------------------------

    fn boundary(&self, index: usize) -> usize {
        let mut index = index.min(self.text.len());
        while !self.text.is_char_boundary(index) {
            index -= 1;
        }
        index
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            text: self.text.clone(),
            anchor: self.anchor,
            focus: self.focus,
        }
    }

    fn restore(&mut self, snapshot: Snapshot) {
        self.text = snapshot.text;
        self.anchor = snapshot.anchor;
        self.focus = snapshot.focus;
        self.upstream = false;
        self.composition = None;
        self.last_edit = None;
    }

    fn replace(&mut self, range: Range<usize>, with: &str, kind: EditKind, merge: bool) {
        if !merge {
            self.undo.push(self.snapshot());
        }
        self.redo.clear();
        self.text.replace_range(range.clone(), with);
        let caret = range.start + with.len();
        self.anchor = caret;
        self.focus = caret;
        self.upstream = false;
        self.last_edit = Some(kind);
    }

    fn delete_toward(
        &mut self,
        layout: &TextLayout,
        to: impl Fn(Cursor, &parley::Layout<Option<astra_core::Color>>) -> usize,
    ) {
        let mut range = self.selection();
        if range.is_empty() {
            let cursor = Cursor::from_byte_index(&layout.inner, self.focus, Affinity::Downstream);
            let other = self.boundary(to(cursor, &layout.inner));
            range = other.min(self.focus)..other.max(self.focus);
            if range.is_empty() {
                return;
            }
            let merge = self.last_edit == Some(EditKind::Deleting);
            self.replace(range, "", EditKind::Deleting, merge);
        } else {
            self.replace(range, "", EditKind::Other, false);
        }
    }

    fn affinity(&self) -> Affinity {
        if self.upstream && self.multiline && !self.is_composing() {
            Affinity::Upstream
        } else {
            Affinity::Downstream
        }
    }

    /// The display caret, preserving the visual side of a soft line break.
    #[must_use]
    pub fn caret_rect(&self, layout: &TextLayout, width: f32) -> Rect {
        layout.caret_with_affinity(self.display_caret(), width, self.affinity())
    }

    fn parley_selection(&self, layout: &TextLayout) -> Selection {
        let l = &layout.inner;
        Selection::new(
            Cursor::from_byte_index(l, self.anchor, Affinity::Downstream),
            Cursor::from_byte_index(l, self.focus, self.affinity()),
        )
    }
}

fn sanitize(text: String, multiline: bool) -> String {
    if !text.chars().any(char::is_control) {
        return text;
    }
    let text = if multiline {
        text.replace("\r\n", "\n").replace('\r', "\n")
    } else {
        text
    };
    text.chars()
        .filter_map(|c| match c {
            '\n' if multiline => Some('\n'),
            '\n' | '\r' | '\t' => Some(' '),
            c if c.is_control() => None,
            c => Some(c),
        })
        .collect()
}

impl TextLayout {
    /// The text offset nearest to `point`, relative to the layout's top-left corner.
    #[must_use]
    pub fn index_at(&self, point: Point) -> usize {
        Cursor::from_point(&self.inner, point.x, point.y).index()
    }

    /// The caret at text offset `index`: a rectangle `width` wide at the position, as tall
    /// as its line, relative to the layout's top-left corner.
    #[must_use]
    pub fn caret_rect(&self, index: usize, width: f32) -> Rect {
        self.caret_with_affinity(index, width, Affinity::Downstream)
    }

    fn caret_with_affinity(&self, index: usize, width: f32, affinity: Affinity) -> Rect {
        let cursor = Cursor::from_byte_index(&self.inner, index, affinity);
        let b = cursor.geometry(&self.inner, width);
        Rect::new(b.x0 as f32, b.y0 as f32, b.x1 as f32, b.y1 as f32)
    }

    /// The rectangles covering the text in `range`, one per line, relative to the
    /// layout's top-left corner.
    #[must_use]
    pub fn selection_rects(&self, range: Range<usize>) -> Vec<Rect> {
        if range.is_empty() {
            return Vec::new();
        }
        let l = &self.inner;
        let selection = Selection::new(
            Cursor::from_byte_index(l, range.start, Affinity::Downstream),
            Cursor::from_byte_index(l, range.end, Affinity::Upstream),
        );
        selection
            .geometry(l)
            .into_iter()
            .map(|(b, _)| Rect::new(b.x0 as f32, b.y0 as f32, b.x1 as f32, b.y1 as f32))
            .collect()
    }
}
