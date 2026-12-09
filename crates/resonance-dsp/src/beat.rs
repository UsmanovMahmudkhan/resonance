use crate::features::AudioFeatures;

const HISTORY: usize = 8;

pub struct BeatTracker {
    clock: f64,
    last: Option<f64>,
    intervals: [f32; HISTORY],
    count: usize,
    cursor: usize,
    mean: f32,
    deviation: f32,
    period: f32,
    confidence: f32,
    pulse: f32,
    min_interval: f64,
}

impl BeatTracker {
    pub fn new(min_interval: f32) -> Self {
        Self {
            clock: 0.0,
            last: None,
            intervals: [0.0; HISTORY],
            count: 0,
            cursor: 0,
            mean: 0.0,
            deviation: 0.0,
            period: 0.0,
            confidence: 0.0,
            pulse: 0.0,
            min_interval: f64::from(min_interval.clamp(0.12, 0.5)),
        }
    }

    pub fn update(&mut self, flux: f32, rms: f32, dt: f32, result: &mut AudioFeatures) {
        self.clock += f64::from(dt);
        let silence = rms < 0.0003;
        let threshold = (self.mean * 1.5 + self.deviation * 2.8).max(0.015);
        let interval = self.last.map_or(f64::INFINITY, |last| self.clock - last);
        let onset = !silence && flux > threshold && interval >= self.min_interval;
        let alpha = 1.0 - (-dt / 0.45).exp();
        self.mean += (flux - self.mean) * alpha;
        self.deviation += ((flux - self.mean).abs() - self.deviation) * alpha;
        self.pulse *= (-dt / 0.11).exp();

        if onset {
            self.last = Some(self.clock);
            self.pulse = 1.0;
            if (0.25..=1.5).contains(&interval) {
                self.intervals[self.cursor] = interval as f32;
                self.cursor = (self.cursor + 1) % HISTORY;
                self.count = (self.count + 1).min(HISTORY);
                self.estimate();
            }
        } else if interval > 2.35 {
            self.last = None;
            self.count = 0;
            self.cursor = 0;
            self.confidence = 0.0;
            self.period = 0.0;
        }

        result.onset = onset;
        result.onset_count = result.onset_count.wrapping_add(u32::from(onset));
        result.beat = self.pulse;
        result.phase = match (self.last, self.period > 0.0) {
            (Some(last), true) => ((self.clock - last) as f32 / self.period).fract(),
            _ => 0.0,
        };
        result.confidence = self.confidence;
        result.tempo = (self.confidence >= 0.54).then(|| 60.0 / self.period);
    }

    fn estimate(&mut self) {
        let Some(recent) = self.intervals.get((self.cursor + HISTORY - 1) % HISTORY) else {
            return;
        };
        let tolerance = recent * 0.12;
        let mut support = 0_u32;
        let mut weighted_period = 0.0;
        let mut total_weight = 0.0;
        for age in 0..self.count {
            let period = self.intervals[(self.cursor + HISTORY - 1 - age) % HISTORY];
            if (period - recent).abs() < tolerance {
                let weight = 1.0 - age as f32 / (HISTORY * 2) as f32;
                weighted_period += weight * period;
                total_weight += weight;
                support += 1;
            }
        }
        self.period = weighted_period / total_weight;
        self.confidence = ((support.saturating_sub(1_u32)) as f32 / 4.0).min(1.0)
            * (support as f32 / self.count as f32).sqrt();
    }
}
