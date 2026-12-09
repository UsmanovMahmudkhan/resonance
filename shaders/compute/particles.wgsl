struct Particle {
    position: vec4f,
    velocity: vec4f,
}

@group(1) @binding(0) var<storage, read_write> particles: array<Particle>;

fn curl(p: vec3f, t: f32) -> vec3f {
    return vec3f(
        -2.7 * cos(p.z * 2.7 + 0.6 * t) - 1.7 * sin(p.y * 1.7 - 0.2 * t),
        -2.3 * cos(p.x * 2.3 - 0.5 * t) - 1.8 * sin(p.z * 1.8 + 0.3 * t),
        -2.1 * cos(p.y * 2.1 + 0.4 * t) - 1.6 * sin(p.x * 1.6 + 0.3 * t),
    ) * 0.2;
}

@compute @workgroup_size(128) fn gravity(@builtin(global_invocation_id) id: vec3u) {
    let idx = id.x;
    if idx >= min(arrayLength(&particles), u32(frame.scene.y)) { return; }
    var data = particles[idx];
    let dt = min(frame.clock.y, 0.035) * frame.settings.y;
    let p = data.position.xyz;
    let len = max(length(p), 0.001);
    let dir = p / len;
    let flattened = vec3f(p.x, p.y * select(3.4, 0.65, frame.scene.x > 0.5), p.z);
    let gravity = -flattened / (0.22 + len * len) * 0.42;
    let spring = -dir * max(0.0, len - 1.3) * 1.5;
    let repel = dir * max(0.0, 0.11 - len) * 7.0;
    let transients = (frame.levels.z * 0.55 + frame.low.x * 0.38) * (1.0 - frame.post.w * 0.8);
    let wave = sin(len * 8.5 - frame.clock.x * 3.4) * transients * frame.settings.x;
    let flow = curl(p * 2.0 + data.position.w, frame.clock.x) * (0.03 + frame.scene.z * 0.2 + frame.low.w * 0.18);
    let dv = gravity + spring + repel + dir * wave + flow;
    let velocity = (data.velocity.xyz + dv * dt) * exp(-dt * 0.047);
    var updated = p + velocity * dt;
    if length(updated) > 2.0 {
        updated *= 0.73;
    }
    data.position = vec4f(updated, data.position.w);
    data.velocity = vec4f(velocity, data.velocity.w);
    particles[idx] = data;
}

struct Spark {
    @builtin(position) uv: vec4f,
    @location(0) local: vec2f,
    @location(1) color: vec3f,
    @location(2) trail: f32,
}

@vertex fn spark(
    @location(0) point: vec4f,
    @location(1) speed: vec4f,
    @builtin(vertex_index) vertex: u32
) -> Spark {
    let corners = array<vec2f, 6>(
        vec2f(-1.0,-1.0), vec2f(1.0,-1.0), vec2f(-1.0,1.0),
        vec2f(-1.0,1.0), vec2f(1.0,-1.0), vec2f(1.0,1.0));
    let uv = corners[vertex];
    let orbit = frame.pointer.w;
    let rx = turn(point.xz, orbit);
    let ry = turn(vec2f(point.y, rx.y), 0.36 + (frame.pointer.y - 0.5) * 0.36);
    let p = turn(vec2f(rx.x, ry.x), 0.32);
    let depth = 2.8 + ry.y;
    let opacity = 0.28 + speed.w * 0.65;
    let brightness = (0.20 + opacity * 0.35 + frame.low.y * 0.24) / max(depth * 0.62, 0.8);
    let size = (0.9 + pow(speed.w, 5.0) * 4.1) * max(1.0, frame.view.y / 760.0);
    let aspect = frame.view.x / frame.view.y;
    let heading = atan2(speed.z, speed.x + 0.0001) + 0.35;
    let trails = frame.post.y * (1.0 - frame.post.w)
        * (0.25 + clamp(length(speed.xyz), 0.0, 1.0));
    let quad_offset = turn(uv * vec2f(1.0 + trails * 3.1, 1.0), heading) * size * 2.0 / frame.view.xy;
    let center = vec2f(p.x / aspect, p.y) * 2.3 / depth + vec2f(0.020, 0.11) + frame.look.xy * vec2f(0.32,-0.32);
    let tint = mix(violet(point.w), vec3f(0.70, 0.72, 1.0), pow(speed.w, 6.0) * 0.8);
    return Spark(vec4f(center + quad_offset, clamp(depth * 0.2,0.0,0.99), 1.0),
        uv, tint * brightness, trails);
}

@fragment fn sparkle(input: Spark) -> @location(0) vec4f {
    let light = exp(-dot(input.local, input.local) * 4.0);
    let streak = exp(-abs(input.local.y) * 11.0 - abs(input.local.x) * 4.5) * input.trail;
    return vec4f(input.color * (light + streak), light);
}
