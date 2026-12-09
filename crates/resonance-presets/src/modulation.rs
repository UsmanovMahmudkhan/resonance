use std::f32::consts::TAU;

use resonance_dsp::{analyzer::approach, features::AudioFeatures};
use resonance_scenes::Seed;
use serde::{Deserialize, Serialize};

use crate::{Controls, MAX_ROUTES, unit};

macro_rules! choices {
    ($name:ident; $($variant:ident => $label:literal),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        #[repr(u8)]
        pub enum $name { $($variant),+ }

        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];
            pub const fn label(self) -> &'static str {
                match self { $(Self::$variant => $label),+ }
            }
        }
    };
}

choices!(Source; SubBass => "Sub-bass", Bass => "Bass", Midrange => "Midrange", Treble => "Treble",
    Rms => "RMS", Peak => "Peak", Beat => "Beat pulse", Phase => "Beat phase",
    Centroid => "Centroid", Flux => "Flux", Time => "Time", Lfo => "LFO", PointerX => "Pointer X", PointerY => "Pointer Y");
choices!(Target; Intensity => "Intensity", Motion => "Motion", Hue => "Color shift",
    Bloom => "Bloom", Trails => "Trails", Detail => "Scene effect", Camera => "Camera pan");
choices!(Curve; Linear => "Linear", Invert => "Invert", Exponential => "Exponential",
    Threshold => "Threshold", Clamp => "Clamp", BeatRandom => "Beat random");

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Route {
    pub source: Source,
    pub target: Target,
    pub curve: Curve,
    pub amount: f32,
    pub sensitivity: f32,
    pub minimum: f32,
    pub maximum: f32,
    pub attack: f32,
    pub release: f32,
    pub rate: f32,
}

impl Default for Route {
    fn default() -> Self {
        Self {
            source: Source::Bass,
            target: Target::Intensity,
            curve: Curve::Linear,
            amount: 0.40,
            sensitivity: 1.0,
            minimum: 0.0,
            maximum: 1.0,
            attack: 0.045,
            release: 0.23,
            rate: 0.30,
        }
    }
}

impl Route {
    pub fn clamp(&mut self) {
        self.amount = self.amount.clamp(-1.0, 1.0);
        self.sensitivity = self.sensitivity.clamp(0.0, 4.0);
        self.minimum = unit(self.minimum);
        self.maximum = unit(self.maximum).max(self.minimum);
        self.attack = self.attack.clamp(0.0, 2.0);
        self.release = self.release.clamp(0.0, 3.0);
        self.rate = self.rate.clamp(0.01, 8.0);
    }
}

pub struct Modulator {
    smooth: [f32; MAX_ROUTES],
    random: [f32; MAX_ROUTES],
    pulse: bool,
    seed: Seed,
}

impl Modulator {
    pub fn new(seed: u32) -> Self {
        Self {
            smooth: [0.0; MAX_ROUTES],
            random: [0.0; MAX_ROUTES],
            pulse: false,
            seed: Seed::new(seed),
        }
    }

    pub fn tick(&mut self, params: &mut Controls, routes: &[Route], frame: Signals<'_>) {
        let raised = frame.audio.beat > 0.78;
        let onset = raised && !self.pulse;
        self.pulse = raised;
        for (index, route) in routes.iter().take(MAX_ROUTES).enumerate() {
            let source = unit(frame.value(route.source, route.rate) * route.sensitivity);
            let mapped = match route.curve {
                Curve::Linear => source,
                Curve::Invert => 1.0 - source,
                Curve::Exponential => source * source,
                Curve::Threshold => (source >= route.minimum.max(0.1)) as u8 as f32,
                Curve::Clamp => ((source - route.minimum)
                    / (route.maximum - route.minimum).max(0.00001))
                .clamp(0.0, 1.0),
                Curve::BeatRandom => {
                    if onset {
                        self.random[index] = self.seed.unit();
                    }
                    self.random[index]
                }
            };
            let value = route.minimum + mapped * (route.maximum - route.minimum);
            let smooth = &mut self.smooth[index];
            *smooth = approach(*smooth, value, frame.dt, route.attack, route.release);
            let change = *smooth * route.amount;
            match route.target {
                Target::Intensity => params.intensity += change,
                Target::Motion => params.motion += change,
                Target::Hue => params.hue += change,
                Target::Bloom => params.bloom += change,
                Target::Trails => params.trails += change,
                Target::Detail => params.amount += change,
                Target::Camera => params.pan[0] += change,
            }
        }
        params.hue = params.hue.rem_euclid(1.0);
    }
}

pub struct Signals<'a> {
    pub audio: &'a AudioFeatures,
    pub pointer: [f32; 2],
    pub time: f32,
    pub dt: f32,
}

impl Signals<'_> {
    fn value(&self, source: Source, rate: f32) -> f32 {
        let f = self.audio;
        match source {
            Source::SubBass => f.bands[0],
            Source::Bass => f.bands[1],
            Source::Midrange => f.bands[3],
            Source::Treble => f.bands[6],
            Source::Rms => f.rms * 3.0,
            Source::Peak => f.peak,
            Source::Beat => f.beat,
            Source::Phase => f.phase,
            Source::Centroid => f.centroid_hz / 12_000.0,
            Source::Flux => f.flux * 4.0,
            Source::Time => (self.time * rate).fract(),
            Source::Lfo => 0.5 + 0.5 * (self.time * rate * TAU).sin(),
            Source::PointerX => self.pointer[0],
            Source::PointerY => self.pointer[1],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use resonance_scenes::SceneId;

    #[test]
    fn modulation_adds_routes_then_clamps_and_releases() {
        let mut modulator = Modulator::new(7);
        let mut params = Controls::default();
        let audio = AudioFeatures {
            bands: [0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            ..Default::default()
        };
        modulator.tick(
            &mut params,
            &[Route::default(); 2],
            Signals {
                audio: &audio,
                pointer: [0.5; 2],
                time: 0.1,
                dt: 0.2,
            },
        );
        assert!(params.intensity > 1.0);
        params.clamp(SceneId::Singularity);
        assert_eq!(params.intensity, 1.0);
        let mut params = Controls::default();
        modulator.tick(
            &mut params,
            &[Route::default(); 2],
            Signals {
                audio: &AudioFeatures::default(),
                pointer: [0.5; 2],
                time: 2.1,
                dt: 2.0,
            },
        );
        assert!((params.intensity - 0.65).abs() < 0.001);
    }
}
