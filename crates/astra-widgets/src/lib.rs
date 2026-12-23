//! The standard widget set.
//!
//! # Owns
//!
//! - Controls: label, button, icon button, toggle, checkbox, radio, slider, numeric field,
//!   text field, combo box, progress indicator, colour swatch.
//! - Containers: scroll area, splitter, tabs, collapsible section, panel card, tree and list.
//! - Application chrome: title bar, menu bar and menus, tool rail, status bar, toasts,
//!   dialogs, tooltips.
//! - Inspector editors: parameter slider, linked sliders, range bar, curve, gradient,
//!   point, vector and XY editors, colour picker.
//!
//! # Does not own
//!
//! Styling values, which come from `astra-style`, or the pan/zoom scene and node graph,
//! which are `astra-canvas` and `astra-nodegraph`.
//!
//! # Built so far
//!
//! - Controls: [`Label`], [`Button`], [`IconButton`], [`CheckBox`], [`Toggle`],
//!   [`ComboBox`], [`Slider`] (the reference's parameter slider), [`TextField`].
//! - Inspector controls include [NumberField], [LinkedSliders] and [RangeBar].
//! - Containers: [`Flex`], [`Grid`], [`Form`], [`Panel`], [`Section`], [`ScrollArea`], [`Drawer`].
//! - Application frame: [`TitleBar`], [`NavItem`], [`Tooltip`].
//! - Documents and chat include [TextArea], [RichText], [MarkdownView],
//!   [CodeBlock] and [MessageList].
//! - [Splitter], [Tabs], [MenuBar], [Dropdown], [Menu], [ContextMenu], [ToolRail], [StatusBar],
//!   [Toast], [Spinner], [ProgressBar], [SplashScreen], [Dialog], [SettingsDialog], [SettingsGroup] and [SearchPalette].
//! - [ColorPicker], [ColorPopup], [GradientEditor] with [GRADIENT_PRESETS], and [CurveEditor].
//! - [PropertyPanel] generates controls from [Property] descriptors, including [FilePathField].
//! - [PointEditor], [XYPad], [VectorEditor] and [ArrayEditor].
//! - Drawing: [`Icon`], and [`Painter`] for custom drawing.
//!
//! Every widget takes its look from the theme through `astra-style`; values the
//! application owns are signals.
//!
//! ```
//! use astra_reactive::signal;
//! use astra_text::FontSystem;
//! use astra_ui::Ui;
//! use astra_widgets::{Section, Slider};
//!
//! let erosion = signal(0.5);
//! let panel = Section::new("Erosion").with([Slider::new("Strength", erosion, 0.0..=1.0).into()]);
//! let ui = Ui::new(FontSystem::without_system_fonts(), panel);
//! assert_eq!(ui.semantics()[1].value.as_deref(), Some("0.50"));
//! ```

mod button;
mod check;
mod chrome;
mod combo;
mod common;
mod containers;
mod dialog;
mod document;
mod drawer;
mod dropdown;
mod dynamic;
mod editors;
mod icon;
mod icon_button;
mod label;
mod linked;
mod markup;
mod nav_item;
mod number;
mod painter;
mod property;
mod range_bar;
mod scroll;
mod settings;
mod slider;
mod spinner;
mod splitter;
mod text_field;
mod title_bar;
mod toggle;
mod tooltip;
mod tree;

pub use button::Button;
pub use check::CheckBox;
pub use chrome::{
    ContextMenu, Menu, MenuBar, ProgressBar, SplashScreen, StatusBar, Tabs, Toast, ToolRail,
};
pub use combo::ComboBox;
pub use common::{Prop, TextCache};
pub use containers::{Flex, Form, Grid, Panel, PanelKind, Section};
pub use dialog::{Dialog, SearchPalette};
pub use document::{CodeBlock, MarkdownView, Message, MessageList, RichText};
pub use drawer::{Drawer, Side};
pub use dropdown::{Dropdown, MenuEntry, find_text, mark_found};
pub use dynamic::Dynamic;
pub use editors::{
    ArrayEditor, ColorPicker, ColorPopup, Curve, CurveEditor, GRADIENT_PRESETS, Gradient,
    GradientEditor, GradientPreset, PointEditor, VectorEditor, XYPad,
};
pub use icon::{Icon, Stroke};
pub use icon_button::IconButton;
pub use label::Label;
pub use linked::LinkedSliders;
pub use nav_item::NavItem;
pub use number::NumberField;
pub use painter::Painter;
pub use property::{FilePathField, Property, PropertyPanel, PropertyValue};
pub use range_bar::RangeBar;
pub use scroll::ScrollArea;
pub use settings::{SettingsDialog, SettingsGroup};
pub use slider::Slider;
pub use spinner::Spinner;
pub use splitter::Splitter;
pub use text_field::{TextArea, TextField};
pub use title_bar::TitleBar;
pub use toggle::Toggle;
pub use tooltip::Tooltip;
pub use tree::{TreeItem, TreePath, TreeView};
