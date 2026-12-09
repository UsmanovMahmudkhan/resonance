struct TerrainState {
    camera: mat4x4f,
    history: array<vec4f, 128>,
}

@group(1) @binding(0) var<uniform> terrain: TerrainState;

struct GridVert {
    @builtin(position) position: vec4f,
    @location(0) grid: vec2f,
    @location(1) level: f32,
    @location(2) range: f32,
}

fn landscape(p: vec2f) -> f32 {
    var v = 0.0;
    var s = 0.54;
    var q = p;
    for (var i = 0u; i < 4u; i++) {
        let id = floor(q);
        let f = fract(q);
        let u = f*f*(3.0 - 2.0*f);
        v += s * mix(mix(hash2(id),hash2(id+vec2f(1.0,0.0)),u.x),
            mix(hash2(id+vec2f(0.0,1.0)),hash2(id+1.0),u.x),u.y);
        q = turn(q*2.02+31.0,0.41);
        s *= 0.49;
    }
    return v;
}

@vertex fn terrain_mesh(@builtin(vertex_index) index: u32) -> GridVert {
    let n = u32(clamp(frame.scene.y,16.0,84.0));
    let square = index / 6u;
    let ix = square % n;
    let iy = square / n;
    let corners = array<vec2u,6>(vec2u(0,0),vec2u(1,0),vec2u(0,1),vec2u(0,1),vec2u(1,0),vec2u(1,1));
    let grid = vec2f(vec2u(ix,iy) + corners[index % 6u]);
    let travel = frame.clock.x * frame.settings.y * 1.78;
    let spacing = 0.72;
    let x = (grid.x-f32(n)*0.5)*spacing;
    let z = (grid.y - fract(travel))*spacing + 1.1;
    let step = vec2f(x, (grid.y + floor(travel))*spacing + frame.settings.w*130.0);
    let historical_x = u32(clamp(grid.x/f32(n)*31.0,0.0,31.0));
    let historical_y = u32(clamp(grid.y/f32(n)*15.0,0.0,15.0));
    let history = terrain.history[historical_y * 8u + historical_x / 4u][historical_x % 4u];
    let bank = smoothstep(0.6,6.0,abs(x));
    let height = landscape(step * 0.18) * (1.0 + bank * 3.1) + history * (0.6 + frame.settings.x * 3.1)
        + frame.low.y * sin(x*0.55)*0.3 - 1.25;
    return GridVert(terrain.camera * vec4f(x,height,-z,1.0), grid, height, z);
}

@fragment fn terrain_surface(input: GridVert) -> @location(0) vec4f {
    let water = vec3f(0.014,0.010,0.041);
    let edge = min(fract(input.grid+0.5),1.0-fract(input.grid+0.5));
    let width = max(fwidth(input.grid), vec2f(0.001));
    let mark = 1.0 - min(smoothstep(0.008,width.x+0.008,0.5-edge.x),
        smoothstep(0.008,width.y+0.008,0.5-edge.y));
    let tint = palette(0.18+input.range*0.008+frame.settings.z);
    let fog = exp(-input.range*0.055);
    let color = water + tint * (0.023 + max(0.0,input.level)*0.042) + tint * mark * fog * 0.58;
    return vec4f(mix(vec3f(0.049,0.018,0.082),color,fog),1.0);
}
