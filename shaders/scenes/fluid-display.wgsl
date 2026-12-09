@group(1) @binding(0) var fluid: texture_2d<f32>;
@group(1) @binding(1) var smooth_fluid: sampler;

@fragment fn fluid_color(input: Quad) -> @location(0) vec4f {
    let uv = input.uv;
    let f = textureSampleLevel(fluid, smooth_fluid, uv, 0.0);
    let dye = 1.0 - exp(-f.z * 0.65);
    let vel = clamp(length(f.xy) * 2.0, 0.0, 1.0);
    let ridge = sqrt(dye) * vel;
    let tint = palette(0.11 + dye * 0.46 + vel * 0.23 + frame.settings.z);
    let edge = smoothstep(0.0, 0.23, uv.x) * smoothstep(0.0, 0.23, 1.0 - uv.x) *
        smoothstep(0.0, 0.20, uv.y) * smoothstep(0.0, 0.20, 1.0 - uv.y);
    return vec4f(vec3f(0.009, 0.009, 0.025) + (tint * dye * 2.0 +
        vec3f(0.12, 0.43, 0.56) * ridge) * edge, 1.0);
}
