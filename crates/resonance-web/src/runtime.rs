use std::cell::{Cell, RefCell};
use std::rc::Rc;

use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{Event, KeyboardEvent, PointerEvent};

use resonance_core::EngineState;
use resonance_dsp::analyzer::FftSize;

use resonance_presets::modulation::Signals;
use resonance_renderer::Frame;
use resonance_scenes::{SceneId, cycle::SceneCycle};

use crate::{
    audio, capture,
    creative::{self, Creative},
    dom,
    monitor::Monitor,
    quality::StudioQuality,
    viewport::Viewport,
};

pub fn start() {
    let viewport = Viewport::new();
    let stage = dom::element("viewport");
    let scene = bind_scenes();
    creative::add_matrix_options();
    let creative = Creative::bind(scene.clone());
    let pointer = bind_pointer();
    audio::bind();
    capture::bind();
    panel("library");
    panel("inspector");
    refresh_panels();
    dom::listen::<Event>(&dom::window(), "resize", |_| refresh_panels());
    dom::click("cinema", cinema);
    dom::click("fullscreen", fullscreen);
    dom::click("exit-fullscreen", || dom::document().exit_fullscreen());
    let stage_element = dom::element("stage");
    dom::listen::<Event>(&stage_element, "fullscreenerror", |_| fullscreen_fallback());
    let mut stage_fullscreen = false;
    dom::listen::<Event>(&dom::document(), "fullscreenchange", move |_| {
        let active = dom::document().fullscreen_element().as_ref() == Some(&stage_element);
        if active != stage_fullscreen {
            stage_fullscreen = active;
            focus_button(if active {
                "exit-fullscreen"
            } else {
                "fullscreen"
            });
        }
    });
    let scene_key = scene.clone();
    let creative_key = creative.clone();
    dom::listen::<KeyboardEvent>(&dom::document(), "keydown", move |event| {
        if event.ctrl_key()
            || event.alt_key()
            || event.meta_key()
            || dom::element("preset-remove-dialog").has_attribute("open")
        {
            return;
        }
        let key = event.key();
        if key != "Escape"
            && let Some(target) = event
                .target()
                .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
            && (target
                .closest("input,select,textarea,[contenteditable]")
                .ok()
                .flatten()
                .is_some()
                || (key == " " && target.closest("button,summary,a").ok().flatten().is_some()))
        {
            return;
        }
        match key.as_str() {
            "f" | "F" => fullscreen(),
            "h" | "H" => cinema(),
            " " => audio::toggle_transport(),
            "r" | "R" => creative_key.borrow_mut().randomize(),
            "ArrowLeft" => step_scene(&scene_key, -1),
            "ArrowRight" => step_scene(&scene_key, 1),
            "Escape" if dom::document().fullscreen_element().is_some() => {
                dom::document().exit_fullscreen();
            }
            "Escape" => {
                let classes = dom::element("studio").class_list();
                let drawer = open_drawer();
                for class in ["mobile-inspector", "mobile-library", "cinema"] {
                    let _ = classes.remove_1(class);
                }
                refresh_panels();
                if let Some(name) = drawer {
                    focus_button(&format!("toggle-{name}"));
                }
            }
            _ => return,
        }
        event.prevent_default();
    });
    let monitor = Monitor::new();
    let mut previous = None::<f64>;
    let mut last_report = 0.0;
    let mut last_audio = 0.0;
    let mut audio = audio::Audio::new();
    let mut elapsed = 0.0_f32;
    let mut frames = 0_u32;
    let mut resolution = (0, 0);
    let mut frame = Frame::new();
    let mut quality = StudioQuality::new();
    let dpr = dom::window();
    let frozen = dpr
        .location()
        .search()
        .unwrap_or_default()
        .trim_start_matches('?')
        .split('&')
        .any(|part| part == "freeze=1");
    let performance = dpr.performance();
    let document = dom::document();
    let fft = dom::select("fft-size");
    let cycle = dom::select("scene-cycle");
    let interval = Rc::new(Cell::new(0));
    let cycle_interval = interval.clone();
    dom::listen::<Event>(&cycle.clone(), "change", move |_| {
        cycle_interval.set(cycle.value().parse::<u32>().unwrap_or_default());
    });
    let mut scene_cycle = SceneCycle::default();
    let mut playback = 0.0;
    let mut cpu_ms = 0.0;
    let mut raw_frame_ms = 0.0;
    animate(move |timestamp| {
        let raw_dt = previous
            .replace(timestamp)
            .map_or(0.0, |last| timestamp - last);
        if document.hidden() {
            quality.suspend();
            frames = 0;
            last_report = timestamp;
            return;
        }
        let dt = raw_dt.clamp(0.0, 60.0);
        if raw_dt > 1000.0 {
            quality.suspend();
            frames = 0;
            last_report = timestamp;
        }
        elapsed += dt as f32 * 0.001;
        frames += 1;
        let start = performance.as_ref().map_or(0.0, |clock| clock.now());
        let capture_size = capture::dimensions();
        let limits = quality.sample(raw_dt, capture_size.is_some());
        let (w, h) = capture_size.unwrap_or_else(|| {
            limits.resolution(
                stage.client_width(),
                stage.client_height(),
                dpr.device_pixel_ratio(),
            )
        });
        let report_signal = timestamp - last_audio >= 150.0;
        if report_signal {
            audio.configure(match fft.selected_index() {
                0 => FftSize::Small,
                2 => FftSize::Large,
                _ => FftSize::Medium,
            });
            let (audio_state, position) = audio::refresh();
            playback = position;
            audio.report();
            let lifecycle = if capture::refresh() {
                EngineState::Recording
            } else {
                viewport.borrow().lifecycle().unwrap_or(audio_state)
            };
            let _ = stage.set_attribute("data-engine", lifecycle.label());
            last_audio = timestamp;
        }
        let (features, analysis_revision) = audio.update(dt as f32 * 0.001);
        if let Some(next) = scene_cycle.update(
            scene.get(),
            interval.get(),
            analysis_revision,
            features.onset_count,
        ) {
            select_scene(&scene, next as usize);
        }
        if report_signal {
            monitor.update(features);
        }
        let p = pointer.get();
        let (controls, seed) = creative.borrow_mut().modulate(Signals {
            audio: features,
            pointer: [p[0], p[1]],
            time: elapsed,
            dt: dt as f32 * 0.001,
        });
        let motion = if monitor.reduced() {
            if scene.get() == SceneId::Fluidity {
                controls.motion.min(0.10)
            } else {
                0.0
            }
        } else {
            controls.motion
        };
        frame.clock = if frozen {
            [3.25, 0.0, playback, 0.0]
        } else {
            [elapsed, dt as f32 * 0.001, playback, 0.0]
        };
        frame.view = [
            w as f32,
            h as f32,
            limits.ray_steps as f32,
            scene.get() as u8 as f32,
        ];
        frame.pointer = p;
        frame.look = [controls.pan[0], controls.pan[1], 0.0, 0.0];
        let count = controls.detail.min(match scene.get() {
            SceneId::Singularity => limits.particles,
            SceneId::Spectrum => 512,
            SceneId::Fluidity => limits.fluid,
            SceneId::Horizon => limits.terrain,
            SceneId::Infinity | SceneId::Morphosis => limits.ray_steps,
            SceneId::Synapse => limits.nodes,
            SceneId::Aurora => limits.ribbons,
            SceneId::FractalBloom => limits.ray_steps / 2,
        });
        frame.scene = [
            u8::from(controls.mode) as f32,
            count as f32,
            controls.amount,
            limits.bloom_divisor as f32,
        ];
        frame.post = [
            controls.bloom.min(limits.bloom),
            controls.trails.min(limits.trails),
            controls.exposure,
            0.0,
        ];
        frame.settings = [
            controls.intensity,
            motion,
            controls.hue,
            seed as f32 / 16_777_215.0,
        ];
        let color = |[r, g, b]: [u8; 3]| {
            [
                r as f32 / 255.0,
                g as f32 / 255.0,
                b as f32 / 255.0,
                f32::from(controls.gradient.enabled),
            ]
        };
        frame.colors = [color(controls.gradient.start), color(controls.gradient.end)];
        Creative::set_audio_sensitivity(&mut frame, features, controls.sensitivity);
        if monitor.low_flash() {
            frame.post[3] = 1.0;
            frame.post[0] = frame.post[0].min(0.40);
            frame.post[2] = frame.post[2].min(0.55);
            frame.levels[2] *= 0.20;
        }
        let (w, h) = Viewport::draw(&viewport, &frame, w, h);
        if let Some(clock) = &performance {
            cpu_ms += clock.now() - start;
        }
        raw_frame_ms += dt;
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
            let sample_size = f64::from(frames.max(1));
            quality.report(
                raw_frame_ms / sample_size,
                cpu_ms / sample_size,
                viewport.borrow().scene_gpu_ms(),
                count,
            );
            let _ = stage.set_attribute("data-frame-ms", &(raw_frame_ms / sample_size).to_string());
            last_report = timestamp;
            frames = 0;
            raw_frame_ms = 0.0;
            cpu_ms = 0.0;
        }
    });
}

fn bind_scenes() -> Rc<Cell<SceneId>> {
    let scene = Rc::new(Cell::new(SceneId::default()));
    for (id, step) in [("prev-scene", -1), ("next-scene", 1)] {
        let scene = scene.clone();
        dom::click(id, move || step_scene(&scene, step));
    }
    for index in 0..SceneId::ALL.len() {
        let scene = scene.clone();
        let selector = format!("[data-scene='{index}']");
        if let Ok(Some(button)) = dom::document().query_selector(&selector) {
            dom::listen::<Event>(&button, "click", move |_| {
                select_scene(&scene, index);
                if mobile() {
                    close_drawer("library");
                }
            });
        }
    }
    scene
}

fn step_scene(scene: &Cell<SceneId>, step: isize) {
    let index = (scene.get() as isize + step).rem_euclid(SceneId::ALL.len() as isize);
    select_scene(scene, index as usize);
}

pub(crate) fn select_scene(scene: &Cell<SceneId>, index: usize) {
    let selected = SceneId::ALL[index];
    if scene.replace(selected) == selected {
        return;
    }
    for id in ["scene-name", "top-scene", "fullscreen-scene"] {
        dom::text(id, selected.name());
    }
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
        let focus = if mobile() {
            let other = if name == "library" {
                "inspector"
            } else {
                "library"
            };
            let _ = studio.remove_1(&format!("mobile-{other}"));
            let open = studio.toggle(&format!("mobile-{name}")).unwrap_or(false);
            Some(if open { "close" } else { "toggle" })
        } else {
            let _ = studio.remove_1("cinema");
            let _ = studio.toggle(&format!("hide-{name}"));
            None
        };
        refresh_panels();
        if let Some(prefix) = focus {
            focus_button(&format!("{prefix}-{name}"));
        }
    });
    dom::click(&format!("close-{name}"), move || close_drawer(name));
}

fn focus_button(id: &str) {
    let button: web_sys::HtmlElement = dom::element(id).unchecked_into();
    let _ = button.focus();
}

fn open_drawer() -> Option<&'static str> {
    if !mobile() {
        return None;
    }
    let classes = dom::element("studio").class_list();
    ["library", "inspector"]
        .into_iter()
        .find(|name| classes.contains(&format!("mobile-{name}")))
}

fn close_drawer(name: &str) {
    let _ = dom::element("studio")
        .class_list()
        .remove_1(&format!("mobile-{name}"));
    refresh_panels();
    focus_button(&format!("toggle-{name}"));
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
    let drawer = open_drawer();
    let _ = classes.remove_2("mobile-library", "mobile-inspector");
    let _ = classes.toggle("cinema");
    refresh_panels();
    if drawer.is_some() {
        focus_button("cinema");
    }
}

fn fullscreen() {
    let document = dom::document();
    if document.fullscreen_element().is_some() {
        document.exit_fullscreen();
    } else if !document.fullscreen_enabled() || dom::element("stage").request_fullscreen().is_err()
    {
        fullscreen_fallback();
    }
}

fn fullscreen_fallback() {
    if !dom::element("studio").class_list().contains("cinema") {
        cinema();
    }
    dom::text(
        "message",
        "Fullscreen is unavailable. Cinema mode is active.",
    );
}
