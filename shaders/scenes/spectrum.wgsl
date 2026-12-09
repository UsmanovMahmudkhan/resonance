fn waveform(index: u32) -> f32 {
    let i = min(index, 127u);
    return frame.wave[i / 4u][i % 4u];
}

fn spectral_level(t: f32) -> f32 {
    let bin = clamp(t, 0.0, 0.9999) * 127.0;
    return mix(bands(u32(bin)), bands(u32(bin) + 1u), fract(bin));
}

fn spectrum(p: vec2f) -> vec3f {
    let space = p - vec2f(0.0, -0.11);
    let linear = frame.scene.x > 0.5;
    let t = select(fract(atan2(space.y, space.x + 0.00001) / TAU + 0.5), space.x * 0.38 + 0.5, linear);
    let radius = length(space);
    let count = clamp(frame.scene.y, 128.0, 512.0);
    let bucket = fract(t * count);
    let s = floor(t * count + 0.001) / count;
    let live = spectral_level(s) * (0.5 + frame.settings.x);
    let idle = (0.06 + 0.14 * pow(0.5 + 0.5 * sin(s * 28.0 + frame.clock.x * frame.settings.y), 3.0));
    let beat = frame.levels.z * (1.0 - frame.post.w) * 0.12;
    let height = 0.07 + 0.45 * max(idle, live);
    let span = select(radius - 0.48 - beat, 0.30 - space.y, linear);
    let in_range = step(0.0, t) * step(t, 1.0);
    let bars = (1.0 - smoothstep(0.50, 0.90, bucket)) *
        smoothstep(-0.013, 0.0, span) * (1.0 - smoothstep(height, height + 0.016, span)) * in_range;
    let color = violet(t * 1.2 + frame.spectral.x * 0.00004) * (0.6 + span * 1.8);
    let glow = exp(-max(span - height, -span) * 26.0) * in_range * (0.14 + live * 0.09);
    let ring = exp(-abs(radius - 0.44 - beat) * 160.0) * select(0.34, 0.0, linear);
    let w = clamp(space.x * 0.9 + 0.5, 0.0, 0.999);
    let wave_x = w * 127.0;
    let wave_y = mix(waveform(u32(wave_x)), waveform(u32(wave_x) + 1u), fract(wave_x)) * 0.37;
    let trace = exp(-abs(space.y - wave_y) * 135.0) * (1.0 - smoothstep(0.32, 0.54, abs(space.x)));
    return color * (bars + glow + ring) + vec3f(0.76, 0.66, 0.96) * trace * frame.scene.z;
}
