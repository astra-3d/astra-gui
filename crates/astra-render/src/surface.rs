//! Presenting to a window.

use crate::gpu::{GpuContext, RenderError};

/// A window's swapchain.
///
/// Handles resizing, minimised (zero-sized) windows, and outdated surfaces internally.
/// Only a lost surface is reported to the caller, which must then recreate it from the
/// window with [`GpuContext::create_surface`].
#[derive(Debug)]
pub struct WindowSurface {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    view_format: wgpu::TextureFormat,
    needs_configure: bool,
}

/// A frame acquired from a [`WindowSurface`]. Draw into [`SurfaceFrame::view`], submit
/// the work, then call [`SurfaceFrame::present`].
#[derive(Debug)]
pub struct SurfaceFrame {
    texture: wgpu::SurfaceTexture,
    /// A view of the frame in the surface's [`WindowSurface::format`].
    pub view: wgpu::TextureView,
    /// Width in physical pixels.
    pub width: u32,
    /// Height in physical pixels.
    pub height: u32,
}

impl SurfaceFrame {
    /// The frame as a render target.
    #[must_use]
    pub fn target(&self) -> crate::RenderTarget<'_> {
        crate::RenderTarget {
            view: &self.view,
            width: self.width,
            height: self.height,
        }
    }

    /// Shows the frame in the window. Submit the frame's rendering work first.
    pub fn present(self, gpu: &GpuContext) {
        gpu.queue.present(self.texture);
    }
}

impl WindowSurface {
    pub(crate) fn new(
        gpu: &GpuContext,
        surface: wgpu::Surface<'static>,
        width: u32,
        height: u32,
    ) -> Result<Self, RenderError> {
        let mut config = surface
            .get_default_config(&gpu.adapter, width.max(1), height.max(1))
            .ok_or(RenderError::UnsupportedSurface)?;
        let caps = surface.get_capabilities(&gpu.adapter);

        // Astra writes sRGB-encoded values, so it renders through a non-sRGB view. Prefer a
        // non-sRGB surface format; otherwise view an sRGB surface as its non-sRGB twin,
        // which wgpu allows for surfaces.
        let preferred = caps.formats.iter().copied().find(|f| {
            matches!(
                f,
                wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm
            )
        });
        let (format, view_format) = match preferred {
            Some(f) => (f, f),
            None => {
                let f = *caps
                    .formats
                    .first()
                    .ok_or(RenderError::UnsupportedSurface)?;
                (f, f.remove_srgb_suffix())
            }
        };
        config.format = format;
        config.view_formats = if view_format == format {
            Vec::new()
        } else {
            vec![view_format]
        };
        config.present_mode = wgpu::PresentMode::AutoVsync;

        let mut this = Self {
            surface,
            config,
            view_format,
            needs_configure: true,
        };
        this.resize(gpu, width, height);
        Ok(this)
    }

    /// The format to create a [`Renderer`](crate::Renderer) with for this surface.
    #[must_use]
    pub fn format(&self) -> wgpu::TextureFormat {
        self.view_format
    }

    /// The current size in physical pixels.
    #[must_use]
    pub fn size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    /// Follows a window resize. A zero width or height (a minimised window) is remembered
    /// and frames are skipped until the window has an area again.
    pub fn resize(&mut self, gpu: &GpuContext, width: u32, height: u32) {
        self.config.width = width;
        self.config.height = height;
        self.needs_configure = true;
        self.configure(gpu);
    }

    fn configure(&mut self, gpu: &GpuContext) {
        if self.needs_configure && self.config.width > 0 && self.config.height > 0 {
            self.surface.configure(&gpu.device, &self.config);
            self.needs_configure = false;
        }
    }

    /// Acquires the next frame, or `Ok(None)` when there is nothing to draw into right now:
    /// the window is minimised or occluded, or the system timed out. Skip the frame in that
    /// case and draw again on the next redraw request.
    ///
    /// # Errors
    ///
    /// [`RenderError::SurfaceLost`] when the surface must be recreated, and
    /// [`RenderError::SurfaceValidation`] on a validation error.
    pub fn acquire(&mut self, gpu: &GpuContext) -> Result<Option<SurfaceFrame>, RenderError> {
        if self.config.width == 0 || self.config.height == 0 {
            return Ok(None);
        }
        self.configure(gpu);
        for _ in 0..2 {
            let texture = match self.surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(t) => t,
                wgpu::CurrentSurfaceTexture::Suboptimal(t) => {
                    // Usable now; reconfigure before the next frame.
                    self.needs_configure = true;
                    t
                }
                wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                    return Ok(None);
                }
                wgpu::CurrentSurfaceTexture::Outdated => {
                    self.needs_configure = true;
                    self.configure(gpu);
                    continue;
                }
                wgpu::CurrentSurfaceTexture::Lost => return Err(RenderError::SurfaceLost),
                wgpu::CurrentSurfaceTexture::Validation => {
                    return Err(RenderError::SurfaceValidation);
                }
            };
            let view = texture.texture.create_view(&wgpu::TextureViewDescriptor {
                format: Some(self.view_format),
                ..Default::default()
            });
            return Ok(Some(SurfaceFrame {
                width: self.config.width,
                height: self.config.height,
                texture,
                view,
            }));
        }
        // Still outdated after reconfiguring: the window is changing size. Skip this frame.
        Ok(None)
    }
}
