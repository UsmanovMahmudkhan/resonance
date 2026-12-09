use resonance_dsp::analyzer::{Analyzer, FftSize};
use std::f32::consts::TAU;

#[test]
fn sine_recovers_rms_center_and_band_at_multiple_sample_rates() {
    for rate in [24_000.0, 44_100.0, 48_000.0, 96_000.0] {
        for size in [FftSize::Small, FftSize::Medium, FftSize::Large] {
            let mut dsp = Analyzer::new(size, rate);
            let pcm: Vec<_> = (0..size.samples())
                .map(|i| 0.4 * (TAU * 920.0 * i as f32 / rate).sin() + 0.15)
                .collect();
            let result = dsp.analyze(&pcm, 0.15);
            assert!((result.rms - 0.4 / 2.0_f32.sqrt()).abs() < 0.008);
            assert!((result.centroid_hz - 920.0).abs() < 20.0);
            assert!((result.rolloff_hz - 920.0).abs() < rate / size.samples() as f32 * 1.5);
            let maximum = result.bands.iter().fold(0.0_f32, |a, &b| a.max(b));
            assert_eq!(result.bands[3], maximum);
            assert!(result.flatness < 0.02);
        }
    }
}

#[test]
fn silence_and_non_finite_samples_remain_bounded() {
    let mut dsp = Analyzer::new(FftSize::Small, 48_000.0);
    let pcm = [f32::NAN; 1024];
    let result = dsp.analyze(&pcm, 0.1);
    assert_eq!(result.rms, 0.0);
    assert_eq!(result.bands, [0.0; 7]);
    assert_eq!(result.tempo, None);
    assert!(!result.onset);
}

#[test]
fn click_track_locks_to_tempo_and_changes_without_inventing_silence_bpm() {
    let rate = 48_000;
    let hop = 480;
    let mut dsp = Analyzer::new(FftSize::Medium, rate as f32);
    let mut pcm = [0.0; 480];
    for i in 0..1800 {
        pcm.fill(0.0);
        let period = if i < 800 { 50 } else { 40 };
        if i < 1500 && i % period == 0 {
            pcm[30] = 1.0;
            pcm[90] = -1.0;
        }
        let result = dsp.push(&pcm[..hop]);
        if i == 790 {
            assert!((result.tempo.unwrap() - 120.0).abs() < 2.0);
            assert!(result.confidence > 0.8);
        }
        if i == 1490 {
            assert!((result.tempo.unwrap() - 150.0).abs() < 2.0);
        }
    }
    assert_eq!(dsp.features().tempo, None);
}

#[test]
fn chirp_moves_centroid_upward() {
    let rate = 48_000.0;
    let mut dsp = Analyzer::new(FftSize::Large, rate);
    let mut pcm = vec![0.0; dsp.samples()];
    let mut last = 0.0;
    for start in [90.0, 260.0, 850.0, 2500.0, 6600.0] {
        for (i, x) in pcm.iter_mut().enumerate() {
            let t = i as f32 / rate;
            *x = 0.3 * (TAU * (start * t + 300.0 * t * t)).sin();
        }
        let features = dsp.analyze(&pcm, 0.04);
        assert!(features.centroid_hz > last);
        last = features.centroid_hz;
    }
}
