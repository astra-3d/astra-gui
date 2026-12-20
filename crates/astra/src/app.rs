//! The application runner: one window, painted by a closure.
//!
//! This is the M1 runner. It wires the platform, the GPU and the renderer together and
//! calls the application's paint function whenever the window needs drawing. The widget
//! tree replaces the paint closure in M3; the wiring stays.

use std::fmt;
use std::time::Duration;

use astra_core::{Color, Size};
use astra_platform::{Application, Platform, PlatformError, Window, WindowEvent, WindowId};
use astra_render::{DisplayList, GpuContext, RenderError, Renderer, WindowSurface};
use astra_style::UiScale;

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
    /// Whether glyphs are hinted (fitted to the pixel grid). Off keeps their designed
    /// shapes, as macOS does; on looks like text on Windows and most Linux desktops.
    pub text_hinting: bool,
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
            text_hinting: false,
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
    let mut runner = Runner {
        options,
        paint,
        state: None,
        list: DisplayList::new(),
        report: RunReport::default(),
        error: None,
    };
    astra_platform::run(&mut runner)?;
    match runner.error {
        Some(e) => Err(e),
        None => Ok(runner.report),
    }
}

struct State {
    window: Window,
    gpu: GpuContext,
    surface: WindowSurface,
    renderer: Renderer,
}

struct Runner<F> {
    options: AppOptions,
    paint: F,
    state: Option<State>,
    list: DisplayList,
    report: RunReport,
    error: Option<AppError>,
}

impl<F: FnMut(&mut DisplayList, Size)> Runner<F> {
    fn fail(&mut self, platform: &Platform<'_>, error: AppError) {
        self.error.get_or_insert(error);
        platform.exit();
    }

    fn open(&mut self, platform: &Platform<'_>) -> Result<(), AppError> {
        let window = platform.create_window(&self.options.window)?;
        let (width, height) = window.physical_size();
        let (gpu, surface) = GpuContext::new_with_window(window.clone(), width, height)?;
        let mut renderer = Renderer::new(&gpu, surface.format());
        renderer.set_text_hinting(self.options.text_hinting);
        self.report.adapter = gpu.adapter_summary();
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
        self.state = Some(State {
            window,
            gpu,
            surface,
            renderer,
        });
        Ok(())
    }

    fn redraw(&mut self) -> Result<(), AppError> {
        let Some(state) = self.state.as_mut() else {
            return Ok(());
        };
        let frame = match state.surface.acquire(&state.gpu) {
            Ok(Some(frame)) => frame,
            Ok(None) => return Ok(()),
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
        let logical = Size::new(frame.width as f32 / scale, frame.height as f32 / scale);
        self.list.clear();
        (self.paint)(&mut self.list, logical);

        let mut encoder = state.gpu.device.create_command_encoder(
            &astra_render::wgpu::CommandEncoderDescriptor {
                label: Some("astra frame"),
            },
        );
        state.renderer.render(
            &state.gpu,
            &mut encoder,
            frame.target(),
            &self.list,
            scale,
            self.options.background,
        );
        state.gpu.queue.submit([encoder.finish()]);
        state.window.pre_present_notify();
        frame.present(&state.gpu);
        self.report.frames += 1;
        Ok(())
    }
}

impl<F: FnMut(&mut DisplayList, Size)> Application for Runner<F> {
    fn started(&mut self, platform: &Platform<'_>) {
        if let Err(e) = self.open(platform) {
            self.fail(platform, e);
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
                if let Some(limit) = self.options.exit_after_frames {
                    if self.report.frames >= limit {
                        platform.exit();
                    } else if let Some(state) = &self.state {
                        state.window.request_redraw();
                    }
                }
            }
            WindowEvent::CloseRequested => platform.exit(),
            _ => {}
        }
    }
}
