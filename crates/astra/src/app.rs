//! The application runner: one window, showing a widget tree ([`run_ui`]) or whatever a
//! closure paints ([`run`]).
//!
//! It wires the platform, the GPU and the renderer together, turns window input into
//! [`InputEvent`]s in logical pixels, and draws only when something changed.

use std::fmt;
use std::time::{Duration, Instant};

use astra_core::{
    AccessRequest, AccessTree, Color, CursorIcon, Point, PointerButton, Rect, ResizeEdge,
    ScrollDelta, Size, Vec2, WindowAction, WindowChrome, WindowPlace,
};
use astra_platform::{Application, Platform, PlatformError, Window, WindowEvent, WindowId};
use astra_render::{DisplayList, GpuContext, GpuRequest, RenderError, Renderer, WindowSurface};
use astra_style::{Theme, UiScale};
use astra_text::FontSystem;
use astra_ui::{Element, InputEvent, Ui};

pub use astra_platform::WindowOptions;

/// How to run an application.
#[derive(Clone, Debug)]
pub struct AppOptions {
    /// The main window.
    pub window: WindowOptions,
    /// The user's interface scale, multiplied into the monitor's scale factor.
    pub ui_scale: UiScale,
    /// The colour the window is cleared to before painting.
    pub background: Color,
    /// The theme a [`run_ui`] interface starts in. Change it later with
    /// [`Ui::set_theme`].
    pub theme: Theme,
    /// Whether glyphs are hinted (fitted to the pixel grid). Off keeps their designed
    /// shapes, as macOS does; on looks like text on Windows and most Linux desktops.
    pub text_hinting: bool,
    /// What a renderer of the application needs of the GPU, for embedded viewports.
    pub gpu: GpuRequest,
    /// Exit after this many frames have been presented, redrawing continuously until then.
    /// For smoke tests and throughput measurements; leave `None` for a normal application.
    pub exit_after_frames: Option<u64>,
    /// Exit this long after the window opens, without otherwise disturbing the event loop.
    /// For idle measurements: [`RunReport::frames`] then counts what was drawn unprompted.
    pub exit_after: Option<Duration>,
}

impl Default for AppOptions {
    fn default() -> Self {
        Self {
            window: WindowOptions::default(),
            ui_scale: UiScale::DEFAULT,
            background: Color::from_hex(0x191919),
            theme: Theme::default(),
            text_hinting: false,
            gpu: GpuRequest::default(),
            exit_after_frames: None,
            exit_after: None,
        }
    }
}

/// What happened during [`run`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunReport {
    /// Frames presented. A window nobody interacts with should present only a handful:
    /// Astra draws when asked to, not continuously.
    pub frames: u64,
    /// Input events received. Opening a window brings a couple; more than that means
    /// somebody used it, and an idle measurement has to be repeated.
    pub inputs: u64,
    /// Time from runner startup to the first presentation, including window and GPU setup.
    pub first_present: Option<Duration>,
    /// What start-up had finished by when, up to the first presentation. The times count
    /// from runner startup.
    pub startup: Vec<(&'static str, Duration)>,
    /// Time of the final presentation relative to startup, for idle checks.
    pub last_present: Option<Duration>,
    /// The GPU adapter that was used.
    pub adapter: String,
}

/// Why [`run`] failed.
#[derive(Debug)]
#[non_exhaustive]
pub enum AppError {
    /// The operating system refused something.
    Platform(PlatformError),
    /// The GPU could not be set up or stopped working.
    Render(RenderError),
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Platform(e) => e.fmt(f),
            Self::Render(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for AppError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Platform(e) => Some(e),
            Self::Render(e) => Some(e),
        }
    }
}

impl From<PlatformError> for AppError {
    fn from(e: PlatformError) -> Self {
        Self::Platform(e)
    }
}

impl From<RenderError> for AppError {
    fn from(e: RenderError) -> Self {
        Self::Render(e)
    }
}

/// Opens a window and runs until it is closed. `paint` is called with an empty display
/// list and the window's size in logical pixels each time the window needs drawing: when
/// it opens, is resized or moves to a monitor with a different scale.
///
/// Must be called from the main thread.
///
/// # Errors
///
/// Fails if the window or the GPU cannot be set up, or the GPU fails while running.
pub fn run<F>(options: AppOptions, paint: F) -> Result<RunReport, AppError>
where
    F: FnMut(&mut DisplayList, Size),
{
    run_content(
        options,
        None,
        PaintFn {
            paint,
            list: DisplayList::new(),
        },
    )
}

/// Opens a window showing the widget tree `root` builds, and runs until the window is
/// closed.
///
/// `fonts` runs on a worker thread while the window and the GPU start, since scanning
/// the system's fonts can take a large part of start-up. `root` runs on the main thread
/// once the fonts are ready; the [`Ui`] it builds lays its text out with them.
///
/// Must be called from the main thread.
///
/// # Errors
///
/// Fails if the window or the GPU cannot be set up, or the GPU fails while running.
pub fn run_ui<Fonts, Root>(
    options: AppOptions,
    fonts: Fonts,
    root: Root,
) -> Result<RunReport, AppError>
where
    Fonts: FnOnce() -> FontSystem + Send + 'static,
    Root: FnOnce() -> Element + 'static,
{
    run_ui_at(options, None, fonts, root)
}

/// Like [`run_ui`], but the window opens where another one was, also one of another process.
/// `EventCx::window_place` tells that place.
///
/// # Errors
///
/// Fails if the window or the GPU cannot be set up, or the GPU fails while running.
pub fn run_ui_at<Fonts, Root>(
    options: AppOptions,
    place: Option<WindowPlace>,
    fonts: Fonts,
    root: Root,
) -> Result<RunReport, AppError>
where
    Fonts: FnOnce() -> FontSystem + Send + 'static,
    Root: FnOnce() -> Element + 'static,
{
    let loading = std::thread::spawn(fonts);
    let theme = options.theme.clone();
    run_content(
        options,
        place,
        UiContent::Starting {
            loading: Some(loading),
            root: Some(Box::new(root)),
            theme: Some(Box::new(theme)),
        },
    )
}

fn run_content<C: Content>(
    options: AppOptions,
    place: Option<WindowPlace>,
    content: C,
) -> Result<RunReport, AppError> {
    let mut runner = Runner {
        options,
        place,
        content,
        state: None,
        report: RunReport::default(),
        error: None,
        scale: 1.0,
        ime: None,
        cursor: CursorIcon::Default,
        pointer_locked: false,
        edge: None,
        pointer_held: false,
        chrome: None,
        started: Instant::now(),
        retry: None,
    };
    astra_platform::run(&mut runner)?;
    match runner.error {
        Some(e) => Err(e),
        None => Ok(runner.report),
    }
}

/// What a window shows.
trait Content {
    /// Attach window-dependent services after native window creation.
    fn attach_window(&mut self, _window: &Window) {}

    /// Produces the frame's drawing for a window of `size` logical pixels.
    fn frame(&mut self, size: Size, elapsed: Duration) -> &DisplayList;
    /// Handles input; returns whether a frame is needed.
    fn input(&mut self, input: InputEvent) -> bool;
    /// Whether another frame is needed right after this one.
    fn animating(&self) -> bool;
    /// Tells the content the time now; returns whether a frame is needed.
    fn tick(&mut self, elapsed: Duration) -> bool;
    /// When the content next needs a frame without input, as time since start.
    fn next_wake(&self) -> Option<Duration>;
    /// The cursor to show.
    fn cursor(&self) -> CursorIcon;
    /// The caret area, in logical pixels, while a widget takes text input.
    fn text_input_area(&self) -> Option<Rect>;
    /// Whether a widget has the pointer locked.
    fn is_pointer_locked(&self) -> bool {
        false
    }
    /// Tells the content about the window's frame.
    fn set_chrome(&mut self, _chrome: WindowChrome) {}
    /// What the content has asked of the window since the last call.
    fn take_window_actions(&mut self) -> Vec<WindowAction> {
        Vec::new()
    }
    /// The content as assistive technology sees it.
    fn access_tree(&self) -> AccessTree {
        AccessTree::default()
    }
    /// Does what assistive technology asked; returns whether a frame is needed.
    fn access(&mut self, _request: AccessRequest) -> bool {
        false
    }
}

/// The operating system's clipboard, for the widget tree. Text it does not accept is kept
/// here, so copy and paste still work within the application.
#[derive(Default)]
struct OsClipboard {
    os: astra_platform::Clipboard,
    rejected: Option<String>,
}

impl astra_ui::Clipboard for OsClipboard {
    fn text(&mut self) -> Option<String> {
        self.rejected.clone().or_else(|| self.os.text())
    }

    fn set_text(&mut self, text: &str) {
        self.rejected = (!self.os.set_text(text)).then(|| text.to_owned());
    }
}

struct PaintFn<F> {
    paint: F,
    list: DisplayList,
}

impl<F: FnMut(&mut DisplayList, Size)> Content for PaintFn<F> {
    fn frame(&mut self, size: Size, _elapsed: Duration) -> &DisplayList {
        self.list.clear();
        (self.paint)(&mut self.list, size);
        &self.list
    }

    fn input(&mut self, _input: InputEvent) -> bool {
        false
    }

    fn animating(&self) -> bool {
        false
    }

    fn tick(&mut self, _elapsed: Duration) -> bool {
        false
    }

    fn next_wake(&self) -> Option<Duration> {
        None
    }

    fn cursor(&self) -> CursorIcon {
        CursorIcon::Default
    }

    fn text_input_area(&self) -> Option<Rect> {
        None
    }
}

type RootFn = Box<dyn FnOnce() -> Element>;

enum UiContent {
    Starting {
        loading: Option<std::thread::JoinHandle<FontSystem>>,
        root: Option<RootFn>,
        theme: Option<Box<Theme>>,
    },
    Running(Box<Ui>),
}

impl UiContent {
    fn ui(&mut self) -> &mut Ui {
        if let UiContent::Starting {
            loading,
            root,
            theme,
        } = self
        {
            let fonts = loading
                .take()
                .and_then(|l| l.join().ok())
                .unwrap_or_else(FontSystem::new);
            let root = root.take().expect("root is built once");
            let theme = theme.take().map(|t| *t).unwrap_or_default();
            let mut ui = Box::new(Ui::with_theme(fonts, theme, root()));
            ui.set_clipboard(Box::new(OsClipboard::default()));
            *self = UiContent::Running(ui);
        }
        match self {
            UiContent::Running(ui) => ui,
            UiContent::Starting { .. } => unreachable!("started above"),
        }
    }
}

impl Content for UiContent {
    fn attach_window(&mut self, window: &Window) {
        let own = window.clone();
        self.ui().set_window_place(move || own.place());
        let parent = window.clone();
        self.ui()
            .set_file_picker(move |request| parent.pick_path(request));
    }

    fn frame(&mut self, size: Size, elapsed: Duration) -> &DisplayList {
        let ui = self.ui();
        ui.set_size(size);
        ui.frame(elapsed).0
    }

    fn input(&mut self, input: InputEvent) -> bool {
        let ui = self.ui();
        ui.handle_input(input);
        ui.needs_frame()
    }

    fn animating(&self) -> bool {
        match self {
            UiContent::Running(ui) => ui.is_animating(),
            UiContent::Starting { .. } => false,
        }
    }

    fn tick(&mut self, elapsed: Duration) -> bool {
        match self {
            UiContent::Running(ui) => {
                ui.set_time(elapsed);
                ui.needs_frame()
            }
            UiContent::Starting { .. } => false,
        }
    }

    fn next_wake(&self) -> Option<Duration> {
        match self {
            UiContent::Running(ui) => ui.next_timer(),
            UiContent::Starting { .. } => None,
        }
    }

    fn cursor(&self) -> CursorIcon {
        match self {
            UiContent::Running(ui) => ui.cursor(),
            UiContent::Starting { .. } => CursorIcon::Default,
        }
    }

    fn text_input_area(&self) -> Option<Rect> {
        match self {
            UiContent::Running(ui) => ui.text_input_area(),
            UiContent::Starting { .. } => None,
        }
    }

    fn is_pointer_locked(&self) -> bool {
        matches!(self, UiContent::Running(ui) if ui.is_pointer_locked())
    }

    fn set_chrome(&mut self, chrome: WindowChrome) {
        self.ui().set_window_chrome(chrome);
    }

    fn take_window_actions(&mut self) -> Vec<WindowAction> {
        match self {
            UiContent::Running(ui) => ui.take_window_actions(),
            UiContent::Starting { .. } => Vec::new(),
        }
    }

    fn access_tree(&self) -> AccessTree {
        match self {
            UiContent::Running(ui) => ui.access_tree(),
            UiContent::Starting { .. } => AccessTree::default(),
        }
    }

    fn access(&mut self, request: AccessRequest) -> bool {
        let ui = self.ui();
        ui.access(request);
        ui.needs_frame()
    }
}

struct State {
    window: Window,
    gpu: GpuContext,
    surface: WindowSurface,
    renderer: Renderer,
}

struct Runner<C> {
    options: AppOptions,
    /// Where another window was that this one stands in for.
    place: Option<WindowPlace>,
    content: C,
    state: Option<State>,
    report: RunReport,
    error: Option<AppError>,
    /// Physical pixels per logical pixel, including the user's UI scale.
    scale: f32,
    started: Instant,
    /// When to try again to draw, after a frame that had nothing to draw into.
    retry: Option<Duration>,
    /// The caret area last given to the input method, in physical pixels; `None` while
    /// input methods are off.
    ime: Option<Rect>,
    /// The cursor last given to the window.
    cursor: CursorIcon,
    /// Whether the window was told to lock the pointer.
    pointer_locked: bool,
    /// The edge of a frameless window under the pointer.
    edge: Option<ResizeEdge>,
    /// Whether a pointer button is held over the content.
    pointer_held: bool,
    /// The state of the window's frame the content was last told, in the window's own
    /// logical pixels, and how those convert to the interface's.
    chrome: Option<(WindowChrome, f32)>,
}

impl<C: Content> Runner<C> {
    fn fail(&mut self, platform: &Platform<'_>, error: AppError) {
        self.error.get_or_insert(error);
        platform.exit();
    }

    /// Notes that a step of start-up is done.
    fn reached(&mut self, step: &'static str) {
        if self.report.first_present.is_none() {
            self.report.startup.push((step, self.started.elapsed()));
        }
    }

    fn open(&mut self, platform: &Platform<'_>) -> Result<(), AppError> {
        self.reached("event loop");
        let window = platform.create_window_at(&self.options.window, self.place)?;
        self.reached("window");
        let (width, height) = window.physical_size();
        let (gpu, surface) =
            GpuContext::new_with_window_and(window.clone(), width, height, self.options.gpu)?;
        self.reached("GPU device");
        let mut renderer = Renderer::new(&gpu, surface.format());
        renderer.set_text_hinting(self.options.text_hinting);
        self.reached("renderer");
        self.report.adapter = gpu.adapter_summary();
        self.scale = self.options.ui_scale.effective(window.scale_factor());
        window.request_redraw();
        if let Some(delay) = self.options.exit_after {
            // A sleeping thread, not a loop timer, so the measurement does not itself wake
            // the event loop.
            let proxy = platform.proxy();
            std::thread::spawn(move || {
                std::thread::sleep(delay);
                proxy.exit();
            });
        }
        self.content.attach_window(&window);
        self.reached("fonts and interface");
        self.state = Some(State {
            window,
            gpu,
            surface,
            renderer,
        });
        Ok(())
    }

    fn redraw(&mut self) -> Result<(), AppError> {
        self.reached("first redraw");
        let Some(state) = self.state.as_mut() else {
            return Ok(());
        };
        let frame = match state.surface.acquire(&state.gpu) {
            Ok(Some(frame)) => {
                self.retry = None;
                frame
            }
            Ok(None) => {
                self.retry = Some(self.started.elapsed() + RETRY);
                return Ok(());
            }
            Err(RenderError::SurfaceLost) => {
                let (width, height) = state.window.physical_size();
                state.surface = state
                    .gpu
                    .create_surface(state.window.clone(), width, height)?;
                state.window.request_redraw();
                return Ok(());
            }
            Err(e) => return Err(e.into()),
        };

        let scale = self.options.ui_scale.effective(state.window.scale_factor());
        self.scale = scale;
        let logical = Size::new(frame.width as f32 / scale, frame.height as f32 / scale);
        // The window measures in its own logical pixels, the interface in scaled ones.
        let chrome = (
            state.window.chrome(),
            state.window.scale_factor() as f32 / scale,
        );
        if self.chrome != Some(chrome) {
            self.chrome = Some(chrome);
            let (chrome, to_ui) = chrome;
            self.content.set_chrome(WindowChrome {
                native_buttons_width: chrome.native_buttons_width * to_ui,
                native_height: chrome.native_height * to_ui,
                ..chrome
            });
        }
        let list = self.content.frame(logical, self.started.elapsed());

        let mut encoder = state.gpu.device.create_command_encoder(
            &astra_render::wgpu::CommandEncoderDescriptor {
                label: Some("astra frame"),
            },
        );
        state.renderer.render(
            &state.gpu,
            &mut encoder,
            frame.target(),
            list,
            scale,
            self.options.background,
        );
        state.gpu.queue.submit([encoder.finish()]);
        state.window.pre_present_notify();
        frame.present(&state.gpu);
        let elapsed = self.started.elapsed();
        if self.report.first_present.is_none() {
            self.report.startup.push(("presented", elapsed));
        }
        self.report.first_present.get_or_insert(elapsed);
        self.report.last_present = Some(elapsed);
        self.report.frames += 1;
        if self.content.animating() {
            state.window.request_redraw();
        }
        // Layout may have moved the caret.
        self.sync_ime();
        Ok(())
    }

    /// Turns input methods on while a widget takes text input, and keeps their candidate
    /// window by its caret.
    fn sync_ime(&mut self) {
        let Some(state) = &self.state else {
            return;
        };
        let scale = self.scale;
        let area = self.content.text_input_area().map(|a| {
            Rect::new(
                a.min.x * scale,
                a.min.y * scale,
                a.max.x * scale,
                a.max.y * scale,
            )
        });
        if area == self.ime {
            return;
        }
        match (self.ime, area) {
            (None, Some(_)) => state.window.set_ime_allowed(true),
            (Some(_), None) => state.window.set_ime_allowed(false),
            _ => {}
        }
        if let Some(area) = area {
            state.window.set_ime_cursor_area(area);
        }
        self.ime = area;
    }

    fn update_access(&self, platform: &Platform<'_>) {
        if let Some(state) = &self.state {
            platform.update_access(&state.window, self.scale, || self.content.access_tree());
        }
    }

    fn input(&mut self, input: InputEvent) {
        let Some(state) = &self.state else {
            return;
        };
        self.report.inputs += 1;
        // Widgets start transitions and timers from the time of the input.
        self.content.tick(self.started.elapsed());
        if self.content.input(input) {
            state.window.request_redraw();
        }
        self.sync_cursor();
        self.sync_pointer_lock();
        self.sync_ime();
    }

    fn sync_pointer_lock(&mut self) {
        let locked = self.content.is_pointer_locked();
        if locked != self.pointer_locked
            && let Some(state) = &self.state
        {
            state.window.set_pointer_locked(locked);
            self.pointer_locked = locked;
        }
    }

    /// Shows the cursor for what is under the pointer: a window edge, else a widget.
    fn sync_cursor(&mut self) {
        let cursor = self.edge.map_or_else(|| self.content.cursor(), edge_cursor);
        if cursor != self.cursor
            && let Some(state) = &self.state
        {
            state.window.set_cursor(cursor);
            self.cursor = cursor;
        }
    }

    /// Carries out what widgets asked of the window.
    fn perform_window_actions(&mut self, platform: &Platform<'_>) {
        for action in self.content.take_window_actions() {
            if action == WindowAction::Close {
                platform.exit();
            }
            if let Some(state) = &self.state {
                let to_window = self.scale / state.window.scale_factor() as f32;
                state.window.perform(match action {
                    WindowAction::ShowMenu(p) => {
                        WindowAction::ShowMenu(Point::new(p.x * to_window, p.y * to_window))
                    }
                    other => other,
                });
            }
        }
    }

    /// The edge at `p`, in physical pixels, of a window that has no frame to resize by.
    fn edge_at(&self, p: Point) -> Option<ResizeEdge> {
        let state = self.state.as_ref()?;
        if !(self.options.window.custom_title_bar && self.options.window.resizable) {
            return None;
        }
        let chrome = state.window.chrome();
        if !chrome.draws_buttons || chrome.maximized {
            return None;
        }
        let (width, height) = state.window.physical_size();
        let border = RESIZE_BORDER * state.window.scale_factor() as f32;
        resize_edge(p, Size::new(width as f32, height as f32), border)
    }
}

impl<C: Content> Application for Runner<C> {
    fn started(&mut self, platform: &Platform<'_>) {
        if let Err(e) = self.open(platform) {
            self.fail(platform, e);
        }
    }

    fn about_to_wait(&mut self, platform: &Platform<'_>) {
        // Draw if a timer has run out; otherwise sleep until the next one does, or until
        // the next event. A timer already due is delivered by the frame requested here.
        let now = self.started.elapsed();
        // A covered window has nothing to draw into, and what it wants to draw stays
        // undrawn. Asking again at once would keep a processor busy for nothing.
        let mut pause = self.retry.filter(|&at| now < at);
        if !self.content.tick(now) {
            pause = None;
        } else if pause.is_none()
            && let Some(state) = &self.state
        {
            state.window.request_redraw();
        }
        // The frame can change without an event: leaving full screen on macOS ends after
        // the last resize. Every change wakes the loop, so looking here misses none.
        if self.options.window.custom_title_bar
            && let (Some((told, _)), Some(state)) = (self.chrome, &self.state)
            && told != state.window.chrome()
        {
            state.window.request_redraw();
        }
        let wake = self
            .content
            .next_wake()
            .filter(|&at| at > now)
            .into_iter()
            .chain(pause)
            .min()
            .map(|at| self.started + at);
        platform.wake_at(wake);
    }

    fn pointer_motion(&mut self, _: &Platform<'_>, delta: Vec2) {
        if self.pointer_locked {
            self.input(InputEvent::PointerMotion(delta));
        }
    }

    fn window_event(&mut self, platform: &Platform<'_>, _window: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::Resized { width, height } => {
                if let Some(state) = self.state.as_mut() {
                    state.surface.resize(&state.gpu, width, height);
                    state.window.request_redraw();
                }
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                if let Some(state) = &self.state {
                    state.window.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => {
                if let Err(e) = self.redraw() {
                    self.fail(platform, e);
                    return;
                }
                self.update_access(platform);
                self.sync_pointer_lock();
                // Timers and animations are delivered by frames, and can ask for something too.
                self.perform_window_actions(platform);
                if let Some(limit) = self.options.exit_after_frames {
                    if self.report.frames >= limit {
                        platform.exit();
                    } else if let Some(state) = &self.state {
                        state.window.request_redraw();
                    }
                }
            }
            WindowEvent::Occluded(false) => {
                self.retry = None;
                if let Some(state) = &self.state {
                    state.window.request_redraw();
                }
            }
            WindowEvent::AccessTreeRequested => self.update_access(platform),
            WindowEvent::Access(request) => {
                self.content.tick(self.started.elapsed());
                if self.content.access(request)
                    && let Some(state) = &self.state
                {
                    state.window.request_redraw();
                }
                self.sync_ime();
                self.perform_window_actions(platform);
            }
            WindowEvent::CloseRequested => platform.exit(),
            WindowEvent::PointerMoved(p) => {
                if !self.pointer_held {
                    self.edge = self.edge_at(p);
                }
                let scale = self.scale;
                self.input(InputEvent::PointerMove(Point::new(
                    p.x / scale,
                    p.y / scale,
                )));
            }
            WindowEvent::PointerLeft => {
                self.edge = None;
                self.input(InputEvent::PointerLeave);
            }
            WindowEvent::PointerButton { button, pressed } => {
                if let (Some(edge), PointerButton::Primary, Some(state)) =
                    (self.edge, button, &self.state)
                {
                    // The operating system holds the pointer from here on.
                    if pressed {
                        state.window.perform(WindowAction::StartResize(edge));
                    }
                    return;
                }
                self.pointer_held = pressed;
                self.input(InputEvent::PointerButton { button, pressed });
                self.perform_window_actions(platform);
            }
            WindowEvent::Scroll(delta) => {
                let delta = match delta {
                    ScrollDelta::Pixels { x, y } => ScrollDelta::Pixels {
                        x: x / self.scale,
                        y: y / self.scale,
                    },
                    lines => lines,
                };
                self.input(InputEvent::Scroll(delta));
            }
            WindowEvent::Key {
                key,
                pressed,
                repeat,
                text,
            } => {
                self.input(InputEvent::Key {
                    key,
                    pressed,
                    repeat,
                    text,
                });
                self.perform_window_actions(platform);
            }
            WindowEvent::Modifiers(m) => self.input(InputEvent::Modifiers(m)),
            WindowEvent::Ime(ime) => self.input(InputEvent::Ime(ime)),
            WindowEvent::Focused(false) => {
                self.pointer_held = false;
                self.input(InputEvent::WindowFocusLost);
            }
            _ => {}
        }
    }
}

/// How far inside a frameless window's edges it can be resized, in logical pixels.
const RESIZE_BORDER: f32 = 5.0;

/// How long to wait before drawing again when the window is covered. It draws at once when
/// the system says that it is visible again.
const RETRY: Duration = Duration::from_millis(500);

/// The edge or corner of a window of `size` that `p` is within `border` of. Corners reach
/// further along the edges, since they are hard to hit otherwise.
fn resize_edge(p: Point, size: Size, border: f32) -> Option<ResizeEdge> {
    let near = |reach: f32| {
        (
            p.y < reach,
            p.y >= size.height - reach,
            p.x < reach,
            p.x >= size.width - reach,
        )
    };
    let (n, s, w, e) = near(border);
    if !(n || s || w || e) {
        return None;
    }
    let (north, south, west, east) = near(border * 3.0);
    Some(match (north, south, west, east) {
        (true, _, true, _) => ResizeEdge::NorthWest,
        (true, _, _, true) => ResizeEdge::NorthEast,
        (_, true, true, _) => ResizeEdge::SouthWest,
        (_, true, _, true) => ResizeEdge::SouthEast,
        _ if n => ResizeEdge::North,
        _ if s => ResizeEdge::South,
        _ if w => ResizeEdge::West,
        _ => ResizeEdge::East,
    })
}

fn edge_cursor(edge: ResizeEdge) -> CursorIcon {
    match edge {
        ResizeEdge::North | ResizeEdge::South => CursorIcon::ResizeVertical,
        ResizeEdge::East | ResizeEdge::West => CursorIcon::ResizeHorizontal,
        ResizeEdge::NorthWest | ResizeEdge::SouthEast => CursorIcon::ResizeNwSe,
        ResizeEdge::NorthEast | ResizeEdge::SouthWest => CursorIcon::ResizeNeSw,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_edges_and_corners_resize_and_the_inside_does_not() {
        let at = |x, y| resize_edge(Point::new(x, y), Size::new(400.0, 300.0), 5.0);
        assert_eq!(at(200.0, 150.0), None);
        assert_eq!(at(200.0, 2.0), Some(ResizeEdge::North));
        assert_eq!(at(200.0, 298.0), Some(ResizeEdge::South));
        assert_eq!(at(1.0, 150.0), Some(ResizeEdge::West));
        assert_eq!(at(399.0, 150.0), Some(ResizeEdge::East));
        // A corner reaches along both of its edges, but not into the window.
        assert_eq!(at(12.0, 2.0), Some(ResizeEdge::NorthWest));
        assert_eq!(at(2.0, 12.0), Some(ResizeEdge::NorthWest));
        assert_eq!(at(12.0, 12.0), None);
        assert_eq!(at(398.0, 290.0), Some(ResizeEdge::SouthEast));
        assert_eq!(at(3.0, 299.0), Some(ResizeEdge::SouthWest));
        assert_eq!(at(390.0, 1.0), Some(ResizeEdge::NorthEast));
    }
}
