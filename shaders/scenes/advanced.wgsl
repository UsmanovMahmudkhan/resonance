fn value_noise(p: vec2f) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash2(i), hash2(i + vec2f(1.0,0.0)), u.x),
        mix(hash2(i + vec2f(0.0,1.0)), hash2(i + 1.0), u.x), u.y);
}

fn fog_noise(p: vec2f) -> f32 {
    var q = p;
    var result = 0.0;
    var amplitude = 0.51;
    for (var i = 0u; i < 4u; i++) {
        result += amplitude * value_noise(q);
        q = turn(q * 2.08 + 11.9, 0.53);
        amplitude *= 0.5;
    }
    return result;
}

fn tunnel_sdf(p: vec3f) -> f32 {
    let tilt = p.z * (0.27 + frame.scene.z * 0.25) + frame.settings.w;
    let q = turn(p.xy, tilt + sin(p.z * 0.51) * 0.31);
    let radius = 1.38 + 0.11 * sin(p.z * 0.87) + frame.low.y * 0.17;
    let facets = mix(length(q), max(abs(q.x), abs(q.y)), 0.30 + frame.scene.x * 0.29);
    let groove = 0.055 * cos(p.z * 6.25) + 0.022 * cos(p.z * 12.5 + atan2(q.y, q.x + 0.0001) * 6.0);
    let wall = radius - facets + groove;
    let period = fract(p.z * 0.9 + 0.5) - 0.5;
    let rings = length(vec2f(length(q) - radius + 0.16, period * 1.11)) -
        (0.04 + frame.low.x * 0.055);
    return min(wall, rings);
}

fn tunnel(p: vec2f) -> vec3f {
    let motion = frame.clock.x * frame.settings.y;
    let surge = frame.levels.z * (1.0 - frame.post.w);
    let speed = 0.40 + frame.scene.z * 0.90;
    let origin = vec3f(sin(motion * 0.27) * 0.19, cos(motion * 0.35) * 0.17,
        motion * speed + surge * 0.14);
    let direction = normalize(vec3f(turn(p, motion * 0.11 + frame.pointer.w * 0.25), 1.15));
    var depth = 0.0;
    var energy = 0.0;
    let steps = u32(clamp(min(frame.view.z, frame.scene.y), 18.0, 100.0));
    for (var i = 0u; i < steps; i++) {
        let q = origin + direction * depth;
        let d = tunnel_sdf(q);
        let lamp = 0.55 + 0.45 * cos(q.z * 4.9 + q.x * 2.3);
        energy += exp(-abs(d) * 23.0) * lamp * 0.017;
        if d < 0.003 || depth > 24.0 { break; }
        depth += max(d * 0.63, 0.008);
    }
    let q = origin + direction * depth;
    let e = 0.003;
    let normal = normalize(vec3f(tunnel_sdf(q+vec3f(e,0.0,0.0))-tunnel_sdf(q-vec3f(e,0.0,0.0)),
        tunnel_sdf(q+vec3f(0.0,e,0.0))-tunnel_sdf(q-vec3f(0.0,e,0.0)),
        tunnel_sdf(q+vec3f(0.0,0.0,e))-tunnel_sdf(q-vec3f(0.0,0.0,e))) + vec3f(0.000001));
    let light = pow(max(dot(normal, normalize(origin-q)), 0.0), 0.55);
    let accents = pow(0.5 + 0.5 * cos(q.z * 10.0 + atan2(q.y,q.x+0.0001)*4.0), 9.0);
    let fog = exp(-depth * 0.16);
    return palette(0.05 + q.z * 0.06 + frame.settings.z + frame.spectral.x * 0.00003) *
        ((light * 0.18 + accents * 0.92) * fog + energy * (0.8 + frame.high.z * 0.6));
}

fn smooth_union(a: f32, b: f32, k: f32) -> f32 {
    let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}

fn sculpture_sdf(p: vec3f) -> f32 {
    let t = frame.clock.x * frame.settings.y;
    let bend = frame.scene.z * 0.25 + frame.low.y * 0.12;
    let xz = turn(p.xz, t * 0.21 + frame.pointer.w + p.y * bend);
    let q = vec3f(xz.x, p.y, xz.y);
    var result = length(q) - (0.41 + frame.levels.x * 0.16);
    for (var i = 0u; i < 5u; i++) {
        let a = f32(i) * TAU / 5.0 + t * (0.22 + 0.02 * f32(i));
        let center = vec3f(cos(a) * 0.49, sin(a * 2.0 + t * 0.2) * 0.39, sin(a) * 0.46);
        result = smooth_union(result, length(q - center) - (0.29 + frame.low.z * 0.07), 0.22);
    }
    let a = abs(q) - vec3f(0.52, 0.50, 0.49);
    let rounded = length(max(a, vec3f(0.0))) + min(max(a.x,max(a.y,a.z)),0.0) - 0.15;
    let morph = 0.17 + 0.23 * sin(t * 0.6) + frame.levels.y * 0.45;
    result = mix(result, rounded, clamp(morph, 0.0, 0.89));
    let cavity = length(q - vec3f(0.03, 0.01, -0.34)) - mix(0.23, 0.45, frame.scene.x);
    return -smooth_union(-result, cavity, 0.15);
}

fn sculpture(p: vec2f) -> vec3f {
    let origin = vec3f(0.0, -0.05, -3.05);
    let direction = normalize(vec3f(p + vec2f(0.0,0.1), 2.3));
    var depth = 0.0;
    var d = 1.0;
    let steps = u32(clamp(min(frame.view.z, frame.scene.y), 22.0, 100.0));
    for (var i = 0u; i < steps; i++) {
        d = sculpture_sdf(origin + direction * depth);
        if d < 0.0015 || depth > 6.5 { break; }
        depth += d * 0.74;
    }
    let glow = violet(length(p) * 0.26) * exp(-dot(p,p) * 2.2) * 0.15;
    if depth > 6.5 || d >= 0.016 { return glow; }
    let q = origin + direction * depth;
    let e = 0.003;
    let n = normalize(vec3f(sculpture_sdf(q+vec3f(e,0.0,0.0))-sculpture_sdf(q-vec3f(e,0.0,0.0)),
        sculpture_sdf(q+vec3f(0.0,e,0.0))-sculpture_sdf(q-vec3f(0.0,e,0.0)),
        sculpture_sdf(q+vec3f(0.0,0.0,e))-sculpture_sdf(q-vec3f(0.0,0.0,e))));
    let key = normalize(vec3f(-0.44,-0.46,-0.54));
    let rim = pow(1.0-max(dot(n, -direction),0.0),3.0);
    let diff = max(dot(n,key),0.0);
    let reflected = reflect(direction,n);
    let spec = pow(max(dot(reflected,key),0.0), 21.0) +
        0.46 * pow(max(dot(reflected,normalize(vec3f(0.8,0.12,0.48))),0.0), 9.0);
    var occlusion = 0.0;
    for(var i = 1u; i <= 3u; i++) {
        let s = 0.065 * f32(i);
        occlusion += max(0.0,s-sculpture_sdf(q+n*s)) / (s * f32(i));
    }
    let material = palette(dot(n,vec3f(0.2,-0.19,0.15)) + rim*0.26 +
        frame.settings.z + frame.high.z*0.19);
    return glow * 0.3 + (material * (diff * 0.68 + rim * 0.63 + 0.11) +
        vec3f(0.72,0.83,1.0) * spec * 0.94) * clamp(1.0 - occlusion * 0.32,0.27,1.0);
}

fn aurora(p: vec2f) -> vec3f {
    let clock = frame.clock.x * frame.settings.y;
    let band = frame.low.w * 0.53 + frame.high.z * 0.22;
    let pan = frame.pointer.w * 0.20;
    let sky = vec3f(0.012, 0.020, 0.050) *
        (1.0 + 2.0 * exp(-abs(p.y - 0.40) * 3.8));
    var ribbons = vec3f(0.0);
    let layers = u32(clamp(frame.scene.y, 3.0, 14.0));
    for (var i = 0u; i < layers; i++) {
        let z = f32(i) / f32(layers);
        let x = p.x * (0.93 + z * 0.62) + pan;
        let warp = sin(x * 1.63 + z * 2.4 + clock * 0.22) * (0.19 + frame.scene.z * 0.23 + band * 0.24);
        let folding = fog_noise(vec2f(x * 1.4 + z * 2.0, z * 12.0 - clock * 0.06));
        let row = p.y - warp + 0.25 + z * 0.23 + (folding - 0.52) * 0.42;
        let veil = exp(-abs(row) * (8.0 + z * 13.0)) * smoothstep(-0.49, -0.05, row);
        let hairs = 0.45 + 0.54 * value_noise(vec2f(x * (18.0 + z * 17.0), clock * 0.73 + z * 8.0));
        let edge = exp(-abs(row + 0.018) * 58.0) * 0.39;
        let color = mix(vec3f(0.014,0.82,0.55), vec3f(0.36,0.13,0.92), clamp(z + band,0.0,1.0));
        let tint = mix(color, palette(z * 0.31 + frame.settings.z), frame.scene.x * 0.78);
        ribbons += tint * ((veil * hairs + edge) * (0.43 + frame.settings.x * 0.28) / f32(layers));
    }
    return sky + ribbons * 3.3 + star_layer(p * 1.28, 31.0) * 0.17;
}
