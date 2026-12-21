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
//! [`Label`], [`Button`], [`CheckBox`], [`ComboBox`], [`Slider`] (the reference's parameter slider),
//! the containers [`Flex`], [`Panel`] and [`Section`], and [`Painter`] for custom drawing. Every widget takes its look
//! from the theme through `astra-style`; values the application owns are signals.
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
mod combo;
mod common;
mod containers;
mod label;
mod painter;
mod scroll;
mod slider;
mod text_field;
mod toggle;
mod tooltip;

pub use button::Button;
pub use check::CheckBox;
pub use combo::ComboBox;
pub use common::{Prop, TextCache};
pub use containers::{Flex, Panel, PanelKind, Section};
pub use label::Label;
pub use painter::Painter;
pub use scroll::ScrollArea;
pub use slider::Slider;
pub use text_field::TextField;
pub use toggle::Toggle;
pub use tooltip::Tooltip;
