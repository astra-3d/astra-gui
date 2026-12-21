//! Typed styling. Astra has no CSS, no selectors and no stylesheet parser.
//!
//! # Owns
//!
//! - `Theme`: a small set of anchor colours from which every other tone is derived.
//! - The derived palette (hover, pressed, disabled, separator, status tones).
//! - Metrics (spacing, radii, stroke widths) and typography roles.
//! - One plain style struct per widget, resolved from the theme and the widget's
//!   interaction state by ordinary Rust functions.
//! - The user interface scale: [`UiScale`].
//!
//! ```
//! use astra_style::{ButtonStyle, Interaction, Styles, Theme};
//!
//! let styles = Styles::new(Theme::light());
//! let hovered = Interaction { hovered: true, ..Default::default() };
//! let button = ButtonStyle::resolve(&styles, hovered);
//! assert_eq!(button.frame.background, styles.palette.raised_hover);
//! ```
//!
//! # Does not own
//!
//! Widget behaviour or painting. A style struct says what a widget looks like, not how
//! it is drawn. Widgets must not hard-code a colour or a metric; they read them from here.

mod canvas;
pub use canvas::{CanvasStyle, GraphStyle, GridLines, PortRows, SplitCards};
mod chrome;
mod document;
mod dropdown;
mod editor;
mod editors;
pub use document::DocumentStyle;
pub use dropdown::DropdownStyle;
pub use editor::EditorTones;
pub use editors::EditorStyle;
mod palette;
mod scale;
mod settings;
mod spinner;
mod theme;
mod tree;
mod widgets;

pub use chrome::{IconButtonStyle, NavItemStyle, ShellStyle, TitleBarStyle, WindowButtonStyle};
pub use palette::{Palette, name_color};
pub use scale::{Sanitized, UiScale};
pub use settings::SettingsStyle;
pub use spinner::SpinnerStyle;
pub use theme::{Anchors, Look, Metrics, Motion, Theme, ThemeKind, Typography};
pub use tree::TreeStyle;
pub use widgets::{
    ButtonStyle, CardStyle, CheckStyle, ComboStyle, DropIndicator, FrameStyle, Interaction,
    LabelStyle, NumberFieldStyle, PanelStyle, PopupStyle, RangeBarStyle, ScrollBarStyle,
    SliderStyle, Styles, TextFieldStyle, TextRole, ToggleStyle, TooltipStyle, Underline,
};
