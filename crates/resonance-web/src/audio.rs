use js_sys::{Array, Float32Array, Promise};
use wasm_bindgen::{JsValue, prelude::wasm_bindgen};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{DragEvent, Event, File, KeyboardEvent};

use resonance_core::EngineState;
use resonance_dsp::{
    analyzer::{Analyzer, FftSize},
    features::AudioFeatures,
    synth::{self, Voice},
};

use crate::dom;

#[wasm_bindgen(raw_module = "/audio.js")]
extern "C" {
    #[wasm_bindgen(js_name = prepareLoop)]
    fn prepare_loop() -> Promise;
    #[wasm_bindgen(js_name = loadFile)]
    fn load_file(file: File) -> Promise;
    #[wasm_bindgen(js_name = playLoop)]
    fn play_loop(ticket: u32, name: &str, kind: &str, samples: &Float32Array) -> Promise;
    fn capture(display: bool) -> Promise;
    fn stop();
    fn toggle() -> Promise;
    fn volume(level: f64);
    #[wasm_bindgen(js_name = setFileRepeat)]
    fn set_file_repeat(enabled: bool);
    fn seek(seconds: f64);
    fn state() -> Array;
    #[wasm_bindgen(js_name = analyserSamples)]
    fn analyser_samples(buffer: &Float32Array) -> f32;
    #[wasm_bindgen(js_name = sourceRevision)]
    fn source_revision() -> u32;
    #[wasm_bindgen(js_name = sampleStatus)]
    fn sample_status() -> f32;
    #[wasm_bindgen(js_name = workletSamples)]
    fn worklet_samples(buffer: &Float32Array) -> bool;
    #[wasm_bindgen(js_name = sampleMetrics)]
    fn sample_metrics() -> Array;
}

pub struct Audio {
    analyzer: Analyzer,
    samples: Vec<f32>,
    analyser_transfer: Float32Array,
    worklet_transfer: Float32Array,
    block: [f32; 1024],
    rate: f32,
    source_revision: u32,
    analysis_revision: u32,
    size: FftSize,
    pub status: &'static str,
}

impl Audio {
    pub fn new() -> Self {
        let size = FftSize::Medium;
        Self {
            analyzer: Analyzer::new(size, 48_000.0),
            samples: vec![0.0; size.samples()],
            analyser_transfer: Float32Array::new_with_length(size.samples() as u32),
            worklet_transfer: Float32Array::new_with_length(1024),
            block: [0.0; 1024],
            rate: 48_000.0,
            source_revision: 0,
            analysis_revision: 0,
            size,
            status: "Idle",
        }
    }

    pub fn configure(&mut self, size: FftSize) {
        if size != self.size {
            self.size = size;
            self.samples.resize(size.samples(), 0.0);
            self.analyser_transfer = Float32Array::new_with_length(size.samples() as u32);
            self.analyzer = Analyzer::new(size, self.rate);
            self.analysis_revision = self.analysis_revision.wrapping_add(1);
        }
    }

    pub fn update(&mut self, dt: f32) -> (&AudioFeatures, u32) {
        let status = sample_status();
        let rate = status.abs();
        if rate > 0.0 && rate != self.rate {
            self.rate = rate;
            self.analyzer = Analyzer::new(self.size, rate);
            self.analysis_revision = self.analysis_revision.wrapping_add(1);
        }
        let revision = source_revision();
        if revision != self.source_revision {
            self.source_revision = revision;
            self.analyzer.reset();
            self.analysis_revision = self.analysis_revision.wrapping_add(1);
        }
        if status > 0.0 {
            self.status = "AudioWorklet";
            for _ in 0..4 {
                if !worklet_samples(&self.worklet_transfer) {
                    break;
                }
                self.worklet_transfer.copy_to(&mut self.block);
                self.analyzer.push(&self.block);
            }
        } else {
            if status < 0.0 && analyser_samples(&self.analyser_transfer) > 0.0 {
                self.status = "AnalyserNode";
                self.analyser_transfer.copy_to(&mut self.samples);
            } else {
                self.status = "Idle";
                self.samples.fill(0.0);
            }
            self.analyzer.analyze(&self.samples, dt);
        }
        (self.analyzer.features(), self.analysis_revision)
    }

    pub fn report(&self) {
        let f = self.analyzer.features();
        dom::text(
            "bpm",
            &f.tempo
                .map_or("— BPM".to_owned(), |tempo| format!("{tempo:.0} BPM")),
        );
        dom::text("confidence", &format!("{:.0}%", f.confidence * 100.0));
        dom::text("audio-rms", &format!("{:.2}", f.rms));
        dom::text("audio-peak", &format!("{:.2}", f.peak));
        dom::text("audio-centroid", &format!("{:.0} Hz", f.centroid_hz));
        dom::text("audio-source-status", self.status);
        let metrics = sample_metrics();
        let latency = metrics.get(0).as_f64().unwrap_or(0.0);
        let dropped = metrics.get(1).as_f64().unwrap_or(0.0);
        dom::text("audio-latency", &format!("{latency:.0} ms / {dropped:.0}"));
    }
}

fn load(file: File) {
    input_pending("Decoding local audio…");
    run(load_file(file), Some("Local audio ready"));
}

fn input_feedback(text: &str, error: bool) {
    let feedback = dom::element("input-feedback");
    feedback.set_text_content(Some(text));
    let _ = feedback.toggle_attribute_with_force("data-error", error);
}

fn input_pending(text: &str) {
    input_feedback(text, false);
    dom::text("message", text);
}

fn run(promise: Promise, source_success: Option<&'static str>) {
    spawn_local(async move {
        match JsFuture::from(promise).await {
            Ok(value) if value.as_bool() == Some(false) => {}
            Ok(_) => {
                let _ = dom::element("viewport").remove_attribute("data-audio-error");
                refresh();
                if source_success.is_some() {
                    input_feedback("", false);
                }
                dom::text("message", source_success.unwrap_or_default());
            }
            Err(error) => report_error(error, source_success.is_some()),
        }
    });
}

fn report_error(error: JsValue, from_source: bool) {
    let reason = js_sys::Reflect::get(&error, &"message".into())
        .ok()
        .and_then(|message| message.as_string())
        .or_else(|| error.as_string())
        .unwrap_or_else(|| "The audio request failed.".into());
    let _ = dom::element("viewport").set_attribute("data-audio-error", "true");
    if from_source {
        input_feedback(&reason, true);
    }
    dom::text("message", &reason);
}

fn start_demo() {
    start_loop(None);
}

fn start_loop(voice: Option<Voice>) {
    input_pending("Preparing procedural audio…");
    let activation = prepare_loop();
    spawn_local(async move {
        match JsFuture::from(activation).await {
            Ok(value) if value.as_bool() == Some(false) => {}
            Ok(value) => {
                let values = Array::from(&value);
                let ticket = values.get(0).as_f64().unwrap_or_default() as u32;
                let rate = values.get(1).as_f64().unwrap_or(48_000.0) as u32;
                let (name, kind, samples, message) = match voice {
                    Some(voice) => (
                        voice.name(),
                        "synth",
                        synth::phrase(voice, rate),
                        "Synth playing",
                    ),
                    None => (
                        "Afterimage",
                        "demo",
                        resonance_dsp::demo::afterimage(rate),
                        "Procedural demo playing",
                    ),
                };
                run(
                    play_loop(ticket, name, kind, &Float32Array::from(samples.as_slice())),
                    Some(message),
                );
            }
            Err(error) => report_error(error, true),
        }
    });
}

pub fn toggle_transport() {
    let kind = state().get(0);
    if kind == "silent" {
        start_demo();
    } else {
        let stopped = (kind == "microphone" || kind == "display").then_some("Capture stopped");
        run(toggle(), stopped);
    }
}

fn pressed(id: &str) -> bool {
    dom::element(id).get_attribute("aria-pressed").as_deref() == Some("true")
}

fn set_pressed(id: &str, active: bool) {
    let _ = dom::element(id).set_attribute("aria-pressed", if active { "true" } else { "false" });
}

fn apply_output_volume() {
    let level = if pressed("mute") {
        0.0
    } else {
        dom::input("volume").value_as_number() / 100.0
    };
    volume(level);
}

fn bind_output_controls() {
    const VOLUME_KEY: &str = "resonance.playback-volume";
    const MUTE_KEY: &str = "resonance.playback-muted";
    let storage = dom::window().local_storage().ok().flatten();
    if let Some(store) = &storage {
        if let Some(level) = store
            .get_item(VOLUME_KEY)
            .ok()
            .flatten()
            .and_then(|value| value.parse::<f64>().ok())
            .filter(|level| (0.0..=100.0).contains(level))
        {
            for id in ["volume", "mobile-volume"] {
                dom::input(id).set_value_as_number(level);
            }
        }
        let muted = store.get_item(MUTE_KEY).ok().flatten().as_deref() == Some("true");
        for id in ["mute", "mobile-mute"] {
            set_pressed(id, muted);
        }
    }
    apply_output_volume();
    for (id, other) in [("volume", "mobile-volume"), ("mobile-volume", "volume")] {
        let input = dom::input(id);
        dom::listen::<Event>(&input, "input", move |_| {
            dom::input(other).set_value_as_number(dom::input(id).value_as_number());
            apply_output_volume();
        });
        let storage = storage.clone();
        dom::listen::<Event>(&input, "change", move |_| {
            if let Some(store) = &storage {
                let _ = store.set_item(VOLUME_KEY, &dom::input(id).value());
            }
        });
    }
    for id in ["mute", "mobile-mute"] {
        let storage = storage.clone();
        dom::click(id, move || {
            let muted = !pressed(id);
            for button in ["mute", "mobile-mute"] {
                set_pressed(button, muted);
            }
            apply_output_volume();
            if let Some(store) = &storage {
                let _ = store.set_item(MUTE_KEY, if muted { "true" } else { "false" });
            }
        });
    }
}

pub fn bind() {
    dom::click("start-demo", start_demo);
    dom::click("demo-source", start_demo);
    dom::click("synth-source", || {
        let voice = match dom::select("synth-voice").value().as_str() {
            "sub" => Voice::Sub,
            "glass" => Voice::Glass,
            "reed" => Voice::Reed,
            _ => Voice::Ensemble,
        };
        start_loop(Some(voice));
    });
    dom::click("silent-preview", || {
        stop();
        let viewport = dom::element("viewport");
        let _ = viewport.set_attribute("data-silent-choice", "true");
        let _ = viewport.remove_attribute("data-audio-error");
        input_feedback("", false);
        refresh();
        dom::text("message", "Silent preview");
    });
    dom::click("play", toggle_transport);
    for id in ["local-source", "open-audio"] {
        dom::click(id, || dom::input("audio-file").click());
    }
    dom::click("mic-source", || {
        input_pending("Waiting for microphone permission…");
        run(capture(false), Some("Microphone active"));
    });
    dom::click("display-source", || {
        input_pending("Choose a tab and enable audio sharing…");
        run(capture(true), Some("Display audio active"));
    });
    dom::listen::<Event>(&dom::input("audio-file"), "change", |_| {
        let input = dom::input("audio-file");
        if let Some(file) = input.files().and_then(|files| files.get(0)) {
            load(file);
        }
        input.set_value("");
    });
    bind_output_controls();
    dom::click("repeat-file", || {
        let enabled = !pressed("repeat-file");
        set_pressed("repeat-file", enabled);
        set_file_repeat(enabled);
    });
    let timeline = dom::input("seek");
    dom::listen::<Event>(&timeline, "input", |_| {
        seek(dom::input("seek").value_as_number());
    });
    dom::listen::<KeyboardEvent>(&timeline, "keydown", seek_from_keyboard);
    let stage = dom::element("viewport");
    dom::listen::<DragEvent>(&stage, "dragover", |event| {
        if let Some(transfer) = event.data_transfer()
            && transfer.types().includes(&"Files".into(), 0)
        {
            event.prevent_default();
            let _ = dom::element("viewport").class_list().add_1("drag-over");
        }
    });
    dom::listen::<DragEvent>(&stage, "dragleave", |_| {
        let _ = dom::element("viewport").class_list().remove_1("drag-over");
    });
    dom::listen::<DragEvent>(&dom::window(), "dragover", |event| {
        if event
            .data_transfer()
            .is_some_and(|transfer| transfer.types().includes(&"Files".into(), 0))
        {
            event.prevent_default();
        }
    });
    dom::listen::<DragEvent>(&dom::window(), "drop", |event| {
        event.prevent_default();
        let _ = dom::element("viewport").class_list().remove_1("drag-over");
        if let Some(file) = event
            .data_transfer()
            .and_then(|transfer| transfer.files())
            .and_then(|files| files.get(0))
        {
            load(file);
        }
    });
    refresh();
}

fn seek_from_keyboard(event: KeyboardEvent) {
    if event.alt_key() || event.ctrl_key() || event.meta_key() {
        return;
    }
    let timeline = dom::input("seek");
    if timeline.disabled() {
        return;
    }
    let current = timeline.value_as_number();
    let target = match event.key().as_str() {
        "ArrowLeft" | "ArrowDown" => current - 5.0,
        "ArrowRight" | "ArrowUp" => current + 5.0,
        "Home" => 0.0,
        "End" => timeline.max().parse().unwrap_or(current),
        _ => return,
    };
    event.prevent_default();
    seek(target);
    refresh();
}

fn show_current_source(kind: &str) {
    let panel = dom::element("audio-input");
    if panel.get_attribute("data-source").as_deref() == Some(kind) {
        return;
    }
    let _ = panel.set_attribute("data-source", kind);
    for (source, control) in [
        ("demo", "demo-source"),
        ("file", "local-source"),
        ("microphone", "mic-source"),
        ("display", "display-source"),
        ("synth", "synth-source"),
    ] {
        let button = dom::element(control);
        if kind == source {
            let _ = button.set_attribute("aria-current", "true");
        } else {
            let _ = button.remove_attribute("aria-current");
        }
    }
}

pub fn refresh() -> (EngineState, f32) {
    let snapshot = state();
    let kind = snapshot.get(0).as_string().unwrap_or_default();
    let playing = snapshot.get(2).as_bool().unwrap_or(false);
    let current = snapshot.get(3).as_f64().unwrap_or(0.0);
    let duration = snapshot.get(4).as_f64().unwrap_or(0.0);
    let ended = snapshot.get(5).as_bool().unwrap_or(false);
    let capture = kind == "microphone" || kind == "display";
    let silent = kind == "silent";
    show_current_source(&kind);
    let _ = dom::element("repeat-file").toggle_attribute_with_force("disabled", kind != "file");
    dom::text(
        "track-name",
        &snapshot.get(1).as_string().unwrap_or_default(),
    );
    dom::text(
        "track-kind",
        match kind.as_str() {
            "file" => "LOCAL FILE",
            "demo" => "PROCEDURAL DEMO",
            "synth" => "SYNTHESIZER",
            "microphone" => "MICROPHONE",
            "display" => "DISPLAY AUDIO",
            _ => "LOCAL SESSION",
        },
    );
    dom::text(
        "viewport-signal",
        if playing {
            "AUDIO ACTIVE"
        } else if ended {
            "ENDED"
        } else if silent {
            "SILENT PREVIEW"
        } else {
            "PAUSED"
        },
    );
    let play = dom::element("play");
    let (symbol, label) = if capture {
        ("■", "Stop capture")
    } else if playing {
        ("Ⅱ", "Pause")
    } else if ended {
        ("↺", "Replay audio")
    } else {
        ("▶", "Play")
    };
    play.set_text_content(Some(symbol));
    let _ = play.set_attribute("aria-label", label);
    let _ = dom::element("stage-actions")
        .class_list()
        .toggle_with_force(
            "dormant",
            !silent || dom::element("viewport").has_attribute("data-silent-choice"),
        );
    let range = dom::input("seek");
    range.set_disabled(duration <= 0.0);
    range.set_max(&duration.to_string());
    range.set_value_as_number(current);
    if duration > 0.0 {
        let time = format!("{} of {}", spoken_time(current), spoken_time(duration));
        if range.get_attribute("aria-valuetext").as_deref() != Some(time.as_str()) {
            let _ = range.set_attribute("aria-valuetext", &time);
        }
    } else {
        let _ = range.remove_attribute("aria-valuetext");
    }
    dom::text(
        "clock",
        &format!("{} / {}", clock(current), clock(duration)),
    );
    let lifecycle = if playing {
        EngineState::Playing
    } else if !silent {
        EngineState::Paused
    } else if dom::element("viewport").has_attribute("data-audio-error") {
        EngineState::Error
    } else {
        EngineState::Ready
    };
    (lifecycle, current as f32)
}

fn clock(time: f64) -> String {
    let seconds = time.max(0.0) as u32;
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

fn spoken_time(time: f64) -> String {
    let whole_seconds = time.max(0.0) as u32;
    let minutes = whole_seconds / 60;
    let seconds = whole_seconds % 60;
    let second_unit = if seconds == 1 { "second" } else { "seconds" };
    if minutes == 0 {
        format!("{seconds} {second_unit}")
    } else {
        let minute_unit = if minutes == 1 { "minute" } else { "minutes" };
        format!("{minutes} {minute_unit}, {seconds} {second_unit}")
    }
}
