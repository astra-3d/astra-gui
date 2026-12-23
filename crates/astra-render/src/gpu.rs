//! The GPU device shared by every window, the renderer and embedded viewports.

use std::fmt;

/// Failures an application can meet in normal operation. Broken invariants panic instead.
#[derive(Debug)]
#[non_exhaustive]
pub enum RenderError {
    /// No GPU adapter is available, not even a software one.
    NoAdapter(wgpu::RequestAdapterError),
    /// The adapter refused to create a device.
    RequestDevice(wgpu::RequestDeviceError),
    /// A window surface could not be created.
    CreateSurface(wgpu::CreateSurfaceError),
    /// The surface cannot be used with the chosen adapter.
    UnsupportedSurface,
    /// The surface was lost and must be recreated from its window.
    SurfaceLost,
    /// Acquiring a frame raised a validation error.
    SurfaceValidation,
    /// The target uses a texture format the renderer cannot read back.
    UnsupportedFormat(wgpu::TextureFormat),
    /// Reading rendered pixels back from the GPU failed.
    Readback(String),
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoAdapter(e) => write!(f, "no usable GPU adapter: {e}"),
            Self::RequestDevice(e) => write!(f, "could not create a GPU device: {e}"),
            Self::CreateSurface(e) => write!(f, "could not create a window surface: {e}"),
            Self::UnsupportedSurface => write!(f, "the window surface is not supported by the GPU"),
            Self::SurfaceLost => write!(f, "the window surface was lost"),
            Self::SurfaceValidation => write!(f, "acquiring a frame raised a validation error"),
            Self::UnsupportedFormat(format) => {
                write!(f, "texture format {format:?} cannot be read back")
            }
            Self::Readback(e) => write!(f, "reading pixels back from the GPU failed: {e}"),
        }
    }
}

impl std::error::Error for RenderError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::NoAdapter(e) => Some(e),
            Self::RequestDevice(e) => Some(e),
            Self::CreateSurface(e) => Some(e),
            _ => None,
        }
    }
}

/// What an application asks of the GPU beyond what Astra itself needs, for a renderer of its
/// own that draws into embedded viewports on the same device.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GpuRequest {
    /// Features to turn on where the adapter has them. Ask the device which ones it got.
    pub features: wgpu::Features,
    /// Prefer the fast GPU of a machine that has two. `WGPU_POWER_PREF` comes first.
    pub high_performance: bool,
}

/// The GPU instance, adapter, device and queue.
///
/// Create one per process and share it: every window surface, the renderer and any
/// embedded viewport use the same device, so textures can move between them without
/// copies.
#[derive(Debug)]
pub struct GpuContext {
    /// The wgpu instance.
    pub instance: wgpu::Instance,
    /// The physical adapter in use.
    pub adapter: wgpu::Adapter,
    /// The logical device.
    pub device: wgpu::Device,
    /// The device's queue.
    pub queue: wgpu::Queue,
}

impl GpuContext {
    /// Creates a context with no window, for offscreen rendering and tests.
    ///
    /// Prefers a hardware adapter and falls back to a software one (such as WARP or
    /// lavapipe) when none is available.
    ///
    /// # Errors
    ///
    /// Fails if no adapter at all is available or the device cannot be created.
    pub fn new_headless() -> Result<Self, RenderError> {
        Self::new_headless_with(GpuRequest::default())
    }

    /// Like [`new_headless`](Self::new_headless), with more than Astra needs.
    ///
    /// # Errors
    ///
    /// Like [`new_headless`](Self::new_headless).
    pub fn new_headless_with(request: GpuRequest) -> Result<Self, RenderError> {
        // Honours WGPU_BACKEND and related variables, which is how a user or a CI job picks
        // a backend without rebuilding.
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = request_adapter(&instance, None, request)?;
        Self::with_adapter(instance, adapter, request)
    }

    /// Creates a context together with a surface for `window`, choosing an adapter that
    /// can present to it. `width` and `height` are the window's size in physical pixels.
    ///
    /// The window also provides the display connection, which the OpenGL backend needs in
    /// order to present, notably on Wayland. Backend selection honours `WGPU_BACKEND`.
    ///
    /// # Errors
    ///
    /// Fails if the surface cannot be created, no compatible adapter exists, or the
    /// device cannot be created.
    pub fn new_with_window<W>(
        window: W,
        width: u32,
        height: u32,
    ) -> Result<(Self, crate::WindowSurface), RenderError>
    where
        W: wgpu::WindowHandle + wgpu::rwh::HasDisplayHandle + Clone + fmt::Debug + 'static,
    {
        Self::new_with_window_and(window, width, height, GpuRequest::default())
    }

    /// Like [`new_with_window`](Self::new_with_window), with more than Astra needs.
    ///
    /// # Errors
    ///
    /// Like [`new_with_window`](Self::new_with_window).
    pub fn new_with_window_and<W>(
        window: W,
        width: u32,
        height: u32,
        request: GpuRequest,
    ) -> Result<(Self, crate::WindowSurface), RenderError>
    where
        W: wgpu::WindowHandle + wgpu::rwh::HasDisplayHandle + Clone + fmt::Debug + 'static,
    {
        let instance = wgpu::Instance::new(
            wgpu::InstanceDescriptor::new_with_display_handle_from_env(Box::new(window.clone())),
        );
        let surface = instance
            .create_surface(window)
            .map_err(RenderError::CreateSurface)?;
        let adapter = request_adapter(&instance, Some(&surface), request)?;
        let gpu = Self::with_adapter(instance, adapter, request)?;
        let surface = crate::WindowSurface::new(&gpu, surface, width, height)?;
        Ok((gpu, surface))
    }

    /// Creates a surface for another window on this context's device.
    ///
    /// # Errors
    ///
    /// Fails if the surface cannot be created or this context's adapter cannot present
    /// to it.
    pub fn create_surface(
        &self,
        window: impl Into<wgpu::SurfaceTarget<'static>>,
        width: u32,
        height: u32,
    ) -> Result<crate::WindowSurface, RenderError> {
        let surface = self
            .instance
            .create_surface(window)
            .map_err(RenderError::CreateSurface)?;
        crate::WindowSurface::new(self, surface, width, height)
    }

    /// A short description of the adapter, for logs and benchmark reports.
    #[must_use]
    pub fn adapter_summary(&self) -> String {
        let info = self.adapter.get_info();
        format!("{} ({:?}, {:?})", info.name, info.backend, info.device_type)
    }

    fn with_adapter(
        instance: wgpu::Instance,
        adapter: wgpu::Adapter,
        request: GpuRequest,
    ) -> Result<Self, RenderError> {
        let descriptor = wgpu::DeviceDescriptor {
            label: Some("astra"),
            // Ask for what the adapter offers, so large windows and textures work on
            // capable hardware while the renderer itself relies only on baseline features.
            required_limits: adapter.limits(),
            required_features: request.features & adapter.features(),
            ..Default::default()
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&descriptor))
            .map_err(RenderError::RequestDevice)?;
        Ok(Self {
            instance,
            adapter,
            device,
            queue,
        })
    }
}

fn request_adapter(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'_>>,
    wanted: GpuRequest,
) -> Result<wgpu::Adapter, RenderError> {
    let preference = if wanted.high_performance {
        wgpu::PowerPreference::HighPerformance
    } else {
        wgpu::PowerPreference::LowPower
    };
    let request = |force_fallback_adapter| {
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::from_env().unwrap_or(preference),
            force_fallback_adapter,
            compatible_surface: surface,
            ..Default::default()
        }))
    };
    match request(false) {
        Ok(adapter) => Ok(adapter),
        Err(first) => request(true).map_err(|_| RenderError::NoAdapter(first)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_gets_the_features_that_were_asked_for_and_exist() {
        let features = wgpu::Features::INDIRECT_FIRST_INSTANCE | wgpu::Features::TIMESTAMP_QUERY;
        let request = GpuRequest {
            features,
            ..Default::default()
        };
        // Without a GPU there is nothing to ask.
        let Ok(gpu) = GpuContext::new_headless_with(request) else {
            return;
        };
        let has = gpu.device.features();
        assert!(has.contains(features & gpu.adapter.features()));
    }
}
