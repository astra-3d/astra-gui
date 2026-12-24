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
//! # Custom title bars
//!
//! With [`WindowOptions::custom_title_bar`] the content fills the whole window and the
//! application draws the title bar:
//!
//! - On macOS the system's own buttons stay, over the content, and
//!   [`Window::chrome`] says how much room they take.
//! - On Windows and Linux the window has no frame. The application draws the window
//!   buttons and passes what they do, and presses on the title bar and the window's
//!   edges, to [`Window::perform`].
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

use std::cell::RefCell;
use std::fmt;
use std::sync::{Arc, Weak};

use astra_core::{
    CursorIcon, ImeEvent, Key, Modifiers, NamedKey, Point, PointerButton, Rect, ScrollDelta, Size,
    Vec2, WindowAction, WindowChrome, WindowPlace,
};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};

mod access;
#[cfg(target_os = "macos")]
mod macos;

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
    /// Whether the application draws the title bar. The content then fills the whole
    /// window; see [`Window::chrome`].
    pub custom_title_bar: bool,
}

impl Default for WindowOptions {
    fn default() -> Self {
        Self {
            title: "Astra".to_owned(),
            size: Size::new(1280.0, 800.0),
            min_size: None,
            resizable: true,
            custom_title_bar: false,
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
    /// Assistive technology started listening: call [`Platform::update_access`].
    AccessTreeRequested,
    /// Assistive technology asked for something to be done.
    Access(astra_core::AccessRequest),
}

/// The application's side of the event loop.
pub trait Application {
    /// Called once when the platform is ready for windows to be created.
    fn started(&mut self, platform: &Platform<'_>);

    /// Called for each event on one of the application's windows.
    fn window_event(&mut self, platform: &Platform<'_>, window: WindowId, event: WindowEvent);

    /// Called when the mouse itself moved, by `delta` as the device reports it. It goes on
    /// while the pointer is locked with [`Window::set_pointer_locked`] or stands at the edge
    /// of the screen, and does not belong to a window. `y` grows downwards.
    fn pointer_motion(&mut self, platform: &Platform<'_>, delta: Vec2) {
        let _ = (platform, delta);
    }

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
    adapters: &'a RefCell<Vec<Adapter>>,
}

/// Connects one window to assistive technology.
struct Adapter {
    window: Weak<winit::window::Window>,
    inner: accesskit_winit::Adapter,
}

/// Messages other threads send to the event loop.
#[derive(Debug)]
enum UserEvent {
    Exit,
    Access(accesskit_winit::Event),
}

impl From<accesskit_winit::Event> for UserEvent {
    fn from(event: accesskit_winit::Event) -> Self {
        UserEvent::Access(event)
    }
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
        self.create_window_at(options, None)
    }

    /// Like [`create_window`](Self::create_window), but where another window was, instead of
    /// where the system wants it. A place that is on no screen is only used for its size.
    ///
    /// # Errors
    ///
    /// Fails if the OS refuses to create the window.
    pub fn create_window_at(
        &self,
        options: &WindowOptions,
        place: Option<WindowPlace>,
    ) -> Result<Window, PlatformError> {
        let mut attributes = winit::window::Window::default_attributes()
            .with_title(options.title.clone())
            .with_inner_size(logical(place.map_or(options.size, |p| p.size)))
            .with_resizable(options.resizable)
            // Assistive technology has to be connected before the window shows.
            .with_visible(false);
        if let Some(min) = options.min_size {
            attributes = attributes.with_min_inner_size(logical(min));
        }
        if let Some(place) = place {
            if let Some([x, y]) = place.corner.filter(|c| self.is_on_a_screen(*c)) {
                attributes = attributes.with_position(winit::dpi::PhysicalPosition::new(x, y));
            }
            attributes = attributes.with_maximized(place.maximized && !place.fullscreen);
            if place.fullscreen {
                let screen = winit::window::Fullscreen::Borderless(None);
                attributes = attributes.with_fullscreen(Some(screen));
            }
        }
        if options.custom_title_bar {
            attributes = without_title_bar(attributes);
        }
        let window = self
            .event_loop
            .create_window(attributes)
            .map_err(|e| PlatformError(e.to_string()))?;
        #[cfg(target_os = "macos")]
        if options.custom_title_bar {
            macos::add_tall_title_bar(&window);
        }
        let window = Arc::new(window);
        self.adapters.borrow_mut().push(Adapter {
            window: Arc::downgrade(&window),
            inner: accesskit_winit::Adapter::with_event_loop_proxy(
                self.event_loop,
                &window,
                self.proxy.clone(),
            ),
        });
        window.set_visible(true);
        Ok(Window {
            inner: window,
            custom_title_bar: options.custom_title_bar,
        })
    }

    /// Whether something at a corner could be seen and taken hold of. Screens can be
    /// unplugged between two runs.
    fn is_on_a_screen(&self, [x, y]: [i32; 2]) -> bool {
        self.event_loop.available_monitors().any(|m| {
            let (at, size) = (m.position(), m.size());
            // Maximised windows begin a little outside.
            let inside = |v: i32, from: i32, long: u32| {
                i64::from(v) >= i64::from(from) - 32
                    && i64::from(v) < i64::from(from) + i64::from(long) - 32
            };
            inside(x, at.x, size.width) && inside(y, at.y, size.height)
        })
    }

    /// Tells assistive technology what `window` shows now, with `scale` physical pixels
    /// per logical pixel of the tree. `tree` is only called while something is listening,
    /// so calling this after every frame costs nothing otherwise.
    pub fn update_access(
        &self,
        window: &Window,
        scale: f32,
        tree: impl FnOnce() -> astra_core::AccessTree,
    ) {
        let mut adapters = self.adapters.borrow_mut();
        if let Some(adapter) = adapters.iter_mut().find(|a| a.is_for(window.inner.id())) {
            adapter
                .inner
                .update_if_active(|| access::update(&tree(), &window.inner.title(), scale));
        }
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

/// The content under the system's title bar, which is transparent and keeps its buttons.
#[cfg(target_os = "macos")]
fn without_title_bar(
    attributes: winit::window::WindowAttributes,
) -> winit::window::WindowAttributes {
    use winit::platform::macos::WindowAttributesExtMacOS;
    attributes
        .with_titlebar_transparent(true)
        .with_title_hidden(true)
        .with_fullsize_content_view(true)
}

/// No frame, but still the system's shadow.
#[cfg(target_os = "windows")]
fn without_title_bar(
    attributes: winit::window::WindowAttributes,
) -> winit::window::WindowAttributes {
    use winit::platform::windows::WindowAttributesExtWindows;
    attributes
        .with_decorations(false)
        .with_undecorated_shadow(true)
}

/// No frame.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn without_title_bar(
    attributes: winit::window::WindowAttributes,
) -> winit::window::WindowAttributes {
    attributes.with_decorations(false)
}

fn logical(size: Size) -> LogicalSize<f64> {
    LogicalSize::new(f64::from(size.width), f64::from(size.height))
}

/// A window. Cheap to clone; all clones refer to the same OS window, which closes when the
/// last clone is dropped.
#[derive(Clone, Debug)]
pub struct Window {
    inner: Arc<winit::window::Window>,
    custom_title_bar: bool,
}

impl Window {
    /// Open a native chooser attached to this window. Run on the UI thread.
    /// A cancelled or unavailable dialog returns no path.
    pub fn pick_path(&self, request: &astra_core::FileDialogRequest) -> Option<std::path::PathBuf> {
        use astra_core::FileDialogMode;
        let mut dialog = rfd::FileDialog::new()
            .set_parent(self)
            .set_title(&request.title);
        let path = &request.current;
        if request.mode == FileDialogMode::Folder || path.is_dir() {
            dialog = dialog.set_directory(path);
        } else {
            if let Some(parent) = path.parent() {
                dialog = dialog.set_directory(parent);
            }
            if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
                dialog = dialog.set_file_name(name);
            }
        }
        if request.mode != FileDialogMode::Folder {
            for (name, extensions) in &request.filters {
                if !extensions.is_empty() {
                    dialog = dialog.add_filter(name, extensions);
                }
            }
        }
        match request.mode {
            FileDialogMode::Open => dialog.pick_file(),
            FileDialogMode::Save => dialog.save_file(),
            FileDialogMode::Folder => dialog.pick_folder(),
        }
    }

    /// The window's identifier, as passed to [`Application::window_event`].
    #[must_use]
    pub fn id(&self) -> WindowId {
        WindowId(self.inner.id())
    }

    /// Physical pixels per logical pixel on the window's current monitor.
    #[must_use]
    pub fn scale_factor(&self) -> f64 {
        self.inner.scale_factor()
    }

    /// The inner size in physical pixels.
    #[must_use]
    pub fn physical_size(&self) -> (u32, u32) {
        let size = self.inner.inner_size();
        (size.width, size.height)
    }

    /// Asks for a [`WindowEvent::RedrawRequested`]. Several requests before the redraw is
    /// delivered result in one redraw.
    pub fn request_redraw(&self) {
        self.inner.request_redraw();
    }

    /// Call immediately before presenting a frame. Lets the platform pace frames to the
    /// display (it matters on Wayland, and is harmless elsewhere).
    pub fn pre_present_notify(&self) {
        self.inner.pre_present_notify();
    }

    /// Changes the title shown by the OS.
    pub fn set_title(&self, title: &str) {
        self.inner.set_title(title);
    }

    /// Allows or stops input method editors for this window. Allow them while a text
    /// field has focus; [`WindowEvent::Ime`] then replaces plain key text where an input
    /// method composes.
    pub fn set_ime_allowed(&self, allowed: bool) {
        self.inner.set_ime_allowed(allowed);
    }

    /// Tells the input method where the caret is, in physical pixels from the content
    /// area's top-left corner, so its candidate window opens beside it.
    pub fn set_ime_cursor_area(&self, area: Rect) {
        self.inner.set_ime_cursor_area(
            winit::dpi::PhysicalPosition::new(f64::from(area.min.x), f64::from(area.min.y)),
            winit::dpi::PhysicalSize::new(f64::from(area.width()), f64::from(area.height())),
        );
    }

    /// The state of the window's frame, for an interface that draws its own title bar.
    ///
    /// Compare it in [`Application::about_to_wait`] to follow it: most changes come with a
    /// [`WindowEvent::Resized`], but the end of leaving full screen on macOS does not.
    #[must_use]
    pub fn chrome(&self) -> WindowChrome {
        let fullscreen = self.inner.fullscreen().is_some();
        let mut chrome = WindowChrome {
            fullscreen,
            // winit briefly changes a fixed-size window to answer this on macOS.
            maximized: self.inner.is_resizable() && self.inner.is_maximized(),
            draws_buttons: self.custom_title_bar && !cfg!(target_os = "macos"),
            ..WindowChrome::default()
        };
        #[cfg(target_os = "macos")]
        if self.custom_title_bar {
            macos::show_tall_title_bar(&self.inner, !fullscreen);
            if !fullscreen {
                (chrome.native_buttons_width, chrome.native_height) =
                    macos::title_bar_size(&self.inner);
            }
        }
        chrome.draws_buttons &= !fullscreen;
        chrome
    }

    /// Where the window is now.
    #[must_use]
    pub fn place(&self) -> WindowPlace {
        let size = self.inner.inner_size();
        let scale = self.inner.scale_factor();
        let size = size.to_logical::<f32>(scale);
        WindowPlace {
            corner: self.inner.outer_position().ok().map(|p| [p.x, p.y]),
            size: Size::new(size.width, size.height),
            maximized: self.inner.is_resizable() && self.inner.is_maximized(),
            fullscreen: self.inner.fullscreen().is_some(),
            focused: self.inner.has_focus(),
        }
    }

    /// Does what the interface asked. [`WindowAction::Close`] is the application's to
    /// decide and does nothing here. Dragging and resizing must be asked for while
    /// handling the button press that starts them.
    pub fn perform(&self, action: WindowAction) {
        // Platforms that cannot do one of these say so; there is nothing to fall back to.
        let _ = match action {
            WindowAction::StartDrag => self.inner.drag_window(),
            WindowAction::StartResize(edge) => self.inner.drag_resize_window(direction(edge)),
            WindowAction::ToggleMaximize => {
                self.inner.set_maximized(!self.inner.is_maximized());
                Ok(())
            }
            WindowAction::Minimize => {
                self.inner.set_minimized(true);
                Ok(())
            }
            WindowAction::ShowMenu(p) => {
                self.inner
                    .show_window_menu(winit::dpi::LogicalPosition::new(p.x, p.y));
                Ok(())
            }
            WindowAction::Close => Ok(()),
        };
    }

    /// Hides the pointer and keeps it where it is, or gives it back. Movement then arrives
    /// only through [`Application::pointer_motion`]. Where the system cannot hold it still,
    /// it stays inside the window. Returns false if neither is possible.
    pub fn set_pointer_locked(&self, locked: bool) -> bool {
        use winit::window::CursorGrabMode as G;
        let done = if locked {
            let grab = self.inner.set_cursor_grab(G::Locked);
            grab.or_else(|_| self.inner.set_cursor_grab(G::Confined))
        } else {
            self.inner.set_cursor_grab(G::None)
        };
        let done = done.is_ok();
        self.inner.set_cursor_visible(!(locked && done));
        done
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
            CursorIcon::ResizeNwSe => C::NwseResize,
            CursorIcon::ResizeNeSw => C::NeswResize,
            CursorIcon::NotAllowed => C::NotAllowed,
            CursorIcon::Progress => C::Progress,
        };
        self.inner.set_cursor(icon);
    }
}

impl HasWindowHandle for Window {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        self.inner.window_handle()
    }
}

impl HasDisplayHandle for Window {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.inner.display_handle()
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
        adapters: RefCell::default(),
    };
    event_loop
        .run_app(&mut handler)
        .map_err(|e| PlatformError(e.to_string()))
}

struct Handler<'a, A> {
    app: &'a mut A,
    proxy: EventLoopProxy<UserEvent>,
    started: bool,
    adapters: RefCell<Vec<Adapter>>,
}

impl Adapter {
    fn is_for(&self, id: winit::window::WindowId) -> bool {
        self.window.upgrade().is_some_and(|w| w.id() == id)
    }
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
                adapters: &self.adapters,
            });
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.app.about_to_wait(&Platform {
            event_loop,
            proxy: &self.proxy,
            adapters: &self.adapters,
        });
    }

    fn device_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _: winit::event::DeviceId,
        event: winit::event::DeviceEvent,
    ) {
        if let winit::event::DeviceEvent::MouseMotion { delta: (x, y) } = event {
            let platform = Platform {
                event_loop,
                proxy: &self.proxy,
                adapters: &self.adapters,
            };
            let delta = Vec2::new(x as f32, y as f32);
            self.app.pointer_motion(&platform, delta);
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Exit => event_loop.exit(),
            UserEvent::Access(event) => {
                use accesskit_winit::WindowEvent as A;
                let access = match &event.window_event {
                    A::InitialTreeRequested => WindowEvent::AccessTreeRequested,
                    A::ActionRequested(request) => match access::request(request) {
                        Some(request) => WindowEvent::Access(request),
                        None => return,
                    },
                    A::AccessibilityDeactivated => return,
                };
                let platform = Platform {
                    event_loop,
                    proxy: &self.proxy,
                    adapters: &self.adapters,
                };
                self.app
                    .window_event(&platform, WindowId(event.window_id), access);
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: winit::window::WindowId,
        event: winit::event::WindowEvent,
    ) {
        use winit::event::WindowEvent as W;
        {
            let mut adapters = self.adapters.borrow_mut();
            adapters.retain(|a| a.window.strong_count() > 0);
            for adapter in adapters.iter_mut() {
                if let Some(window) = adapter.window.upgrade().filter(|w| w.id() == window_id) {
                    adapter.inner.process_event(&window, &event);
                }
            }
        }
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
            adapters: &self.adapters,
        };
        self.app.window_event(&platform, WindowId(window_id), event);
    }
}

fn direction(edge: astra_core::ResizeEdge) -> winit::window::ResizeDirection {
    use astra_core::ResizeEdge as E;
    use winit::window::ResizeDirection as D;
    match edge {
        E::North => D::North,
        E::South => D::South,
        E::East => D::East,
        E::West => D::West,
        E::NorthEast => D::NorthEast,
        E::NorthWest => D::NorthWest,
        E::SouthEast => D::SouthEast,
        E::SouthWest => D::SouthWest,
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
