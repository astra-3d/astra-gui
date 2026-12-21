//! A height field mesh with a closed rim, an orthographic camera and a depth buffer.
use super::{SUMMIT, Scene, Shape};
use astra::render::{
    GpuFrame,
    wgpu::{self, util::DeviceExt},
};

const N: usize = 160;
pub(crate) const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;
pub(crate) const SAMPLES: u32 = 4;
type Vertex = [f32; 8];

struct Mesh {
    shape: Shape,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}
impl Mesh {
    fn new(device: &wgpu::Device, shape: Shape) -> Self {
        // Heights and finite differences depend on terrain alone. Orbit, light,
        // water, vertical exaggeration and contour changes only update uniforms.
        let step = 2. / N as f32;
        let coord = |i: usize| i as f32 * step - 1.;
        let mut heights = Vec::with_capacity((N + 1) * (N + 1));
        for j in 0..=N {
            for i in 0..=N {
                heights.push(
                    shape.elevation(coord(i) * shape.extent * 0.5, coord(j) * shape.extent * 0.5)
                        / SUMMIT,
                );
            }
        }
        let h = |i: usize, j: usize| heights[j * (N + 1) + i];
        let mut verts = Vec::<Vertex>::with_capacity(heights.len() + 8 * (N + 1) + 4);
        let mut indices = Vec::with_capacity(6 * (N * N + 4 * N + 1));
        let mut quad = |a: usize, b: usize, c: usize, d: usize| {
            indices.extend([a, b, c, c, b, d].map(|v| v as u32))
        };
        for j in 0..=N {
            for i in 0..=N {
                let x0 = i.saturating_sub(1);
                let x1 = (i + 1).min(N);
                let z0 = j.saturating_sub(1);
                let z1 = (j + 1).min(N);
                let dx = (h(x1, j) - h(x0, j)) / ((x1 - x0) as f32 * step);
                let dz = (h(i, z1) - h(i, z0)) / ((z1 - z0) as f32 * step);
                let nearby = h(i.saturating_sub(4), j)
                    + h((i + 4).min(N), j)
                    + h(i, j.saturating_sub(4))
                    + h(i, (j + 4).min(N));
                let ao = (nearby * 0.25 - h(i, j)).clamp(0., 0.15);
                let k = verts.len();
                verts.push([coord(i), coord(j), h(i, j), 0., dx, dz, ao, 0.]);
                if i < N && j < N {
                    quad(k, k + 1, k + N + 1, k + N + 2);
                }
            }
        }
        for side in 0..4 {
            for t in 0..=N {
                let (i, j, nx, nz) = match side {
                    0 => (0, t, -1., 0.),
                    1 => (N, t, 1., 0.),
                    2 => (t, 0, 0., -1.),
                    _ => (t, N, 0., 1.),
                };
                let k = verts.len();
                for bottom in [0., 1.] {
                    verts.push([coord(i), coord(j), h(i, j), 1., nx, nz, 0., bottom]);
                }
                if t < N {
                    quad(k, k + 1, k + 2, k + 3);
                }
            }
        }
        let k = verts.len();
        for (x, z) in [(-64., -64.), (64., -64.), (-64., 64.), (64., 64.)] {
            verts.push([x, z, 0., 2., 0., 0., 0., 1.]);
        }
        quad(k, k + 1, k + 2, k + 3);
        let buffer = |label, contents, usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            })
        };
        Self {
            shape,
            vertices: buffer(
                "Terrain vertices",
                bytemuck::cast_slice(&verts),
                wgpu::BufferUsages::VERTEX,
            ),
            indices: buffer(
                "Terrain indices",
                bytemuck::cast_slice(&indices),
                wgpu::BufferUsages::INDEX,
            ),
            count: indices.len() as u32,
        }
    }
}
pub(crate) struct Attachments {
    pub(crate) size: (u32, u32),
    pub(crate) depth: wgpu::TextureView,
    pub(crate) color: wgpu::TextureView,
}
impl Attachments {
    pub(crate) fn new(device: &wgpu::Device, width: u32, height: u32) -> Self {
        let attachment = |format| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("Terrain MSAA attachment"),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: SAMPLES,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
                .create_view(&Default::default())
        };
        Self {
            size: (width, height),
            depth: attachment(DEPTH),
            color: attachment(GpuFrame::FORMAT),
        }
    }
}

pub(super) struct Resources {
    device: wgpu::Device,
    mesh: Option<Mesh>,
    attachments: Attachments,
    pipeline: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    group: wgpu::BindGroup,
}

impl Resources {
    fn new(device: &wgpu::Device, width: u32, height: u32) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Astra terrain"),
            source: wgpu::ShaderSource::Wgsl(include_str!("relief.wgsl").into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Terrain"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0=>Float32x4,1=>Float32x4],
                })],
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: SAMPLES,
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: GpuFrame::FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Camera and surface"),
            size: 5 * 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Terrain settings"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });
        Self {
            device: device.clone(),
            mesh: None,
            attachments: Attachments::new(device, width, height),
            pipeline,
            uniforms,
            group,
        }
    }
}

pub(super) fn draw(resources: &mut Option<Resources>, scene: &Scene, frame: GpuFrame<'_>) {
    let device = &frame.gpu.device;
    let (width, height) = (frame.target.width, frame.target.height);
    if resources.as_ref().is_some_and(|s| s.device != *device) {
        *resources = None;
    }
    let res = resources.get_or_insert_with(|| Resources::new(device, width, height));
    if res.attachments.size != (width, height) {
        res.attachments = Attachments::new(device, width, height);
    }
    if let Some(shape) = scene.shape
        && res.mesh.as_ref().is_none_or(|mesh| mesh.shape != shape)
    {
        res.mesh = Some(Mesh::new(device, shape));
    }
    let c = scene.camera;
    let (w, h) = (width as f32, height as f32);
    let scale = c.zoom * (w / 1.58).min(h / (0.72 + 0.86 * c.pitch.sin()));
    let bg = scene.background;
    let grid = scene.grid;
    let data = [
        [scale / w, scale / h, 2. * c.pan.x, -2. * c.pan.y],
        [c.yaw.cos(), c.yaw.sin(), c.pitch.cos(), c.pitch.sin()],
        [scene.water, scene.interval, scene.height * 0.65, scene.sun],
        [bg.r, bg.g, bg.b, 1.],
        [grid.r, grid.g, grid.b, 1.],
    ];
    frame
        .gpu
        .queue
        .write_buffer(&res.uniforms, 0, bytemuck::cast_slice(&data));
    let mut pass = frame
        .encoder
        .begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("3D terrain"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &res.attachments.color,
                resolve_target: Some(frame.target.view),
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: bg.r.into(),
                        g: bg.g.into(),
                        b: bg.b.into(),
                        a: 1.,
                    }),
                    store: wgpu::StoreOp::Discard,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &res.attachments.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
    if let Some(mesh) = &res.mesh
        && scene.shape.is_some()
    {
        pass.set_pipeline(&res.pipeline);
        pass.set_bind_group(0, &res.group, &[]);
        pass.set_vertex_buffer(0, mesh.vertices.slice(..));
        pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..mesh.count, 0, 0..1);
    }
}
