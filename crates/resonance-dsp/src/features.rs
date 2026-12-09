pub const BARS: usize = 128;
pub const BAND_EDGES: [f32; 8] = [20.0, 60.0, 250.0, 500.0, 2000.0, 4000.0, 6000.0, 20000.0];

#[derive(Clone, Debug)]
pub struct AudioFeatures {
    pub rms: f32,
    pub peak: f32,
    pub bands: [f32; 7],
    pub spectrum: [f32; BARS],
    pub waveform: [f32; BARS],
    pub centroid_hz: f32,
    pub rolloff_hz: f32,
    pub flatness: f32,
    pub flux: f32,
    pub onset: bool,
    pub onset_count: u32,
    pub beat: f32,
    pub phase: f32,
    pub tempo: Option<f32>,
    pub confidence: f32,
    pub gain: f32,
}

impl Default for AudioFeatures {
    fn default() -> Self {
        Self {
            rms: 0.0,
            peak: 0.0,
            bands: [0.0; 7],
            spectrum: [0.0; BARS],
            waveform: [0.0; BARS],
            centroid_hz: 0.0,
            rolloff_hz: 0.0,
            flatness: 0.0,
            flux: 0.0,
            onset: false,
            onset_count: 0,
            beat: 0.0,
            phase: 0.0,
            tempo: None,
            confidence: 0.0,
            gain: 1.0,
        }
    }
}
