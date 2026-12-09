use resonance_scenes::{Particle, particles};
use std::borrow::Cow;
use wgpu::*;

use crate::PARTICLE_SHADER;

pub const MAX_PARTICLES: u32 = 64_000;

pub struct ParticlePipeline {
    simulation: ComputePipeline,
    pipeline: RenderPipeline,
    buffer: Buffer,
    state: BindGroup,
    variant: (u32, bool),
}

impl ParticlePipeline {
    pub fn create(device: &Device, frame_layout: &BindGroupLayout, format: TextureFormat) -> Self {
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("Singularity shader"),
            source: ShaderSource::Wgsl(Cow::Borrowed(PARTICLE_SHADER)),
        });
        let buffer = device.create_buffer(&BufferDescriptor {
            label: Some("Singularity particle state"),
            size: u64::from(MAX_PARTICLES) * size_of::<Particle>() as u64,
            usage: BufferUsages::STORAGE | BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("Particle state"),
            entries: &[BindGroupLayoutEntry {
                binding: 0,
                visibility: ShaderStages::COMPUTE,
                ty: BindingType::Buffer {
                    ty: BufferBindingType::Storage { read_only: false },
                    has_dynamic_offset: false,
                    min_binding_size: BufferSize::new(size_of::<Particle>() as u64),
                },
                count: None,
            }],
        });
        let state = device.create_bind_group(&BindGroupDescriptor {
            label: Some("Particle state"),
            layout: &layout,
            entries: &[BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("Particle compute layout"),
            bind_group_layouts: &[Some(frame_layout), Some(&layout)],
            immediate_size: 0,
        });
        let simulation = device.create_compute_pipeline(&ComputePipelineDescriptor {
            label: Some("Gravity and curl motion"),
            layout: Some(&layout),
            module: &module,
            entry_point: Some("gravity"),
            compilation_options: PipelineCompilationOptions::default(),
            cache: None,
        });
        let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("Particle render layout"),
            bind_group_layouts: &[Some(frame_layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("Particle quads"),
            layout: Some(&layout),
            vertex: VertexState {
                module: &module,
                entry_point: Some("spark"),
                compilation_options: PipelineCompilationOptions::default(),
                buffers: &[Some(VertexBufferLayout {
                    array_stride: size_of::<Particle>() as u64,
                    step_mode: VertexStepMode::Instance,
                    attributes: &vertex_attr_array![0 => Float32x4, 1 => Float32x4],
                })],
            },
            fragment: Some(FragmentState {
                module: &module,
                entry_point: Some("sparkle"),
                compilation_options: PipelineCompilationOptions::default(),
                targets: &[Some(ColorTargetState {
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
                })],
            }),
            primitive: PrimitiveState::default(),
            depth_stencil: None,
            multisample: MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        Self {
            simulation,
            pipeline,
            buffer,
            state,
            variant: (0, false),
        }
    }

    pub fn simulate(
        &mut self,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        frame: &BindGroup,
        count: u32,
        seed: u32,
        spherical: bool,
    ) {
        let variant = (seed.max(1), spherical);
        if variant != self.variant {
            let points = particles(MAX_PARTICLES as usize, variant.0, spherical);
            queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&points));
            self.variant = variant;
        }
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("Singularity gravity"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.simulation);
        pass.set_bind_group(0, frame, &[]);
        pass.set_bind_group(1, &self.state, &[]);
        pass.dispatch_workgroups(count.div_ceil(128), 1, 1);
    }

    pub fn draw(&self, pass: &mut RenderPass<'_>, count: u32) {
        pass.set_pipeline(&self.pipeline);
        pass.set_vertex_buffer(0, self.buffer.slice(..));
        pass.draw(0..6, 0..count);
    }
}
