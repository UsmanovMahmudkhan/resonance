pub mod cycle;
pub mod network;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
#[serde(rename_all = "snake_case")]
pub enum SceneId {
    #[default]
    Singularity,
    Spectrum,
    Fluidity,
    Horizon,
    Infinity,
    Synapse,
    Morphosis,
    Aurora,
    FractalBloom,
}

impl SceneId {
    pub const ALL: [Self; 9] = [
        Self::Singularity,
        Self::Spectrum,
        Self::Fluidity,
        Self::Horizon,
        Self::Infinity,
        Self::Synapse,
        Self::Morphosis,
        Self::Aurora,
        Self::FractalBloom,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Singularity => "Singularity",
            Self::Spectrum => "Spectrum",
            Self::Fluidity => "Fluidity",
            Self::Horizon => "Horizon",
            Self::Infinity => "Infinity",
            Self::Synapse => "Synapse",
            Self::Morphosis => "Morphosis",
            Self::Aurora => "Aurora",
            Self::FractalBloom => "Fractal Bloom",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Singularity => "A particle field in orbit around a central attractor.",
            Self::Spectrum => "Logarithmic frequencies and live waveform.",
            Self::Fluidity => "Drag to stir an audio-reactive dye field.",
            Self::Horizon => "A landscape shaped by the spectral history.",
            Self::Infinity => "A light tunnel that bends with every beat.",
            Self::Synapse => "Pulses travel through an evolving network.",
            Self::Morphosis => "An iridescent sculpture reshaped by sound.",
            Self::Aurora => "Ribbons of light drift through a layered atmosphere.",
            Self::FractalBloom => "Audio bends a field of recursive filaments.",
        }
    }
}

#[derive(Clone, Copy)]
pub struct SceneControls {
    pub title: &'static str,
    pub variants: [&'static str; 2],
    pub detail: &'static str,
    pub range: [u32; 3],
    pub default_count: u32,
    pub parameter: &'static str,
    pub default_parameter: f32,
}

impl SceneId {
    pub const fn controls(self) -> SceneControls {
        let (title, variants, detail, range, default_count, parameter, default_parameter) =
            match self {
                Self::Singularity => (
                    "Distribution",
                    ["Orbital", "Spherical"],
                    "Particles",
                    [1000, 64000, 1000],
                    10000,
                    "Turbulence",
                    0.38,
                ),
                Self::Spectrum => (
                    "Layout",
                    ["Circular", "Linear"],
                    "Bars",
                    [128, 512, 1],
                    192,
                    "Waveform mix",
                    0.48,
                ),
                Self::Fluidity => (
                    "Brush",
                    ["Fine", "Wide"],
                    "Simulation grid",
                    [64, 384, 16],
                    128,
                    "Dissipation",
                    0.32,
                ),
                Self::Horizon => (
                    "Projection",
                    ["Perspective", "Orthographic"],
                    "Grid density",
                    [16, 84, 1],
                    52,
                    "Camera height",
                    0.33,
                ),
                Self::Infinity => (
                    "Cross-section",
                    ["Rounded", "Faceted"],
                    "Ray steps",
                    [24, 100, 1],
                    48,
                    "Travel speed",
                    0.47,
                ),
                Self::Synapse => (
                    "Network",
                    ["Tight", "Spread"],
                    "Nodes",
                    [32, 256, 1],
                    170,
                    "Connection radius",
                    0.55,
                ),
                Self::Morphosis => (
                    "Cavity",
                    ["Shallow", "Deep"],
                    "Ray steps",
                    [24, 100, 1],
                    48,
                    "Twist",
                    0.48,
                ),
                Self::Aurora => (
                    "Atmosphere",
                    ["Polar", "Iridescent"],
                    "Ribbons",
                    [3, 14, 1],
                    8,
                    "Turbulence",
                    0.43,
                ),
                Self::FractalBloom => (
                    "Fractal form",
                    ["Julia", "Folded"],
                    "Iterations",
                    [8, 36, 1],
                    20,
                    "Zoom",
                    0.42,
                ),
            };
        SceneControls {
            title,
            variants,
            detail,
            range,
            default_count,
            parameter,
            default_parameter,
        }
    }
}

pub struct Seed(u32);

impl Seed {
    pub fn new(seed: u32) -> Self {
        Self(seed.max(1))
    }

    pub fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Particle {
    pub position: [f32; 4],
    pub velocity: [f32; 4],
}

pub fn particles(count: usize, seed: u32, sphere: bool) -> Vec<Particle> {
    use std::f32::consts::TAU;
    let mut rng = Seed::new(seed);
    (0..count)
        .map(|i| {
            let arm = (i % 5) as f32 * TAU * 0.2;
            let r = 0.07 + rng.unit().powf(0.72) * 1.17;
            let phase = rng.unit();
            let angle = if sphere {
                phase * TAU
            } else {
                arm + r * 4.4 + (phase - 0.5) * 1.0
            };
            let height = rng.unit() * 2.0 - 1.0;
            let (y, planar) = if sphere {
                (height * r, (1.0 - height * height).sqrt() * r)
            } else {
                (height * (0.06 + r * 0.09), r)
            };
            let (sin, cos) = angle.sin_cos();
            let orbit = (0.42 * r / (0.22 + r * r)).sqrt() * (0.71 + rng.unit() * 0.58);
            Particle {
                position: [planar * cos, y, planar * sin, phase],
                velocity: [
                    -sin * orbit,
                    (rng.unit() - 0.5) * 0.08,
                    cos * orbit,
                    rng.unit(),
                ],
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeded_particle_cloud_is_stable_and_bounded() {
        let cloud = particles(10_000, 54, false);
        assert_eq!(cloud, particles(10_000, 54, false));
        assert_ne!(cloud, particles(10_000, 55, false));
        assert_ne!(cloud, particles(10_000, 54, true));
        assert!(cloud.iter().all(|particle| {
            particle
                .position
                .iter()
                .all(|x| x.is_finite() && x.abs() < 1.25)
        }));
    }
}
