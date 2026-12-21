//! The operating system boundary for Windows, macOS and Linux (X11 and Wayland).
//!
//! # Owns
//!
//! - Windows, monitors and the event loop, including waking it from other threads.
//! - Input translated into Astra events: pointer, keyboard, scroll, touch, IME.
//! - Per-monitor scale factors, cursors, clipboard, drag and drop.
//! - Window chrome: frameless windows, caption and resize hit-testing, and deferring
//!   drag, snap and maximise to the OS so that native window management keeps working.
//!
//! As of M1 this crate opens windows, runs an event-driven loop and reports the window
//! lifecycle: size, scale factor, redraw requests and close requests. Input translation
//! arrives with the UI core in M3 and window chrome in M5.
//!
//! # Does not own
//!
//! Widgets or rendering. A [`Window`] exposes raw window and display handles; the renderer
//! turns them into a surface. Nothing above this crate may contain `cfg(target_os)` code.
//!
//! # Idle behaviour
//!
//! The loop sleeps until the OS has an event. Nothing in this crate polls or ticks; a frame
//! is drawn only when something calls [`Window::request_redraw`] or the OS asks for one.

use std::fmt;
use std::sync::Arc;

use astra_core::{
    CursorIcon, ImeEvent, Key, Modifiers, NamedKey, Point, PointerButton, Rect, ScrollDelta, Size,
};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};

/// How to create a window.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowOptions {
    /// Title shown by the OS.
    pub title: String,
    /// Initial inner size in logical pixels.
    pub size: Size,
    /// Smallest inner size in logical pixels the user can resize to.
    pub min_size: Option<Size>,
    /// Whether the user can resize the window.
    pub resizable: bool,
}

impl Default for WindowOptions {
    fn default() -> Self {
        Self {
            title: "Astra".to_owned(),
            size: Size::new(1280.0, 800.0),
            min_size: None,
            resizable: true,
        }
    }
}

/// Identifies a window in [`Application::window_event`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WindowId(winit::window::WindowId);

/// Something that happened to a window.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum WindowEvent {
    /// The inner size changed. Values are physical pixels; either may be zero while the
    /// window is minimised.
    Resized {
        /// Width in physical pixels.
        width: u32,
        /// Height in physical pixels.
        height: u32,
    },
    /// The monitor scale factor changed, for example because the window moved to another
    /// display. A [`WindowEvent::Resized`] with the new physical size follows.
    ScaleFactorChanged {
        /// Physical pixels per logical pixel, as reported by the OS.
        scale_factor: f64,
    },
    /// The window should be drawn now.
    RedrawRequested,
    /// The user asked to close the window. Nothing closes until the application acts.
    CloseRequested,
    /// The window gained (`true`) or lost (`false`) keyboard focus.
    Focused(bool),
    /// The window became fully hidden (`true`) or visible again (`false`). Applications can
    /// stop animating while occluded. Not every platform reports this.
    Occluded(bool),
    /// The pointer moved over the window. The position is in physical pixels from the
    /// top-left corner of the content area.
    PointerMoved(Point),
    /// The pointer entered the window.
    PointerEntered,
    /// The pointer left the window.
    PointerLeft,
    /// A pointer button was pressed (`pressed` is true) or released.
    PointerButton {
        /// Which button.
        button: PointerButton,
        /// Pressed or released.
        pressed: bool,
    },
    /// The wheel or trackpad scrolled. Pixel deltas are physical pixels.
    Scroll(ScrollDelta),
    /// A key was pressed or released.
    Key {
        /// The key, as the keyboard layout names it.
        key: Key,
        /// Pressed or released.
        pressed: bool,
        /// Whether this press repeats because the key is held.
        repeat: bool,
        /// Text the press produces, if any. Text fields should insert this, not the key.
        text: Option<String>,
    },
    /// The set of held modifier keys changed.
    Modifiers(Modifiers),
    /// The input method composed or entered text. Arrives only while input methods are
    /// allowed with [`Window::set_ime_allowed`].
    Ime(ImeEvent),
}

/// The application's side of the event loop.
pub trait Application {
    /// Called once when the platform is ready for windows to be created.
    fn started(&mut self, platform: &Platform<'_>);

    /// Called for each event on one of the application's windows.
    fn window_event(&mut self, platform: &Platform<'_>, window: WindowId, event: WindowEvent);

    /// Called when the loop has handled the events at hand and is about to sleep. Set
    /// when to wake with [`Platform::wake_at`]; by default it sleeps until the next event.
    fn about_to_wait(&mut self, platform: &Platform<'_>) {
        let _ = platform;
    }
}

/// Access to the running event loop, passed to every [`Application`] callback.
pub struct Platform<'a> {
    event_loop: &'a ActiveEventLoop,
    proxy: &'a EventLoopProxy<UserEvent>,
}

/// Messages other threads send to the event loop.
#[derive(Clone, Copy, Debug)]
enum UserEvent {
    Exit,
}

/// A handle that reaches the event loop from any thread. Obtain one with
/// [`Platform::proxy`].
#[derive(Clone, Debug)]
pub struct LoopProxy(EventLoopProxy<UserEvent>);

impl LoopProxy {
    /// Wakes the loop and stops it, as [`Platform::exit`] would. Returns false if the loop
    /// has already ended.
    pub fn exit(&self) -> bool {
        self.0.send_event(UserEvent::Exit).is_ok()
    }
}

impl fmt::Debug for Platform<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Platform").finish_non_exhaustive()
    }
}

impl Platform<'_> {
    /// Opens a window. It becomes visible immediately and receives a
    /// [`WindowEvent::RedrawRequested`] soon after.
    ///
    /// # Errors
    ///
    /// Fails if the OS refuses to create the window.
    pub fn create_window(&self, options: &WindowOptions) -> Result<Window, PlatformError> {
        let mut attributes = winit::window::Window::default_attributes()
            .with_title(options.title.clone())
            .with_inner_size(logical(options.size))
            .with_resizable(options.resizable);
        if let Some(min) = options.min_size {
            attributes = attributes.with_min_inner_size(logical(min));
        }
        let window = self
            .event_loop
            .create_window(attributes)
            .map_err(|e| PlatformError(e.to_string()))?;
        Ok(Window(Arc::new(window)))
    }

    /// Wakes the loop at `at` even if no event arrives, or, with `None`, sleeps until the
    /// next event. Applies until changed; set it again from each
    /// [`Application::about_to_wait`].
    pub fn wake_at(&self, at: Option<std::time::Instant>) {
        self.event_loop.set_control_flow(match at {
            Some(at) => ControlFlow::WaitUntil(at),
            None => ControlFlow::Wait,
        });
    }

    /// Stops the event loop after the current callback returns. [`run`] then returns.
    pub fn exit(&self) {
        self.event_loop.exit();
    }

    /// A handle for reaching the event loop from other threads.
    #[must_use]
    pub fn proxy(&self) -> LoopProxy {
        LoopProxy(self.proxy.clone())
    }
}

fn logical(size: Size) -> LogicalSize<f64> {
    LogicalSize::new(f64::from(size.width), f64::from(size.height))
}

/// A window. Cheap to clone; all clones refer to the same OS window, which closes when the
/// last clone is dropped.
#[derive(Clone, Debug)]
pub struct Window(Arc<winit::window::Window>);

impl Window {
    /// The window's identifier, as passed to [`Application::window_event`].
    #[must_use]
    pub fn id(&self) -> WindowId {
        WindowId(self.0.id())
    }

    /// Physical pixels per logical pixel on the window's current monitor.
    #[must_use]
    pub fn scale_factor(&self) -> f64 {
        self.0.scale_factor()
    }

    /// The inner size in physical pixels.
    #[must_use]
    pub fn physical_size(&self) -> (u32, u32) {
        let size = self.0.inner_size();
        (size.width, size.height)
    }

    /// Asks for a [`WindowEvent::RedrawRequested`]. Several requests before the redraw is
    /// delivered result in one redraw.
    pub fn request_redraw(&self) {
        self.0.request_redraw();
    }

    /// Call immediately before presenting a frame. Lets the platform pace frames to the
    /// display (it matters on Wayland, and is harmless elsewhere).
    pub fn pre_present_notify(&self) {
        self.0.pre_present_notify();
    }

    /// Changes the title shown by the OS.
    pub fn set_title(&self, title: &str) {
        self.0.set_title(title);
    }

    /// Allows or stops input method editors for this window. Allow them while a text
    /// field has focus; [`WindowEvent::Ime`] then replaces plain key text where an input
    /// method composes.
    pub fn set_ime_allowed(&self, allowed: bool) {
        self.0.set_ime_allowed(allowed);
    }

    /// Tells the input method where the caret is, in physical pixels from the content
    /// area's top-left corner, so its candidate window opens beside it.
    pub fn set_ime_cursor_area(&self, area: Rect) {
        self.0.set_ime_cursor_area(
            winit::dpi::PhysicalPosition::new(f64::from(area.min.x), f64::from(area.min.y)),
            winit::dpi::PhysicalSize::new(f64::from(area.width()), f64::from(area.height())),
        );
    }

    /// Changes the shape of the mouse cursor over the window.
    pub fn set_cursor(&self, icon: CursorIcon) {
        use winit::window::CursorIcon as C;
        let icon = match icon {
            CursorIcon::Default => C::Default,
            CursorIcon::Pointer => C::Pointer,
            CursorIcon::Text => C::Text,
            CursorIcon::Crosshair => C::Crosshair,
            CursorIcon::Grab => C::Grab,
            CursorIcon::Grabbing => C::Grabbing,
            CursorIcon::Move => C::Move,
            CursorIcon::ResizeHorizontal => C::EwResize,
            CursorIcon::ResizeVertical => C::NsResize,
            CursorIcon::NotAllowed => C::NotAllowed,
            CursorIcon::Progress => C::Progress,
        };
        self.0.set_cursor(icon);
    }
}

impl HasWindowHandle for Window {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        self.0.window_handle()
    }
}

impl HasDisplayHandle for Window {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.0.display_handle()
    }
}

/// A failure reported by the operating system.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlatformError(String);

impl fmt::Display for PlatformError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "platform error: {}", self.0)
    }
}

impl std::error::Error for PlatformError {}

/// The operating system's clipboard, for plain text.
///
/// Opened on first use. Where the clipboard is unavailable (no display server, a sandbox
/// that forbids it) reads return `None` and writes report failure.
#[derive(Default)]
pub struct Clipboard {
    inner: Option<arboard::Clipboard>,
    failed: bool,
}

impl fmt::Debug for Clipboard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Clipboard")
            .field("open", &self.inner.is_some())
            .finish()
    }
}

impl Clipboard {
    /// A clipboard handle; nothing is opened until it is used.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn open(&mut self) -> Option<&mut arboard::Clipboard> {
        if self.inner.is_none() && !self.failed {
            match arboard::Clipboard::new() {
                Ok(c) => self.inner = Some(c),
                Err(_) => self.failed = true,
            }
        }
        self.inner.as_mut()
    }

    /// The clipboard's text, if it holds text.
    pub fn text(&mut self) -> Option<String> {
        self.open()?.get_text().ok()
    }

    /// Puts `text` on the clipboard. Returns false if the clipboard is unavailable.
    pub fn set_text(&mut self, text: &str) -> bool {
        self.open()
            .is_some_and(|c| c.set_text(text.to_owned()).is_ok())
    }
}

/// Runs the event loop on the current thread until [`Platform::exit`] is called. The
/// application is borrowed, so its state can be inspected after the loop ends.
///
/// Must be called from the main thread, and only once per process; macOS requires both.
///
/// # Errors
///
/// Fails if the event loop cannot be created or ends with an OS error.
pub fn run<A: Application>(app: &mut A) -> Result<(), PlatformError> {
    let event_loop = EventLoop::<UserEvent>::with_user_event()
        .build()
        .map_err(|e| PlatformError(e.to_string()))?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut handler = Handler {
        app,
        proxy: event_loop.create_proxy(),
        started: false,
    };
    event_loop
        .run_app(&mut handler)
        .map_err(|e| PlatformError(e.to_string()))
}

struct Handler<'a, A> {
    app: &'a mut A,
    proxy: EventLoopProxy<UserEvent>,
    started: bool,
}

impl<A: Application> ApplicationHandler<UserEvent> for Handler<'_, A> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        // Desktop platforms resume once. Mobile platforms resume repeatedly; they are not
        // supported yet, and windows are created only the first time.
        if !self.started {
            self.started = true;
            self.app.started(&Platform {
                event_loop,
                proxy: &self.proxy,
            });
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.app.about_to_wait(&Platform {
            event_loop,
            proxy: &self.proxy,
        });
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Exit => event_loop.exit(),
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: winit::window::WindowId,
        event: winit::event::WindowEvent,
    ) {
        use winit::event::WindowEvent as W;
        let event = match event {
            W::Resized(size) => WindowEvent::Resized {
                width: size.width,
                height: size.height,
            },
            W::ScaleFactorChanged { scale_factor, .. } => {
                WindowEvent::ScaleFactorChanged { scale_factor }
            }
            W::RedrawRequested => WindowEvent::RedrawRequested,
            W::CloseRequested => WindowEvent::CloseRequested,
            W::Focused(focused) => WindowEvent::Focused(focused),
            W::Occluded(occluded) => WindowEvent::Occluded(occluded),
            W::CursorMoved { position, .. } => {
                WindowEvent::PointerMoved(Point::new(position.x as f32, position.y as f32))
            }
            W::CursorEntered { .. } => WindowEvent::PointerEntered,
            W::CursorLeft { .. } => WindowEvent::PointerLeft,
            W::MouseInput { state, button, .. } => WindowEvent::PointerButton {
                button: pointer_button(button),
                pressed: state.is_pressed(),
            },
            W::MouseWheel { delta, .. } => WindowEvent::Scroll(match delta {
                winit::event::MouseScrollDelta::LineDelta(x, y) => ScrollDelta::Lines { x, y },
                winit::event::MouseScrollDelta::PixelDelta(p) => ScrollDelta::Pixels {
                    x: p.x as f32,
                    y: p.y as f32,
                },
            }),
            W::KeyboardInput { event, .. } => WindowEvent::Key {
                key: key(&event.logical_key),
                pressed: event.state.is_pressed(),
                repeat: event.repeat,
                text: event.text.as_ref().map(|t| t.to_string()),
            },
            W::ModifiersChanged(m) => {
                let state = m.state();
                WindowEvent::Modifiers(Modifiers {
                    shift: state.shift_key(),
                    ctrl: state.control_key(),
                    alt: state.alt_key(),
                    logo: state.super_key(),
                })
            }
            W::Ime(ime) => WindowEvent::Ime(match ime {
                winit::event::Ime::Enabled => ImeEvent::Enabled,
                winit::event::Ime::Preedit(text, cursor) => ImeEvent::Preedit { text, cursor },
                winit::event::Ime::Commit(text) => ImeEvent::Commit(text),
                winit::event::Ime::Disabled => ImeEvent::Disabled,
            }),
            _ => return,
        };
        let platform = Platform {
            event_loop,
            proxy: &self.proxy,
        };
        self.app.window_event(&platform, WindowId(window_id), event);
    }
}

fn pointer_button(button: winit::event::MouseButton) -> PointerButton {
    use winit::event::MouseButton as M;
    match button {
        M::Left => PointerButton::Primary,
        M::Right => PointerButton::Secondary,
        M::Middle => PointerButton::Middle,
        M::Back => PointerButton::Back,
        M::Forward => PointerButton::Forward,
        M::Other(n) => PointerButton::Other(n),
    }
}

fn key(key: &winit::keyboard::Key) -> Key {
    use winit::keyboard::{Key as K, NamedKey as N};
    let named = match key {
        K::Character(c) => return Key::Character(c.to_string()),
        K::Named(n) => n,
        _ => return Key::Unidentified,
    };
    Key::Named(match named {
        N::Enter => NamedKey::Enter,
        N::Tab => NamedKey::Tab,
        N::Space => NamedKey::Space,
        N::Escape => NamedKey::Escape,
        N::Backspace => NamedKey::Backspace,
        N::Delete => NamedKey::Delete,
        N::Insert => NamedKey::Insert,
        N::ArrowLeft => NamedKey::ArrowLeft,
        N::ArrowRight => NamedKey::ArrowRight,
        N::ArrowUp => NamedKey::ArrowUp,
        N::ArrowDown => NamedKey::ArrowDown,
        N::Home => NamedKey::Home,
        N::End => NamedKey::End,
        N::PageUp => NamedKey::PageUp,
        N::PageDown => NamedKey::PageDown,
        N::Shift => NamedKey::Shift,
        N::Control => NamedKey::Control,
        N::Alt => NamedKey::Alt,
        N::Super | N::Meta => NamedKey::Logo,
        N::CapsLock => NamedKey::CapsLock,
        N::ContextMenu => NamedKey::ContextMenu,
        N::F1 => NamedKey::F1,
        N::F2 => NamedKey::F2,
        N::F3 => NamedKey::F3,
        N::F4 => NamedKey::F4,
        N::F5 => NamedKey::F5,
        N::F6 => NamedKey::F6,
        N::F7 => NamedKey::F7,
        N::F8 => NamedKey::F8,
        N::F9 => NamedKey::F9,
        N::F10 => NamedKey::F10,
        N::F11 => NamedKey::F11,
        N::F12 => NamedKey::F12,
        _ => return Key::Unidentified,
    })
}
