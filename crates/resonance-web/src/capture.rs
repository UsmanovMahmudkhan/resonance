use js_sys::{Array, Promise};
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen_futures::{JsFuture, spawn_local};

use crate::dom;

#[wasm_bindgen(raw_module = "/capture.js")]
extern "C" {
    fn capabilities() -> Array;
    fn screenshot() -> Promise;
    fn record(format: &str, profile: &str, with_audio: bool) -> Promise;
    #[wasm_bindgen(js_name = stopRecording)]
    fn stop_recording();
    #[wasm_bindgen(js_name = recordingState)]
    fn recording_state() -> Array;
    #[wasm_bindgen(js_name = recordingDimensions)]
    fn recording_dimensions() -> Option<Array>;
}

pub fn dimensions() -> Option<(u32, u32)> {
    let dimensions = recording_dimensions()?;
    Some((
        dimensions.get(0).as_f64()? as u32,
        dimensions.get(1).as_f64()? as u32,
    ))
}

pub fn bind() {
    dom::click("screenshot", || run(screenshot(), "PNG exported"));
    dom::click("record", || {
        if recording_state().get(0).as_bool().unwrap_or(false) {
            stop_recording();
        } else {
            run(
                record(
                    &dom::select("record-format").value(),
                    &dom::select("record-quality").value(),
                    dom::input("record-audio").checked(),
                ),
                "Recording is limited to two minutes or 128 MiB.",
            );
        }
    });
    refresh();
}

fn run(promise: Promise, success: &'static str) {
    spawn_local(async move {
        match JsFuture::from(promise).await {
            Ok(_) => dom::text("message", success),
            Err(error) => {
                let reason = js_sys::Reflect::get(&error, &"message".into())
                    .ok()
                    .and_then(|message| message.as_string())
                    .unwrap_or_else(|| "Capture failed in the browser.".to_owned());
                dom::text("message", &reason);
            }
        }
        refresh();
    });
}

pub fn refresh() -> bool {
    let ready = capabilities();
    let exists = |index| ready.get(index).as_bool().unwrap_or(false);
    disabled("screenshot", !exists(0));
    disabled("record-format-webm", !exists(1));
    disabled("record-format-mp4", !exists(2));
    disabled("display-source", !exists(3));
    let state = recording_state();
    let active = state.get(0).as_bool().unwrap_or(false);
    let seconds = state.get(1).as_f64().unwrap_or(0.0) as u32;
    disabled("record", !active && !exists(1) && !exists(2));
    disabled("record-format", active);
    disabled("record-quality", active);
    disabled("record-audio", active);
    let control = dom::element("record");
    let _ = control.class_list().toggle_with_force("recording", active);
    control.set_text_content(Some(if active { "■" } else { "●" }));
    let _ = control.set_attribute(
        "aria-label",
        if active {
            "Stop recording"
        } else {
            "Record video"
        },
    );
    let _ = control.set_attribute("aria-pressed", if active { "true" } else { "false" });
    let clock = if active {
        format!("{:02}:{:02}", seconds / 60, seconds % 60)
    } else {
        String::new()
    };
    dom::text("record-clock", &clock);
    let caption = state.get(2).as_string().unwrap_or_default();
    dom::text("record-mime", &caption);
    if let Some(message) = state
        .get(3)
        .as_string()
        .filter(|message| !message.is_empty())
    {
        dom::text("message", &message);
    }
    active
}

fn disabled(id: &str, value: bool) {
    let _ = dom::element(id).toggle_attribute_with_force("disabled", value);
}
