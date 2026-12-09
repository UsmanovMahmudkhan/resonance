fn fractal_field(p: vec2f) -> vec3f {
    let motion = frame.settings.y;
    let t = frame.clock.x * motion;
    let energy = clamp(frame.low.y + frame.high.x * 0.4, 0.0, 1.0);
    let fold = frame.scene.x > 0.5;
    let zoom = mix(1.48, 0.68, frame.scene.z) / (1.0 + energy * 0.09);
    var z = turn(p * zoom, t * 0.075);
    let drift = vec2f(sin(t * 0.35), cos(t * 0.28)) * (0.043 + energy * 0.017);
    let steer = (frame.pointer.xy - 0.5) * frame.pointer.z * 0.13;
    let c = select(vec2f(-0.745, 0.114), vec2f(-0.49, -0.53), fold) + drift + steer;
    let budget = u32(clamp(frame.scene.y, 8.0, 36.0));
    var trap = 3.0;
    var escaped = f32(budget);
    for (var i = 0u; i < budget; i += 1u) {
        if fold {
            z.x = abs(z.x);
        }
        z = vec2f(z.x * z.x - z.y * z.y, 2.0 * z.x * z.y) + c;
        let radius = dot(z, z);
        if radius > 16.0 {
            escaped = f32(i) + 1.0 - log2(log2(sqrt(radius)));
            break;
        }
        let seam = abs(length(z + vec2f(0.08, -0.14)) - 0.48);
        trap = min(trap, seam * (1.0 + f32(i) * 0.035));
    }
    let filament = exp(-trap * 82.0);
    let halo = exp(-trap * 16.0);
    let rim = smoothstep(1.0, 14.0, escaped) * (0.36 + 0.64 * filament);
    let hue = escaped * 0.027 + frame.settings.z + frame.levels.y * 0.09;
    let light = halo * 0.18 + rim * (0.33 + energy * 0.30);
    return (palette(hue) * light + palette(hue + 0.27) * filament * 0.20)
        * (0.44 + frame.settings.x * 0.93);
}
