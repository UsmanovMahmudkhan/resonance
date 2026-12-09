use std::borrow::Cow;
use wgpu::*;

use crate::{Frame, POST_SHADER};

use super::fullscreen_pipeline;

pub const FORMAT: TextureFormat = TextureFormat::Rgba16Float;

pub(super) fn uses_feedback(frame: &Frame) -> bool {
    use resonance_scenes::SceneId;
    let scene = frame.view[3] as u8;
    frame.post[1] > 0.01
        && frame.post[3] < 0.5
        && (scene == SceneId::Singularity as u8 || scene == SceneId::FractalBloom as u8)
}

pub struct RenderGraph {
    layout: BindGroupLayout,
    sampler: Sampler,
    emissive: RenderPipeline,
    horizontal: RenderPipeline,
    vertical: RenderPipeline,
    feedback: RenderPipeline,
    present: RenderPipeline,
    targets: Option<Targets>,
    cursor: usize,
    history_valid: bool,
    last_scene: u32,
}

struct Targets {
    extent: [u32; 4],
    color: TextureView,
    bloom: [TextureView; 2],
    history: [TextureView; 2],
    extract: BindGroup,
    blur: [BindGroup; 2],
    accumulate: [BindGroup; 2],
    composite: [BindGroup; 3],
}

impl RenderGraph {
    pub fn new(device: &Device, frame: &BindGroupLayout, surface: TextureFormat) -> Self {
        let texture = |binding| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Texture {
                sample_type: TextureSampleType::Float { filterable: true },
                view_dimension: TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("Post-process inputs"),
            entries: &[
                BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Sampler(SamplerBindingType::Filtering),
                    count: None,
                },
                texture(1),
                texture(2),
            ],
        });
        let sampler = device.create_sampler(&SamplerDescriptor {
            label: Some("Post-process linear sampler"),
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        });
        let pipeline_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("Post-process layout"),
            bind_group_layouts: &[Some(frame), Some(&layout)],
            immediate_size: 0,
        });
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("Bloom, feedback, and tone mapping"),
            source: ShaderSource::Wgsl(Cow::Borrowed(POST_SHADER)),
        });
        let pipeline =
            |entry, format| fullscreen_pipeline(device, &pipeline_layout, &module, entry, format);
        Self {
            emissive: pipeline("emissive", FORMAT),
            horizontal: pipeline("blur_horizontal", FORMAT),
            vertical: pipeline("blur_vertical", FORMAT),
            feedback: pipeline("history", FORMAT),
            present: pipeline(
                if surface.is_srgb() {
                    "present_srgb"
                } else {
                    "present_linear"
                },
                surface,
            ),
            layout,
            sampler,
            targets: None,
            cursor: 0,
            history_valid: false,
            last_scene: u32::MAX,
        }
    }

    pub fn resize(
        &mut self,
        device: &Device,
        width: u32,
        height: u32,
        downsample: u32,
        trails: bool,
    ) {
        let extent = [width, height, downsample.max(2), u32::from(trails)];
        if self
            .targets
            .as_ref()
            .is_some_and(|targets| targets.extent == extent)
        {
            return;
        }
        let color = texture(device, "Scene HDR", width, height);
        let history = std::array::from_fn(|_| {
            texture(
                device,
                "Feedback history",
                if trails { width } else { 1 },
                if trails { height } else { 1 },
            )
        });
        let bloom = std::array::from_fn(|_| {
            texture(
                device,
                "Bloom",
                width.div_ceil(extent[2]),
                height.div_ceil(extent[2]),
            )
        });
        let bind = |a: &TextureView, b: &TextureView| {
            device.create_bind_group(&BindGroupDescriptor {
                label: Some("Post-process textures"),
                layout: &self.layout,
                entries: &[
                    BindGroupEntry {
                        binding: 0,
                        resource: BindingResource::Sampler(&self.sampler),
                    },
                    BindGroupEntry {
                        binding: 1,
                        resource: BindingResource::TextureView(a),
                    },
                    BindGroupEntry {
                        binding: 2,
                        resource: BindingResource::TextureView(b),
                    },
                ],
            })
        };
        self.targets = Some(Targets {
            extent,
            extract: bind(&color, &color),
            blur: std::array::from_fn(|i| bind(&bloom[i], &bloom[i])),
            accumulate: std::array::from_fn(|i| bind(&color, &history[i])),
            composite: [
                bind(&color, &bloom[0]),
                bind(&history[0], &bloom[0]),
                bind(&history[1], &bloom[0]),
            ],
            color,
            bloom,
            history,
        });
        self.history_valid = false;
    }

    pub fn scene_target(&self) -> Option<&TextureView> {
        self.targets.as_ref().map(|targets| &targets.color)
    }

    pub fn execute(
        &mut self,
        encoder: &mut CommandEncoder,
        frame: &Frame,
        uniforms: &BindGroup,
        target: &TextureView,
    ) {
        let Some(targets) = &self.targets else {
            return;
        };
        if frame.post[0] > 0.001 {
            draw(
                encoder,
                &self.emissive,
                uniforms,
                &targets.extract,
                &targets.bloom[0],
            );
            draw(
                encoder,
                &self.horizontal,
                uniforms,
                &targets.blur[0],
                &targets.bloom[1],
            );
            draw(
                encoder,
                &self.vertical,
                uniforms,
                &targets.blur[1],
                &targets.bloom[0],
            );
        }
        let scene = frame.view[3] as u32;
        let mut composite = 0;
        if uses_feedback(frame) {
            if self.last_scene != scene || !self.history_valid {
                for view in &targets.history {
                    encoder.begin_render_pass(&RenderPassDescriptor {
                        label: Some("Clear inactive feedback"),
                        color_attachments: &[Some(attachment(view))],
                        ..Default::default()
                    });
                }
                self.history_valid = true;
            }
            let next = self.cursor ^ 1;
            draw(
                encoder,
                &self.feedback,
                uniforms,
                &targets.accumulate[self.cursor],
                &targets.history[next],
            );
            self.cursor = next;
            composite = next + 1;
        } else {
            self.history_valid = false;
        }
        self.last_scene = scene;
        draw(
            encoder,
            &self.present,
            uniforms,
            &targets.composite[composite],
            target,
        );
    }
}

fn texture(device: &Device, label: &str, width: u32, height: u32) -> TextureView {
    device
        .create_texture(&TextureDescriptor {
            label: Some(label),
            size: Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: FORMAT,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&TextureViewDescriptor::default())
}

fn attachment(view: &TextureView) -> RenderPassColorAttachment<'_> {
    RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: Operations {
            load: LoadOp::Clear(Color::BLACK),
            store: StoreOp::Store,
        },
    }
}

fn draw(
    encoder: &mut CommandEncoder,
    pipeline: &RenderPipeline,
    uniforms: &BindGroup,
    input: &BindGroup,
    target: &TextureView,
) {
    let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some("Post-process pass"),
        color_attachments: &[Some(attachment(target))],
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, uniforms, &[]);
    pass.set_bind_group(1, input, &[]);
    pass.draw(0..3, 0..1);
}
