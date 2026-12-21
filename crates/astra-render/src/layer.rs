//! Retained GPU content embedded at a position in a display list.
use crate::{GpuContext, RenderTarget, wgpu};
use std::{fmt, sync::Arc};

/// Resources borrowed for one draw of an embedded image. Record commands
/// into this encoder before Astra composites the result. Astra submits it.
pub struct GpuFrame<'a> {
    /// Device and queue shared with the UI.
    pub gpu: &'a GpuContext,
    /// Command encoder for the current UI frame.
    pub encoder: &'a mut wgpu::CommandEncoder,
    /// Single-sampled attachment, sized in physical pixels.
    pub target: RenderTarget<'a>,
}
impl GpuFrame<'_> {
    /// Store premultiplied sRGB-encoded colours in this non-sRGB format.
    pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
}

/// An immutable drawing recipe. Clone the handle to reuse its rendered pixels.
/// Create a new layer when the content changes. The renderer can replay a recipe
/// after resizing, clipping out and revealing the layer, or changing devices.
#[derive(Clone)]
pub struct GpuLayer(Arc<dyn Fn(GpuFrame<'_>) + Send + Sync>);

impl GpuLayer {
    /// The callback must initialise the entire target, including the background.
    pub fn new(draw: impl Fn(GpuFrame<'_>) + Send + Sync + 'static) -> Self {
        Self(Arc::new(draw))
    }
    pub(crate) fn draw(&self, frame: GpuFrame<'_>) {
        (self.0)(frame);
    }
}
impl PartialEq for GpuLayer {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
impl fmt::Debug for GpuLayer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("GpuLayer")
            .field(&Arc::as_ptr(&self.0))
            .finish()
    }
}
