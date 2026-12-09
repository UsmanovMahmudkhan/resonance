use std::f32::consts::TAU;

use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

pub struct Preview {
    context: CanvasRenderingContext2d,
    points: Vec<[f32; 4]>,
    width: u32,
    height: u32,
    network: resonance_scenes::network::Network,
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
            network: resonance_scenes::network::Network::new(151),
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

    pub fn advanced(&mut self, frame: &resonance_renderer::Frame) {
        let ctx = &self.context;
        let w = f64::from(self.width);
        let h = f64::from(self.height);
        let t = f64::from(frame.clock[0] * frame.settings[1]);
        let size = w.min(h);
        let hue = f64::from(frame.settings[2]) * 360.0;
        let bass = f64::from(frame.low[1]);
        let center = (w * 0.5, h * 0.43);
        ctx.set_global_alpha(1.0);
        let _ = ctx.set_global_composite_operation("source-over");
        ctx.set_fill_style_str("#080711");
        ctx.fill_rect(0.0, 0.0, w, h);
        let _ = ctx.set_global_composite_operation("lighter");
        ctx.set_line_width(1.0);
        match frame.view[3] as u8 {
            3 => {
                ctx.set_stroke_style_str(&format!("hsl({},82%,68%)", 276.0 + hue));
                for i in 0..28 {
                    let z = (i as f64 / 27.0 + t * 0.09).fract().max(0.01);
                    ctx.set_global_alpha(z * 0.68);
                    ctx.begin_path();
                    for j in 0..50 {
                        let x = j as f64 / 49.0;
                        let dy = (x * 24.0 + i as f64 * 0.31 + t * 0.55).sin()
                            * size
                            * (0.013 + bass * 0.032);
                        let y = h * 0.36 + z.powi(3) * h * 0.73 + dy * z * (0.4 + (x - 0.5).abs());
                        if j == 0 {
                            ctx.move_to(x * w, y);
                        } else {
                            ctx.line_to(x * w, y);
                        }
                    }
                    ctx.stroke();
                }
                ctx.set_global_alpha(0.25);
                for i in -10..=10 {
                    ctx.begin_path();
                    ctx.move_to(center.0 + f64::from(i) * w * 0.009, h * 0.36);
                    ctx.line_to(center.0 + f64::from(i) * w * 0.078, h);
                    ctx.stroke();
                }
            }
            4 => {
                for i in (0..34).rev() {
                    let z = (i as f64 / 34.0 + t * 0.16).fract();
                    let r = size * (0.055 + z.powi(3) * 1.12);
                    ctx.set_stroke_style_str(&format!("hsl({},83%,67%)", 205.0 + z * 140.0 + hue));
                    ctx.set_global_alpha(0.23 + z * 0.5);
                    ctx.set_line_width(1.0 + z * 2.0);
                    ctx.begin_path();
                    for j in 0..=8 {
                        let a = j as f64 * std::f64::consts::TAU / 8.0 + z * 2.2 + t * 0.17;
                        let x = center.0 + a.cos() * r + (z * 3.1 + t).sin() * size * 0.09;
                        let y = center.1 + a.sin() * r + (z * 3.5 + t).cos() * size * 0.08;
                        if j == 0 {
                            ctx.move_to(x, y);
                        } else {
                            ctx.line_to(x, y);
                        }
                    }
                    ctx.stroke();
                }
            }
            5 => {
                let links = self.network.update(
                    t as f32,
                    (0.15 + bass * 0.09) as f32,
                    (frame.scene[1] as usize).min(150),
                );
                ctx.set_stroke_style_str(&format!("hsl({},91%,70%)", 258.0 + hue));
                ctx.set_fill_style_str("#d1c0ff");
                for link in links {
                    let x = center.0 + f64::from(link.start[0]) * size * 0.52;
                    let y = center.1 + f64::from(link.start[1]) * size * 0.45;
                    if link.start[2] > 0.5 {
                        ctx.set_global_alpha(0.7);
                        ctx.fill_rect(x - 1.2, y - 1.2, 2.4, 2.4);
                    } else {
                        let end_x = center.0 + f64::from(link.end[0]) * size * 0.52;
                        let end_y = center.1 + f64::from(link.end[1]) * size * 0.45;
                        ctx.set_global_alpha(0.07 + f64::from(link.start[3]) * 0.32);
                        ctx.begin_path();
                        ctx.move_to(x, y);
                        ctx.line_to(end_x, end_y);
                        ctx.stroke();
                    }
                }
            }
            6 => {
                for i in 0..30 {
                    let z = i as f64 / 29.0;
                    ctx.set_stroke_style_str(&format!("hsl({},93%,72%)", 241.0 + z * 108.0 + hue));
                    ctx.set_global_alpha(0.19 + z * 0.31);
                    ctx.begin_path();
                    for j in 0..=90 {
                        let a = j as f64 / 90.0 * std::f64::consts::TAU;
                        let r = size
                            * 0.36
                            * (z * std::f64::consts::PI).sin()
                            * (0.74
                                + 0.16 * (a * 3.0 + t + z * 5.0).cos()
                                + (0.03 + bass * 0.055) * (a * 5.0 - t * 1.2).sin());
                        let x = center.0 + a.cos() * r + size * 0.035 * (z * 5.0 + t).sin();
                        let y = center.1 + a.sin() * r * 0.58 + size * (z - 0.5) * 0.53;
                        if j == 0 {
                            ctx.move_to(x, y);
                        } else {
                            ctx.line_to(x, y);
                        }
                    }
                    ctx.stroke();
                }
            }
            7 => {
                for i in 0..57 {
                    let z = i as f64 / 56.0;
                    ctx.set_stroke_style_str(&format!("hsl({},80%,57%)", 155.0 + z * 105.0 + hue));
                    ctx.set_global_alpha(0.07 + (1.0 - z) * 0.12);
                    ctx.set_line_width(1.5);
                    ctx.begin_path();
                    for j in 0..80 {
                        let x = j as f64 / 79.0;
                        let dy = (x * 7.0 + z * 1.4 + t * 0.65).sin() * (0.10 + bass * 0.07)
                            + (x * 14.0 - t * 0.19).sin() * 0.038;
                        let y = h * (0.33 + z * 0.30 + dy);
                        if j == 0 {
                            ctx.move_to(x * w, y);
                        } else {
                            ctx.line_to(x * w, y);
                        }
                    }
                    ctx.stroke();
                }
            }
            8 => self.fractal(frame, size, t, center),
            _ => {}
        }
        ctx.set_global_alpha(1.0);
    }

    fn fractal(&self, frame: &resonance_renderer::Frame, size: f64, time: f64, center: (f64, f64)) {
        let ctx = &self.context;
        let folded = frame.scene[0] > 0.5;
        let energy = f64::from((frame.low[1] + frame.high[0] * 0.4).clamp(0.0, 1.0));
        let zoom = size * 0.46 * (1.0 + energy * 0.09) / (1.48 - 0.80 * f64::from(frame.scene[2]));
        let (base_x, base_y) = if folded {
            (-0.49, -0.53)
        } else {
            (-0.745, 0.114)
        };
        let drift = 0.043 + energy * 0.017;
        let c_x = base_x
            + (time * 0.35).sin() * drift
            + f64::from((frame.pointer[0] - 0.5) * frame.pointer[2]) * 0.13;
        let c_y = base_y
            + (time * 0.28).cos() * drift
            + f64::from((frame.pointer[1] - 0.5) * frame.pointer[2]) * 0.13;
        let (sin, cos) = (time * 0.075).sin_cos();
        let mut rng = resonance_scenes::Seed::new((frame.settings[3] * 16_777_215.0) as u32);
        let (mut x, mut y) = (0.0_f64, 0.0_f64);
        let detail = frame.scene[1] as usize;
        let side = (size * 0.002).max(1.0);
        let center = (
            center.0 + f64::from(frame.look[0]) * size * 0.175,
            size * 0.07 + center.1 + f64::from(frame.look[1]) * size * 0.175,
        );
        ctx.set_global_alpha(0.17 + f64::from(frame.settings[0]) * 0.27 + energy * 0.12);
        for band in 0..4 {
            let hue = 191.0 + f64::from(frame.settings[2]) * 360.0 + f64::from(band) * 24.0;
            ctx.set_fill_style_str(&format!("hsl({hue},86%,68%)"));
            for _ in 0..detail * 55 {
                let dx = x - c_x;
                let dy = y - c_y;
                let radius = dx.hypot(dy);
                let sign = if rng.unit() < 0.5 { -1.0 } else { 1.0 };
                x = ((radius + dx) * 0.5).sqrt() * sign;
                y = ((radius - dx) * 0.5).sqrt() * dy.signum() * sign;
                if folded && rng.unit() < 0.5 {
                    x = -x;
                }
                ctx.fill_rect(
                    center.0 + (x * cos + y * sin) * zoom,
                    center.1 + (-x * sin + y * cos) * zoom,
                    side,
                    side,
                );
            }
        }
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
