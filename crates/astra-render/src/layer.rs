//! Retained GPU content embedded at a position in a display list.
use crate::{GpuContext, RenderTarget, wgpu};
use astra_core::Color;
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
pub struct GpuLayer(Arc<Source>);

enum Source {
    Draw(Box<dyn Fn(GpuFrame<'_>) + Send + Sync>),
    Pixels {
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    },
}

impl GpuLayer {
    /// The callback must initialise the entire target, including the background.
    pub fn new(draw: impl Fn(GpuFrame<'_>) + Send + Sync + 'static) -> Self {
        Self(Arc::new(Source::Draw(Box::new(draw))))
    }
    /// A bitmap of `width` by `height` straight-alpha pixels in row order, scaled
    /// smoothly to the rectangle it is drawn in. Missing pixels are transparent.
    ///
    /// Each layer is uploaded once, so keep the handle while the picture is the same.
    #[must_use]
    pub fn from_pixels(width: u32, height: u32, pixels: &[Color]) -> Self {
        let (width, height) = (width.max(1), height.max(1));
        let count = width as usize * height as usize;
        let mut rgba = Vec::with_capacity(count * 4);
        for color in pixels.iter().take(count) {
            rgba.extend(
                color
                    .premultiplied()
                    .map(|v| (v.clamp(0., 1.) * 255.).round() as u8),
            );
        }
        rgba.resize(count * 4, 0);
        Self(Arc::new(Source::Pixels {
            width,
            height,
            rgba,
        }))
    }
    /// The size of a bitmap; a drawing takes the size of its rectangle.
    pub(crate) fn pixel_size(&self) -> Option<(u32, u32)> {
        match *self.0 {
            Source::Pixels { width, height, .. } => Some((width, height)),
            Source::Draw(_) => None,
        }
    }
    pub(crate) fn draw(&self, frame: GpuFrame<'_>, texture: &wgpu::Texture) {
        match &*self.0 {
            Source::Draw(draw) => draw(frame),
            Source::Pixels {
                width,
                height,
                rgba,
            } if (texture.width(), texture.height()) == (*width, *height) => {
                frame.gpu.queue.write_texture(
                    texture.as_image_copy(),
                    rgba,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(width * 4),
                        rows_per_image: Some(*height),
                    },
                    texture.size(),
                );
            }
            // Larger than the device allows; the layer stays empty.
            Source::Pixels { .. } => {}
        }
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
