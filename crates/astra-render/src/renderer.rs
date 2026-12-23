//! The GPU backend: one pipeline of instanced signed-distance shapes and atlas glyphs.

use astra_core::{Color, Size};

use crate::display_list::DisplayList;
use crate::glyph_cache::{ATLAS_WIDTH, GlyphCache};
use crate::gpu::GpuContext;
use crate::prepare::{Instance, PrepareStats, Prepared, prepare};
use crate::{GpuFrame, GpuLayer};

/// What one call to [`Renderer::render`] did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RenderStats {
    /// Shapes and glyphs drawn.
    pub instances: usize,
    /// Of `instances`, how many are glyphs.
    pub glyphs: usize,
    /// Shapes skipped because they were invisible or outside the target or clip.
    pub culled: usize,
    /// UI draw calls, including layer composites. Excludes application commands.
    pub draw_calls: u32,
    /// Embedded GPU callbacks run this frame, excluding cached layers.
    pub layers_rendered: usize,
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
    atlases: [wgpu::Texture; 2],
    layers: Vec<LayerSlot>,
}

#[derive(Debug)]
struct LayerSlot {
    size: (u32, u32),
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    group: wgpu::BindGroup,
    content: Option<GpuLayer>,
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
        let texture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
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
                texture(1),
                texture(2),
            ],
        });
        let max_atlas_height = device.limits().max_texture_dimension_2d.min(4096);
        let glyphs = GlyphCache::new(max_atlas_height);
        let atlases = [
            create_atlas(device, glyphs.height(false), wgpu::TextureFormat::R8Unorm),
            create_atlas(device, glyphs.height(true), wgpu::TextureFormat::Rgba8Unorm),
        ];
        let bind_group = create_bind_group(device, &bind_group_layout, &globals, &atlases);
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
            atlases,
            layers: Vec::new(),
        }
    }

    /// Whether glyphs are hinted: fitted to the pixel grid by the font's instructions.
    /// Off by default. Changing it empties the glyph cache.
    pub fn set_text_hinting(&mut self, hinting: bool) {
        self.glyphs.set_hinting(hinting);
    }

    /// Total cached glyph images across both atlases and the mask atlas height in texels.
    #[must_use]
    pub fn glyph_cache_stats(&self) -> (usize, u32) {
        (self.glyphs.len(), self.atlases[0].height())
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
        // The target is a non-sRGB format, so the clear value is written as given: an
        // sRGB-encoded colour, premultiplied.
        let [r, g, b, a] = clear.premultiplied().map(f64::from);
        let load = wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a });
        self.draw(gpu, encoder, target, list, scale, load)
    }

    /// Draws `list` like [`render`](Self::render), but over what `target` already shows. For
    /// an application that draws its own picture and wants an interface on top of it.
    pub fn render_over(
        &mut self,
        gpu: &GpuContext,
        encoder: &mut wgpu::CommandEncoder,
        target: RenderTarget<'_>,
        list: &DisplayList,
        scale: f32,
    ) -> RenderStats {
        self.draw(gpu, encoder, target, list, scale, wgpu::LoadOp::Load)
    }

    fn draw(
        &mut self,
        gpu: &GpuContext,
        encoder: &mut wgpu::CommandEncoder,
        target: RenderTarget<'_>,
        list: &DisplayList,
        scale: f32,
        load: wgpu::LoadOp<wgpu::Color>,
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
        let glyphs_rasterized = self.upload_glyphs(gpu);
        let layers_rendered = self.render_layers(gpu, encoder);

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

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("astra shapes"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load,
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
            pass.set_vertex_buffer(0, self.instances.slice(..bytes.len() as u64));
            let mut first = 0;
            for ((index, _), slot) in self.prepared.layers.iter().zip(&self.layers) {
                if first < *index {
                    pass.set_bind_group(0, &self.bind_group, &[]);
                    pass.draw(0..4, first..*index);
                    draw_calls += 1;
                }
                pass.set_bind_group(0, &slot.group, &[]);
                first = *index + 1;
                pass.draw(0..4, *index..first);
                draw_calls += 1;
            }
            if first < instances as u32 {
                pass.set_bind_group(0, &self.bind_group, &[]);
                pass.draw(0..4, first..instances as u32);
                draw_calls += 1;
            }
        }

        RenderStats {
            instances,
            glyphs,
            culled,
            draw_calls,
            layers_rendered,
            uploaded_bytes: bytes.len(),
            glyphs_rasterized,
        }
    }

    // Each visible layer has its own attachment. Replacing a snapshot at the
    // same size keeps the allocation. Hidden layers release their slots.
    fn render_layers(&mut self, gpu: &GpuContext, encoder: &mut wgpu::CommandEncoder) -> usize {
        self.layers.truncate(self.prepared.layers.len());
        if self.prepared.layers.is_empty() {
            return 0;
        }
        let max = gpu.device.limits().max_texture_dimension_2d;
        let mut count = 0;
        for (i, (index, layer)) in self.prepared.layers.iter().enumerate() {
            let [x, y, right, bottom] = self.prepared.instances[*index as usize].shape;
            let (width, height) = layer
                .pixel_size()
                .filter(|&(w, h)| w <= max && h <= max)
                .unwrap_or((
                    ((right - x) as u32).clamp(1, max),
                    ((bottom - y) as u32).clamp(1, max),
                ));
            if self.layers.get(i).is_none_or(|s| s.size != (width, height)) {
                let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("astra GPU layer"),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: GpuFrame::FORMAT,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING
                        | wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                });
                let view = texture.create_view(&Default::default());
                let group = bind_views(
                    &gpu.device,
                    &self.bind_group_layout,
                    &self.globals,
                    &view,
                    &view,
                );
                let slot = LayerSlot {
                    size: (width, height),
                    texture,
                    view,
                    group,
                    content: None,
                };
                if i == self.layers.len() {
                    self.layers.push(slot);
                } else {
                    self.layers[i] = slot;
                }
            }
            let slot = &mut self.layers[i];
            if slot.content.as_ref() != Some(layer) {
                let frame = GpuFrame {
                    gpu,
                    encoder,
                    target: RenderTarget {
                        view: &slot.view,
                        width,
                        height,
                    },
                };
                layer.draw(frame, &slot.texture);
                slot.content = Some(layer.clone());
                count += 1;
            }
        }
        count
    }

    /// Grows the atlas texture if the cache outgrew it, then writes new glyph images.
    fn upload_glyphs(&mut self, gpu: &GpuContext) -> usize {
        let mut changed = false;
        for (index, atlas) in self.atlases.iter_mut().enumerate() {
            let height = self.glyphs.height(index == 1);
            if height <= atlas.height() {
                continue;
            }
            let grown = create_atlas(&gpu.device, height, atlas.format());
            // Copy before the queue writes. New glyphs can reuse free space in
            // old shelves, so a later copy would overwrite them.
            if atlas.height() > 1 {
                let mut copy = gpu.device.create_command_encoder(&Default::default());
                copy.copy_texture_to_texture(
                    atlas.as_image_copy(),
                    grown.as_image_copy(),
                    atlas.size(),
                );
                gpu.queue.submit([copy.finish()]);
            }
            *atlas = grown;
            changed = true;
        }
        if changed {
            self.bind_group = create_bind_group(
                &gpu.device,
                &self.bind_group_layout,
                &self.globals,
                &self.atlases,
            );
        }
        let count = self.glyphs.uploads.len();
        for upload in self.glyphs.uploads.drain(..) {
            let stride = upload.width * if upload.color { 4 } else { 1 };
            let len = (stride * upload.height) as usize;
            gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.atlases[usize::from(upload.color)],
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
                    bytes_per_row: Some(stride),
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

fn create_atlas(device: &wgpu::Device, height: u32, format: wgpu::TextureFormat) -> wgpu::Texture {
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
        format,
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
    atlases: &[wgpu::Texture; 2],
) -> wgpu::BindGroup {
    let colors = atlases[1].create_view(&Default::default());
    let view = atlases[0].create_view(&wgpu::TextureViewDescriptor::default());
    bind_views(device, layout, globals, &view, &colors)
}

fn bind_views(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    globals: &wgpu::Buffer,
    view: &wgpu::TextureView,
    colors: &wgpu::TextureView,
) -> wgpu::BindGroup {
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
                resource: wgpu::BindingResource::TextureView(view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(colors),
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
