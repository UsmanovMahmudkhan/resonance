use std::cell::RefCell;
use std::rc::Rc;

use resonance_core::EngineState;
use resonance_renderer::{
    Frame,
    gpu::{Gpu, Tier},
};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::{CanvasRenderingContext2d, Event, HtmlCanvasElement};

use crate::{dom, preview::Preview};

pub struct Viewport {
    canvas: HtmlCanvasElement,
    preview: Option<Preview>,
    gpu: Option<Gpu>,
    retries: u8,
    force: Option<Tier>,
    canvas_only: bool,
    gl_lost: bool,
    pending: bool,
}

impl Viewport {
    pub fn new() -> Rc<RefCell<Self>> {
        let canvas: HtmlCanvasElement = dom::element("visual").unchecked_into();
        let preview = canvas
            .get_context("2d")
            .ok()
            .flatten()
            .and_then(|context| context.dyn_into::<CanvasRenderingContext2d>().ok())
            .map(Preview::new);
        let query = dom::window().location().search().unwrap_or_default();
        let options = query.trim_start_matches('?').split('&');
        let canvas_only = options.clone().any(|item| item == "renderer=canvas");
        let force = options
            .clone()
            .any(|item| item == "renderer=webgl")
            .then_some(Tier::WebGl);
        let viewport = Rc::new(RefCell::new(Self {
            canvas,
            preview,
            gpu: None,
            retries: 0,
            force,
            canvas_only,
            gl_lost: false,
            pending: !canvas_only,
        }));
        update_badge(&viewport.borrow());
        if !canvas_only {
            connect(&viewport, force.unwrap_or(Tier::WebGpu));
        }
        viewport
    }

    pub fn scene_gpu_ms(&self) -> Option<f64> {
        self.gpu.as_ref().and_then(Gpu::scene_gpu_ms)
    }

    pub fn lifecycle(&self) -> Option<EngineState> {
        if self.pending {
            if self.retries > 0 {
                Some(EngineState::Recovering)
            } else {
                Some(EngineState::Initializing)
            }
        } else if self.gpu.is_none() && self.preview.is_none() {
            Some(EngineState::Unsupported)
        } else {
            None
        }
    }

    pub fn draw(
        viewport: &Rc<RefCell<Self>>,
        frame: &Frame,
        width: u32,
        height: u32,
    ) -> (u32, u32) {
        let mut view = viewport.borrow_mut();
        let gl_lost = std::mem::take(&mut view.gl_lost);
        let mut reconnect = None;
        if let Some(gpu) = &mut view.gpu {
            if !gl_lost && gpu.render(frame, width, height) {
                return gpu.resolution();
            }
            let tier = gpu.tier;
            gpu.canvas.remove();
            view.gpu = None;
            view.canvas.set_hidden(false);
            view.retries += 1;
            if view.retries <= 2 && !view.canvas_only {
                reconnect = Some(if view.retries > 1 && tier == Tier::WebGpu {
                    Tier::WebGl
                } else {
                    tier
                });
            }
            update_badge(&view);
            dom::text("message", "Graphics device interrupted. Preview resumed.");
        }
        let canvas = view.canvas.clone();
        if let Some(preview) = &mut view.preview {
            preview.resize(&canvas, width, height);
            if frame.view[3] == 1.0 {
                preview.spectrum(frame);
            } else if frame.view[3] == 2.0 {
                preview.fluidity(frame);
            } else if frame.view[3] >= 3.0 {
                preview.advanced(frame);
            } else {
                preview.render(
                    frame.clock[0],
                    (frame.settings[0] + frame.low[1] * 0.6).min(1.5),
                    frame.settings[1],
                    frame.settings[2] * 360.0,
                );
            }
        }
        drop(view);
        if let Some(tier) = reconnect {
            connect(viewport, tier);
        }
        (width, height)
    }
}

fn update_badge(view: &Viewport) {
    let mut label = if view.preview.is_some() {
        "Canvas 2D"
    } else {
        "Unsupported"
    };
    let badge = dom::element("backend");
    if let Some(gpu) = &view.gpu {
        label = gpu.tier.name();
        let _ = badge.set_attribute("title", &gpu.adapter_name);
    } else {
        let _ = badge.remove_attribute("title");
    }
    badge.set_text_content(Some(label));
}

fn connect(viewport: &Rc<RefCell<Viewport>>, tier: Tier) {
    let viewport = viewport.clone();
    viewport.borrow_mut().pending = true;
    spawn_local(async move {
        let tiers = [tier, Tier::WebGl];
        let count = if tier == Tier::WebGl || viewport.borrow().force.is_some() {
            1
        } else {
            2
        };
        for &tier in &tiers[..count] {
            let canvas: HtmlCanvasElement = dom::document()
                .create_element("canvas")
                .expect("create canvas")
                .unchecked_into();
            canvas.set_id("visual-gpu");
            let _ = canvas.set_attribute("aria-label", "Audio-reactive GPU scene");
            let stage = dom::element("viewport");
            let overlay = stage.first_child();
            let _ = stage.insert_before(&canvas, overlay.as_ref());
            canvas.set_hidden(true);
            match Gpu::create(canvas.clone(), tier).await {
                Ok(gpu) => {
                    if tier == Tier::WebGl {
                        let weak = Rc::downgrade(&viewport);
                        dom::listen::<Event>(&canvas, "webglcontextlost", move |event| {
                            event.prevent_default();
                            if let Some(viewport) = weak.upgrade() {
                                viewport.borrow_mut().gl_lost = true;
                            }
                        });
                    }
                    let mut view = viewport.borrow_mut();
                    view.canvas.set_hidden(true);
                    gpu.canvas.set_hidden(false);
                    view.gpu = Some(gpu);
                    view.pending = false;
                    let _ = stage.remove_attribute("data-renderer-error");
                    update_badge(&view);
                    return;
                }
                Err(error) => {
                    canvas.remove();
                    let _ = stage.set_attribute("data-renderer-error", &error);
                }
            }
        }
        let mut view = viewport.borrow_mut();
        view.pending = false;
        update_badge(&view);
    });
}
