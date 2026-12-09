use std::cell::{Cell, RefCell};
use std::rc::Rc;

use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{Event, KeyboardEvent, PointerEvent};

use resonance_dsp::analyzer::FftSize;

use resonance_renderer::Frame;
use resonance_scenes::SceneId;

use crate::{audio, dom, viewport::Viewport};

pub fn start() {
    let viewport = Viewport::new();
    let stage = dom::element("viewport");
    let controls = Rc::new([0.65_f32, 0.5, 0.0, 0.35, 0.25, 0.4].map(Cell::new));
    for (index, (id, scale, suffix)) in [
        ("intensity", 0.01, "%"),
        ("motion", 0.01, "%"),
        ("hue", 1.0, "°"),
        ("bloom", 0.01, "%"),
        ("trails", 0.01, "%"),
        ("exposure", 0.01, "%"),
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
    let scene = bind_scenes();
    let pointer = bind_pointer();
    audio::bind();
    panel("library");
    panel("inspector");
    refresh_panels();
    dom::listen::<Event>(&dom::window(), "resize", |_| refresh_panels());
    dom::click("cinema", cinema);
    dom::click("fullscreen", fullscreen);
    let scene_key = scene.clone();
    dom::listen::<KeyboardEvent>(&dom::document(), "keydown", move |event| {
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
            "ArrowLeft" => select_scene(&scene_key, (scene_key.get() as usize + 7) % 8),
            "ArrowRight" => select_scene(&scene_key, (scene_key.get() as usize + 1) % 8),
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
    let mut frame = Frame::new();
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
        let w = (stage.client_width() as f64 * scale).max(1.0) as u32;
        let h = (stage.client_height() as f64 * scale).max(1.0) as u32;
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
        frame.clock = [elapsed, dt as f32 * 0.001, 0.0, 0.0];
        frame.view = [w as f32, h as f32, 48.0, scene.get() as u8 as f32];
        frame.pointer = pointer.get();
        frame.scene[0] = dom::select("scene-form")
            .value()
            .parse::<f32>()
            .unwrap_or(0.0);
        frame.scene[1] = dom::input("scene-count").value_as_number() as f32;
        frame.post = [controls[3].get(), controls[4].get(), controls[5].get(), 0.0];
        frame.scene[2] = (dom::input("scene-extra").value_as_number() / 100.0) as f32;
        frame.scene[3] = 3.0;
        frame.settings = [
            controls[0].get(),
            motion,
            controls[2].get() / 360.0,
            0.31459,
        ];
        frame.set_audio(features);
        let (w, h) = Viewport::draw(&viewport, &frame, w, h);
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

fn bind_scenes() -> Rc<Cell<SceneId>> {
    let scene = Rc::new(Cell::new(SceneId::default()));
    for index in 0..SceneId::ALL.len() {
        let scene = scene.clone();
        let selector = format!("[data-scene='{index}']");
        if let Ok(Some(button)) = dom::document().query_selector(&selector) {
            dom::listen::<Event>(&button, "click", move |_| select_scene(&scene, index));
        }
    }
    let slider = dom::input("scene-count");
    dom::listen::<Event>(&slider.clone(), "input", move |_| {
        dom::text("scene-count-value", &slider.value());
    });
    let extra = dom::input("scene-extra");
    dom::listen::<Event>(&extra.clone(), "input", move |_| {
        dom::text("scene-extra-value", &format!("{}%", extra.value()));
    });
    scene
}

fn select_scene(scene: &Cell<SceneId>, index: usize) {
    let selected = SceneId::ALL[index];
    if scene.replace(selected) == selected {
        return;
    }
    dom::text("scene-name", selected.name());
    dom::text("scene-detail", selected.description());
    for (i, _) in SceneId::ALL.iter().enumerate() {
        let selector = format!("[data-scene='{i}']");
        if let Ok(Some(button)) = dom::document().query_selector(&selector) {
            let _ = button.set_attribute("aria-pressed", if i == index { "true" } else { "false" });
        }
    }
    let form = dom::select("scene-form");
    let count = dom::input("scene-count");
    let schema = selected.controls();
    dom::text("form-label", schema.title);
    dom::text("form-first", schema.variants[0]);
    dom::text("form-second", schema.variants[1]);
    dom::text("count-label", schema.detail);
    dom::text("extra-label", schema.parameter);
    form.set_value("0");
    count.set_min(&schema.range[0].to_string());
    count.set_max(&schema.range[1].to_string());
    count.set_step(&schema.range[2].to_string());
    count.set_value_as_number(f64::from(schema.default_count));
    dom::text("scene-count-value", &schema.default_count.to_string());
    let extra = (schema.default_parameter * 100.0).round();
    dom::input("scene-extra").set_value_as_number(f64::from(extra));
    dom::text("scene-extra-value", &format!("{extra:.0}%"));
    let viewport = dom::element("viewport");
    let _ = viewport.class_list().remove_1("scene-enter");
    let _ = viewport.client_width();
    let _ = viewport.class_list().add_1("scene-enter");
}

fn bind_pointer() -> Rc<Cell<[f32; 4]>> {
    let state = Rc::new(Cell::new([0.5, 0.5, 0.0, 0.0]));
    let viewport = dom::element("viewport");
    for kind in [
        "pointerdown",
        "pointermove",
        "pointerup",
        "pointercancel",
        "lostpointercapture",
    ] {
        let state = state.clone();
        let viewport = viewport.clone();
        dom::listen::<PointerEvent>(&viewport.clone(), kind, move |event| {
            if event
                .target()
                .and_then(|el| el.dyn_into::<web_sys::Element>().ok())
                .is_some_and(|element| {
                    element
                        .closest("button, input, label")
                        .ok()
                        .flatten()
                        .is_some()
                })
            {
                return;
            }
            let rect = viewport.get_bounding_client_rect();
            let mut p = state.get();
            let x = ((event.client_x() as f64 - rect.left()) / rect.width().max(1.0))
                .clamp(0.0, 1.0) as f32;
            let y = ((event.client_y() as f64 - rect.top()) / rect.height().max(1.0))
                .clamp(0.0, 1.0) as f32;
            match kind {
                "pointerdown" => {
                    let _ = viewport.set_pointer_capture(event.pointer_id());
                    p[2] = 1.0;
                }
                "pointermove" if p[2] > 0.5 => p[3] += (x - p[0]) * 3.7,
                "pointerup" | "pointercancel" | "lostpointercapture" => p[2] = 0.0,
                _ => {}
            }
            state.set([x, y, p[2], p[3]]);
        });
    }
    state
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
