//! Single-line text field.

use std::sync::Arc;

use astra_core::{CursorIcon, ImeEvent, Key, Modifiers, NamedKey, Point, PointerButton, Rect};
use astra_layout::{Extent, SizeHint};
use astra_reactive::Signal;
use astra_style::{Interaction, Styles, TextFieldStyle};
use astra_text::{Movement, TextEditor, TextLayout};
use astra_ui::{Event, EventCx, KeyEvent, MeasureCx, PaintCx, Propagation, Role, TimerId, Widget};

use crate::common::{Prop, StateTweens, TextCache, blended_frame, interaction, paint_frame};

type Submit = Box<dyn FnMut(&str)>;

/// What a drag selects by: characters after a single click, words after a double click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DragBy {
    Character,
    Word { start: usize, end: usize },
}

/// A box of editable single-line text, bound to `text`.
///
/// It has what a desktop text field is expected to have: a blinking caret; selection by
/// dragging, double click (a word), triple click (everything) and Shift with arrows or a
/// click; movement and deletion by character or word; cut, copy and paste with the
/// system clipboard; undo and redo; and input method composition for languages typed
/// through one. Text wider than the box scrolls to keep the caret in view.
///
/// Shortcuts follow the platform: Command on macOS and Control elsewhere for the
/// clipboard, select all and undo; Option on macOS and Control elsewhere to move or
/// delete by word.
pub struct TextField {
    text: Signal<String>,
    placeholder: Option<Prop<String>>,
    disabled: Prop<bool>,
    on_submit: Option<Submit>,
    editor: TextEditor,
    layout: TextCache,
    placeholder_cache: TextCache,
    tweens: StateTweens,
    /// How far the text is scrolled left to keep the caret in view.
    scroll: f32,
    drag: Option<DragBy>,
    /// The press that focused the field, so focusing by click does not select all.
    pressing: bool,
    blink: Option<TimerId>,
    caret_on: bool,
    /// Blinks left before the caret stops blinking and stays shown.
    blinks_left: u32,
}

impl std::fmt::Debug for TextField {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextField")
            .field("editor", &self.editor)
            .field("scroll", &self.scroll)
            .finish_non_exhaustive()
    }
}

impl TextField {
    /// A field editing `text`. Setting the signal from elsewhere replaces what the field
    /// shows, and its undo history.
    pub fn new(text: Signal<String>) -> Self {
        Self {
            editor: TextEditor::new(text.get_untracked()),
            text,
            placeholder: None,
            disabled: Prop::Fixed(false),
            on_submit: None,
            layout: TextCache::default(),
            placeholder_cache: TextCache::default(),
            tweens: StateTweens::default(),
            scroll: 0.0,
            drag: None,
            pressing: false,
            blink: None,
            caret_on: true,
            blinks_left: 0,
        }
    }

    /// A hint shown in the field while it is empty.
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<Prop<String>>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// Disables the field while `disabled` is true.
    #[must_use]
    pub fn disabled(mut self, disabled: impl Into<Prop<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /// Calls `submit` with the text when Enter is pressed in the field.
    #[must_use]
    pub fn on_submit(mut self, submit: impl FnMut(&str) + 'static) -> Self {
        self.on_submit = Some(Box::new(submit));
        self
    }

    /// Takes the signal's value if it was set from elsewhere.
    fn pull(&mut self, value: &str) {
        if value != self.editor.text() {
            self.editor.set_text(value);
            self.scroll = 0.0;
        }
    }

    /// Writes the editor's text to the signal if an edit changed it.
    fn push(&mut self) {
        if self.text.with(|t| t != self.editor.text()) {
            self.text.set(self.editor.text().to_owned());
        }
    }

    fn style(styles: &Styles) -> TextFieldStyle {
        TextFieldStyle::resolve(styles, Interaction::default())
    }

    fn display_layout(&mut self, cx: &mut EventCx<'_>) -> Arc<TextLayout> {
        let style = Self::style(&cx.styles());
        let text = self.editor.display_text().into_owned();
        self.layout.get(cx.fonts(), &text, &style.text)
    }

    /// Where the text starts in window coordinates: its left edge, scrolled, and its top.
    fn text_origin(&self, rect: Rect, layout: &TextLayout, style: &TextFieldStyle) -> Point {
        let top = ((rect.height() - layout.size().height) / 2.0).floor();
        Point::new(
            rect.min.x + style.text_inset - self.scroll,
            rect.min.y + top,
        )
    }

    /// Scrolls so the caret is in view and no space is wasted past the text's end.
    fn scroll_to_caret(&mut self, rect: Rect, layout: &TextLayout, style: &TextFieldStyle) {
        let visible = (rect.width() - 2.0 * style.text_inset - style.caret_width).max(0.0);
        let caret = layout.caret_rect(self.editor.display_caret(), 0.0).min.x;
        if caret - self.scroll > visible {
            self.scroll = caret - visible;
        }
        if caret < self.scroll {
            self.scroll = caret;
        }
        let max = (layout.size().width - visible).max(0.0);
        self.scroll = self.scroll.clamp(0.0, max).round();
    }

    /// After anything that moves the caret or changes the text: scroll it into view, show
    /// it and restart its blink, tell the input method where it is, and repaint.
    fn refresh(&mut self, cx: &mut EventCx<'_>) {
        let styles = cx.styles();
        let style = Self::style(&styles);
        let layout = self.display_layout(cx);
        let rect = cx.rect();
        self.scroll_to_caret(rect, &layout, &style);
        if cx.has_focus() {
            let origin = self.text_origin(rect, &layout, &style);
            let caret = layout
                .caret_rect(self.editor.display_caret(), style.caret_width)
                .translate(astra_core::Vec2::new(origin.x, origin.y));
            cx.set_text_input(Some(caret));
            self.restart_blink(cx, &styles);
        }
        cx.request_paint();
    }

    fn restart_blink(&mut self, cx: &mut EventCx<'_>, styles: &Styles) {
        if let Some(timer) = self.blink.take() {
            cx.cancel_timer(timer);
        }
        self.caret_on = true;
        let motion = styles.theme.motion;
        if !motion.caret_blink.is_zero() {
            self.blinks_left = blink_count(motion);
            self.blink = Some(cx.start_timer(motion.caret_blink));
        }
    }

    fn stop_blink(&mut self, cx: &mut EventCx<'_>) {
        if let Some(timer) = self.blink.take() {
            cx.cancel_timer(timer);
        }
        self.caret_on = true;
    }

    /// The point in the layout's coordinates under `position`.
    fn layout_point(&mut self, cx: &mut EventCx<'_>, position: Point) -> (Arc<TextLayout>, Point) {
        let style = Self::style(&cx.styles());
        let layout = self.display_layout(cx);
        let origin = self.text_origin(cx.rect(), &layout, &style);
        let point = Point::new(position.x - origin.x, position.y - origin.y);
        (layout, point)
    }

    fn pointer_down(&mut self, cx: &mut EventCx<'_>, position: Point, clicks: u8) {
        self.pressing = true;
        // The composition belongs to the old caret. The input method still holds its text
        // and shows it again at the new one if the user goes on composing.
        if self.editor.is_composing() {
            self.editor.set_composition("", None);
        }
        let (layout, point) = self.layout_point(cx, position);
        match clicks {
            1 => {
                self.editor.click(&layout, point, cx.modifiers().shift);
                self.drag = Some(DragBy::Character);
            }
            2 => {
                self.editor.select_word_at(&layout, point);
                let range = self.editor.selection();
                self.drag = Some(DragBy::Word {
                    start: range.start,
                    end: range.end,
                });
            }
            _ => {
                self.editor.select_all();
                self.drag = None;
            }
        }
        self.refresh(cx);
    }

    fn pointer_drag(&mut self, cx: &mut EventCx<'_>, position: Point) {
        let Some(drag) = self.drag else {
            return;
        };
        let (layout, point) = self.layout_point(cx, position);
        let index = layout.index_at(point);
        match drag {
            DragBy::Character => self.editor.select(self.editor.anchor(), index),
            DragBy::Word { start, end } => {
                // Extend by whole words, keeping the first word selected.
                let mut word = self.editor.clone();
                word.select_word_at(&layout, point);
                let w = word.selection();
                if index < start {
                    self.editor.select(end, w.start.min(index));
                } else {
                    self.editor.select(start, w.end.max(end));
                }
            }
        }
        self.refresh(cx);
    }

    fn key(&mut self, cx: &mut EventCx<'_>, k: &KeyEvent) -> Propagation {
        // While composing, keys belong to the input method.
        if self.editor.is_composing() {
            return Propagation::Stop;
        }
        let m = k.modifiers;
        let (action, word) = shortcut_modifiers(m);
        let shift = m.shift;
        let layout = self.display_layout(cx);
        let edited_before = self.editor.text().to_owned();
        let caret_before = (self.editor.anchor(), self.editor.focus());
        let handled = match &k.key {
            Key::Named(named) => match named {
                NamedKey::ArrowLeft | NamedKey::ArrowRight => {
                    let left = *named == NamedKey::ArrowLeft;
                    let movement = match (left, word, action && cfg!(target_os = "macos")) {
                        (true, _, true) => Movement::LineStart,
                        (false, _, true) => Movement::LineEnd,
                        (true, true, _) => Movement::WordLeft,
                        (false, true, _) => Movement::WordRight,
                        (true, false, _) => Movement::Left,
                        (false, false, _) => Movement::Right,
                    };
                    self.editor.move_caret(&layout, movement, shift);
                    true
                }
                NamedKey::Home | NamedKey::End => {
                    let movement = if *named == NamedKey::Home {
                        Movement::LineStart
                    } else {
                        Movement::LineEnd
                    };
                    self.editor.move_caret(&layout, movement, shift);
                    true
                }
                NamedKey::Backspace => {
                    if word {
                        self.editor.delete_word_backward(&layout);
                    } else {
                        self.editor.backspace(&layout);
                    }
                    true
                }
                NamedKey::Delete => {
                    if word {
                        self.editor.delete_word_forward(&layout);
                    } else {
                        self.editor.delete(&layout);
                    }
                    true
                }
                NamedKey::Enter => {
                    if let Some(submit) = &mut self.on_submit {
                        submit(self.editor.text());
                        true
                    } else {
                        false
                    }
                }
                NamedKey::Space if !action => {
                    self.editor.insert(" ");
                    true
                }
                _ => false,
            },
            Key::Character(c) if action => match c.to_lowercase().as_str() {
                "a" => {
                    self.editor.select_all();
                    true
                }
                "c" | "x" => {
                    let selected = self.editor.selected_text().to_owned();
                    if !selected.is_empty() {
                        cx.set_clipboard_text(&selected);
                        if c.eq_ignore_ascii_case("x") {
                            self.editor.insert("");
                        }
                    }
                    true
                }
                "v" => {
                    if let Some(text) = cx.clipboard_text() {
                        self.editor.insert(&text);
                    }
                    true
                }
                "z" if shift => {
                    self.editor.redo();
                    true
                }
                "z" => {
                    self.editor.undo();
                    true
                }
                "y" if !cfg!(target_os = "macos") => {
                    self.editor.redo();
                    true
                }
                _ => false,
            },
            _ => false,
        };
        let handled = handled || self.type_text(k);
        if !handled {
            return Propagation::Continue;
        }
        if self.editor.text() != edited_before
            || (self.editor.anchor(), self.editor.focus()) != caret_before
        {
            self.push();
        }
        self.refresh(cx);
        Propagation::Stop
    }

    /// Inserts the text a key produces, unless a shortcut modifier is held.
    fn type_text(&mut self, k: &KeyEvent) -> bool {
        let (action, _) = shortcut_modifiers(k.modifiers);
        if action {
            return false;
        }
        match &k.text {
            Some(text) if !text.is_empty() && !text.chars().any(char::is_control) => {
                self.editor.insert(text);
                true
            }
            _ => false,
        }
    }

    fn ime(&mut self, cx: &mut EventCx<'_>, ime: &ImeEvent) {
        match ime {
            ImeEvent::Preedit { text, cursor } => {
                self.editor
                    .set_composition(text, cursor.map(|(_, end)| end));
                // Composing over a selection deletes it.
                self.push();
            }
            ImeEvent::Commit(text) => {
                self.editor.commit_composition(text);
                self.push();
            }
            ImeEvent::Disabled => self.editor.set_composition("", None),
            ImeEvent::Enabled => return,
        }
        self.refresh(cx);
    }
}

/// The action modifier (clipboard, undo, select all) and the word modifier (move and
/// delete by word), as the platform has them. Control with Alt is not a shortcut: it is
/// how Windows reports AltGr, which types characters.
fn shortcut_modifiers(m: Modifiers) -> (bool, bool) {
    if cfg!(target_os = "macos") {
        (m.logo, m.alt)
    } else {
        let ctrl = m.ctrl && !m.alt;
        (ctrl, ctrl)
    }
}

/// How many times the caret blinks before it stops and stays shown.
fn blink_count(motion: astra_style::Motion) -> u32 {
    let ms = motion.caret_blink.as_millis().max(1);
    u32::try_from(motion.caret_blink_timeout.as_millis() / ms).unwrap_or(u32::MAX)
}

impl Widget for TextField {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let style = Self::style(&cx.styles());
        // Room for about twenty characters.
        let sample = cx
            .fonts()
            .layout("0000000000", &style.text, Default::default());
        let preferred = 2.0 * sample.size().width + 2.0 * style.text_inset;
        SizeHint::new(
            Extent::expanding(style.height * 2.0, preferred.ceil()),
            Extent::fixed(style.height),
        )
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let value = self.text.get();
        self.pull(&value);
        let disabled = self.disabled.get();
        let focused = cx.has_focus();
        // Taking text, it shows its focus after a click too.
        let state = Interaction {
            focused: !disabled && focused,
            ..interaction(cx, disabled, false)
        };
        let styles = cx.styles();
        let style = TextFieldStyle::resolve(&styles, state);
        let amounts = self.tweens.update(cx, &styles, state);
        let frame = blended_frame(
            |s| TextFieldStyle::resolve(&styles, s).frame,
            state,
            amounts,
        );
        let rect = cx.rect();
        paint_frame(cx.list(), rect, &frame);

        let text = self.editor.display_text().into_owned();
        let layout = self.layout.get(cx.fonts(), &text, &style.text);
        self.scroll_to_caret(rect, &layout, &style);
        let origin = self.text_origin(rect, &layout, &style);
        let clip = Rect::new(
            rect.min.x + style.text_inset - style.caret_width,
            rect.min.y,
            rect.max.x - style.text_inset + style.caret_width,
            rect.max.y,
        );
        cx.list().push_clip(clip);

        if text.is_empty() {
            if let Some(placeholder) = &self.placeholder {
                let hint = placeholder.get();
                let hint = self.placeholder_cache.get(cx.fonts(), &hint, &style.text);
                let top = ((rect.height() - hint.size().height) / 2.0).floor();
                let at = Point::new(rect.min.x + style.text_inset, rect.min.y + top);
                cx.list().text(at, &hint, style.placeholder_color);
            }
        } else {
            let selection: Vec<Rect> = layout
                .selection_rects(self.editor.display_selection())
                .into_iter()
                .map(|r| r.translate(astra_core::Vec2::new(origin.x, origin.y)))
                .collect();
            for r in &selection {
                cx.list().fill_rect(*r, style.selection);
            }
            cx.list().text(origin, &layout, style.text_color);
            if style.selected_text_color != style.text_color {
                for r in &selection {
                    cx.list().push_clip(*r);
                    cx.list().text(origin, &layout, style.selected_text_color);
                    cx.list().pop_clip();
                }
            }
            if let Some(range) = self.editor.composition_range() {
                let y = (origin.y + layout.first_baseline()).round() + 1.0;
                for r in layout.selection_rects(range) {
                    let r = r.translate(astra_core::Vec2::new(origin.x, origin.y));
                    cx.list().fill_rect(
                        Rect::new(r.min.x, y, r.max.x, y + 1.0),
                        style.composition_underline,
                    );
                }
            }
        }

        if focused && !disabled && self.caret_on {
            let caret = layout
                .caret_rect(self.editor.display_caret(), style.caret_width)
                .translate(astra_core::Vec2::new(origin.x, origin.y));
            let x = caret.min.x.round();
            cx.list().fill_rect(
                Rect::new(x, caret.min.y, x + style.caret_width, caret.max.y),
                style.caret,
            );
        }
        cx.list().pop_clip();
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        let value = self.text.get_untracked();
        self.pull(&value);
        if self.disabled.get_untracked() {
            if matches!(event, Event::FocusIn) {
                cx.release_focus();
            }
            return Propagation::Continue;
        }
        match event {
            Event::PointerMove { position } => {
                cx.set_cursor(CursorIcon::Text);
                if cx.is_pressed() {
                    self.pointer_drag(cx, *position);
                }
                Propagation::Continue
            }
            Event::PointerDown {
                button: PointerButton::Primary,
                position,
                clicks,
            } => {
                self.pointer_down(cx, *position, *clicks);
                Propagation::Stop
            }
            Event::PointerUp {
                button: PointerButton::Primary,
                ..
            } => {
                self.drag = None;
                self.pressing = false;
                Propagation::Stop
            }
            Event::FocusIn => {
                // Tabbing into a field selects its text, so typing replaces it.
                if !self.pressing {
                    self.editor.select_all();
                }
                self.refresh(cx);
                Propagation::Continue
            }
            Event::FocusOut => {
                self.pressing = false;
                self.drag = None;
                self.editor.finish_composition();
                self.push();
                self.stop_blink(cx);
                cx.request_paint();
                Propagation::Continue
            }
            Event::Timer(id) if Some(*id) == self.blink => {
                self.caret_on = !self.caret_on;
                self.blinks_left = self.blinks_left.saturating_sub(1);
                let motion = cx.styles().theme.motion;
                // Stop on shown once the blinks run out, so an idle field costs nothing.
                self.blink = (self.blinks_left > 0 || !self.caret_on)
                    .then(|| cx.start_timer(motion.caret_blink));
                cx.request_paint();
                Propagation::Stop
            }
            Event::Key(k) if k.pressed => self.key(cx, k),
            Event::Ime(ime) => {
                self.ime(cx, ime);
                Propagation::Stop
            }
            _ => Propagation::Continue,
        }
    }

    fn accepts_focus(&self) -> bool {
        !self.disabled.get_untracked()
    }

    fn role(&self) -> Role {
        Role::TextInput
    }

    fn label(&self) -> Option<String> {
        self.placeholder.as_ref().map(Prop::get_untracked)
    }

    fn value(&self) -> Option<String> {
        Some(self.editor.text().to_owned())
    }
}
