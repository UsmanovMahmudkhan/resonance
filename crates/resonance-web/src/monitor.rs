use resonance_dsp::features::AudioFeatures;
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, Event, HtmlCanvasElement, HtmlInputElement};

use crate::dom;

pub struct Monitor {
    wave: Option<(HtmlCanvasElement, CanvasRenderingContext2d)>,
    reduced: HtmlInputElement,
    low_flash: HtmlInputElement,
}

impl Monitor {
    pub fn new() -> Self {
        let canvas: HtmlCanvasElement = dom::element("transport-wave").unchecked_into();
        let wave = canvas
            .get_context("2d")
            .ok()
            .flatten()
            .and_then(|context| context.dyn_into::<CanvasRenderingContext2d>().ok())
            .map(|context| (canvas, context));
        let reduced = bind_preference(
            "reduced-motion",
            dom::window()
                .match_media("(prefers-reduced-motion: reduce)")
                .ok()
                .flatten()
                .is_some_and(|media| media.matches()),
        );
        let low_flash = bind_preference("low-flash", true);
        Self {
            wave,
            reduced,
            low_flash,
        }
    }

    pub fn reduced(&self) -> bool {
        self.reduced.checked()
    }

    pub fn low_flash(&self) -> bool {
        self.low_flash.checked()
    }

    pub fn update(&self, features: &AudioFeatures) {
        for (index, value) in features.bands.iter().enumerate() {
            let _ =
                dom::element(&format!("band-{index}")).set_attribute("value", &value.to_string());
        }
        let Some((canvas, context)) = &self.wave else {
            return;
        };
        let w = canvas.client_width() as u32;
        let h = canvas.client_height() as u32;
        if w == 0 || h == 0 {
            return;
        }
        if canvas.width() != w || canvas.height() != h {
            canvas.set_width(w);
            canvas.set_height(h);
        }
        let (w, h) = (f64::from(w), f64::from(h));
        context.clear_rect(0.0, 0.0, w, h);
        context.set_fill_style_str(if features.rms > 0.001 {
            "#9276d9"
        } else {
            "#38324d"
        });
        for (i, group) in features.waveform.chunks(2).enumerate() {
            let strength = group
                .iter()
                .map(|sample| sample.abs())
                .fold(0.0_f32, f32::max) as f64;
            let length = 1.0 + strength * h * 0.92;
            let bar = w / 64.0;
            context.fill_rect(
                i as f64 * bar,
                (h - length) * 0.5,
                (bar - 2.0).max(1.0),
                length,
            );
        }
    }
}

fn bind_preference(id: &'static str, default: bool) -> HtmlInputElement {
    let input = dom::input(id);
    let key = format!("resonance.{id}");
    let storage = dom::window().local_storage().ok().flatten();
    let checked = storage
        .as_ref()
        .and_then(|store| store.get_item(&key).ok().flatten())
        .map_or(default, |value| value == "true");
    input.set_checked(checked);
    let preference = input.clone();
    dom::listen::<Event>(&input, "change", move |_| {
        if let Some(storage) = &storage {
            let _ = storage.set_item(
                &key,
                if preference.checked() {
                    "true"
                } else {
                    "false"
                },
            );
        }
    });
    input
}
