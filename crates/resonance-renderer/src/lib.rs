use bytemuck::{Pod, Zeroable};
use resonance_dsp::features::{AudioFeatures, BARS};

#[cfg(target_arch = "wasm32")]
pub mod gpu;

pub const FRAME_SHADER: &str = concat!(
    include_str!("../../../shaders/common/frame.wgsl"),
    "\n",
    include_str!("../../../shaders/scenes/spectrum.wgsl"),
    "\n",
    include_str!("../../../shaders/scenes/advanced.wgsl"),
    "\n",
    include_str!("../../../shaders/scenes/fractal.wgsl"),
    "\n",
    include_str!("../../../shaders/scenes/viewport.wgsl")
);

pub const PARTICLE_SHADER: &str = concat!(
    include_str!("../../../shaders/common/frame.wgsl"),
    "\n",
    include_str!("../../../shaders/compute/particles.wgsl")
);

pub const POST_SHADER: &str = concat!(
    include_str!("../../../shaders/common/frame.wgsl"),
    "\n",
    include_str!("../../../shaders/postprocess/post.wgsl")
);

pub const FLUID_SHADER: &str = concat!(
    include_str!("../../../shaders/common/frame.wgsl"),
    "\n",
    include_str!("../../../shaders/compute/fluid.wgsl")
);

pub const FLUID_DISPLAY_SHADER: &str = concat!(
    include_str!("../../../shaders/common/frame.wgsl"),
    "\n",
    include_str!("../../../shaders/scenes/fluid-display.wgsl")
);

pub const TERRAIN_SHADER: &str = concat!(
    include_str!("../../../shaders/common/frame.wgsl"),
    "\n",
    include_str!("../../../shaders/scenes/terrain.wgsl")
);

pub const NETWORK_SHADER: &str = concat!(
    include_str!("../../../shaders/common/frame.wgsl"),
    "\n",
    include_str!("../../../shaders/scenes/network.wgsl")
);

#[repr(C, align(16))]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Frame {
    pub clock: [f32; 4],
    pub view: [f32; 4],
    pub settings: [f32; 4],
    pub pointer: [f32; 4],
    pub levels: [f32; 4],
    pub low: [f32; 4],
    pub high: [f32; 4],
    pub spectral: [f32; 4],
    pub post: [f32; 4],
    pub scene: [f32; 4],
    pub look: [f32; 4],
    pub colors: [[f32; 4]; 2],
    pub spectrum: [[f32; 4]; BARS / 4],
    pub wave: [[f32; 4]; BARS / 4],
}

impl Frame {
    pub fn new() -> Self {
        Self::zeroed()
    }

    pub fn set_audio(&mut self, audio: &AudioFeatures) {
        self.levels = [audio.rms, audio.peak, audio.beat, audio.phase];
        self.low.copy_from_slice(&audio.bands[..4]);
        self.high[..3].copy_from_slice(&audio.bands[4..]);
        self.high[3] = audio.tempo.unwrap_or(0.0);
        self.spectral = [
            audio.centroid_hz,
            audio.flux,
            audio.rolloff_hz,
            audio.flatness,
        ];
        bytemuck::cast_slice_mut(&mut self.spectrum).copy_from_slice(&audio.spectrum);
        bytemuck::cast_slice_mut(&mut self.wave).copy_from_slice(&audio.waveform);
    }
}

impl Default for Frame {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn validate(source: &str) -> naga::Module {
        let module = naga::front::wgsl::parse_str(source)
            .unwrap_or_else(|error| panic!("{}", error.emit_to_string(source)));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap_or_else(|error| panic!("{}", error.emit_to_string(source)));
        module
    }

    #[test]
    fn particle_shader_validates() {
        validate(PARTICLE_SHADER);
    }

    #[test]
    fn post_shader_validates() {
        validate(POST_SHADER);
    }

    #[test]
    fn fluid_shaders_validate() {
        validate(FLUID_SHADER);
        validate(FLUID_DISPLAY_SHADER);
    }

    #[test]
    fn advanced_geometry_validates() {
        validate(NETWORK_SHADER);
        validate(TERRAIN_SHADER);
    }

    #[test]
    fn frame_uniform_matches_wgsl() {
        let module = validate(FRAME_SHADER);
        let (_, ty) = module
            .types
            .iter()
            .find(|(_, ty)| ty.name.as_deref() == Some("Frame"))
            .unwrap();
        let naga::TypeInner::Struct { members, span } = &ty.inner else {
            panic!("expected Frame struct")
        };
        assert_eq!(*span as usize, std::mem::size_of::<Frame>());
        assert_eq!(std::mem::align_of::<Frame>(), 16);
        assert_eq!(
            members[12].offset as usize,
            std::mem::offset_of!(Frame, spectrum)
        );
        assert_eq!(
            members[13].offset as usize,
            std::mem::offset_of!(Frame, wave)
        );
    }
}
