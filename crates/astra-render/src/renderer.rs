//! The GPU backend: one pipeline of instanced signed-distance shapes and atlas glyphs.

use astra_core::{Color, Size};

use crate::display_list::DisplayList;
use crate::glyph_cache::{ATLAS_WIDTH, GlyphCache};
use crate::gpu::GpuContext;
use crate::prepare::{Instance, PrepareStats, Prepared, prepare};

/// What one call to [`Renderer::render`] did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RenderStats {
    /// Shapes and glyphs drawn.
    pub instances: usize,
    /// Of `instances`, how many are glyphs.
    pub glyphs: usize,
    /// Shapes skipped because they were invisible or outside the target or clip.
    pub culled: usize,
    /// Draw calls issued.
    pub draw_calls: u32,
    /// Bytes of instance data uploaded to the GPU.
    pub uploaded_bytes: usize,
    /// Glyph images rasterised and uploaded to the atlas this frame.
    pub glyphs_rasterized: usize,
}

/// A render target: a texture view of a known size and format.
#[derive(Clone, Copy, Debug)]
pub struct RenderTarget<'a> {
    /// The view to draw into.
    pub view: &'a wgpu::TextureView,
    /// Width in physical pixels.
    pub width: u32,
    /// Height in physical pixels.
    pub height: u32,
}

/// Draws display lists with the GPU.
///
/// A renderer is created for one target texture format. Windows that share a format can
/// share a renderer.
#[derive(Debug)]
pub struct Renderer {
    format: wgpu::TextureFormat,
    pipeline: wgpu::RenderPipeline,
    globals: wgpu::Buffer,
    bind_group_layout: wgpu::BindGroupLayout,
    bind_group: wgpu::BindGroup,
    instances: wgpu::Buffer,
    prepared: Prepared,
    glyphs: GlyphCache,
    atlas: wgpu::Texture,
}

const INITIAL_INSTANCE_CAPACITY: u64 = 1024;
const INSTANCE_SIZE: u64 = std::mem::size_of::<Instance>() as u64;

impl Renderer {
    /// Creates a renderer for targets of `format`. Use a non-sRGB format, such as the one
    /// [`WindowSurface::format`](crate::WindowSurface::format) reports: Astra blends in
    /// sRGB-encoded space and writes sRGB-encoded values.
    #[must_use]
    pub fn new(gpu: &GpuContext, format: wgpu::TextureFormat) -> Self {
        let device = &gpu.device;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("astra shapes"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shapes.wgsl").into()),
        });

        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("astra globals"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("astra globals and atlas"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let max_atlas_height = device.limits().max_texture_dimension_2d.min(4096);
        let glyphs = GlyphCache::new(max_atlas_height);
        let atlas = create_atlas(device, glyphs.height());
        let bind_group = create_bind_group(device, &bind_group_layout, &globals, &atlas);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("astra shapes"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        const ATTRIBUTES: [wgpu::VertexAttribute; 8] = wgpu::vertex_attr_array![
            0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4,
            4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4,
        ];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("astra shapes"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: INSTANCE_SIZE,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &ATTRIBUTES,
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        Self {
            format,
            pipeline,
            globals,
            bind_group_layout,
            bind_group,
            instances: create_instance_buffer(device, INITIAL_INSTANCE_CAPACITY),
            prepared: Prepared::default(),
            glyphs,
            atlas,
        }
    }

    /// Whether glyphs are hinted: fitted to the pixel grid by the font's instructions.
    /// Off by default. Changing it empties the glyph cache.
    pub fn set_text_hinting(&mut self, hinting: bool) {
        self.glyphs.set_hinting(hinting);
    }

    /// Distinct glyph images in the atlas, and the atlas height in texels.
    #[must_use]
    pub fn glyph_cache_stats(&self) -> (usize, u32) {
        (self.glyphs.len(), self.atlas.height())
    }

    /// The target texture format this renderer draws to.
    #[must_use]
    pub fn format(&self) -> wgpu::TextureFormat {
        self.format
    }

    /// Clears `target` to `clear` and draws `list` on it, at `scale` physical pixels per
    /// logical pixel. Records into `encoder`; the caller submits it.
    pub fn render(
        &mut self,
        gpu: &GpuContext,
        encoder: &mut wgpu::CommandEncoder,
        target: RenderTarget<'_>,
        list: &DisplayList,
        scale: f32,
        clear: Color,
    ) -> RenderStats {
        let target_size = Size::new(target.width as f32, target.height as f32);
        let mut stats = prepare(
            list,
            scale,
            target_size,
            &mut self.glyphs,
            &mut self.prepared,
        );
        if self.prepared.atlas_full {
            // The frame needs more glyphs than fit next to those cached from earlier frames.
            // Start the atlas over and prepare again; whatever still does not fit is left out.
            self.glyphs.clear();
            stats = prepare(
                list,
                scale,
                target_size,
                &mut self.glyphs,
                &mut self.prepared,
            );
        }
        let PrepareStats {
            instances,
            glyphs,
            culled,
        } = stats;
        let glyphs_rasterized = self.upload_glyphs(gpu, encoder);

        let bytes: &[u8] = bytemuck::cast_slice(&self.prepared.instances);
        if bytes.len() as u64 > self.instances.size() {
            let capacity = (instances as u64).next_power_of_two();
            self.instances = create_instance_buffer(&gpu.device, capacity);
        }
        if !bytes.is_empty() {
            gpu.queue.write_buffer(&self.instances, 0, bytes);
        }
        let globals: [f32; 4] = [target_size.width, target_size.height, 0.0, 0.0];
        gpu.queue
            .write_buffer(&self.globals, 0, bytemuck::cast_slice(&globals));

        // The target is a non-sRGB format, so the clear value is written as given: an
        // sRGB-encoded colour, premultiplied.
        let [r, g, b, a] = clear.premultiplied();
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("astra shapes"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: f64::from(r),
                        g: f64::from(g),
                        b: f64::from(b),
                        a: f64::from(a),
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        let mut draw_calls = 0;
        if instances > 0 {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_vertex_buffer(0, self.instances.slice(..bytes.len() as u64));
            pass.draw(0..4, 0..instances as u32);
            draw_calls = 1;
        }

        RenderStats {
            instances,
            glyphs,
            culled,
            draw_calls,
            uploaded_bytes: bytes.len(),
            glyphs_rasterized,
        }
    }

    /// Grows the atlas texture if the cache outgrew it, then writes new glyph images.
    fn upload_glyphs(&mut self, gpu: &GpuContext, encoder: &mut wgpu::CommandEncoder) -> usize {
        if self.glyphs.height() > self.atlas.height() {
            let grown = create_atlas(&gpu.device, self.glyphs.height());
            // Existing entries keep their places, so the old rows are copied across.
            encoder.copy_texture_to_texture(
                self.atlas.as_image_copy(),
                grown.as_image_copy(),
                self.atlas.size(),
            );
            self.atlas = grown;
            self.bind_group = create_bind_group(
                &gpu.device,
                &self.bind_group_layout,
                &self.globals,
                &self.atlas,
            );
        }
        let count = self.glyphs.uploads.len();
        for upload in self.glyphs.uploads.drain(..) {
            let len = (upload.width * upload.height) as usize;
            gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.atlas,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: upload.x,
                        y: upload.y,
                        z: 0,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                &self.glyphs.upload_data[upload.offset..upload.offset + len],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(upload.width),
                    rows_per_image: Some(upload.height),
                },
                wgpu::Extent3d {
                    width: upload.width,
                    height: upload.height,
                    depth_or_array_layers: 1,
                },
            );
        }
        self.glyphs.upload_data.clear();
        count
    }
}

fn create_atlas(device: &wgpu::Device, height: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("astra glyph atlas"),
        size: wgpu::Extent3d {
            width: ATLAS_WIDTH,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn create_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    globals: &wgpu::Buffer,
    atlas: &wgpu::Texture,
) -> wgpu::BindGroup {
    let view = atlas.create_view(&wgpu::TextureViewDescriptor::default());
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("astra globals and atlas"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&view),
            },
        ],
    })
}

fn create_instance_buffer(device: &wgpu::Device, capacity: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("astra instances"),
        size: capacity.max(1) * INSTANCE_SIZE,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
