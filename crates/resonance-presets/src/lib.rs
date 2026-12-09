use resonance_scenes::{SceneId, Seed};
use serde::{Deserialize, Serialize};

use crate::modulation::Route;

pub mod modulation;

pub const VERSION: u32 = 2;
pub const MAX_FILE_BYTES: usize = 32 * 1024;
pub const MAX_ROUTES: usize = 16;
pub const MAX_LOCAL: usize = 32;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Controls {
    pub intensity: f32,
    pub motion: f32,
    pub hue: f32,
    pub mode: bool,
    pub detail: u32,
    pub amount: f32,
    pub sensitivity: f32,
    pub bloom: f32,
    pub trails: f32,
    pub exposure: f32,
    pub gradient: Gradient,
    pub pan: [f32; 2],
}

impl Default for Controls {
    fn default() -> Self {
        Self::for_scene(SceneId::Singularity)
    }
}

impl Controls {
    pub fn for_scene(scene: SceneId) -> Self {
        let schema = scene.controls();
        Self {
            intensity: 0.65,
            motion: 0.5,
            hue: 0.0,
            mode: false,
            detail: schema.default_count,
            amount: schema.default_parameter,
            sensitivity: 0.5,
            bloom: 0.35,
            trails: 0.25,
            exposure: 0.40,
            gradient: Gradient::default(),
            pan: [0.0; 2],
        }
    }

    pub fn clamp(&mut self, scene: SceneId) {
        for value in [
            &mut self.intensity,
            &mut self.motion,
            &mut self.hue,
            &mut self.amount,
            &mut self.sensitivity,
            &mut self.bloom,
            &mut self.trails,
            &mut self.exposure,
        ] {
            *value = unit(*value);
        }
        for axis in &mut self.pan {
            *axis = if axis.is_finite() {
                axis.clamp(-1.0, 1.0)
            } else {
                0.0
            };
        }
        let [min, max, step] = scene.controls().range;
        self.detail = min + (self.detail.clamp(min, max) - min).div_ceil(step) * step;
        self.detail = self.detail.min(max);
    }
}

pub fn unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Gradient {
    pub enabled: bool,
    pub start: [u8; 3],
    pub end: [u8; 3],
}

impl Default for Gradient {
    fn default() -> Self {
        Self {
            enabled: false,
            start: [93, 119, 245],
            end: [233, 109, 209],
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Preset {
    pub version: u32,
    pub name: String,
    pub scene: SceneId,
    pub seed: u32,
    pub controls: Controls,
    #[serde(default)]
    pub routes: Vec<Route>,
}

impl Preset {
    pub fn new(scene: SceneId) -> Self {
        Self {
            version: VERSION,
            name: scene.name().into(),
            scene,
            seed: 5_277_390,
            controls: Controls::for_scene(scene),
            routes: Vec::new(),
        }
    }

    pub fn validate(&mut self) -> Result<(), &'static str> {
        if self.version != VERSION {
            return Err("Unsupported preset version.");
        }
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control) {
            return Err("Preset names must have 1–64 printable characters.");
        }
        if name.len() != self.name.len() {
            self.name = name.to_owned();
        }
        self.seed = self.seed.clamp(1, 16_777_215);
        if self.routes.len() > MAX_ROUTES {
            return Err("A preset can contain up to 16 modulation routes.");
        }
        self.controls.clamp(self.scene);
        for route in &mut self.routes {
            route.clamp();
        }
        Ok(())
    }

    pub fn randomize(&mut self, seed: u32) {
        self.seed = seed.clamp(1, 16_777_215);
        let mut rng = Seed::new(self.seed);
        self.controls.hue = rng.unit();
        self.controls.intensity = 0.34 + rng.unit() * 0.60;
        self.controls.motion = 0.25 + rng.unit() * 0.53;
        self.controls.amount = 0.14 + rng.unit() * 0.75;
        self.controls.mode = rng.unit() > 0.57;
        self.controls.bloom = rng.unit() * 0.67;
        self.controls.pan = [(rng.unit() - 0.5) * 0.36, (rng.unit() - 0.5) * 0.25];
        self.controls.clamp(self.scene);
    }
}

pub fn decode(text: &str) -> Result<Preset, &'static str> {
    if text.len() > MAX_FILE_BYTES {
        return Err("Preset exceeds 32 KiB.");
    }
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|_| "Malformed preset JSON.")?;
    let mut preset = match value.get("version").and_then(serde_json::Value::as_u64) {
        Some(1) => migrate_v1(value)?,
        Some(2) => serde_json::from_value(value).map_err(|_| "Preset fields are invalid.")?,
        _ => return Err("Unsupported preset version."),
    };
    preset.validate()?;
    Ok(preset)
}

fn migrate_v1(value: serde_json::Value) -> Result<Preset, &'static str> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Legacy {
        version: u8,
        name: String,
        scene: SceneId,
        intensity: f32,
        motion: f32,
        hue: f32,
        seed: Option<u32>,
    }
    let legacy: Legacy =
        serde_json::from_value(value).map_err(|_| "Version 1 preset fields are invalid.")?;
    if legacy.version != 1 {
        return Err("Unsupported legacy version.");
    }
    let mut preset = Preset::new(legacy.scene);
    preset.name = legacy.name;
    preset.controls.intensity = legacy.intensity;
    preset.controls.motion = legacy.motion;
    preset.controls.hue = legacy.hue.rem_euclid(360.0) / 360.0;
    preset.seed = legacy.seed.unwrap_or(preset.seed);
    Ok(preset)
}

pub fn builtins() -> Vec<Preset> {
    let groups = [
        [
            ("Event Horizon", 0.02, 0.48, 0.62, 0.42, false, 0.31),
            ("Redshift", 0.72, 0.36, 0.88, 0.72, true, 0.52),
            ("Dust Lanes", 0.21, 0.30, 0.48, 0.25, false, 0.46),
        ],
        [
            ("Prism", 0.17, 0.52, 0.75, 0.62, false, 0.43),
            ("Signal Grid", 0.58, 0.34, 0.57, 0.30, true, 0.19),
            ("Infrared", 0.79, 0.60, 0.91, 0.80, false, 0.63),
        ],
        [
            ("Abyssal Ink", 0.05, 0.62, 0.69, 0.21, false, 0.32),
            ("Oil Slick", 0.26, 0.70, 0.84, 0.12, true, 0.54),
            ("Coral Drift", 0.82, 0.44, 0.49, 0.65, false, 0.36),
        ],
        [
            ("Violet Basin", 0.04, 0.38, 0.65, 0.31, false, 0.29),
            ("Solar Dunes", 0.78, 0.59, 0.80, 0.63, false, 0.54),
            ("Atlas", 0.51, 0.29, 0.55, 0.42, true, 0.20),
        ],
        [
            ("Event Loop", 0.03, 0.61, 0.62, 0.41, true, 0.39),
            ("Copper Relay", 0.80, 0.74, 0.76, 0.75, true, 0.50),
            ("Fathom", 0.37, 0.27, 0.45, 0.33, false, 0.23),
        ],
        [
            ("Neural Bloom", 0.07, 0.61, 0.68, 0.61, true, 0.56),
            ("Ion Mesh", 0.48, 0.39, 0.60, 0.43, false, 0.32),
            ("Axon Rain", 0.74, 0.77, 0.86, 0.70, false, 0.44),
        ],
        [
            ("Chromatic Stone", 0.13, 0.46, 0.64, 0.37, true, 0.24),
            ("Mercury", 0.60, 0.29, 0.54, 0.68, false, 0.20),
            ("Vespertine", 0.89, 0.59, 0.78, 0.75, true, 0.53),
        ],
        [
            ("Polar Veil", 0.04, 0.36, 0.59, 0.38, false, 0.36),
            ("Sun Dog", 0.79, 0.43, 0.69, 0.62, true, 0.44),
            ("Noctilucent", 0.29, 0.29, 0.48, 0.18, true, 0.23),
        ],
        [
            ("Glass Orchard", 0.09, 0.38, 0.76, 0.38, false, 0.43),
            ("Carbon Lace", 0.58, 0.52, 0.70, 0.48, true, 0.30),
            ("Pollen Drift", 0.84, 0.32, 0.66, 0.62, false, 0.48),
        ],
    ];
    groups
        .into_iter()
        .zip(SceneId::ALL)
        .enumerate()
        .flat_map(|(index, (group, scene))| {
            group.into_iter().enumerate().map(
                move |(i, (name, hue, motion, intensity, amount, mode, bloom))| {
                    let mut preset = Preset::new(scene);
                    preset.name = name.into();
                    preset.seed = ((index as u32 + 1) * 139_801 + (i as u32 + 1) * 381_471).max(1);
                    let c = &mut preset.controls;
                    c.hue = hue;
                    c.motion = motion;
                    c.intensity = intensity;
                    c.amount = amount;
                    c.mode = mode;
                    c.bloom = bloom;
                    let schema = scene.controls();
                    if i == 1 {
                        c.detail =
                            (schema.default_count + schema.range[2] * 2).min(schema.range[1]);
                    }
                    if i == 2 {
                        c.detail = schema
                            .default_count
                            .saturating_sub(schema.range[2] * 2)
                            .max(schema.range[0]);
                    }
                    preset
                },
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curated_library_covers_all_scenes_and_roundtrips() {
        let presets = builtins();
        assert_eq!(presets.len(), SceneId::ALL.len() * 3);
        for preset in presets {
            assert_eq!(
                decode(&serde_json::to_string(&preset).unwrap()).unwrap(),
                preset
            );
        }
    }

    #[test]
    fn imports_migrate_and_enforce_bounds_and_version() {
        let json = r#"{"version":1,"name":" Orbit ","scene":"spectrum","intensity":4,"motion":-1,"hue":450}"#;
        let new = decode(json).unwrap();
        assert_eq!(new.version, VERSION);
        assert_eq!(new.name, "Orbit");
        assert_eq!(new.controls.intensity, 1.0);
        assert_eq!(new.controls.motion, 0.0);
        assert_eq!(new.controls.hue, 0.25);
        assert!(decode(&" ".repeat(MAX_FILE_BYTES + 1)).is_err());
        assert!(decode(r#"{"version":13}"#).is_err());
        assert!(decode(r#"{"version":1,"name":"A","scene":"spectrum","intensity":1,"motion":1,"hue":1,"audioPath":"private.mp3"}"#).is_err());
    }

    #[test]
    fn randomization_is_stable_for_same_seed() {
        let mut a = Preset::new(SceneId::Synapse);
        let mut b = a.clone();
        a.randomize(12_934);
        b.randomize(12_934);
        assert_eq!(a, b);
        b.randomize(12_935);
        assert_ne!(a, b);
    }
}
