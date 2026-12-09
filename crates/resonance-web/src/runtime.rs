use std::cell::{Cell, RefCell};
use std::rc::Rc;

use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{CanvasRenderingContext2d, Event, HtmlCanvasElement, KeyboardEvent};

use resonance_dsp::analyzer::FftSize;

use crate::{audio, dom, preview::Preview};

pub fn start() {
    let canvas: HtmlCanvasElement = dom::element("visual").unchecked_into();
    let Some(context) = canvas
        .get_context("2d")
        .ok()
        .flatten()
        .and_then(|context| context.dyn_into::<CanvasRenderingContext2d>().ok())
    else {
        dom::text("backend", "Unsupported");
        dom::text("message", "This browser cannot create a canvas.");
        return;
    };
    let mut preview = Preview::new(context);
    let controls = Rc::new([Cell::new(0.65_f32), Cell::new(0.5), Cell::new(0.0)]);
    for (index, (id, scale, suffix)) in [
        ("intensity", 0.01, "%"),
        ("motion", 0.01, "%"),
        ("hue", 1.0, "°"),
    ]
    .into_iter()
    .enumerate()
    {
        let controls = controls.clone();
        let slider = dom::input(id);
        dom::listen::<Event>(&slider.clone(), "input", move |_| {
            let value = slider.value_as_number() as f32;
            if value.is_finite() {
                controls[index].set(value * scale);
                dom::text(&format!("{id}-value"), &format!("{value:.0}{suffix}"));
            }
        });
    }
    audio::bind();
    panel("library");
    panel("inspector");
    refresh_panels();
    dom::listen::<Event>(&dom::window(), "resize", |_| refresh_panels());
    dom::click("cinema", cinema);
    dom::click("fullscreen", fullscreen);
    dom::listen::<KeyboardEvent>(&dom::document(), "keydown", |event| {
        if event.ctrl_key() || event.alt_key() || event.meta_key() {
            return;
        }
        if let Some(target) = event
            .target()
            .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
            && target
                .closest("input,select,textarea,button,[contenteditable]")
                .ok()
                .flatten()
                .is_some()
        {
            return;
        }
        match event.key().as_str() {
            "f" | "F" => fullscreen(),
            "h" | "H" => cinema(),
            " " => audio::toggle_transport(),
            "Escape" => {
                let classes = dom::element("studio").class_list();
                for class in ["mobile-inspector", "mobile-library", "cinema"] {
                    let _ = classes.remove_1(class);
                }
                refresh_panels();
            }
            _ => return,
        }
        event.prevent_default();
    });
    dom::text("backend", "Canvas 2D");
    let mut previous = None::<f64>;
    let mut last_report = 0.0;
    let mut last_audio = 0.0;
    let mut audio = audio::Audio::new();
    let mut elapsed = 0.0_f32;
    let mut frames = 0_u32;
    let mut resolution = (0, 0);
    let reduced = dom::window()
        .match_media("(prefers-reduced-motion: reduce)")
        .ok()
        .flatten();
    animate(move |timestamp| {
        let dt = previous
            .replace(timestamp)
            .map_or(0.0, |last| (timestamp - last).clamp(0.0, 64.0));
        if dom::document().hidden() {
            return;
        }
        elapsed += dt as f32 * 0.001;
        frames += 1;
        let scale = dom::window().device_pixel_ratio().clamp(1.0, 2.0);
        let w = (canvas.client_width() as f64 * scale).max(1.0) as u32;
        let h = (canvas.client_height() as f64 * scale).max(1.0) as u32;
        preview.resize(&canvas, w, h);
        let motion = if reduced.as_ref().is_some_and(|query| query.matches()) {
            0.0
        } else {
            controls[1].get()
        };
        if timestamp - last_audio >= 200.0 {
            audio.configure(match dom::select("fft-size").value().as_str() {
                "1024" => FftSize::Small,
                "4096" => FftSize::Large,
                _ => FftSize::Medium,
            });
            audio::refresh();
            audio.report();
            last_audio = timestamp;
        }
        let features = audio.update(dt as f32 * 0.001);
        preview.render(
            elapsed,
            (controls[0].get() + features.bands[1] * 0.6).min(1.5),
            motion,
            controls[2].get(),
        );
        if (w, h) != resolution {
            resolution = (w, h);
            dom::text("resolution", &format!("{w} × {h}"));
        }
        let interval = timestamp - last_report;
        if interval >= 550.0 {
            dom::text(
                "fps",
                &format!("{:.0} FPS", f64::from(frames) * 1000.0 / interval),
            );
            last_report = timestamp;
            frames = 0;
        }
    });
}

type FrameCallback = Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>>;

fn animate(mut render: impl FnMut(f64) + 'static) {
    let frame: FrameCallback = Rc::default();
    let next = frame.clone();
    let browser = dom::window();
    let scheduler = browser.clone();
    *frame.borrow_mut() = Some(Closure::new(move |timestamp| {
        render(timestamp);
        if let Some(callback) = next.borrow().as_ref() {
            let _ = scheduler.request_animation_frame(callback.as_ref().unchecked_ref());
        }
    }));
    if let Some(callback) = frame.borrow().as_ref() {
        let _ = browser.request_animation_frame(callback.as_ref().unchecked_ref());
    }
}

fn mobile() -> bool {
    dom::window()
        .match_media("(max-width: 880px)")
        .ok()
        .flatten()
        .is_some_and(|query| query.matches())
}

fn panel(name: &'static str) {
    dom::click(&format!("toggle-{name}"), move || {
        let studio = dom::element("studio").class_list();
        if mobile() {
            let other = if name == "library" {
                "inspector"
            } else {
                "library"
            };
            let _ = studio.remove_1(&format!("mobile-{other}"));
            let _ = studio.toggle(&format!("mobile-{name}"));
        } else {
            let _ = studio.remove_1("cinema");
            let _ = studio.toggle(&format!("hide-{name}"));
        }
        refresh_panels();
    });
    dom::click(&format!("close-{name}"), move || {
        let _ = dom::element("studio")
            .class_list()
            .remove_1(&format!("mobile-{name}"));
        refresh_panels();
        if let Ok(button) =
            dom::element(&format!("toggle-{name}")).dyn_into::<web_sys::HtmlElement>()
        {
            let _ = button.focus();
        }
    });
}

fn refresh_panels() {
    let studio = dom::element("studio").class_list();
    let cinema = studio.contains("cinema");
    for name in ["library", "inspector"] {
        let open = if mobile() {
            studio.contains(&format!("mobile-{name}"))
        } else {
            !cinema && !studio.contains(&format!("hide-{name}"))
        };
        let _ = dom::element(&format!("toggle-{name}"))
            .set_attribute("aria-expanded", if open { "true" } else { "false" });
    }
    let _ =
        dom::element("cinema").set_attribute("aria-pressed", if cinema { "true" } else { "false" });
}

fn cinema() {
    let classes = dom::element("studio").class_list();
    let _ = classes.remove_2("mobile-library", "mobile-inspector");
    let _ = classes.toggle("cinema");
    refresh_panels();
}

fn fullscreen() {
    if dom::document().fullscreen_element().is_some() {
        dom::document().exit_fullscreen();
    } else if dom::element("stage").request_fullscreen().is_err() {
        cinema();
    }
}
