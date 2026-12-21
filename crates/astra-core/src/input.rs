//! The vocabulary of user input: pointer buttons, scrolling, keys, modifiers and cursor
//! shapes. Plain data, shared by the platform layer that produces it and the UI layer
//! that routes it.

/// A pointer button.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PointerButton {
    /// The primary button, usually the left one.
    Primary,
    /// The secondary button, usually the right one.
    Secondary,
    /// The middle button or wheel press.
    Middle,
    /// The "back" side button.
    Back,
    /// The "forward" side button.
    Forward,
    /// Any other button, by platform number.
    Other(u16),
}

/// How far a wheel or trackpad scrolled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScrollDelta {
    /// Wheel notches, as lines. Positive `y` means the wheel moved away from the user,
    /// which conventionally scrolls toward the top of the content; positive `x` scrolls
    /// toward the left edge.
    Lines {
        /// Horizontal lines.
        x: f32,
        /// Vertical lines.
        y: f32,
    },
    /// Precise scrolling, as from a trackpad, in logical pixels, with the same signs.
    Pixels {
        /// Horizontal pixels.
        x: f32,
        /// Vertical pixels.
        y: f32,
    },
}
impl ScrollDelta {
    /// Steps of zoom for a vertical scroll, positive for closer. A notch is at least one:
    /// macOS reports a slowly turned wheel as a tenth of a line, which would not show.
    pub fn zoom_steps(self) -> f32 {
        const PIXELS: f32 = 48.;
        match self {
            Self::Lines { y: 0., .. } => 0.,
            Self::Lines { y, .. } => y.signum() * y.abs().clamp(1., 6.),
            Self::Pixels { y, .. } => y / PIXELS,
        }
    }
}

/// Modifier keys held down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Modifiers {
    /// Shift.
    pub shift: bool,
    /// Control.
    pub ctrl: bool,
    /// Alt, or Option on macOS.
    pub alt: bool,
    /// The logo key: Command on macOS, Windows on Windows, Super on Linux.
    pub logo: bool,
}

impl Modifiers {
    /// No modifiers.
    pub const NONE: Self = Self {
        shift: false,
        ctrl: false,
        alt: false,
        logo: false,
    };

    /// The key that accompanies shortcuts on this platform: Command on macOS, Control
    /// elsewhere.
    #[must_use]
    pub fn command(&self) -> bool {
        if cfg!(target_os = "macos") {
            self.logo
        } else {
            self.ctrl
        }
    }
}

/// A key, as the current keyboard layout names it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// A key that produces a character, such as `"a"` or `"A"` with Shift. Holds the
    /// character as the layout produces it.
    Character(String),
    /// A key with a name.
    Named(NamedKey),
    /// A key the platform could not identify.
    Unidentified,
}

impl Key {
    /// Whether this is the named key `named`.
    #[must_use]
    pub fn is(&self, named: NamedKey) -> bool {
        *self == Key::Named(named)
    }
}

/// Keys that do not produce a character.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
#[allow(missing_docs)]
pub enum NamedKey {
    Enter,
    Tab,
    Space,
    Escape,
    Backspace,
    Delete,
    Insert,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    ArrowDown,
    Home,
    End,
    PageUp,
    PageDown,
    Shift,
    Control,
    Alt,
    Logo,
    CapsLock,
    ContextMenu,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
}

/// The shape of the mouse cursor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CursorIcon {
    /// The platform's default arrow.
    #[default]
    Default,
    /// A hand, over something clickable.
    Pointer,
    /// An I-beam, over editable text.
    Text,
    /// Crosshairs.
    Crosshair,
    /// An open hand: something can be dragged.
    Grab,
    /// A closed hand: something is being dragged.
    Grabbing,
    /// Moving in any direction.
    Move,
    /// Resizing left and right, as over a vertical splitter.
    ResizeHorizontal,
    /// Resizing up and down, as over a horizontal splitter.
    ResizeVertical,
    /// Resizing by the top left or bottom right corner.
    ResizeNwSe,
    /// Resizing by the top right or bottom left corner.
    ResizeNeSw,
    /// The action is not allowed here.
    NotAllowed,
    /// Busy, but still interactive.
    Progress,
}

/// What an input method editor (IME) reports while the user composes text, for example
/// Japanese from its reading or an accented letter from a dead key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImeEvent {
    /// The input method became active for the focused text field.
    Enabled,
    /// Text being composed, shown at the caret but not yet entered. `cursor` is the
    /// method's selection within it, as byte offsets, if it gave one. Empty text ends
    /// the composition without entering anything.
    Preedit {
        /// The text being composed.
        text: String,
        /// The method's caret or selection within `text`, as byte offsets.
        cursor: Option<(usize, usize)>,
    },
    /// Text the user finished composing, to insert in place of the composition.
    Commit(String),
    /// The input method was turned off.
    Disabled,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slow_wheel_still_zooms() {
        let lines = |y| ScrollDelta::Lines { x: 0., y }.zoom_steps();
        assert_eq!(
            [lines(0.1), lines(-0.1), lines(2.), lines(0.)],
            [1., -1., 2., 0.]
        );
        assert_eq!(ScrollDelta::Pixels { x: 0., y: 24. }.zoom_steps(), 0.5);
    }
}
