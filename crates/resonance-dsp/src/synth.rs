use std::f32::consts::TAU;

#[derive(Clone, Copy)]
pub enum Voice {
    Ensemble,
    Sub,
    Glass,
    Reed,
}

impl Voice {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ensemble => "Synth ensemble",
            Self::Sub => "Sub bass",
            Self::Glass => "Glass bells",
            Self::Reed => "Pulse reed",
        }
    }
}

const BEAT: f32 = 0.5;
const BARS: usize = 4;
const ROOTS: [i32; BARS] = [45, 41, 48, 43];

pub fn phrase(voice: Voice, sample_rate: u32) -> Vec<f32> {
    let rate = sample_rate.clamp(8_000, 192_000);
    let bar_samples = rate as usize * 2;
    let frequency = |note: i32| 440.0 * 2.0_f32.powf((note - 69) as f32 / 12.0);
    let mut samples = Vec::with_capacity(BARS * bar_samples);
    for (bar, root) in ROOTS.into_iter().enumerate() {
        let bass = [root - 12, root - 12, root - 5, root];
        let bells = [
            root + 12,
            root + 19,
            root + 24,
            root + 15 + (bar % 2) as i32,
        ];
        let reed = [root + 7, root + 12, root + 7, root + 10];
        let [bass, bells, reed] = [bass, bells, reed].map(|part| part.map(frequency));

        for n in 0..bar_samples {
            let t = n as f32 / rate as f32;
            let beat = ((t / BEAT) as usize).min(3);
            let local = t - beat as f32 * BEAT;
            let edge = |position: f32, length: f32| {
                (position.min(length - position) / 0.012).clamp(0.0, 1.0)
            };

            let sub_phase = TAU * bass[beat] * local;
            let sub = (sub_phase.sin() + 0.19 * (sub_phase * 2.0).sin())
                * edge(local, BEAT)
                * (-3.0 * local).exp();
            let bell_phase = TAU * bells[beat] * local;
            let glass = (bell_phase + 1.35 * (-12.0 * local).exp() * (bell_phase * 2.74).sin())
                .sin()
                * edge(local, BEAT)
                * (-7.0 * local).exp();
            let step = local % (BEAT * 0.5);
            let reed_phase = TAU * reed[beat] * step;
            let pulse = (reed_phase.sin()
                + 0.29 * (reed_phase * 3.0).sin()
                + 0.14 * (reed_phase * 5.0).sin())
                * edge(step, BEAT * 0.5)
                * (-5.0 * step).exp();

            samples.push(match voice {
                Voice::Ensemble => 0.42 * sub + 0.24 * glass + 0.21 * pulse,
                Voice::Sub => 0.72 * sub,
                Voice::Glass => 0.68 * glass,
                Voice::Reed => 0.57 * pulse,
            });
        }
    }
    samples
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_voices_produce_distinct_bounded_pcm() {
        let voices = [Voice::Ensemble, Voice::Sub, Voice::Glass, Voice::Reed]
            .map(|voice| phrase(voice, 8_000));
        for (i, samples) in voices.iter().enumerate() {
            assert_eq!(samples.len(), 64_000);
            assert_eq!(samples[0], 0.0);
            assert!(samples.last().unwrap().abs() < 0.01);
            assert!(samples.iter().all(|sample| sample.abs() <= 1.0));
            assert!(samples.iter().any(|sample| sample.abs() > 0.3));
            assert!(voices[..i].iter().all(|other| other != samples));
        }
    }
}
