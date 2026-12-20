//! Rendering to memory, for snapshot tests, screenshots and benchmarks.

use astra_core::Color;

use crate::display_list::DisplayList;
use crate::gpu::{GpuContext, RenderError};
use crate::renderer::{RenderStats, RenderTarget, Renderer};

/// Pixels read back from the GPU.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Rows of RGBA8 pixels, top row first, sRGB-encoded with premultiplied alpha. Where
    /// the image is opaque, which it is whenever it was cleared to an opaque colour,
    /// premultiplied and straight alpha are the same.
    pub pixels: Vec<u8>,
}

impl Image {
    /// The pixel at `(x, y)` as `[r, g, b, a]`.
    ///
    /// # Panics
    ///
    /// Panics if the coordinates are outside the image.
    #[must_use]
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        assert!(
            x < self.width && y < self.height,
            "pixel ({x}, {y}) is outside the image"
        );
        let i = ((y * self.width + x) * 4) as usize;
        [
            self.pixels[i],
            self.pixels[i + 1],
            self.pixels[i + 2],
            self.pixels[i + 3],
        ]
    }
}

impl Renderer {
    /// Renders `list` into a new `width` × `height` texture and reads it back.
    ///
    /// Blocks until the GPU has finished. Intended for tests, screenshots and benchmarks,
    /// not for per-frame use.
    ///
    /// # Errors
    ///
    /// Fails if the renderer's format cannot be read back as RGBA8, or the readback fails.
    pub fn render_to_image(
        &mut self,
        gpu: &GpuContext,
        list: &DisplayList,
        width: u32,
        height: u32,
        scale: f32,
        clear: Color,
    ) -> Result<(Image, RenderStats), RenderError> {
        let format = self.format();
        let swap_red_blue = match format {
            wgpu::TextureFormat::Rgba8Unorm => false,
            wgpu::TextureFormat::Bgra8Unorm => true,
            other => return Err(RenderError::UnsupportedFormat(other)),
        };
        let size = wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        };
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("astra offscreen"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        let padded_row = (size.width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let readback = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("astra readback"),
            size: u64::from(padded_row) * u64::from(size.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("astra offscreen"),
            });
        let target = RenderTarget {
            view: &view,
            width: size.width,
            height: size.height,
        };
        let stats = self.render(gpu, &mut encoder, target, list, scale, clear);
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_row),
                    rows_per_image: None,
                },
            },
            size,
        );
        gpu.queue.submit([encoder.finish()]);

        let slice = readback.slice(..);
        let (sender, receiver) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            // The receiver outlives this callback: it is dropped only after recv returns.
            let _ = sender.send(result);
        });
        gpu.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| RenderError::Readback(e.to_string()))?;
        receiver
            .recv()
            .map_err(|e| RenderError::Readback(e.to_string()))?
            .map_err(|e| RenderError::Readback(e.to_string()))?;

        let mapped = slice
            .get_mapped_range()
            .map_err(|e| RenderError::Readback(e.to_string()))?;
        let row_bytes = (size.width * 4) as usize;
        let mut pixels = Vec::with_capacity(row_bytes * size.height as usize);
        for row in mapped.chunks_exact(padded_row as usize) {
            pixels.extend_from_slice(&row[..row_bytes]);
        }
        drop(mapped);
        readback.unmap();

        if swap_red_blue {
            for px in pixels.as_chunks_mut::<4>().0 {
                px.swap(0, 2);
            }
        }
        Ok((
            Image {
                width: size.width,
                height: size.height,
                pixels,
            },
            stats,
        ))
    }
}
