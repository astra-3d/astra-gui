//! Where copied text goes.

/// A place to copy text to and paste it from. The application runner installs the
/// operating system's clipboard; a [`Ui`](crate::Ui) without one keeps copied text in
/// memory, which is what tests use.
pub trait Clipboard {
    /// The clipboard's text, if it holds text.
    fn text(&mut self) -> Option<String>;
    /// Puts `text` on the clipboard.
    fn set_text(&mut self, text: &str);
}

/// A clipboard that lives in memory, within one [`Ui`](crate::Ui).
#[derive(Clone, Debug, Default)]
pub struct MemoryClipboard(Option<String>);

impl Clipboard for MemoryClipboard {
    fn text(&mut self) -> Option<String> {
        self.0.clone()
    }

    fn set_text(&mut self, text: &str) {
        self.0 = Some(text.to_owned());
    }
}
