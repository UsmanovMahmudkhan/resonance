@group(1) @binding(0) var field: texture_2d<f32>;
@group(1) @binding(1) var output_field: texture_storage_2d<rgba16float, write>;
@group(1) @binding(2) var pressure: texture_2d<f32>;

fn state_at(p: vec2i) -> vec4f {
    return textureLoad(field, clamp(p, vec2i(0), vec2i(textureDimensions(field)) - 1), 0);
}

fn pressure_at(p: vec2i) -> f32 {
    return textureLoad(pressure, clamp(p, vec2i(0), vec2i(textureDimensions(pressure)) - 1), 0).x;
}

fn sample_state(p: vec2f) -> vec4f {
    let xy = vec2i(floor(p));
    let weight = fract(p);
    return mix(mix(state_at(xy), state_at(xy + vec2i(1,0)), weight.x),
        mix(state_at(xy + vec2i(0,1)), state_at(xy + 1), weight.x), weight.y);
}

fn curl_at(p: vec2i) -> f32 {
    let u = state_at(p + vec2i(0,1)).x - state_at(p - vec2i(0,1)).x;
    let v = state_at(p + vec2i(1,0)).y - state_at(p - vec2i(1,0)).y;
    return (v - u) * 0.5;
}

@compute @workgroup_size(8, 8) fn advect(@builtin(global_invocation_id) id: vec3u) {
    let dims = textureDimensions(field);
    if any(id.xy >= dims) { return; }
    let p = vec2i(id.xy);
    let uv = (vec2f(p) + 0.5) / vec2f(dims);
    let dt = min(frame.clock.y, 0.034) * frame.settings.y;
    let vel = state_at(p).xy;
    let flow = sample_state(vec2f(p) - vel * vec2f(dims) * dt);
    var velocity = flow.xy * exp(-dt * 1.45);
    var ink = flow.z * exp(-dt * (0.92 + frame.scene.z * 1.6));

    let c = curl_at(p);
    let g = vec2f(abs(curl_at(p + vec2i(1,0))) - abs(curl_at(p - vec2i(1,0))),
        abs(curl_at(p + vec2i(0,1))) - abs(curl_at(p - vec2i(0,1))));
    let grad = g / max(length(g), 0.0003);
    velocity += vec2f(grad.y, -grad.x) * c * dt * (7.0 + frame.low.w * 10.0);

    let t = frame.clock.x * frame.settings.y;
    let emitter = vec2f(0.5 + 0.18 * cos(t * 0.61), 0.50 + 0.13 * sin(t * 0.71));
    let sw = uv - emitter;
    let audio_force = exp(-dot(sw,sw) * (28.0 + frame.high.z * 130.0));
    let bass = frame.low.x + frame.low.y + frame.levels.z * (1.0 - frame.post.w);
    let kick = (0.17 + bass * frame.settings.x) * audio_force;
    velocity += vec2f(-sw.y, sw.x) * kick * dt * 18.0;
    velocity += vec2f(cos(t * 0.92), sin(t * 0.92)) * kick * dt * 0.36;
    ink += (0.9 + bass * 1.7) * audio_force * dt;

    let pointer = uv - frame.pointer.xy;
    let brush = exp(-dot(pointer,pointer) * mix(1800.0, 120.0, frame.scene.x)) * frame.pointer.z;
    velocity += (vec2f(-pointer.y, pointer.x) * 22.0 + vec2f(0.2, -0.15)) * brush * dt * 3.0;
    ink += brush * dt * 8.0;
    textureStore(output_field, p, vec4f(clamp(velocity, vec2f(-1.0), vec2f(1.0)), min(ink, 3.0), 0.0));
}

@compute @workgroup_size(8, 8) fn divergence(@builtin(global_invocation_id) id: vec3u) {
    if any(id.xy >= textureDimensions(field)) { return; }
    let p = vec2i(id.xy);
    let horizontal = state_at(p + vec2i(1,0)).x - state_at(p - vec2i(1,0)).x;
    let vertical = state_at(p + vec2i(0,1)).y - state_at(p - vec2i(0,1)).y;
    textureStore(output_field, p, vec4f(state_at(p).xyz, 0.5 * (horizontal + vertical)));
}

@compute @workgroup_size(8, 8) fn jacobi(@builtin(global_invocation_id) id: vec3u) {
    if any(id.xy >= textureDimensions(field)) { return; }
    let p = vec2i(id.xy);
    let sum = pressure_at(p + vec2i(1,0)) + pressure_at(p - vec2i(1,0)) +
        pressure_at(p + vec2i(0,1)) + pressure_at(p - vec2i(0,1));
    textureStore(output_field, p, vec4f((sum - state_at(p).w) * 0.25, 0.0, 0.0, 0.0));
}

@compute @workgroup_size(8, 8) fn project(@builtin(global_invocation_id) id: vec3u) {
    let dims = textureDimensions(field);
    if any(id.xy >= dims) { return; }
    let p = vec2i(id.xy);
    let gradient = vec2f(pressure_at(p + vec2i(1,0)) - pressure_at(p - vec2i(1,0)),
        pressure_at(p + vec2i(0,1)) - pressure_at(p - vec2i(0,1))) * 0.5;
    let data = state_at(p);
    let outer = vec2f(select(1.0, 0.0, id.x == 0u || id.x + 1u == dims.x),
        select(1.0, 0.0, id.y == 0u || id.y + 1u == dims.y));
    textureStore(output_field, p, vec4f((data.xy - gradient) * outer, data.z, 0.0));
}
