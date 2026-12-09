use std::borrow::Cow;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use resonance_scenes::network::{Link, MAX_INSTANCES, MAX_NODES, Network};
use wgpu::*;

use crate::{Frame, NETWORK_SHADER, TERRAIN_SHADER};

const DEPTH: TextureFormat = TextureFormat::Depth24Plus;

pub struct Terrain {
    state: TerrainState,
    pipeline: RenderPipeline,
    buffer: Buffer,
    resources: BindGroup,
    depth: Option<(u32, u32, TextureView)>,
    sample: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct TerrainState {
    camera: [[f32; 4]; 4],
    history: [[f32; 4]; 128],
}

impl Terrain {
    pub fn create(device: &Device, frame: &BindGroupLayout, format: TextureFormat) -> Self {
        let layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("Horizon history layout"),
            entries: &[BindGroupLayoutEntry {
                binding: 0,
                visibility: ShaderStages::VERTEX,
                ty: BindingType::Buffer {
                    ty: BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: BufferSize::new(size_of::<TerrainState>() as u64),
                },
                count: None,
            }],
        });
        let buffer = device.create_buffer(&BufferDescriptor {
            label: Some("Horizon spectral history"),
            size: size_of::<TerrainState>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let resources = device.create_bind_group(&BindGroupDescriptor {
            label: Some("Horizon history"),
            layout: &layout,
            entries: &[BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        let pipeline = GeometryDescriptor {
            source: TERRAIN_SHADER,
            name: "Horizon mesh",
            entry: ["terrain_mesh", "terrain_surface"],
            layout: &[Some(frame), Some(&layout)],
            vertices: &[],
            depth: Some(DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(CompareFunction::Less),
                stencil: StencilState::default(),
                bias: DepthBiasState::default(),
            }),
            color: ColorTargetState {
                format,
                blend: None,
                write_mask: ColorWrites::ALL,
            },
        }
        .build(device);
        Self {
            state: TerrainState::zeroed(),
            pipeline,
            buffer,
            resources,
            depth: None,
            sample: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.state.history.fill([0.0; 4]);
        self.sample = 0.0;
        self.depth = None;
    }

    pub fn update(
        &mut self,
        device: &Device,
        queue: &Queue,
        data: &Frame,
        width: u32,
        height: u32,
    ) {
        if self
            .depth
            .as_ref()
            .is_none_or(|(w, h, _)| (*w, *h) != (width, height))
        {
            let view = device
                .create_texture(&TextureDescriptor {
                    label: Some("Horizon depth"),
                    size: Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format: DEPTH,
                    usage: TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                })
                .create_view(&TextureViewDescriptor::default());
            self.depth = Some((width, height, view));
        }
        self.sample += data.clock[1];
        if self.sample >= 0.065 {
            self.sample %= 0.065;
            self.state.history.copy_within(0..120, 8);
            for i in 0..32 {
                self.state.history[i / 4][i % 4] = data.spectrum[i][1];
            }
        }
        let aspect = width as f32 / height as f32;
        let orbit = data.pointer[3];
        let view = Mat4::look_at_rh(
            Vec3::new(orbit.sin() * 2.5, 4.78 + data.scene[2] * 3.5, 0.25),
            Vec3::new(
                orbit.sin() * 5.6 - data.look[0] * 11.0,
                0.55 + data.look[1] * 9.0,
                -18.0,
            ),
            Vec3::Y,
        );
        let projection = if data.scene[0] < 0.5 {
            Mat4::perspective_rh(58_f32.to_radians(), aspect, 0.1, 128.0)
        } else {
            Mat4::orthographic_rh(-11.0 * aspect, 11.0 * aspect, -7.5, 7.5, 0.1, 128.0)
        };
        self.state.camera = (projection * view).to_cols_array_2d();
        queue.write_buffer(&self.buffer, 0, bytemuck::bytes_of(&self.state));
    }

    pub fn render(
        &self,
        encoder: &mut CommandEncoder,
        uniforms: &BindGroup,
        target: &TextureView,
        frame: &Frame,
    ) {
        let Some((_, _, depth)) = &self.depth else {
            return;
        };
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("Horizon terrain with depth"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(Operations {
                    load: LoadOp::Clear(1.0),
                    store: StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, uniforms, &[]);
        pass.set_bind_group(1, &self.resources, &[]);
        let density = (frame.scene[1] as u32).clamp(16, 84);
        pass.draw(0..density * density * 6, 0..1);
    }
}

pub struct Synapse {
    pipeline: RenderPipeline,
    buffer: Buffer,
    network: Network,
    seed: u32,
    count: u32,
}

impl Synapse {
    pub fn create(device: &Device, frame: &BindGroupLayout, format: TextureFormat) -> Self {
        let pipeline = GeometryDescriptor {
            source: NETWORK_SHADER,
            name: "Synapse instances",
            entry: ["network_geometry", "network_ink"],
            layout: &[Some(frame)],
            vertices: &[Some(VertexBufferLayout {
                array_stride: size_of::<Link>() as u64,
                step_mode: VertexStepMode::Instance,
                attributes: &vertex_attr_array![0 => Float32x4, 1 => Float32x4],
            })],
            depth: None,
            color: ColorTargetState {
                format,
                blend: Some(BlendState {
                    color: BlendComponent {
                        src_factor: BlendFactor::One,
                        dst_factor: BlendFactor::One,
                        operation: BlendOperation::Add,
                    },
                    alpha: BlendComponent::REPLACE,
                }),
                write_mask: ColorWrites::COLOR,
            },
        }
        .build(device);
        let buffer = device.create_buffer(&BufferDescriptor {
            label: Some("Synapse node and link instances"),
            size: (MAX_INSTANCES * size_of::<Link>()) as u64,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            pipeline,
            buffer,
            network: Network::new(1),
            seed: 1,
            count: 0,
        }
    }

    pub fn update(&mut self, queue: &Queue, frame: &Frame) {
        let seed = (frame.settings[3] * 16_777_215.0) as u32;
        if self.seed != seed {
            self.network = Network::new(seed);
            self.seed = seed;
        }
        let density = (frame.scene[1] as usize).clamp(32, MAX_NODES);
        let radius = 0.07
            + frame.scene[0] * 0.028
            + frame.scene[2] * 0.13
            + frame.low[1] * frame.settings[0] * 0.045;
        let links = self
            .network
            .update(frame.clock[0] * frame.settings[1], radius, density);
        queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(links));
        self.count = links.len() as u32;
    }

    pub fn render(&self, pass: &mut RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        pass.set_vertex_buffer(0, self.buffer.slice(..));
        pass.draw(0..6, 0..self.count);
    }
}

struct GeometryDescriptor<'a> {
    source: &'a str,
    name: &'a str,
    entry: [&'a str; 2],
    layout: &'a [Option<&'a BindGroupLayout>],
    vertices: &'a [Option<VertexBufferLayout<'a>>],
    depth: Option<DepthStencilState>,
    color: ColorTargetState,
}

impl GeometryDescriptor<'_> {
    fn build(self, device: &Device) -> RenderPipeline {
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some(self.name),
            source: ShaderSource::Wgsl(Cow::Borrowed(self.source)),
        });
        let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some(self.name),
            bind_group_layouts: self.layout,
            immediate_size: 0,
        });
        device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some(self.name),
            layout: Some(&layout),
            vertex: VertexState {
                module: &module,
                entry_point: Some(self.entry[0]),
                compilation_options: PipelineCompilationOptions::default(),
                buffers: self.vertices,
            },
            fragment: Some(FragmentState {
                module: &module,
                entry_point: Some(self.entry[1]),
                compilation_options: PipelineCompilationOptions::default(),
                targets: &[Some(self.color)],
            }),
            primitive: PrimitiveState::default(),
            depth_stencil: self.depth,
            multisample: MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        })
    }
}
