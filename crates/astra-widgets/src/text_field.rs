//! Shared single-line and multiline text input.

use std::{cell::Cell, ops::Range, path::PathBuf, rc::Rc, sync::Arc};
use unicode_segmentation::UnicodeSegmentation;

use astra_core::{
    CursorIcon, FontWeight, ImeEvent, Key, Modifiers, NamedKey, Point, PointerButton, Rect,
};
use astra_layout::{Extent, SizeHint};
use astra_reactive::Signal;
use astra_style::{Interaction, LabelStyle, Styles, TextFieldStyle, TextRole};
use astra_text::{Movement, TextEditor, TextLayout};
use astra_ui::{
    AccessState, Event, EventCx, KeyEvent, MeasureCx, PaintCx, Propagation, Role, TimerId, Widget,
};

use crate::common::{Prop, StateTweens, TextCache, blended_frame, interaction, paint_frame};

type Submit = Box<dyn FnMut(&str)>;

// Keep native paths intact when a field only displays or selects text.
// Only an actual text edit replaces the application's path with Unicode input.
#[derive(Clone, Copy)]
enum TextSource {
    String(Signal<String>),
    Path(Signal<PathBuf>),
}
impl TextSource {
    fn get(self) -> String {
        match self {
            Self::String(s) => s.get(),
            Self::Path(p) => p.with(|path| path.to_string_lossy().into_owned()),
        }
    }
    fn get_untracked(self) -> String {
        match self {
            Self::String(s) => s.get_untracked(),
            Self::Path(p) => p.get_untracked().to_string_lossy().into_owned(),
        }
    }
    fn publish(self, text: &str) {
        match self {
            Self::String(s) if s.with(|v| v != text) => s.set(text.to_owned()),
            Self::Path(p) if p.with(|v| v.to_string_lossy() != text) => p.set(PathBuf::from(text)),
            _ => {}
        }
    }
}

/// What a drag selects by: characters after a single click, words after a double click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DragBy {
    Character,
    Word { start: usize, end: usize },
}

/// Editable single-line text.
pub type TextField = TextInput<false>;

/// A wrapping, vertically scrollable editor. Enter inserts a line break unless
/// a submit action is set, in which case Shift+Enter inserts a line break.
pub type TextArea = TextInput<true>;

/// Text input bound to `text`.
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
pub struct TextInput<const MULTI: bool> {
    // Source byte boundaries for each displayed bullet, including the end.
    mask: Option<Vec<usize>>,
    // The popup returns its command when focus comes back to the editor.
    menu: Option<Rc<Cell<Option<usize>>>>,
    autofocus: bool,
    menu_filter: bool,
    numeric_label: Option<Prop<String>>,
    manual_scroll: bool,
    framed: bool,
    leading: Option<crate::Icon>,
    text_role: TextRole,
    text_weight: Option<FontWeight>,
    text: TextSource,
    placeholder: Option<Prop<String>>,
    name: Option<Prop<String>>,
    placeholder_weight: Option<FontWeight>,
    disabled: Prop<bool>,
    loading: Prop<bool>,
    on_submit: Option<Submit>,
    require_modifier: Prop<bool>,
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

impl<const MULTI: bool> std::fmt::Debug for TextInput<MULTI> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut debug = f.debug_struct("TextField");
        if self.mask.is_none() {
            debug.field("editor", &self.editor);
        } else {
            debug.field("password", &true);
        }
        debug.field("scroll", &self.scroll).finish_non_exhaustive()
    }
}

const BULLET: &str = "•";
impl TextInput<false> {
    // Keep the caption and right-aligned number in place during inspector editing.
    pub(crate) fn numeric(mut self, label: Prop<String>) -> Self {
        self.numeric_label = Some(label);
        self
    }
    pub(crate) fn path(value: Signal<PathBuf>) -> Self {
        Self::from_source(TextSource::Path(value))
    }

    pub(crate) fn menu_open(&self) -> bool {
        self.menu.is_some()
    }
    pub(crate) fn composing(&self) -> bool {
        self.editor.is_composing()
    }
    /// Mask each grapheme, including composition, and omit the value from inspection
    /// and clipboard exports. The bound signal and submit handler still get plain text.
    #[must_use]
    pub fn password(mut self) -> Self {
        self.mask = Some(vec![0]);
        self
    }
}

impl<const MULTI: bool> TextInput<MULTI> {
    /// A field editing `text`. Setting the signal from elsewhere replaces what the field
    /// shows, and its undo history.
    pub fn new(text: Signal<String>) -> Self {
        Self::from_source(TextSource::String(text))
    }

    fn from_source(text: TextSource) -> Self {
        Self {
            menu: None,
            mask: None,
            autofocus: false,
            menu_filter: false,
            numeric_label: None,
            manual_scroll: false,
            framed: true,
            leading: None,
            text_role: TextRole::Body,
            text_weight: None,
            editor: if MULTI {
                TextEditor::multiline(text.get_untracked())
            } else {
                TextEditor::new(text.get_untracked())
            },
            text,
            placeholder: None,
            name: None,
            placeholder_weight: None,
            disabled: Prop::Fixed(false),
            loading: false.into(),
            on_submit: None,
            require_modifier: false.into(),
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

    // Let the dropdown own navigation keys when there is no text to edit.
    pub(crate) fn menu_filter(mut self) -> Self {
        self.menu_filter = true;
        self
    }

    /// Focus the field when it enters the tree, for example in a search palette.
    #[must_use]
    pub fn autofocus(mut self) -> Self {
        self.autofocus = true;
        self
    }

    /// Use the theme font for this role for both the hint and the editable text.
    #[must_use]
    pub fn text_role(mut self, role: TextRole) -> Self {
        self.text_role = role;
        self
    }

    /// Override the role's weight for editing and for the hint unless it has its own weight.
    #[must_use]
    pub fn text_weight(mut self, weight: FontWeight) -> Self {
        self.text_weight = Some(weight);
        self
    }

    /// An icon before the text, such as a magnifying glass.
    #[must_use]
    pub fn leading_icon(mut self, icon: crate::Icon) -> Self {
        self.leading = Some(icon);
        self
    }
    /// Omit the background and border when embedding in a larger input surface.
    #[must_use]
    pub fn frameless(mut self) -> Self {
        self.framed = false;
        self
    }

    /// A hint shown in the field while it is empty.
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<Prop<String>>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// Override the hint's weight. By default it follows the editable text.
    #[must_use]
    pub fn placeholder_weight(mut self, weight: FontWeight) -> Self {
        self.placeholder_weight = Some(weight);
        self
    }

    /// Show a spinner and block interaction while work is in progress.
    /// An explicitly disabled control stays disabled after loading ends.
    #[must_use]
    pub fn loading(mut self, loading: impl Into<Prop<bool>>) -> Self {
        self.loading = loading.into();
        self
    }

    /// Names the field for assistive technology where no label of its own is shown.
    #[must_use]
    pub fn named(mut self, name: impl Into<Prop<String>>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Disables the field while `disabled` is true.
    #[must_use]
    pub fn disabled(mut self, disabled: impl Into<Prop<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }

    /// Require Command+Enter on macOS or Control+Enter elsewhere to submit
    /// multiline text. Enter alone inserts a newline when this is enabled.
    #[must_use]
    pub fn submit_with_modifier(mut self, enabled: impl Into<Prop<bool>>) -> Self {
        self.require_modifier = enabled.into();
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
            self.manual_scroll = false;
        }
    }

    /// Writes the editor's text to the signal if an edit changed it.
    fn push(&mut self) {
        self.text.publish(self.editor.text());
    }

    fn style(&self, styles: &Styles, state: Interaction) -> TextFieldStyle {
        let mut style = TextFieldStyle::resolve(styles, state);
        if self.text_role != TextRole::Body {
            style.text = LabelStyle::resolve(styles, self.text_role, state).text;
        }
        if let Some(weight) = self.text_weight {
            style.text.weight = weight;
        }
        style
    }

    fn display_text(&mut self) -> String {
        let raw = self.editor.display_text();
        let Some(map) = &mut self.mask else {
            return raw.into_owned();
        };
        map.clear();
        map.extend(raw.grapheme_indices(true).map(|(i, _)| i));
        map.push(raw.len());
        BULLET.repeat(map.len() - 1)
    }

    fn source_index(&self, index: usize) -> usize {
        self.mask
            .as_ref()
            .map_or(index, |m| m[(index / BULLET.len()).min(m.len() - 1)])
    }

    fn display_index(&self, index: usize) -> usize {
        self.mask
            .as_ref()
            .map_or(index, |m| m.partition_point(|&i| i < index) * BULLET.len())
    }

    fn display_range(&self, range: Range<usize>) -> Range<usize> {
        self.display_index(range.start)..self.display_index(range.end)
    }

    fn caret(&self, layout: &TextLayout, width: f32) -> Rect {
        if self.mask.is_some() {
            layout.caret_rect(self.display_index(self.editor.display_caret()), width)
        } else {
            self.editor.caret_rect(layout, width)
        }
    }

    // The layout only knows bullet offsets. Edit at source grapheme boundaries
    // and treat the whole password as a single word.
    fn masked_key(&mut self, key: NamedKey, word: bool, action: bool, shift: bool) -> bool {
        let Some(map) = &self.mask else { return false };
        let backwards = match key {
            NamedKey::ArrowLeft | NamedKey::Home | NamedKey::Backspace => true,
            NamedKey::ArrowRight | NamedKey::End | NamedKey::Delete => false,
            _ => return false,
        };
        let delete = matches!(key, NamedKey::Backspace | NamedKey::Delete);
        let edge = matches!(key, NamedKey::Home | NamedKey::End)
            || word
            || (!delete && action && cfg!(target_os = "macos"));
        let selection = self.editor.selection();
        let focus = self.editor.focus();
        let end = map.len() - 1;
        let target = if edge {
            if backwards { 0 } else { map[end] }
        } else if !shift && !selection.is_empty() {
            if backwards {
                selection.start
            } else {
                selection.end
            }
        } else if backwards {
            map[map.partition_point(|&i| i < focus).saturating_sub(1)]
        } else {
            map[map.partition_point(|&i| i <= focus).min(end)]
        };
        if delete {
            if selection.is_empty() {
                self.editor.select(focus, target);
            }
            if !self.editor.selection().is_empty() {
                self.editor.insert("");
            }
        } else {
            self.editor
                .select(if shift { self.editor.anchor() } else { target }, target);
        }
        true
    }

    fn display_layout(&mut self, cx: &mut EventCx<'_>) -> Arc<TextLayout> {
        let style = self.style(&cx.styles(), Interaction::default());
        let text = self.display_text();
        let width = Self::width(self.room(cx.rect(), &cx.styles()), &style);
        self.layout
            .get_wrapped(cx.fonts(), &text, &style.text, width)
    }

    fn width(rect: Rect, style: &TextFieldStyle) -> Option<f32> {
        MULTI.then(|| {
            (rect.width() - style.text_inset * 2.0 - style.caret_width).max(style.caret_width)
        })
    }

    /// The part of the field that text may take, right of the icon.
    fn room(&self, mut rect: Rect, styles: &astra_style::Styles) -> Rect {
        if self.leading.is_some() {
            let taken = styles.theme.metrics.icon_size + 5.;
            rect.min.x = (rect.min.x + taken).min(rect.max.x);
        }
        rect
    }

    /// Where the text starts in window coordinates: its left edge, scrolled, and its top.
    fn text_origin(&self, rect: Rect, layout: &TextLayout, style: &TextFieldStyle) -> Point {
        if MULTI {
            return Point::new(
                rect.min.x + style.text_inset,
                rect.min.y + style.text_inset / 2. - self.scroll,
            );
        }
        let top = ((rect.height() - layout.size().height) / 2.0).floor();
        let left = rect.min.x + style.text_inset;
        let x = if self.numeric_label.is_some() {
            (rect.max.x - style.text_inset - layout.size().width).max(left)
        } else {
            left
        };
        Point::new(x - self.scroll, rect.min.y + top)
    }

    /// Scrolls so the caret is in view and no space is wasted past the text's end.
    fn scroll_to_caret(&mut self, rect: Rect, layout: &TextLayout, style: &TextFieldStyle) {
        if MULTI {
            let visible = (rect.height() - style.text_inset).max(0.0);
            if !self.manual_scroll {
                let caret = self.caret(layout, 0.0);
                self.scroll = self.scroll.max(caret.max.y - visible).min(caret.min.y);
            }
            self.scroll = self
                .scroll
                .clamp(0.0, (layout.size().height - visible).max(0.0));
            return;
        }
        let visible = (rect.width() - 2.0 * style.text_inset - style.caret_width).max(0.0);
        let caret = self.caret(layout, 0.0).min.x;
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
        let style = self.style(&styles, Interaction::default());
        let layout = self.display_layout(cx);
        let rect = self.room(cx.rect(), &cx.styles());
        self.manual_scroll = false;
        self.scroll_to_caret(rect, &layout, &style);
        if cx.has_focus() {
            let origin = self.text_origin(rect, &layout, &style);
            let caret = self
                .caret(&layout, style.caret_width)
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
        let style = self.style(&cx.styles(), Interaction::default());
        let layout = self.display_layout(cx);
        let origin = self.text_origin(self.room(cx.rect(), &cx.styles()), &layout, &style);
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
                if self.mask.is_some() {
                    let index = self.source_index(layout.index_at(point));
                    self.editor.select(
                        if cx.modifiers().shift {
                            self.editor.anchor()
                        } else {
                            index
                        },
                        index,
                    );
                } else {
                    self.editor.click(&layout, point, cx.modifiers().shift);
                }
                self.drag = Some(DragBy::Character);
            }
            2 if self.mask.is_none() => {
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
        let index = self.source_index(layout.index_at(point));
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

    fn open_menu(&mut self, cx: &mut EventCx<'_>, anchor: Rect) {
        let action = Rc::new(Cell::new(None));
        self.menu = Some(action.clone());
        let start = if self.mask.is_some() { 2 } else { 0 };
        let commands = ["Cut", "Copy", "Paste", "Select all", "Undo", "Redo"];
        crate::Menu::new(
            "Edit",
            commands[start..]
                .iter()
                .map(|s| s.to_string())
                .collect::<Vec<_>>(),
            move |i| action.set(Some(start + i)),
        )
        .open(cx, anchor);
    }

    fn copy(&mut self, cx: &mut EventCx<'_>, cut: bool) {
        if self.mask.is_some() {
            return;
        }
        let text = self.editor.selected_text();
        if !text.is_empty() {
            cx.set_clipboard_text(text);
            if cut {
                self.editor.insert("");
            }
        }
    }

    fn key(&mut self, cx: &mut EventCx<'_>, k: &KeyEvent) -> Propagation {
        // While composing, keys belong to the input method.
        if self.editor.is_composing() {
            return Propagation::Stop;
        }
        if self.menu_filter
            && self.editor.text().is_empty()
            && matches!(
                k.key,
                Key::Named(
                    NamedKey::ArrowLeft
                        | NamedKey::ArrowRight
                        | NamedKey::Home
                        | NamedKey::End
                        | NamedKey::Backspace
                )
            )
        {
            return Propagation::Continue;
        }
        let m = k.modifiers;
        let (action, word) = shortcut_modifiers(m);
        let shift = m.shift;
        let layout = self.display_layout(cx);
        let edited_before = self.editor.text().to_owned();
        let caret_before = (self.editor.anchor(), self.editor.focus());
        let handled = match &k.key {
            Key::Named(named) if self.masked_key(*named, word, action, shift) => true,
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
                NamedKey::ArrowUp | NamedKey::ArrowDown if MULTI => {
                    self.editor.move_caret(
                        &layout,
                        if *named == NamedKey::ArrowUp {
                            Movement::Up
                        } else {
                            Movement::Down
                        },
                        shift,
                    );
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
                    if MULTI
                        && (shift
                            || self.on_submit.is_none()
                            || (self.require_modifier.get_untracked() && !action))
                    {
                        self.editor.insert("\n");
                        true
                    } else if let Some(submit) = &mut self.on_submit {
                        submit(self.editor.text());
                        self.pull(&self.text.get_untracked());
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
                    self.copy(cx, c.eq_ignore_ascii_case("x"));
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

impl<const MULTI: bool> Widget for TextInput<MULTI> {
    fn mounted(&mut self, cx: &mut EventCx<'_>) {
        if self.autofocus && self.accepts_focus() {
            cx.request_focus()
        }
    }
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let style = self.style(&cx.styles(), Interaction::default());
        // Room for about twenty characters.
        let sample = cx
            .fonts()
            .layout("0000000000", &style.text, Default::default());
        let preferred = 2.0 * sample.size().width + 2.0 * style.text_inset;
        SizeHint::new(
            Extent::expanding(style.height * 2.0, preferred.ceil()),
            if MULTI {
                Extent::expanding(style.height, style.height * 3.0)
            } else {
                Extent::fixed(style.height)
            },
        )
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let value = self.text.get();
        self.pull(&value);
        let disabled = self.disabled.get();
        let loading = self.loading.get() && !disabled;
        let focused = cx.has_focus();
        if focused && (disabled || loading) {
            cx.request_animation();
        }
        // Taking text, it shows its focus after a click too.
        let mut state = interaction(cx, disabled, false);
        state.focused = !disabled && !loading && focused;
        if loading {
            state.hovered = false;
            state.pressed = false;
        }
        let styles = cx.styles();
        let style = self.style(&styles, state);
        let amounts = self.tweens.update(cx, &styles, state);
        let frame = blended_frame(
            |s| TextFieldStyle::resolve(&styles, s).frame,
            state,
            amounts,
        );
        let mut rect = cx.rect();
        if self.framed {
            paint_frame(cx.list(), rect, &frame);
        }
        if let Some(icon) = self.leading {
            let size = styles.theme.metrics.icon_size;
            let at = Rect::from_xywh(
                rect.x() + style.text_inset - 2.,
                rect.center().y - size / 2.,
                size,
                size,
            );
            icon.paint(cx.list(), at, style.placeholder_color);
        }
        rect = self.room(rect, &styles);
        if loading {
            let spin = astra_style::SpinnerStyle::resolve(&styles);
            let area = Rect::from_xywh(
                rect.max.x - style.text_inset - spin.diameter,
                rect.y(),
                spin.diameter,
                rect.height(),
            )
            .intersect(rect);
            crate::spinner::paint(cx, area, spin, spin.color);
            rect.max.x = (rect.max.x - spin.diameter - spin.gap).max(rect.x());
        }

        let text = self.display_text();
        let width = Self::width(rect, &style);
        let layout = self
            .layout
            .get_wrapped(cx.fonts(), &text, &style.text, width);
        self.scroll_to_caret(rect, &layout, &style);
        let origin = self.text_origin(rect, &layout, &style);
        let clip = Rect::new(
            rect.min.x + style.text_inset - style.caret_width,
            rect.min.y,
            rect.max.x - style.text_inset + style.caret_width,
            rect.max.y,
        );
        cx.list().push_clip(clip);
        if let Some(label) = &self.numeric_label {
            let row = astra_style::NumberFieldStyle::resolve(&styles, state).row;
            let left = rect.x() + row.label_inset;
            let caption = self.placeholder_cache.get_elided(
                cx.fonts(),
                &label.get(),
                &row.text,
                (origin.x - left - row.label_inset).max(0.),
            );
            cx.list().text(
                crate::common::text_origin(rect, &caption, left),
                &caption,
                row.label_color,
            );
        }

        if text.is_empty() {
            if let Some(placeholder) = &self.placeholder {
                let hint = placeholder.get();
                let mut hint_style = style.text;
                if let Some(weight) = self.placeholder_weight {
                    hint_style.weight = weight;
                }
                let hint =
                    self.placeholder_cache
                        .get_wrapped(cx.fonts(), &hint, &hint_style, width);
                let top = ((rect.height() - hint.size().height) / 2.0).floor();
                let at = if MULTI {
                    origin
                } else {
                    Point::new(rect.min.x + style.text_inset, rect.min.y + top)
                };
                cx.list().text(at, &hint, style.placeholder_color);
            }
        } else if disabled || loading {
            cx.list().text(origin, &layout, style.text_color);
        } else {
            let selection: Vec<Rect> = layout
                .selection_rects(self.display_range(self.editor.display_selection()))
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
                for r in layout.selection_rects(self.display_range(range)) {
                    let r = r.translate(astra_core::Vec2::new(origin.x, origin.y));
                    let y = (r.min.y + layout.first_baseline()).round() + style.caret_width;
                    cx.list().fill_rect(
                        Rect::new(r.min.x, y, r.max.x, y + style.caret_width),
                        style.composition_underline,
                    );
                }
            }
        }

        if focused && !disabled && !loading && self.caret_on {
            let caret = self
                .caret(&layout, style.caret_width)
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
        if !self.accepts_focus() {
            if cx.has_focus() {
                cx.release_focus();
            }
            self.stop_blink(cx);
            self.drag = None;
            self.pressing = false;
            self.menu = None;
            self.editor.set_composition("", None);
            return Propagation::Continue;
        }
        match event {
            Event::Scroll { delta, .. } if MULTI => {
                let layout = self.display_layout(cx);
                let style = self.style(&cx.styles(), Interaction::default());
                let before = self.scroll;
                self.manual_scroll = true;
                self.scroll -= match delta {
                    astra_core::ScrollDelta::Lines { y, .. } => y * style.height,
                    astra_core::ScrollDelta::Pixels { y, .. } => *y,
                };
                self.scroll_to_caret(self.room(cx.rect(), &cx.styles()), &layout, &style);
                if before == self.scroll {
                    return Propagation::Continue;
                }
                cx.request_paint();
                Propagation::Stop
            }
            Event::PointerDown {
                button: PointerButton::Secondary,
                position,
                ..
            } => {
                self.open_menu(cx, Rect::from_xywh(position.x, position.y, 0., 0.));
                Propagation::Stop
            }
            Event::Key(k)
                if k.pressed
                    && (k.key.is(NamedKey::ContextMenu)
                        || k.key.is(NamedKey::F10) && k.modifiers.shift) =>
            {
                self.open_menu(cx, cx.rect());
                Propagation::Stop
            }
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
                if let Some(command) = self.menu.take() {
                    match command.get() {
                        Some(0) => self.copy(cx, true),
                        Some(1) => self.copy(cx, false),
                        Some(2) => {
                            if let Some(text) = cx.clipboard_text() {
                                self.editor.insert(&text);
                            }
                        }
                        Some(3) => self.editor.select_all(),
                        Some(4) => {
                            self.editor.undo();
                        }
                        Some(5) => {
                            self.editor.redo();
                        }
                        _ => {}
                    }
                    self.push();
                } else if !self.pressing {
                    // Tabbing into a field selects its text, so typing replaces it.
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
            Event::SetValue(text) => {
                self.editor.select_all();
                self.editor.insert(text);
                self.push();
                self.refresh(cx);
                Propagation::Stop
            }
            Event::Ime(ime) => {
                self.ime(cx, ime);
                Propagation::Stop
            }
            _ => Propagation::Continue,
        }
    }

    fn accepts_focus(&self) -> bool {
        !self.disabled.get_untracked() && !self.loading.get_untracked()
    }

    fn role(&self) -> Role {
        match (self.mask.is_some(), MULTI) {
            (true, _) => Role::PasswordInput,
            (false, true) => Role::TextArea,
            (false, false) => Role::TextInput,
        }
    }

    fn access_state(&self) -> AccessState {
        AccessState {
            disabled: self.disabled.get_untracked(),
            busy: self.loading.get_untracked(),
            ..AccessState::default()
        }
    }

    fn label(&self) -> Option<String> {
        let name = self.name.as_ref().or(self.placeholder.as_ref());
        name.map(Prop::get_untracked)
    }

    fn value(&self) -> Option<String> {
        self.mask.is_none().then(|| self.editor.text().to_owned())
    }
}
