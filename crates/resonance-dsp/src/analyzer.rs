use std::f32::consts::TAU;
use std::sync::Arc;

use rustfft::num_complex::Complex32;
use rustfft::{Fft, FftPlanner};

use crate::beat::BeatTracker;
use crate::features::{AudioFeatures, BAND_EDGES, BARS};
use crate::pcm::PcmWindow;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FftSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl FftSize {
    pub const fn samples(self) -> usize {
        match self {
            Self::Small => 1024,
            Self::Medium => 2048,
            Self::Large => 4096,
        }
    }
}

pub struct Analyzer {
    fft: Arc<dyn Fft<f32>>,
    fft_scratch: Vec<Complex32>,
    fft_input: Vec<Complex32>,
    window: Vec<f32>,
    window_power: f32,
    previous: Vec<f32>,
    power: Vec<f32>,
    bands: [Vec<(usize, f32)>; 7],
    logarithmic_bins: [f32; BARS],
    ring: PcmWindow,
    pcm: Vec<f32>,
    result: AudioFeatures,
    tracker: BeatTracker,
    sample_rate: f32,
}

impl Analyzer {
    pub fn new(size: FftSize, sample_rate: f32) -> Self {
        let n = size.samples();
        let sample_rate = if sample_rate.is_finite() {
            sample_rate.clamp(8_000.0, 192_000.0)
        } else {
            48_000.0
        };
        let bin_width = sample_rate / n as f32;
        let nyquist = sample_rate * 0.5;
        let bands = std::array::from_fn(|band| {
            (1..=n / 2)
                .filter_map(|bin| {
                    let hz = bin as f32 * bin_width;
                    let left = hz - bin_width * 0.5;
                    let right = (hz + bin_width * 0.5).min(nyquist);
                    let overlap = right.min(BAND_EDGES[band + 1]) - left.max(BAND_EDGES[band]);
                    (overlap > 0.0).then(|| (bin, overlap / (right - left)))
                })
                .collect()
        });
        let logarithmic_bins = std::array::from_fn(|i| {
            let progress = i as f32 / (BARS - 1) as f32;
            let hz = 20.0 * (nyquist.min(20_000.0) / 20.0).powf(progress);
            (hz / bin_width).min((n / 2) as f32)
        });
        let window: Vec<f32> = (0..n)
            .map(|i| 0.5 - 0.5 * (TAU * i as f32 / n as f32).cos())
            .collect();
        let window_power = window.iter().map(|value| value * value).sum::<f32>();
        let fft = FftPlanner::new().plan_fft_forward(n);
        let zero = Complex32::new(0.0, 0.0);
        Self {
            fft_scratch: vec![zero; fft.get_inplace_scratch_len()],
            fft,
            fft_input: vec![zero; n],
            window,
            window_power,
            previous: vec![0.0; n / 2 + 1],
            power: vec![0.0; n / 2 + 1],
            bands,
            logarithmic_bins,
            ring: PcmWindow::new(n),
            pcm: vec![0.0; n],
            result: AudioFeatures::default(),
            tracker: BeatTracker::new(0.23),
            sample_rate,
        }
    }

    pub fn samples(&self) -> usize {
        self.pcm.len()
    }

    pub fn features(&self) -> &AudioFeatures {
        &self.result
    }

    pub fn reset(&mut self) {
        self.ring.clear();
        self.previous.fill(0.0);
        self.result = AudioFeatures::default();
        self.tracker = BeatTracker::new(0.23);
    }

    pub fn push(&mut self, block: &[f32]) -> &AudioFeatures {
        self.ring.push(block);
        if self.ring.is_full() {
            self.ring.snapshot(&mut self.pcm);
            self.process(block.len() as f32 / self.sample_rate);
        }
        &self.result
    }

    pub fn analyze(&mut self, pcm: &[f32], dt: f32) -> &AudioFeatures {
        assert_eq!(pcm.len(), self.pcm.len());
        self.pcm.copy_from_slice(pcm);
        self.process(dt.clamp(0.0, 0.15));
        &self.result
    }

    fn process(&mut self, dt: f32) {
        let n = self.pcm.len() as f32;
        for value in &mut self.pcm {
            *value = if value.is_finite() {
                value.clamp(-1.0, 1.0)
            } else {
                0.0
            };
        }
        let mean = self.pcm.iter().sum::<f32>() / n;
        let mut squared = 0.0;
        let mut peak = 0.0_f32;
        for (i, &value) in self.pcm.iter().enumerate() {
            let centered = value - mean;
            squared += centered * centered;
            peak = peak.max(centered.abs());
            self.fft_input[i] = Complex32::new(centered * self.window[i], 0.0);
        }
        let rms = (squared / n).sqrt();
        self.result.rms = rms;
        self.result.peak = peak.min(1.0);
        self.fft
            .process_with_scratch(&mut self.fft_input, &mut self.fft_scratch);

        let bin_width = self.sample_rate / n;
        let compensation = 2.0 / (n * self.window_power);
        let mut summed = 0.0;
        let mut center = 0.0;
        let mut log_sum = 0.0;
        let mut flux = 0.0;

        let last_bin = self.power.len() - 1;
        for (bin, energy) in self.power.iter_mut().enumerate() {
            if bin == 0 {
                *energy = 0.0;
                continue;
            }
            *energy = self.fft_input[bin].norm_sqr() * compensation;
            if bin == last_bin {
                *energy *= 0.5;
            }
            let hz = bin as f32 * bin_width;
            summed += *energy;
            center += hz * *energy;
            log_sum += energy.max(1e-15).ln();
            let amplitude = energy.sqrt();
            let delta = (amplitude - self.previous[bin]).max(0.0);
            flux += delta * delta;
            self.previous[bin] = amplitude;
        }
        let summed_bands = self.bands.each_ref().map(|weights| {
            weights
                .iter()
                .map(|&(bin, weight)| self.power[bin] * weight)
                .sum::<f32>()
        });
        let flux = flux.sqrt();
        self.result.flux = flux;
        self.result.centroid_hz = 0.0;
        self.result.rolloff_hz = 0.0;
        self.result.flatness = 0.0;
        if summed > 1e-10 {
            let bins = last_bin as f32;
            self.result.centroid_hz = center / summed;
            self.result.flatness = ((log_sum / bins).exp() / (summed / bins)).clamp(0.0, 1.0);
            let mut running = 0.0;
            for (i, energy) in self.power.iter().enumerate() {
                running += energy;
                if running >= summed * 0.85 {
                    self.result.rolloff_hz = i as f32 * bin_width;
                    break;
                }
            }
        }
        self.tracker.update(flux, rms, dt, &mut self.result);
        let goal_gain = if rms > 0.001 {
            (0.18 / rms).clamp(0.5, 4.0)
        } else {
            1.0
        };
        self.result.gain = approach(self.result.gain, goal_gain, dt, 0.6, 0.24);
        for (band, energy) in self.result.bands.iter_mut().zip(summed_bands) {
            let magnitude = (energy.sqrt() * self.result.gain * 3.5).min(1.0);
            *band = approach(*band, magnitude, dt, 0.032, 0.16);
        }

        for i in 0..BARS {
            let bin = self.logarithmic_bins[i];
            let lo = bin.floor() as usize;
            let hi = (lo + 1).min(last_bin);
            let energy = lerp(self.power[lo], self.power[hi], bin.fract());
            let level = (energy.sqrt() * self.result.gain * 5.0).min(1.0);
            self.result.spectrum[i] = approach(self.result.spectrum[i], level, dt, 0.025, 0.13);
            self.result.waveform[i] = (self.pcm[i * self.pcm.len() / BARS] - mean).clamp(-1.0, 1.0);
        }
    }
}

fn lerp(from: f32, to: f32, amount: f32) -> f32 {
    from + (to - from) * amount
}

pub fn approach(from: f32, to: f32, dt: f32, attack: f32, release: f32) -> f32 {
    let tau = if to > from { attack } else { release };
    lerp(from, to, 1.0 - (-dt / tau.max(0.0001)).exp())
}
