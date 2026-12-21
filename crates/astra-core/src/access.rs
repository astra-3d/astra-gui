//! The interface as assistive technology sees it, as plain data. The UI core produces an
//! [`AccessTree`]; the platform layer translates it for the operating system and sends
//! back [`AccessRequest`]s.

use crate::Rect;

/// What a widget is, for assistive technology and tests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
#[allow(missing_docs)]
pub enum Role {
    #[default]
    Generic,
    Group,
    Label,
    Button,
    CheckBox,
    Switch,
    RadioButton,
    Slider,
    SpinBox,
    ComboBox,
    TextInput,
    /// A text input of several lines.
    TextArea,
    /// A text input that hides what is typed.
    PasswordInput,
    MenuBar,
    Menu,
    MenuItem,
    TabList,
    Tab,
    List,
    ListItem,
    Image,
    Canvas,
    Splitter,
    ScrollArea,
    ScrollBar,
    Dialog,
    ToolTip,
    ProgressBar,
    /// A short message that appears by itself and should be read out.
    Status,
}

/// A number a widget edits or shows, and its bounds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AccessRange {
    /// The value now.
    pub value: f64,
    /// The least value.
    pub min: f64,
    /// The greatest value.
    pub max: f64,
    /// The usual change per step; zero if there is none.
    pub step: f64,
}

/// The parts of a widget's condition that assistive technology reports. `None` means the
/// notion does not apply.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AccessState {
    /// Shown but not available.
    pub disabled: bool,
    /// Working; the result will appear later.
    pub busy: bool,
    /// On or off.
    pub toggled: Option<bool>,
    /// Chosen among its siblings.
    pub selected: Option<bool>,
    /// Whether what it opens is open.
    pub expanded: Option<bool>,
    /// The number behind the value.
    pub range: Option<AccessRange>,
}

/// Part of a widget that it draws itself but that is a thing of its own to the user, such
/// as a row of a menu.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AccessItem {
    /// What it is.
    pub role: Role,
    /// Its name.
    pub label: String,
    /// More about it, if any.
    pub value: Option<String>,
    /// Its condition.
    pub state: AccessState,
    /// Where it is, in window coordinates.
    pub rect: Rect,
    /// Whether the keyboard acts on it while its widget has focus.
    pub active: bool,
}

/// One entry of an [`AccessTree`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AccessNode {
    /// Identifies the entry between trees.
    pub id: u64,
    /// What it is.
    pub role: Role,
    /// Its name, if any.
    pub label: Option<String>,
    /// Its value as text, if any.
    pub value: Option<String>,
    /// Its condition.
    pub state: AccessState,
    /// Where it is, in logical pixels.
    pub rect: Rect,
    /// Whether it hides the parts of its children that lie outside it.
    pub clips: bool,
    /// Whether it can take keyboard focus.
    pub focusable: bool,
    /// The child the keyboard acts on while this has focus.
    pub active_child: Option<u64>,
    /// Its children, in reading order.
    pub children: Vec<u64>,
}

/// The whole interface at one moment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AccessTree {
    /// Every entry; each child is listed once.
    pub nodes: Vec<AccessNode>,
    /// The entries at the top: the interface, then what is open above it.
    pub roots: Vec<u64>,
    /// The entry with keyboard focus.
    pub focus: Option<u64>,
}

/// What assistive technology asks a widget to do.
#[derive(Clone, Debug, PartialEq)]
pub enum AccessAction {
    /// As if clicked.
    Press,
    /// Take keyboard focus.
    Focus,
    /// One step up.
    Increment,
    /// One step down.
    Decrement,
    /// Take this value, written as the user would type it.
    SetValue(String),
    /// Come into view.
    ScrollIntoView,
}

/// An [`AccessAction`] and the entry it is for.
#[derive(Clone, Debug, PartialEq)]
pub struct AccessRequest {
    /// [`AccessNode::id`] of the entry.
    pub target: u64,
    /// What to do.
    pub action: AccessAction,
}
