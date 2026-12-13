use std::cell::{Cell, RefCell};
use std::rc::Rc;

use js_sys::Promise;
use resonance_dsp::features::AudioFeatures;
use resonance_presets::{
    Controls, Gradient, MAX_FILE_BYTES, MAX_LOCAL, MAX_ROUTES, Preset, builtins, decode,
    modulation::{Curve, Modulator, Route, Signals, Source, Target},
};
use resonance_scenes::SceneId;
use wasm_bindgen::{JsCast, prelude::wasm_bindgen};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    Element, Event, File, HtmlDialogElement, HtmlElement, HtmlInputElement, HtmlSelectElement,
    UrlSearchParams,
};

use crate::{dom, runtime::select_scene};

const STORAGE: &str = "resonance.user-presets.v2";

#[wasm_bindgen(raw_module = "/studio-interop.js")]
extern "C" {
    pub fn download(name: &str, content: &str, mime: &str);
    #[wasm_bindgen(js_name = copyText)]
    fn copy_text(text: &str) -> Promise;
    #[wasm_bindgen(js_name = readText)]
    fn read_text(file: File) -> Promise;
}

pub struct Inputs {
    sliders: [HtmlInputElement; 11],
    form: HtmlSelectElement,
    custom: HtmlInputElement,
    start: HtmlInputElement,
    end: HtmlInputElement,
}

const SLIDERS: [(&str, f32, &str); 11] = [
    ("intensity", 100.0, "%"),
    ("motion", 100.0, "%"),
    ("hue", 360.0, "°"),
    ("bloom", 100.0, "%"),
    ("trails", 100.0, "%"),
    ("exposure", 100.0, "%"),
    ("scene-count", 1.0, ""),
    ("scene-extra", 100.0, "%"),
    ("sensitivity", 100.0, "%"),
    ("pan-x", 100.0, "%"),
    ("pan-y", 100.0, "%"),
];

impl Inputs {
    fn new() -> Self {
        let sliders = SLIDERS.map(|(id, _, _)| dom::input(id));
        Self {
            sliders,
            form: dom::select("scene-form"),
            custom: dom::input("custom-gradient"),
            start: dom::input("gradient-start"),
            end: dom::input("gradient-end"),
        }
    }

    pub fn read(&self) -> Controls {
        let values = self
            .sliders
            .each_ref()
            .map(|input| input.value_as_number() as f32);
        let gradient = if self.custom.checked() {
            Gradient {
                enabled: true,
                start: color(&self.start.value()),
                end: color(&self.end.value()),
            }
        } else {
            Gradient::default()
        };
        Controls {
            intensity: values[0] / 100.0,
            motion: values[1] / 100.0,
            hue: values[2] / 360.0,
            bloom: values[3] / 100.0,
            trails: values[4] / 100.0,
            exposure: values[5] / 100.0,
            detail: values[6] as u32,
            amount: values[7] / 100.0,
            sensitivity: values[8] / 100.0,
            pan: [values[9] / 100.0, values[10] / 100.0],
            mode: self.form.selected_index() == 1,
            gradient,
        }
    }

    fn write(&self, value: Controls) {
        let normalized = [
            value.intensity,
            value.motion,
            value.hue,
            value.bloom,
            value.trails,
            value.exposure,
            value.detail as f32,
            value.amount,
            value.sensitivity,
            value.pan[0],
            value.pan[1],
        ];
        for ((input, (id, scale, suffix)), value) in
            self.sliders.iter().zip(SLIDERS).zip(normalized)
        {
            let actual = (value * scale).round();
            input.set_value_as_number(f64::from(actual));
            dom::text(&format!("{id}-value"), &format!("{actual:.0}{suffix}"));
        }
        self.form.set_selected_index(i32::from(value.mode));
        self.custom.set_checked(value.gradient.enabled);
        self.start.set_value(&color_hex(value.gradient.start));
        self.end.set_value(&color_hex(value.gradient.end));
    }

    fn bind(&self) {
        for (input, (id, _, suffix)) in self.sliders.iter().zip(SLIDERS) {
            let input = input.clone();
            dom::listen::<Event>(&input.clone(), "input", move |_| {
                dom::text(
                    &format!("{id}-value"),
                    &format!("{}{suffix}", input.value()),
                );
            });
        }
    }
}

fn color(hex: &str) -> [u8; 3] {
    let n = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0);
    [(n >> 16) as u8, (n >> 8) as u8, n as u8]
}

fn color_hex(color: [u8; 3]) -> String {
    let [r, g, b] = color;
    format!("#{r:02x}{g:02x}{b:02x}")
}

pub struct Creative {
    scene: Rc<Cell<SceneId>>,
    pub inputs: Inputs,
    active: Preset,
    builtins: Vec<Preset>,
    saved: Vec<Preset>,
    pending_removal: Option<usize>,
    modulation: Modulator,
}

impl Creative {
    pub fn bind(scene: Rc<Cell<SceneId>>) -> Rc<RefCell<Self>> {
        let active = Preset::new(scene.get());
        let creative = Rc::new(RefCell::new(Self {
            scene,
            inputs: Inputs::new(),
            modulation: Modulator::new(active.seed),
            active,
            builtins: builtins(),
            saved: load_saved(),
            pending_removal: None,
        }));
        creative.borrow().inputs.bind();
        creative.borrow().refresh_presets(None);
        creative.borrow().refresh_routes();
        for (id, handler) in [
            ("preset-save", Self::save as fn(&mut Self)),
            ("preset-copy", Self::duplicate),
            ("preset-rename", Self::rename),
            ("preset-remove", Self::request_removal),
            ("preset-remove-confirm", Self::remove_saved),
            ("preset-reset", Self::reset),
            ("preset-random", Self::randomize),
            ("preset-export", Self::export),
            ("preset-share", Self::share),
            ("route-add", Self::add_route),
            ("route-remove", Self::remove_route),
        ] {
            let state = creative.clone();
            dom::click(id, move || handler(&mut state.borrow_mut()));
        }
        let state = creative.clone();
        dom::listen::<Event>(&dom::select("preset-select"), "change", move |_| {
            let mut state = state.borrow_mut();
            let index = dom::select("preset-select").selected_index() - 1;
            if let Some(preset) = state
                .builtins
                .iter()
                .chain(&state.saved)
                .nth(index as usize)
                .cloned()
            {
                state.apply(preset);
            }
            state.refresh_preset_actions();
        });
        dom::click("preset-remove-cancel", || preset_dialog().close());
        let state = creative.clone();
        dom::listen::<Event>(&preset_dialog(), "close", move |_| {
            let mut state = state.borrow_mut();
            let cancelled = state.pending_removal.take().is_some();
            let target = if cancelled && state.selected_saved().is_some() {
                "preset-remove"
            } else {
                "preset-select"
            };
            let control: HtmlElement = dom::element(target).unchecked_into();
            let _ = control.focus();
        });
        dom::click("preset-import", || dom::input("preset-file").click());
        let shared = creative.clone();
        dom::listen::<Event>(&dom::input("preset-file"), "change", move |_| {
            let input = dom::input("preset-file");
            let file = input.files().and_then(|files| files.get(0));
            input.set_value("");
            let Some(file) = file else {
                return;
            };
            if file.size() > MAX_FILE_BYTES as f64 {
                dom::text("message", "Preset exceeds 32 KiB.");
                return;
            }
            let creative = shared.clone();
            spawn_local(async move {
                match JsFuture::from(read_text(file)).await {
                    Ok(text) => creative
                        .borrow_mut()
                        .import(&text.as_string().unwrap_or_default()),
                    Err(_) => dom::text("message", "The preset file could not be read."),
                }
            });
        });
        let hash = dom::window().location().hash().unwrap_or_default();
        if let Some(fragment) = hash.strip_prefix("#preset=")
            && fragment.len() <= MAX_FILE_BYTES * 3
            && let Ok(parameters) = UrlSearchParams::new_with_str(&hash[1..])
            && let Some(value) = parameters.get("preset")
        {
            creative.borrow_mut().import(&value);
        }
        creative
    }

    pub fn modulate(&mut self, frame: Signals<'_>) -> (Controls, u32) {
        let mut controls = self.inputs.read();
        self.modulation
            .tick(&mut controls, &self.active.routes, frame);
        controls.clamp(self.scene.get());
        (controls, self.active.seed)
    }

    pub fn set_audio_sensitivity(
        frame: &mut resonance_renderer::Frame,
        audio: &AudioFeatures,
        sensitivity: f32,
    ) {
        frame.set_audio(audio);
        let scale = sensitivity * 2.0;
        for level in frame
            .low
            .iter_mut()
            .chain(frame.high[..3].iter_mut())
            .chain(frame.spectrum.iter_mut().flatten())
        {
            *level = (*level * scale).min(1.0);
        }
    }

    fn apply(&mut self, preset: Preset) {
        select_scene(&self.scene, preset.scene as usize);
        self.inputs.write(preset.controls);
        self.modulation = Modulator::new(preset.seed);
        dom::input("preset-name").set_value(&preset.name);
        dom::text("message", &format!("Applied {}", preset.name));
        self.active = preset;
        self.refresh_routes();
    }

    fn capture(&self) -> Preset {
        let mut preset = self.active.clone();
        preset.scene = self.scene.get();
        preset.controls = self.inputs.read();
        let name = dom::input("preset-name").value();
        if !name.trim().is_empty() {
            preset.name = name;
        }
        preset
    }

    fn selected_saved(&self) -> Option<usize> {
        let selected = dom::select("preset-select").selected_index() as usize;
        selected
            .checked_sub(self.builtins.len() + 1)
            .filter(|&index| index < self.saved.len())
    }

    fn save(&mut self) {
        let mut preset = self.capture();
        if let Err(message) = preset.validate() {
            dom::text("message", message);
            return;
        }
        let index = self.saved.iter().position(|item| item.name == preset.name);
        if let Some(index) = index {
            self.saved[index] = preset;
            self.store(index);
        } else {
            self.insert(preset);
        }
    }

    fn insert(&mut self, preset: Preset) {
        if self.saved.len() >= MAX_LOCAL {
            dom::text("message", "The local library holds up to 32 presets.");
            return;
        }
        self.saved.push(preset);
        self.store(self.saved.len() - 1);
    }

    fn duplicate(&mut self) {
        let mut preset = self.capture();
        let base: String = preset.name.chars().take(53).collect();
        for i in 1..=MAX_LOCAL {
            let suffix = if i == 1 {
                "Copy".into()
            } else {
                format!("Copy {i}")
            };
            let name = format!("{base} {suffix}");
            if !self.saved.iter().any(|saved| saved.name == name) {
                preset.name = name;
                break;
            }
        }
        if let Err(message) = preset.validate() {
            dom::text("message", message);
            return;
        }
        dom::input("preset-name").set_value(&preset.name);
        self.insert(preset);
    }

    fn rename(&mut self) {
        let Some(index) = self.selected_saved() else {
            dom::text("message", "Select a saved preset to rename it.");
            return;
        };
        let mut preset = self.saved[index].clone();
        preset.name = dom::input("preset-name").value();
        if let Err(message) = preset.validate() {
            dom::text("message", message);
            return;
        }
        if self
            .saved
            .iter()
            .enumerate()
            .any(|(i, item)| i != index && item.name == preset.name)
        {
            dom::text("message", "That preset name is already taken.");
            return;
        }
        self.saved[index] = preset;
        self.store(index);
    }

    fn request_removal(&mut self) {
        let Some(index) = self.selected_saved() else {
            return;
        };
        dom::text("preset-remove-name", &self.saved[index].name);
        if preset_dialog().show_modal().is_ok() {
            self.pending_removal = Some(index);
        } else {
            dom::text("message", "The preset removal dialog could not open.");
        }
    }

    fn remove_saved(&mut self) {
        let Some(index) = self.pending_removal.take() else {
            return;
        };
        self.saved.remove(index);
        self.refresh_presets(None);
        dom::text(
            "message",
            if self.persist_saved() {
                "Preset removed from this device"
            } else {
                "Preset removed for this session. Local storage is unavailable."
            },
        );
        preset_dialog().close();
    }

    fn reset(&mut self) {
        self.apply(Preset::new(self.scene.get()));
        self.clear_preset_selection();
    }

    pub fn randomize(&mut self) {
        let mut preset = self.capture();
        let requested = dom::input("random-seed").value_as_number();
        let seed = if requested.is_finite() {
            requested as u32
        } else {
            (js_sys::Math::random() * 16_777_214.0) as u32 + 1
        };
        preset.randomize(seed);
        self.apply(preset);
        self.clear_preset_selection();
        dom::text("message", &format!("Randomized with seed {seed}"));
    }

    fn export(&mut self) {
        let mut preset = self.capture();
        if let Err(message) = preset.validate() {
            dom::text("message", message);
            return;
        }
        if let Ok(json) = serde_json::to_string_pretty(&preset) {
            download(
                &format!("resonance-{}.json", preset.scene.name().to_lowercase()),
                &json,
                "application/json",
            );
            dom::text("message", "Preset exported");
        }
    }

    fn share(&mut self) {
        let mut preset = self.capture();
        if let Err(message) = preset.validate() {
            dom::text("message", message);
            return;
        }
        let location = dom::window().location();
        let Ok(parameters) = UrlSearchParams::new() else {
            return;
        };
        let Ok(json) = serde_json::to_string(&preset) else {
            return;
        };
        parameters.set("preset", &json);
        let link = format!(
            "{}{}{}#{}",
            location.origin().unwrap_or_default(),
            location.pathname().unwrap_or_default(),
            location.search().unwrap_or_default(),
            String::from(parameters.to_string())
        );
        let input = dom::input("share-url");
        input.set_hidden(false);
        input.set_value(&link);
        let _ = input.focus();
        input.select();
        spawn_local(async move {
            let result = JsFuture::from(copy_text(&link)).await;
            dom::text(
                "message",
                if result.is_ok() {
                    "Preset link copied"
                } else {
                    "Select and copy the preset link."
                },
            );
        });
    }

    fn import(&mut self, json: &str) {
        match decode(json) {
            Ok(preset) => {
                self.apply(preset);
                self.clear_preset_selection();
            }
            Err(message) => dom::text("message", message),
        }
    }

    fn refresh_presets(&self, selected: Option<usize>) {
        let dropdown = dom::select("preset-select");
        dropdown.set_text_content(None);
        option(&dropdown, "Browse presets");
        let builtins = option_group(&dropdown, "Built-in presets");
        for preset in &self.builtins {
            option(
                &builtins,
                &format!("{} · {}", preset.scene.name(), preset.name),
            );
        }
        if !self.saved.is_empty() {
            let saved = option_group(&dropdown, "Saved on this device");
            for preset in &self.saved {
                option(&saved, &preset.name);
            }
        }
        if let Some(index) = selected {
            dropdown.set_selected_index((self.builtins.len() + 1 + index) as i32);
        }
        self.refresh_preset_actions();
    }

    fn refresh_preset_actions(&self) {
        let unavailable = self.selected_saved().is_none();
        for id in ["preset-rename", "preset-remove"] {
            let _ = dom::element(id).toggle_attribute_with_force("disabled", unavailable);
        }
    }

    fn clear_preset_selection(&self) {
        dom::select("preset-select").set_selected_index(0);
        self.refresh_preset_actions();
    }

    fn persist_saved(&self) -> bool {
        serde_json::to_string(&self.saved)
            .ok()
            .and_then(|json| {
                dom::window()
                    .local_storage()
                    .ok()
                    .flatten()
                    .and_then(|storage| storage.set_item(STORAGE, &json).ok())
            })
            .is_some()
    }

    fn store(&self, index: usize) {
        self.refresh_presets(Some(index));
        dom::text(
            "message",
            if self.persist_saved() {
                "Preset saved on this device"
            } else {
                "Preset retained for this session. Local storage is unavailable."
            },
        );
    }

    fn add_route(&mut self) {
        if self.active.routes.len() >= MAX_ROUTES {
            dom::text("message", "The modulation matrix holds up to 16 routes.");
            return;
        }
        let mut route = Route {
            source: Source::ALL[dom::select("route-source").selected_index().max(0) as usize],
            target: Target::ALL[dom::select("route-target").selected_index().max(0) as usize],
            curve: Curve::ALL[dom::select("route-curve").selected_index().max(0) as usize],
            amount: number("route-amount", 0.4),
            sensitivity: number("route-sensitivity", 1.0),
            minimum: number("route-minimum", 0.0),
            maximum: number("route-maximum", 1.0),
            attack: number("route-attack", 0.045),
            release: number("route-release", 0.23),
            rate: number("route-rate", 0.3),
        };
        route.clamp();
        self.active.routes.push(route);
        self.refresh_routes();
    }

    fn remove_route(&mut self) {
        let index = dom::select("route-list").selected_index();
        if index >= 0 && (index as usize) < self.active.routes.len() {
            self.active.routes.remove(index as usize);
            self.modulation = Modulator::new(self.active.seed);
            self.refresh_routes();
        }
    }

    fn refresh_routes(&self) {
        let dropdown = dom::select("route-list");
        dropdown.set_text_content(None);
        if self.active.routes.is_empty() {
            option(&dropdown, "No routes");
        }
        for route in &self.active.routes {
            option(
                &dropdown,
                &format!(
                    "{} → {}  {:+.0}%",
                    route.source.label(),
                    route.target.label(),
                    route.amount * 100.0
                ),
            );
        }
    }
}

fn load_saved() -> Vec<Preset> {
    let json = dom::window()
        .local_storage()
        .ok()
        .flatten()
        .and_then(|store| store.get_item(STORAGE).ok().flatten());
    let mut presets = json
        .filter(|json| json.len() <= MAX_FILE_BYTES * MAX_LOCAL)
        .and_then(|json| serde_json::from_str::<Vec<Preset>>(&json).ok())
        .unwrap_or_default();
    presets.truncate(MAX_LOCAL);
    presets.retain_mut(|preset| preset.validate().is_ok());
    presets
}

fn number(id: &str, default: f32) -> f32 {
    let value = dom::input(id).value_as_number() as f32;
    if value.is_finite() { value } else { default }
}

fn preset_dialog() -> HtmlDialogElement {
    dom::element("preset-remove-dialog").unchecked_into()
}

fn option_group(select: &HtmlSelectElement, label: &str) -> Element {
    let group = dom::document()
        .create_element("optgroup")
        .expect("create preset group");
    let _ = group.set_attribute("label", label);
    let _ = select.append_child(&group);
    group
}

fn option(parent: &Element, text: &str) {
    if let Ok(item) = dom::document().create_element("option") {
        item.set_text_content(Some(text));
        let _ = parent.append_child(&item);
    }
}

pub fn add_matrix_options() {
    let sources = dom::select("route-source");
    let targets = dom::select("route-target");
    let curves = dom::select("route-curve");
    for source in Source::ALL {
        option(&sources, source.label());
    }
    for target in Target::ALL {
        option(&targets, target.label());
    }
    for curve in Curve::ALL {
        option(&curves, curve.label());
    }
    sources.set_selected_index(Source::Bass as i32);
}
