use std::borrow::Cow;
use wgpu::*;

use super::fullscreen_pipeline;
use crate::{FLUID_DISPLAY_SHADER, FLUID_SHADER, Frame};

const FORMAT: TextureFormat = TextureFormat::Rgba16Float;

pub struct Fluid {
    update: [ComputePipeline; 4],
    draw: RenderPipeline,
    compute_layout: BindGroupLayout,
    render_layout: BindGroupLayout,
    sampler: Sampler,
    buffers: Option<Buffers>,
    state: usize,
}

struct Buffers {
    resolution: u32,
    advection: [BindGroup; 2],
    divergence: [BindGroup; 2],
    jacobi: [[BindGroup; 2]; 2],
    projection: [[BindGroup; 2]; 2],
    preview: [BindGroup; 2],
}

impl Fluid {
    pub fn new(device: &Device, frame: &BindGroupLayout, format: TextureFormat) -> Self {
        let sample = |binding, visibility| BindGroupLayoutEntry {
            binding,
            visibility,
            ty: BindingType::Texture {
                sample_type: TextureSampleType::Float { filterable: true },
                view_dimension: TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let compute_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("Fluid state compute"),
            entries: &[
                sample(0, ShaderStages::COMPUTE),
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::COMPUTE,
                    ty: BindingType::StorageTexture {
                        access: StorageTextureAccess::WriteOnly,
                        format: FORMAT,
                        view_dimension: TextureViewDimension::D2,
                    },
                    count: None,
                },
                sample(2, ShaderStages::COMPUTE),
            ],
        });
        let render_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("Fluid display input"),
            entries: &[
                sample(0, ShaderStages::FRAGMENT),
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Sampler(SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let compute_pipeline_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("Fluid compute layout"),
            bind_group_layouts: &[Some(frame), Some(&compute_layout)],
            immediate_size: 0,
        });
        let display_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("Fluid display layout"),
            bind_group_layouts: &[Some(frame), Some(&render_layout)],
            immediate_size: 0,
        });
        let fluid = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("Fluid simulation"),
            source: ShaderSource::Wgsl(Cow::Borrowed(FLUID_SHADER)),
        });
        let display = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("Fluid dye"),
            source: ShaderSource::Wgsl(Cow::Borrowed(FLUID_DISPLAY_SHADER)),
        });
        let sampler = device.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        });
        let update = ["advect", "divergence", "jacobi", "project"].map(|entry| {
            device.create_compute_pipeline(&ComputePipelineDescriptor {
                label: Some(entry),
                module: &fluid,
                layout: Some(&compute_pipeline_layout),
                entry_point: Some(entry),
                compilation_options: PipelineCompilationOptions::default(),
                cache: None,
            })
        });
        Self {
            update,
            compute_layout,
            render_layout,
            sampler,
            buffers: None,
            state: 0,
            draw: fullscreen_pipeline(device, &display_layout, &display, "fluid_color", format),
        }
    }

    pub fn reset(&mut self) {
        self.buffers = None;
        self.state = 0;
    }

    fn resize(&mut self, device: &Device, resolution: u32) {
        if self
            .buffers
            .as_ref()
            .is_some_and(|buffers| buffers.resolution == resolution)
        {
            return;
        }
        let state: [_; 2] = std::array::from_fn(|_| field(device, resolution, "Velocity and dye"));
        let pressure: [_; 2] = std::array::from_fn(|_| field(device, resolution, "Pressure"));
        let compute = |input: &TextureView, output: &TextureView, auxiliary: &TextureView| {
            device.create_bind_group(&BindGroupDescriptor {
                label: Some("Fluid update textures"),
                layout: &self.compute_layout,
                entries: &[
                    BindGroupEntry {
                        binding: 0,
                        resource: BindingResource::TextureView(input),
                    },
                    BindGroupEntry {
                        binding: 1,
                        resource: BindingResource::TextureView(output),
                    },
                    BindGroupEntry {
                        binding: 2,
                        resource: BindingResource::TextureView(auxiliary),
                    },
                ],
            })
        };
        self.buffers = Some(Buffers {
            resolution,
            advection: std::array::from_fn(|i| compute(&state[i], &state[i ^ 1], &state[i])),
            divergence: std::array::from_fn(|i| compute(&state[i ^ 1], &state[i], &state[i ^ 1])),
            jacobi: std::array::from_fn(|s| {
                std::array::from_fn(|p| compute(&state[s], &pressure[p ^ 1], &pressure[p]))
            }),
            projection: std::array::from_fn(|s| {
                std::array::from_fn(|p| compute(&state[s], &state[s ^ 1], &pressure[p]))
            }),
            preview: std::array::from_fn(|i| {
                device.create_bind_group(&BindGroupDescriptor {
                    label: Some("Fluid display textures"),
                    layout: &self.render_layout,
                    entries: &[
                        BindGroupEntry {
                            binding: 0,
                            resource: BindingResource::TextureView(&state[i]),
                        },
                        BindGroupEntry {
                            binding: 1,
                            resource: BindingResource::Sampler(&self.sampler),
                        },
                    ],
                })
            }),
        });
        self.state = 0;
    }

    pub fn simulate(
        &mut self,
        device: &Device,
        encoder: &mut CommandEncoder,
        frame: &Frame,
        uniforms: &BindGroup,
    ) {
        let resolution = (frame.scene[1] as u32).clamp(64, 384);
        self.resize(device, resolution);
        let buffers = self.buffers.as_ref().expect("fluid fields were configured");
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("Fluid advection and pressure projection"),
            timestamp_writes: None,
        });
        let groups = resolution.div_ceil(8);
        pass.set_bind_group(0, uniforms, &[]);
        let mut step = |pipeline: &ComputePipeline, bindings: &BindGroup| {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(1, bindings, &[]);
            pass.dispatch_workgroups(groups, groups, 1);
        };
        let s = self.state;
        step(&self.update[0], &buffers.advection[s]);
        step(&self.update[1], &buffers.divergence[s]);
        let iterations = if resolution > 192 { 14 } else { 8 };
        for i in 0..iterations {
            step(&self.update[2], &buffers.jacobi[s][i % 2]);
        }
        step(&self.update[3], &buffers.projection[s][iterations % 2]);
        self.state ^= 1;
    }

    pub fn render(&self, pass: &mut RenderPass<'_>) {
        if let Some(buffers) = &self.buffers {
            pass.set_pipeline(&self.draw);
            pass.set_bind_group(1, &buffers.preview[self.state], &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

fn field(device: &Device, size: u32, label: &str) -> TextureView {
    device
        .create_texture(&TextureDescriptor {
            label: Some(label),
            size: Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: FORMAT,
            usage: TextureUsages::STORAGE_BINDING | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&TextureViewDescriptor::default())
}
