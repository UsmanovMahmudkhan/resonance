mod fluid;
mod geometry;

use fluid::Fluid;
use geometry::{Synapse, Terrain};
mod particles;
mod post;
mod timer;

use particles::{MAX_PARTICLES, ParticlePipeline};
use std::borrow::Cow;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use web_sys::HtmlCanvasElement;
use wgpu::*;

use crate::{FRAME_SHADER, Frame};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    WebGpu,
    WebGl,
}

impl Tier {
    pub const fn name(self) -> &'static str {
        match self {
            Self::WebGpu => "WebGPU",
            Self::WebGl => "WebGL2",
        }
    }

    fn backends(self) -> Backends {
        match self {
            Self::WebGpu => Backends::BROWSER_WEBGPU,
            Self::WebGl => Backends::GL,
        }
    }
}

pub struct Gpu {
    pub tier: Tier,
    pub adapter_name: String,
    pub canvas: HtmlCanvasElement,
    device: Device,
    queue: Queue,
    surface: Surface<'static>,
    config: SurfaceConfiguration,
    buffer: Buffer,
    binding: BindGroup,
    pipeline: RenderPipeline,
    lost: Arc<AtomicBool>,
    particles: Option<ParticlePipeline>,
    graph: Option<post::RenderGraph>,
    fluid: Option<Fluid>,
    last_scene: u32,
    terrain: Terrain,
    synapse: Synapse,
    timer: Option<timer::GpuTimer>,
}

impl Gpu {
    pub async fn create(canvas: HtmlCanvasElement, tier: Tier) -> Result<Self, String> {
        if tier == Tier::WebGpu && !util::is_browser_webgpu_supported().await {
            return Err("No WebGPU adapter available".into());
        }
        let instance = Instance::new(InstanceDescriptor {
            backends: tier.backends(),
            ..InstanceDescriptor::new_without_display_handle()
        });
        let surface = instance
            .create_surface(SurfaceTarget::Canvas(canvas.clone()))
            .map_err(|error| error.to_string())?;
        let adapter = instance
            .request_adapter(&RequestAdapterOptions {
                power_preference: PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
                ..Default::default()
            })
            .await
            .map_err(|error| format!("No {} surface adapter available: {error}", tier.name()))?;
        let adapter_name = adapter.get_info().name;
        let limits = if tier == Tier::WebGl {
            Limits {
                max_color_attachments: 1,
                ..Limits::downlevel_webgl2_defaults()
            }
        } else {
            Limits::downlevel_defaults()
        }
        .using_resolution(adapter.limits());
        let timestamps =
            tier == Tier::WebGpu && adapter.features().contains(Features::TIMESTAMP_QUERY);
        let (device, queue) = adapter
            .request_device(&DeviceDescriptor {
                label: Some("RESONANCE"),
                required_features: if timestamps {
                    Features::TIMESTAMP_QUERY
                } else {
                    Features::empty()
                },
                required_limits: limits,
                memory_hints: MemoryHints::Performance,
                ..Default::default()
            })
            .await
            .map_err(|error| error.to_string())?;
        let config = surface
            .get_default_config(&adapter, canvas.width().max(1), canvas.height().max(1))
            .ok_or_else(|| "No presentation format available".to_string())?;
        let lost = Arc::new(AtomicBool::new(false));
        let notify = lost.clone();
        device.set_device_lost_callback(move |_, _| notify.store(true, Ordering::Relaxed));
        let validation = device.push_error_scope(ErrorFilter::Validation);
        surface.configure(&device, &config);
        let buffer = device.create_buffer(&BufferDescriptor {
            label: Some("Frame uniform"),
            size: std::mem::size_of::<Frame>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("Frame"),
            entries: &[BindGroupLayoutEntry {
                binding: 0,
                visibility: ShaderStages::VERTEX_FRAGMENT | ShaderStages::COMPUTE,
                ty: BindingType::Buffer {
                    ty: BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: BufferSize::new(std::mem::size_of::<Frame>() as u64),
                },
                count: None,
            }],
        });
        let binding = device.create_bind_group(&BindGroupDescriptor {
            label: Some("Frame"),
            layout: &layout,
            entries: &[BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("Viewport pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("Viewport WGSL"),
            source: ShaderSource::Wgsl(Cow::Borrowed(FRAME_SHADER)),
        });
        let graph =
            (tier == Tier::WebGpu).then(|| post::RenderGraph::new(&device, &layout, config.format));
        let scene_format = if graph.is_some() {
            post::FORMAT
        } else {
            config.format
        };
        let pipeline =
            fullscreen_pipeline(&device, &pipeline_layout, &shader, "viewport", scene_format);
        let particles = (tier == Tier::WebGpu)
            .then(|| ParticlePipeline::create(&device, &layout, scene_format));
        let fluid = (tier == Tier::WebGpu).then(|| Fluid::new(&device, &layout, scene_format));
        let terrain = Terrain::create(&device, &layout, scene_format);
        let synapse = Synapse::create(&device, &layout, scene_format);
        let timer = timestamps.then(|| timer::GpuTimer::new(&device, &queue));
        if let Some(error) = validation.pop().await {
            return Err(error.to_string());
        }
        Ok(Self {
            tier,
            adapter_name,
            canvas,
            device,
            queue,
            surface,
            config,
            buffer,
            binding,
            pipeline,
            lost,
            particles,
            graph,
            fluid,
            last_scene: 0,
            terrain,
            synapse,
            timer,
        })
    }

    pub fn scene_gpu_ms(&self) -> Option<f64> {
        self.timer.as_ref().and_then(timer::GpuTimer::duration)
    }

    pub fn resolution(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    pub fn render(&mut self, frame: &Frame, width: u32, height: u32) -> bool {
        if self.lost.load(Ordering::Relaxed) {
            return false;
        }
        let limit = self.device.limits().max_texture_dimension_2d;
        let width = width.clamp(1, limit);
        let height = height.clamp(1, limit);
        if self.resolution() != (width, height) {
            self.canvas.set_width(width);
            self.canvas.set_height(height);
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.device, &self.config);
        }
        let target = match self.surface.get_current_texture() {
            CurrentSurfaceTexture::Success(target) | CurrentSurfaceTexture::Suboptimal(target) => {
                target
            }
            CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&self.device, &self.config);
                return true;
            }
            CurrentSurfaceTexture::Timeout | CurrentSurfaceTexture::Occluded => return true,
            CurrentSurfaceTexture::Lost | CurrentSurfaceTexture::Validation => return false,
        };
        let view = target
            .texture
            .create_view(&TextureViewDescriptor::default());
        self.queue
            .write_buffer(&self.buffer, 0, bytemuck::bytes_of(frame));
        let mut encoder = self
            .device
            .create_command_encoder(&CommandEncoderDescriptor {
                label: Some("RESONANCE frame"),
            });
        if let Some(graph) = &mut self.graph {
            graph.resize(
                &self.device,
                width,
                height,
                (frame.scene[3] as u32).clamp(2, 6),
                frame.post[1] > 0.01 && frame.post[3] < 0.5 && frame.view[3] == 0.0,
            );
        }
        let scene_view = self
            .graph
            .as_ref()
            .and_then(post::RenderGraph::scene_target)
            .unwrap_or(&view);
        let count = (frame.scene[1] as u32).clamp(128, MAX_PARTICLES);
        let particles = self.particles.as_mut().filter(|_| frame.view[3] == 0.0);
        if let Some(particles) = particles {
            particles.simulate(
                &self.queue,
                &mut encoder,
                &self.binding,
                count,
                (frame.settings[3] * 16_777_215.0) as u32,
                frame.scene[0] > 0.5,
            );
        }
        let scene = frame.view[3] as u32;
        if let Some(fluid) = &mut self.fluid {
            if scene == 2 {
                fluid.simulate(&self.device, &mut encoder, frame, &self.binding);
            } else if self.last_scene == 2 {
                fluid.reset();
            }
        }
        if scene == 3 {
            self.terrain
                .update(&self.device, &self.queue, frame, width, height);
        } else if self.last_scene == 3 {
            self.terrain.reset();
        }
        if scene == 5 {
            self.synapse.update(&self.queue, frame);
        }
        self.last_scene = scene;
        let sample = self.timer.as_mut().is_some_and(timer::GpuTimer::sample);
        let timer = self.timer.as_ref().filter(|_| sample);
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("Viewport"),
                timestamp_writes: timer.map(timer::GpuTimer::timestamps),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: scene_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color::BLACK),
                        store: StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_bind_group(0, &self.binding, &[]);
            if scene == 2
                && let Some(fluid) = &self.fluid
            {
                fluid.render(&mut pass);
            } else {
                pass.set_pipeline(&self.pipeline);
                pass.draw(0..3, 0..1);
            }
            if frame.view[3] == 0.0
                && let Some(particles) = &self.particles
            {
                particles.draw(&mut pass, count);
            }
            if scene == 5 {
                self.synapse.render(&mut pass);
            }
        }
        if scene == 3 {
            self.terrain
                .render(&mut encoder, &self.binding, scene_view, frame);
        }
        if let Some(graph) = &mut self.graph {
            graph.execute(&mut encoder, frame, &self.binding, &view);
        }
        if let Some(timer) = timer {
            timer.resolve(&mut encoder);
        }
        self.queue.submit([encoder.finish()]);
        if let Some(timer) = timer {
            timer.read();
        }
        self.queue.present(target);
        true
    }
}

fn fullscreen_pipeline(
    device: &Device,
    layout: &PipelineLayout,
    module: &ShaderModule,
    fragment: &str,
    format: TextureFormat,
) -> RenderPipeline {
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some(fragment),
        layout: Some(layout),
        vertex: VertexState {
            module,
            entry_point: Some("quad"),
            compilation_options: PipelineCompilationOptions::default(),
            buffers: &[],
        },
        fragment: Some(FragmentState {
            module,
            entry_point: Some(fragment),
            compilation_options: PipelineCompilationOptions::default(),
            targets: &[Some(ColorTargetState {
                format,
                blend: None,
                write_mask: ColorWrites::ALL,
            })],
        }),
        primitive: PrimitiveState::default(),
        depth_stencil: None,
        multisample: MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}
