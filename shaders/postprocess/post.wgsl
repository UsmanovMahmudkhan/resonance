@group(1) @binding(0) var sampler_linear: sampler;
@group(1) @binding(1) var primary: texture_2d<f32>;
@group(1) @binding(2) var secondary: texture_2d<f32>;

fn primary_at(uv: vec2f) -> vec3f {
    return textureSampleLevel(primary, sampler_linear, uv, 0.0).rgb;
}

@fragment fn emissive(input: Quad) -> @location(0) vec4f {
    let delta = 1.0 / vec2f(textureDimensions(primary)) * 1.25;
    let sample = (primary_at(input.uv + delta) + primary_at(input.uv - delta) +
        primary_at(input.uv + delta * vec2f(1.0, -1.0)) +
        primary_at(input.uv - delta * vec2f(1.0, -1.0))) * 0.25;
    let bright = max(sample.r, max(sample.g, sample.b));
    return vec4f(sample * smoothstep(0.14, 0.85, bright), 1.0);
}

fn blur(uv: vec2f, direction: vec2f) -> vec4f {
    let d = direction / vec2f(textureDimensions(primary));
    let a = primary_at(uv + d * 1.384615) + primary_at(uv - d * 1.384615);
    let b = primary_at(uv + d * 3.230769) + primary_at(uv - d * 3.230769);
    return vec4f(primary_at(uv) * 0.227027 + a * 0.316216 + b * 0.070270, 1.0);
}

@fragment fn blur_horizontal(input: Quad) -> @location(0) vec4f {
    return blur(input.uv, vec2f(1.0, 0.0));
}

@fragment fn blur_vertical(input: Quad) -> @location(0) vec4f {
    return blur(input.uv, vec2f(0.0, 1.0));
}

@fragment fn history(input: Quad) -> @location(0) vec4f {
    var uv = input.uv;
    if u32(frame.view.w) == 8u {
        let aspect = vec2f(frame.view.x / max(frame.view.y, 1.0), 1.0);
        let drift = frame.clock.y * frame.settings.y;
        let angle = drift * mix(-0.32, 0.37, frame.scene.x);
        let scale = 1.0 + drift * (0.12 + frame.low.y * 0.35);
        uv = turn((uv - 0.5) * aspect, angle) * scale / aspect + 0.5;
    }
    let previous = textureSampleLevel(secondary, sampler_linear, uv, 0.0).rgb;
    let scene = primary_at(input.uv);
    let decay = exp(-frame.clock.y * (22.0 - frame.post.y * 17.0));
    return vec4f(max(scene, previous * decay), 1.0);
}

fn tonemap(linear: vec3f) -> vec3f {
    return (linear * (2.51 * linear + 0.03)) /
        (linear * (2.43 * linear + 0.59) + 0.14);
}

fn grade(uv: vec2f) -> vec3f {
    var hdr = primary_at(uv);
    if frame.post.x > 0.001 {
        let glow = textureSampleLevel(secondary, sampler_linear, uv, 0.0).rgb;
        hdr += glow * frame.post.x;
    }
    hdr *= 0.55 + frame.post.z * 1.3;
    let luma = dot(hdr, vec3f(0.2126, 0.7152, 0.0722));
    hdr = mix(hdr, vec3f(luma), -0.09);
    let curve = tonemap(max(hdr, vec3f(0.0)));
    let vignette = 1.0 - 0.46 * smoothstep(0.36, 0.74, length(uv - 0.5));
    let safeguard = mix(1.0, 0.76, frame.post.w);
    return clamp(curve * vignette * safeguard, vec3f(0.0), vec3f(1.0));
}

@fragment fn present_srgb(input: Quad) -> @location(0) vec4f {
    return vec4f(grade(input.uv), 1.0);
}

@fragment fn present_linear(input: Quad) -> @location(0) vec4f {
    let color = grade(input.uv);
    return vec4f(pow(color, vec3f(1.0 / 2.2)), 1.0);
}
