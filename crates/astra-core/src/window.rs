//! What a window tells the interface about its frame, and what the interface can ask of
//! it. Plain data, shared by the platform layer and the UI layer.

use crate::{Point, Size};

/// The state of a window's frame, for an interface that draws its own title bar.
///
/// Sizes are logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WindowChrome {
    /// Width the operating system's own window buttons take at the left of the title
    /// bar. Zero where there are none, as on Windows and Linux and in full screen.
    pub native_buttons_width: f32,
    /// Height of the area the operating system centres its window buttons in, which the
    /// title bar should match. Zero if the platform does not decide it.
    pub native_height: f32,
    /// Whether the interface has to draw the minimise, maximise and close buttons,
    /// because the window has no frame of its own.
    pub draws_buttons: bool,
    /// The window fills its screen's work area.
    pub maximized: bool,
    /// The window covers its whole screen.
    pub fullscreen: bool,
}

/// Where a window is, so that another one can open in its place.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WindowPlace {
    /// The outer top-left corner on the desktop, in physical pixels. `None` where the
    /// system does not tell, as on Wayland.
    pub corner: Option<[i32; 2]>,
    /// The inner size in logical pixels.
    pub size: Size,
    /// The window fills its screen's work area.
    pub maximized: bool,
    /// The window covers its whole screen.
    pub fullscreen: bool,
    /// The window has the keyboard.
    pub focused: bool,
}

/// A side or corner by which a window can be resized.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[allow(missing_docs)]
pub enum ResizeEdge {
    North,
    South,
    East,
    West,
    NorthEast,
    NorthWest,
    SouthEast,
    SouthWest,
}

/// Something the interface asks of its window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WindowAction {
    /// Move the window with the pointer until the button held now is released. The
    /// operating system does the moving, so its snapping keeps working.
    StartDrag,
    /// Resize the window by an edge until the button held now is released.
    StartResize(ResizeEdge),
    /// Maximise the window, or restore it if it is maximised.
    ToggleMaximize,
    /// Minimise the window.
    Minimize,
    /// Close the window, as its own close button would.
    Close,
    /// Show the operating system's window menu at a position in the window, where there
    /// is one.
    ShowMenu(Point),
}
