//! Portable options for a single path selection.
use std::path::PathBuf;

/// The kind of path to choose. No mode reads or writes the selected file.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum FileDialogMode {
    /// Choose an existing file.
    #[default]
    Open,
    /// Choose a destination for a file.
    Save,
    /// Choose a directory.
    Folder,
}

/// Request passed from an editor to the application's path picker.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FileDialogRequest {
    /// Title or prompt for the native window.
    pub title: String,
    /// The selection mode.
    pub mode: FileDialogMode,
    /// The current path used to initialise the chooser. Empty means no preference.
    pub current: PathBuf,
    /// Named lists of extensions without dots, ignored in folder mode.
    pub filters: Vec<(String, Vec<String>)>,
}
