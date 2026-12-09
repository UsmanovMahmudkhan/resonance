#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineState {
    Initializing,
    Ready,
    Playing,
    Paused,
    Recording,
    Recovering,
    Unsupported,
    Error,
}

impl EngineState {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Initializing => "initializing",
            Self::Ready => "ready",
            Self::Playing => "playing",
            Self::Paused => "paused",
            Self::Recording => "recording",
            Self::Recovering => "recovering",
            Self::Unsupported => "unsupported",
            Self::Error => "error",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Quality {
    Eco,
    Balanced,
    High,
    Ultra,
}

#[derive(Clone, Copy)]
pub struct Limits {
    pub scale: f64,
    pub dpr: f64,
    pub pixels: f64,
    pub particles: u32,
    pub fluid: u32,
    pub ray_steps: u32,
    pub terrain: u32,
    pub nodes: u32,
    pub ribbons: u32,
    pub bloom_divisor: u32,
    pub bloom: f32,
    pub trails: f32,
}

impl Quality {
    pub const ALL: [Self; 4] = [Self::Eco, Self::Balanced, Self::High, Self::Ultra];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Eco => "Eco",
            Self::Balanced => "Balanced",
            Self::High => "High",
            Self::Ultra => "Ultra",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|quality| quality.name() == name)
    }

    pub const fn limits(self) -> Limits {
        match self {
            Self::Eco => Limits {
                scale: 0.68,
                dpr: 1.0,
                pixels: 1_000_000.0,
                particles: 4_000,
                fluid: 96,
                ray_steps: 30,
                terrain: 40,
                nodes: 96,
                ribbons: 5,
                bloom_divisor: 6,
                bloom: 0.0,
                trails: 0.0,
            },
            Self::Balanced => Limits {
                scale: 0.86,
                dpr: 1.45,
                pixels: 1_650_000.0,
                particles: 10_000,
                fluid: 128,
                ray_steps: 48,
                terrain: 60,
                nodes: 180,
                ribbons: 8,
                bloom_divisor: 4,
                bloom: 0.75,
                trails: 0.38,
            },
            Self::High => Limits {
                scale: 1.0,
                dpr: 1.75,
                pixels: 2_600_000.0,
                particles: 32_000,
                fluid: 224,
                ray_steps: 68,
                terrain: 72,
                nodes: 224,
                ribbons: 11,
                bloom_divisor: 3,
                bloom: 1.0,
                trails: 0.72,
            },
            Self::Ultra => Limits {
                scale: 1.0,
                dpr: 2.0,
                pixels: 3_300_000.0,
                particles: 64_000,
                fluid: 384,
                ray_steps: 100,
                terrain: 84,
                nodes: 256,
                ribbons: 14,
                bloom_divisor: 2,
                bloom: 1.0,
                trails: 1.0,
            },
        }
    }
}

impl Limits {
    pub fn resolution(self, width: i32, height: i32, dpr: f64) -> (u32, u32) {
        let width = f64::from(width.max(1));
        let height = f64::from(height.max(1));
        let requested = self.scale * dpr.clamp(1.0, self.dpr);
        let budget = (self.pixels / (width * height)).sqrt();
        let scale = requested.min(budget);
        (
            (width * scale).floor().max(1.0) as u32,
            (height * scale).floor().max(1.0) as u32,
        )
    }
}

pub struct AutoQuality {
    profile: Quality,
    frame_ms: f64,
    slow: f64,
    fast: f64,
    cooldown: f64,
}

impl Default for AutoQuality {
    fn default() -> Self {
        Self {
            profile: Quality::Balanced,
            frame_ms: 16.67,
            slow: 0.0,
            fast: 0.0,
            cooldown: 1.5,
        }
    }
}

impl AutoQuality {
    pub fn observe(&mut self, dt_ms: f64) -> Quality {
        if !dt_ms.is_finite() || !(1.0..=150.0).contains(&dt_ms) {
            return self.profile;
        }
        let seconds = dt_ms * 0.001;
        self.frame_ms += (dt_ms - self.frame_ms) * (1.0 - (-seconds / 0.65).exp());
        self.cooldown -= seconds;
        self.slow = if self.frame_ms > 21.9 {
            self.slow + seconds
        } else {
            0.0
        };
        self.fast = if self.frame_ms < 17.2 {
            self.fast + seconds
        } else {
            0.0
        };
        let index = self.profile as usize;
        if self.cooldown <= 0.0 && self.slow > 1.25 && index > 0 {
            self.profile = Quality::ALL[index - 1];
            self.cooldown = 5.5;
            self.fast = 0.0;
        } else if self.cooldown <= 0.0 && self.fast > 5.0 && index < Quality::ALL.len() - 1 {
            self.profile = Quality::ALL[index + 1];
            self.cooldown = 4.2;
            self.slow = 0.0;
        }
        self.profile
    }

    pub fn frame_ms(&self) -> f64 {
        self.frame_ms
    }

    pub fn suspend(&mut self) {
        self.frame_ms = 16.67;
        self.slow = 0.0;
        self.fast = 0.0;
        self.cooldown = self.cooldown.max(1.5);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_quality_has_hysteresis_and_cooldown() {
        let mut auto = AutoQuality::default();
        for _ in 0..40 {
            assert_eq!(auto.observe(18.5), Quality::Balanced);
        }
        for _ in 0..110 {
            auto.observe(30.0);
        }
        assert_eq!(auto.profile, Quality::Eco);
        for _ in 0..266 {
            assert_eq!(auto.observe(16.67), Quality::Eco);
        }
        for _ in 0..240 {
            auto.observe(16.67);
        }
        assert_eq!(auto.profile, Quality::Balanced);
        auto.suspend();
        assert_eq!(auto.observe(4000.0), Quality::Balanced);
    }

    #[test]
    fn pixel_budget_preserves_aspect_and_limits_retina_size() {
        let limits = Quality::Ultra.limits();
        let (w, h) = limits.resolution(1920, 1080, 2.0);
        assert!(f64::from(w) * f64::from(h) <= limits.pixels);
        assert!((f64::from(w) / f64::from(h) - 16.0 / 9.0).abs() < 0.003);
    }
}
