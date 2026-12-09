struct NetworkDraw {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) signal: vec4f,
}

@vertex fn network_geometry(
    @builtin(vertex_index) vertex: u32,
    @location(0) source_pt: vec4f,
    @location(1) target_pt: vec4f,
) -> NetworkDraw {
    let quad = array<vec2f,6>(vec2f(0.0,-1.0),vec2f(1.0,-1.0),vec2f(0.0,1.0),
        vec2f(0.0,1.0),vec2f(1.0,-1.0),vec2f(1.0,1.0));
    let uv = quad[vertex];
    let aspect = frame.view.x / frame.view.y;
    let scale = vec2f(min(1.0,1.0/aspect),min(1.0,aspect)) * 1.15;
    let center = vec2f(0.0,0.12) + frame.look.xy * vec2f(0.32,-0.32);
    let activation = max(0.0, 1.0 - abs(length(source_pt.xy) - frame.levels.w * 1.2) * 4.0)
        * frame.levels.z * (1.0 - frame.post.w) * frame.settings.x;
    if source_pt.z > 0.5 {
        let local = vec2f(uv.x * 2.0 - 1.0, uv.y);
        let size = (3.5 + activation * 5.0 + target_pt.w * 2.0) * 2.0 / frame.view.xy;
        return NetworkDraw(vec4f(source_pt.xy * scale + center + local * size, 0.0,1.0),local,
            vec4f(1.0,source_pt.w,target_pt.z,activation));
    }
    let delta = target_pt.xy - source_pt.xy;
    let n = vec2f(-delta.y,delta.x) / max(length(delta),0.00001);
    let p = (mix(source_pt.xy,target_pt.xy,uv.x) + n * uv.y * (0.005 + activation * 0.004)) * scale + center;
    return NetworkDraw(vec4f(p,0.0,1.0),uv,vec4f(0.0,source_pt.w,target_pt.z,activation));
}

@fragment fn network_ink(input: NetworkDraw) -> @location(0) vec4f {
    let tint = violet(input.signal.z * 0.8 + frame.high.z * 0.23);
    let activation = input.signal.w;
    if input.signal.x > 0.5 {
        let d = dot(input.uv,input.uv);
        return vec4f(tint * (exp(-6.0*d) * (0.74 + activation) + exp(-19.0*d) * 0.6), 1.0);
    }
    let t = fract(frame.clock.x * frame.settings.y * 0.66 + input.signal.z);
    let spark = exp(-abs(input.uv.x-t) * 32.0) * (0.34 + activation * 0.9);
    let energy = exp(-input.uv.y * input.uv.y * 5.0) *
        (0.10 + input.signal.y * 0.27 + activation * 0.18 + spark);
    return vec4f(tint * energy, 1.0);
}
