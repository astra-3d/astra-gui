//! Events delivered to widgets. Positions are logical pixels in window coordinates.

use std::time::Duration;

use astra_core::{ImeEvent, Key, Modifiers, Point, PointerButton, ScrollDelta, Vec2};

/// An event delivered to a widget.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Event {
    /// The pointer moved. Sent to the widget under it, or to the widget holding the
    /// pointer after a press.
    PointerMove {
        /// Pointer position.
        position: Point,
    },
    /// A pointer button was pressed.
    PointerDown {
        /// Pointer position.
        position: Point,
        /// Which button.
        button: PointerButton,
        /// 1 for a single click, 2 for a double click, 3 for a triple click and so on:
        /// presses of the same button in quick succession at nearly the same place.
        clicks: u8,
    },
    /// A pointer button was released. Sent to the widget that handled the press.
    PointerUp {
        /// Pointer position.
        position: Point,
        /// Which button.
        button: PointerButton,
    },
    /// The mouse moved by `delta`, as the device reports it, while the widget has the pointer
    /// locked with [`EventCx::lock_pointer`](crate::EventCx::lock_pointer).
    PointerMotion {
        /// How far, with `y` downwards.
        delta: Vec2,
    },
    /// The pointer came over the widget or one of its children.
    PointerEnter,
    /// The pointer is no longer over the widget or any of its children.
    PointerLeave,
    /// The wheel or trackpad scrolled over the widget.
    Scroll {
        /// Pointer position.
        position: Point,
        /// How far.
        delta: ScrollDelta,
    },
    /// A key was pressed or released. Sent to the focused widget, then its ancestors.
    Key(KeyEvent),
    /// The window lost focus. Cancel transient input such as a drag or held key.
    WindowFocusLost,
    /// The widget received keyboard focus.
    FocusIn,
    /// The widget lost keyboard focus.
    FocusOut,
    /// A frame is about to be drawn and the widget asked for animation frames. `elapsed`
    /// is the time since the UI started; request another frame to keep animating.
    AnimationFrame {
        /// Time since the UI was created.
        elapsed: Duration,
    },
    /// The input method composed or entered text. Sent to the focused widget.
    Ime(ImeEvent),
    /// Assistive technology gave the widget a new value, written as the user would type
    /// it. Sent to that widget only.
    SetValue(String),
    /// A timer the widget started with [`EventCx::start_timer`](crate::EventCx::start_timer)
    /// has run out.
    Timer(TimerId),
}

/// A timer a widget started; it identifies the [`Event::Timer`] it delivers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TimerId(pub(crate) u64);

impl Event {
    /// The pointer position, for pointer events.
    #[must_use]
    pub fn position(&self) -> Option<Point> {
        match self {
            Event::PointerMove { position }
            | Event::PointerDown { position, .. }
            | Event::PointerUp { position, .. }
            | Event::Scroll { position, .. } => Some(*position),
            _ => None,
        }
    }
}

/// A key press or release.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyEvent {
    /// The key.
    pub key: Key,
    /// Pressed or released.
    pub pressed: bool,
    /// Whether the press repeats because the key is held.
    pub repeat: bool,
    /// Text the press produces, if any.
    pub text: Option<String>,
    /// Modifiers held at the time.
    pub modifiers: Modifiers,
}

/// Input as it arrives from the window, before routing. The application runner converts
/// platform events into these; tests construct them directly.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum InputEvent {
    /// The pointer moved to `position`.
    PointerMove(Point),
    /// The pointer left the window.
    PointerLeave,
    /// The mouse itself moved while the pointer is locked.
    PointerMotion(Vec2),
    /// A button was pressed or released at the last pointer position.
    PointerButton {
        /// Which button.
        button: PointerButton,
        /// Pressed or released.
        pressed: bool,
    },
    /// Scrolling at the last pointer position.
    Scroll(ScrollDelta),
    /// A key was pressed or released.
    Key {
        /// The key.
        key: Key,
        /// Pressed or released.
        pressed: bool,
        /// Whether the press repeats.
        repeat: bool,
        /// Text produced, if any.
        text: Option<String>,
    },
    /// The held modifiers changed.
    Modifiers(Modifiers),
    /// The input method composed or entered text.
    Ime(ImeEvent),
    /// The window lost keyboard focus: held keys and buttons are forgotten.
    WindowFocusLost,
}
