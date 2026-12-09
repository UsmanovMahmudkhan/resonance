use resonance_core::{AutoQuality, Limits, Quality};
use web_sys::{Event, HtmlSelectElement};

use crate::dom;

const KEY: &str = "resonance.quality";

pub struct StudioQuality {
    chooser: HtmlSelectElement,
    auto: AutoQuality,
    active: Quality,
}

impl StudioQuality {
    pub fn new() -> Self {
        let chooser = dom::select("quality");
        let storage = dom::window().local_storage().ok().flatten();
        if let Some(value) = storage
            .as_ref()
            .and_then(|store| store.get_item(KEY).ok().flatten())
            && Quality::parse(&value).is_some()
        {
            chooser.set_value(&value);
        }
        let preference = chooser.clone();
        dom::listen::<Event>(&chooser, "change", move |_| {
            if let Some(storage) = &storage {
                let _ = storage.set_item(KEY, &preference.value());
            }
        });
        Self {
            chooser,
            auto: AutoQuality::default(),
            active: Quality::Balanced,
        }
    }

    pub fn sample(&mut self, dt: f64, recording: bool) -> Limits {
        if !recording {
            self.active = match self.chooser.selected_index() {
                1 => Quality::Eco,
                2 => Quality::Balanced,
                3 => Quality::High,
                4 => Quality::Ultra,
                _ => self.auto.observe(dt),
            };
        }
        self.active.limits()
    }

    pub fn report(&self, dt: f64, cpu: f64, gpu: Option<f64>, count: u32) {
        let mode = if self.chooser.selected_index() == 0 {
            format!("Auto · {}", self.active.name())
        } else {
            self.active.name().to_string()
        };
        dom::text("perf-quality", &mode);
        dom::text("perf-frame", &format!("{dt:.1} ms"));
        dom::text("perf-cpu", &format!("{cpu:.1} ms"));
        dom::text(
            "perf-gpu",
            &gpu.map_or_else(|| "—".into(), |ms| format!("{ms:.2} ms")),
        );
        dom::text("perf-count", &format!("{count}"));
    }

    pub fn suspend(&mut self) {
        self.auto.suspend();
    }
}
