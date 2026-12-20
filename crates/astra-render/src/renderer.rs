//! The GPU backend: one pipeline of instanced signed-distance shapes.

use astra_core::{Color, Size};

use crate::display_list::DisplayList;
use crate::gpu::GpuContext;
use crate::prepare::{Instance, PrepareStats, Prepared, prepare};

/// What one call to [`Renderer::render`] did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RenderStats {
    /// Shapes drawn.
    pub instances: usize,
    /// Shapes skipped because they were invisible or outside the target or clip.
    pub culled: usize,
    /// Draw calls issued.
    pub draw_calls: u32,
    /// Bytes of instance data uploaded to the GPU.
    pub uploaded_bytes: usize,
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
    bind_group: wgpu::BindGroup,
    instances: wgpu::Buffer,
    prepared: Prepared,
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
            label: Some("astra globals"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("astra globals"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            }],
        });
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
            bind_group,
            instances: create_instance_buffer(device, INITIAL_INSTANCE_CAPACITY),
            prepared: Prepared::default(),
        }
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
        let PrepareStats { instances, culled } =
            prepare(list, scale, target_size, &mut self.prepared);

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
            culled,
            draw_calls,
            uploaded_bytes: bytes.len(),
        }
    }
}

fn create_instance_buffer(device: &wgpu::Device, capacity: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("astra instances"),
        size: capacity.max(1) * INSTANCE_SIZE,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
