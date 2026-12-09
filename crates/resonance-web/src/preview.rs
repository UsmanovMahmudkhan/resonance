use std::f32::consts::TAU;

use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

pub struct Preview {
    context: CanvasRenderingContext2d,
    points: Vec<[f32; 4]>,
    width: u32,
    height: u32,
}

impl Preview {
    pub fn new(context: CanvasRenderingContext2d) -> Self {
        let mut seed = 315393_u32;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            (seed >> 8) as f32 / 16_777_216.0
        };
        let points = (0..3200)
            .map(|_| [next(), next(), next(), next()])
            .collect();
        Self {
            context,
            points,
            width: 0,
            height: 0,
        }
    }

    pub fn resize(&mut self, canvas: &HtmlCanvasElement, width: u32, height: u32) {
        if (width, height) != (self.width, self.height) {
            canvas.set_width(width);
            canvas.set_height(height);
            self.width = width;
            self.height = height;
        }
    }

    pub fn spectrum(&self, frame: &resonance_renderer::Frame) {
        let ctx = &self.context;
        let w = f64::from(self.width);
        let h = f64::from(self.height);
        let size = w.min(h);
        let count = (frame.scene[1] as usize).clamp(128, 512);
        let linear = frame.scene[0] > 0.5;
        let center = (w * 0.5, h * 0.43);
        ctx.set_global_alpha(1.0);
        let _ = ctx.set_global_composite_operation("source-over");
        ctx.set_fill_style_str("#080711");
        ctx.fill_rect(0.0, 0.0, w, h);
        let hue = 245.0 + frame.settings[2] as f64 * 360.0;
        ctx.set_stroke_style_str(&format!("hsl({hue},85%,70%)"));
        ctx.set_line_width((size / 260.0).max(1.0));
        ctx.begin_path();
        for i in 0..count {
            let k = i * 128 / count;
            let level = frame.spectrum[k / 4][k % 4] as f64;
            let t = i as f64 / count as f64;
            let phase = frame.clock[0] as f64 * frame.settings[1] as f64;
            let baseline = 0.07 + 0.04 * (1.0 + (t * 18.0 + phase).sin());
            let signal = (baseline + level * 0.5) * size * 0.42;
            if linear {
                let x = w * (0.11 + t * 0.78);
                ctx.move_to(x, center.1 + size * 0.22);
                ctx.line_to(x, center.1 + size * 0.22 - signal);
            } else {
                let theta = t * std::f64::consts::TAU;
                let radius = size * (0.25 + frame.levels[2] as f64 * 0.035);
                let (sin, cos) = theta.sin_cos();
                ctx.move_to(center.0 + cos * radius, center.1 + sin * radius);
                ctx.line_to(
                    center.0 + cos * (radius + signal),
                    center.1 + sin * (radius + signal),
                );
            }
        }
        ctx.stroke();
        ctx.set_stroke_style_str("#c2abff");
        ctx.set_line_width(1.0);
        ctx.begin_path();
        for i in 0..128 {
            let x = center.0 + (i as f64 / 127.0 - 0.5) * size * 0.5;
            let y = center.1 + frame.wave[i / 4][i % 4] as f64 * size * 0.23;
            if i == 0 {
                ctx.move_to(x, y);
            } else {
                ctx.line_to(x, y);
            }
        }
        ctx.stroke();
    }

    pub fn fluidity(&self, frame: &resonance_renderer::Frame) {
        let ctx = &self.context;
        let w = f64::from(self.width);
        let h = f64::from(self.height);
        let size = w.min(h);
        let t = f64::from(frame.clock[0] * frame.settings[1]);
        ctx.set_global_alpha(1.0);
        let _ = ctx.set_global_composite_operation("source-over");
        ctx.set_fill_style_str("#080711");
        ctx.fill_rect(0.0, 0.0, w, h);
        let _ = ctx.set_global_composite_operation("lighter");
        let steer = f64::from(frame.pointer[2]) * 0.27;
        let x = w * (0.5 + f64::from(frame.pointer[0] - 0.5) * steer);
        let y = h * (0.43 + f64::from(frame.pointer[1] - 0.5) * steer);
        for i in 0..26 {
            let phase = i as f64 * 0.14;
            ctx.set_stroke_style_str(&format!(
                "hsl({}, 83%, 64%)",
                172.0 + phase * 29.0 + f64::from(frame.settings[2]) * 360.0
            ));
            ctx.set_global_alpha(0.29 - i as f64 * 0.006);
            ctx.set_line_width((size * 0.0015).max(1.0));
            ctx.begin_path();
            for j in 0..120 {
                let r = (j as f64 / 120.0).powf(1.3) * (0.49 + f64::from(frame.low[1]) * 0.11);
                let a = phase + r * 16.0 + t + (phase + t * 0.4).sin() * r * 2.3;
                let point = (x + a.cos() * r * size, y + a.sin() * r * size * 0.75);
                if j == 0 {
                    ctx.move_to(point.0, point.1);
                } else {
                    ctx.line_to(point.0, point.1);
                }
            }
            ctx.stroke();
        }
        ctx.set_global_alpha(1.0);
    }

    pub fn render(&self, time: f32, intensity: f32, movement: f32, hue: f32) {
        let ctx = &self.context;
        let (w, h) = (self.width as f64, self.height as f64);
        let size = w.min(h);
        let center_x = w * 0.52;
        let center_y = h * 0.44;
        let hue = 261.0 + hue;
        ctx.set_global_alpha(1.0);
        let _ = ctx.set_global_composite_operation("source-over");
        ctx.set_fill_style_str("#080711");
        ctx.fill_rect(0.0, 0.0, w, h);
        let glow =
            ctx.create_radial_gradient(center_x, center_y, 0.0, center_x, center_y, size * 0.68);
        if let Ok(glow) = glow {
            let _ = glow.add_color_stop(0.0, &format!("hsla({hue},67%,18%,.96)"));
            let _ = glow.add_color_stop(0.36, &format!("hsla({hue},70%,15%,.72)"));
            let _ = glow.add_color_stop(1.0, "transparent");
            ctx.set_fill_style_canvas_gradient(&glow);
            ctx.fill_rect(0.0, 0.0, w, h);
        }
        ctx.set_fill_style_str("#dbd5f4");
        for p in self.points.iter().step_by(10) {
            ctx.set_global_alpha((p[2] * 0.34 + 0.03) as f64);
            let side = 0.5 + p[3] as f64 * 1.4;
            ctx.fill_rect(p[0] as f64 * w, p[1] as f64 * h, side, side);
        }
        let _ = ctx.set_global_composite_operation("lighter");
        for (band, offset) in [0.0, 0.15, 0.32, -0.26].into_iter().enumerate() {
            ctx.set_fill_style_str(&format!("hsl({},88%,71%)", hue + offset * 125.0));
            for p in self.points.iter().skip(band).step_by(4) {
                let a = p[0] * TAU + time * movement * (0.15 + p[3] * 0.4);
                let arm = (p[1] * 5.0).floor() * TAU / 5.0;
                let r = (0.05 + p[2].powf(1.15) * 0.49) as f64 * size;
                let a = (a * 0.23 + arm + r as f32 / size as f32 * 5.3) as f64;
                let y = a.sin() * r * 0.37 + f64::from(p[3] - 0.5) * size * 0.09;
                let x = a.cos() * r;
                let strength = f64::from(p[2] * 0.25 + p[3].powi(5) * 0.54 + intensity * 0.18);
                ctx.set_global_alpha(strength);
                let side = 0.4 + p[3].powi(4) as f64 * size / 220.0;
                ctx.fill_rect(
                    center_x + x * 0.96 + y * 0.29,
                    center_y + y * 0.96 - x * 0.29,
                    side,
                    side,
                );
            }
        }
        ctx.set_global_alpha(1.0);
    }
}
