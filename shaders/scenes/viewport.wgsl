fn star_layer(uv: vec2f, zoom: f32) -> vec3f {
    let g = uv * zoom;
    let id = floor(g);
    let h = hash2(id);
    let q = fract(g) - vec2f(0.15 + 0.7 * h, 0.12 + 0.76 * hash2(id + 97.8));
    let light = exp(-dot(q, q) * (120.0 + 240.0 * h)) * pow(h, 10.0);
    let halo = exp(-dot(q, q) * 16.0) * pow(h, 15.0) * 0.15;
    return violet(h) * (light * 0.65 + halo);
}

fn orbit_field(p: vec2f) -> vec3f {
    let drift = frame.clock.x * 0.22 * frame.settings.y;
    let ar = frame.view.x / max(frame.view.y, 1.0);
    let orbit = turn(p - vec2f(0.025 * ar, -0.10), 0.33);
    let plane = orbit * vec2f(1.0, 2.55);
    let r = length(plane);
    let a = atan2(plane.y, plane.x + 0.0001);
    let arms = 0.5 + 0.5 * cos(a * 4.0 - r * 12.3 + drift);
    let core = exp(-r * 15.5);
    let disk = exp(-pow((r - 0.46) * 3.1, 2.0)) * (0.08 + 0.30 * pow(arms, 4.0));
    let grain = 0.5 + 0.5 * hash2(floor(p * frame.view.y * 0.5));
    let bass = frame.low.x + frame.low.y;
    let light = 0.7 + frame.settings.x * 0.36 + bass * 0.18;
    let mist = violet(a * 0.12 + r * 0.5) * (disk * grain * 0.43 + core * 0.25) * light;
    return mist + vec3f(0.20, 0.11, 0.42) * exp(-r * 3.4) * 0.16;
}

fn ink_preview(p: vec2f) -> vec3f {
    let e = p - (frame.pointer.xy - 0.5) * frame.pointer.z * 0.62;
    let r = length(e);
    let a = atan2(e.y, e.x + 0.0001);
    let t = frame.clock.x * frame.settings.y;
    let ripples = sin(r * 18.0 - a * 3.0 + sin(a * 2.0 - t) * 2.3 - t);
    let threads = pow(0.5 + 0.5 * ripples, 9.0) *
        exp(-r * 2.2) * smoothstep(0.0, 0.19, r);
    return palette(a * 0.08 + r * 0.45 + frame.settings.z) * threads *
        (0.5 + frame.low.y + frame.pointer.z * 0.5);
}

@fragment fn viewport(input: Quad) -> @location(0) vec4f {
    let aspect = frame.view.x / max(frame.view.y, 1.0);
    let p = (input.uv * 2.0 - 1.0) * vec2f(aspect, 1.0) - frame.look.xy * 0.35;
    let seed = frame.settings.w;
    let stars = star_layer(p + seed, 19.0) * 0.38 + star_layer(p - 2.3 - seed, 47.0) * 0.22;
    let base = vec3f(0.009, 0.007, 0.019);
    var art: vec3f;
    switch u32(frame.view.w) {
        case 1u: { art = spectrum(p); }
        case 2u: { art = ink_preview(p); }
        case 3u: { art = palette(0.22 + frame.settings.z) * exp(-abs(p.y + 0.13) * 7.0) * 0.26; }
        case 4u: { art = tunnel(p); }
        case 5u: { art = violet(0.8) * exp(-dot(p,p) * 2.1) * 0.14; }
        case 6u: { art = sculpture(p); }
        case 7u: { art = aurora(p); }
        case 8u: { art = fractal_field(p); }
        default: { art = orbit_field(p); }
    }
    return vec4f(base + stars + art, 1.0);
}
