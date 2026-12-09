struct Frame {
    clock: vec4f,
    view: vec4f,
    settings: vec4f,
    pointer: vec4f,
    levels: vec4f,
    low: vec4f,
    high: vec4f,
    spectral: vec4f,
    post: vec4f,
    scene: vec4f,
    look: vec4f,
    colors: array<vec4f, 2>,
    spectrum: array<vec4f, 32>,
    wave: array<vec4f, 32>,
}

@group(0) @binding(0) var<uniform> frame: Frame;

const TAU: f32 = 6.2831853;
const PI: f32 = 3.14159265;

fn hash2(p: vec2f) -> f32 {
    let f = fract(vec3f(p.xyx) * 0.1031);
    let h = f + dot(f, f.yzx + 33.33);
    return fract((h.x + h.y) * h.z);
}

fn turn(p: vec2f, angle: f32) -> vec2f {
    let cs = vec2f(cos(angle), sin(angle));
    return vec2f(dot(p, vec2f(cs.x, -cs.y)), dot(p, cs.yx));
}

fn palette(t: f32) -> vec3f {
    if frame.colors[0].w > 0.5 {
        let grad = mix(frame.colors[0].rgb, frame.colors[1].rgb, 0.5 + 0.5 * sin(TAU * t));
        return pow(grad,vec3f(2.2)) * 1.32;
    }
    return 0.54 + 0.46 * cos(TAU * (vec3f(0.37, 0.16, 0.07) + t));
}

fn violet(t: f32) -> vec3f {
    return palette(0.08 + t * 0.2 + frame.settings.z);
}

fn bands(index: u32) -> f32 {
    let i = min(index, 127u);
    return frame.spectrum[i / 4u][i % 4u];
}

struct Quad {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
}

@vertex fn quad(@builtin(vertex_index) index: u32) -> Quad {
    let uv = vec2f(f32((index << 1u) & 2u), f32(index & 2u));
    return Quad(vec4f(uv * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0), uv);
}
