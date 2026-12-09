use std::f32::consts::TAU;

pub const DEMO_SECONDS: usize = 16;

pub fn afterimage(sample_rate: u32) -> Vec<f32> {
    let mut noise = 0xf9a8b872_u32;
    let sample_rate = sample_rate.clamp(8_000, 192_000);
    let mut last_noise = 0.0;
    let bass_notes = [41.203, 41.203, 48.999, 36.708, 41.203, 55.0, 36.708, 43.654];
    let chord = [164.81, 196.0, 246.94, 329.63, 261.63, 293.66, 392.0, 493.88];

    (0..DEMO_SECONDS * sample_rate as usize)
        .map(|sample| {
            let t = sample as f32 / sample_rate as f32;
            let beat = (t * 2.0) as usize;
            let b = t % 0.5;
            let s = t % 0.25;
            let phrase = (beat / 4) % 8;
            let progress = t % 0.125;
            noise ^= noise << 13;
            noise ^= noise >> 17;
            noise ^= noise << 5;
            let white = (noise >> 8) as f32 / 8_388_608.0 - 1.0;
            let bright = (white - last_noise) * 0.5;
            last_noise = white;

            let kick = (TAU * (49.0 * b + 3.2 * (1.0 - (-48.0 * b).exp()))).sin()
                * (-18.0 * b).exp()
                * attack(b, 0.008);
            let snap = if beat % 2 == 1 {
                (white * 0.75 + (TAU * 182.0 * b).sin() * 0.25)
                    * (-29.0 * b).exp()
                    * attack(b, 0.003)
            } else {
                0.0
            };
            let hat = bright * (-60.0 * s).exp() * attack(s, 0.005);
            let note = if beat % 4 == 3 {
                bass_notes[phrase] * 1.5
            } else {
                bass_notes[phrase]
            };
            let phase = TAU * note * s;
            let bass =
                (phase.sin() + 0.24 * (2.0 * phase).sin()) * attack(s, 0.032) * (-8.0 * s).exp();
            let note = chord[((t * 8.0) as usize + phrase) % chord.len()];
            let phase = TAU * note * progress;
            let pluck = (phase + 0.8 * (phase * 2.01).sin()).sin()
                * attack(progress, 0.012)
                * (-29.0 * progress).exp();
            let accent = if phrase >= 4 { 0.10 } else { 0.045 };
            let edge = (t.min(DEMO_SECONDS as f32 - t) * 125.0).clamp(0.0, 1.0);
            edge * (0.63 * kick + 0.21 * snap + 0.14 * hat + 0.32 * bass + accent * pluck).tanh()
        })
        .collect()
}

fn attack(time: f32, length: f32) -> f32 {
    (time / length).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_loop_is_deterministic_and_bounded() {
        let samples = afterimage(8_000);
        assert_eq!(samples.len(), 128_000);
        assert_eq!(samples, afterimage(8_000));
        assert_eq!(samples[0], 0.0);
        assert!(samples.iter().all(|&sample| sample.abs() <= 1.0));
        assert!(samples.iter().any(|&sample| sample.abs() > 0.35));
    }
}
