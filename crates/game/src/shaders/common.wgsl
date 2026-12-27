struct Globals {
    vp: mat4x4f,
    inv_vp: mat4x4f,
    sun_vp: mat4x4f,
    planes: array<vec4f, 6>,
    cam: vec4f,        // eye, time
    sun: vec4f,        // direction to the sun, instance count
    map: vec4f,        // size, water level, fog on, ray tracing on
    screen: vec4f,     // size, 1/size
    mood: vec4f,       // construction dust etc: unused, sun strength, ambient strength, grid overlay
    fate: vec4f,       // how far the land has dried out, how far the sun has sunk, how hard it storms, lightning
};
@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var s_rep: sampler;
@group(0) @binding(2) var s_clamp: sampler;
@group(0) @binding(3) var t_noise: texture_2d<f32>;
@group(0) @binding(4) var t_fog: texture_2d<f32>;
@group(0) @binding(5) var t_height: texture_2d<f32>;
@group(0) @binding(6) var t_splat: texture_2d<f32>;

struct Inst {
    pos: vec3f,
    yaw: f32,
    mesh: u32,
    flags: u32,        // team | anim << 8 | bits << 16
    phase: f32,
    scale: f32,
    progress: f32,
    tint: u32,
    pitch: f32,
    fade: f32,
};
struct Mesh {
    first_index: u32,
    index_count: u32,
    base_vertex: u32,
    slot: u32,         // first entry in the visible list
    radius: f32,
    height: f32,
    max_dist: f32,
    kind: u32,         // bit 0: archer stance, bit 1: foliage
    pivots: array<vec4f, 16>,
};

const FOG_INK = vec3f(0.012, 0.011, 0.014);

/// What lies under water is lit as the surface above it, so shadows of ships float too.
fn surfaced(w: vec3f) -> vec3f {
    if w.y >= g.map.y - 0.01 { return w; }
    return mix(g.cam.xyz, w, (g.map.y - g.cam.y) / (w.y - g.cam.y));
}
fn lin(c: vec3f) -> vec3f { return c * c * (c * 0.305306011 + 0.682171111) + c * 0.012522878; }
fn unpack_rgb(c: u32) -> vec3f { return lin(unpack4x8unorm(c).rgb); }

fn team_color(t: u32) -> vec3f {
    var pal = array<vec3f, 8>(
        vec3f(0.80, 0.16, 0.07), vec3f(0.05, 0.27, 0.62), vec3f(0.07, 0.46, 0.33), vec3f(0.86, 0.55, 0.05),
        vec3f(0.42, 0.13, 0.52), vec3f(0.72, 0.74, 0.70), vec3f(0.30, 0.22, 0.14), vec3f(0.075, 0.055, 0.085));
    return pal[t & 7u];
}

fn ground(p: vec2f) -> f32 {
    // Vertex heights: texel centres sit on tile corners.
    let n = g.map.x + 1.0;
    return textureSampleLevel(t_height, s_clamp, (p + 0.5) / n, 0.0).r;
}
fn ground_normal(p: vec2f) -> vec3f {
    let e = 0.7;
    let dx = ground(p + vec2f(e, 0.0)) - ground(p - vec2f(e, 0.0));
    let dz = ground(p + vec2f(0.0, e)) - ground(p - vec2f(0.0, e));
    return normalize(vec3f(-dx, 2.0 * e, -dz));
}

/// x: seen now, y: ever seen
fn fog_at(p: vec2f) -> vec2f {
    let e = min(min(p.x, p.y), min(g.map.x - p.x, g.map.x - p.y));
    let rim = smoothstep(-0.2, 1.6, e);
    if g.map.z < 0.5 { return vec2f(1.0, rim); }
    let wob = (textureSampleLevel(t_noise, s_rep, p * 0.031, 0.0).rg - 0.5) * 1.1;
    let f = textureSampleLevel(t_fog, s_clamp, (p + wob) / g.map.x, 0.0).rg;
    return smoothstep(vec2f(0.12), vec2f(0.88), f) * rim;
}
fn apply_fog(c: vec3f, p: vec2f) -> vec3f {
    let f = fog_at(p);
    let grey = vec3f(dot(c, vec3f(0.3, 0.55, 0.15)));
    let dim = mix(grey, c, 0.45) * vec3f(0.30, 0.31, 0.36);
    return mix(FOG_INK, mix(dim, c, f.x), f.y);
}
/// Sunlight, whiter at noon and redder when the age runs out. In a storm little of it is left.
fn sunlight() -> vec3f {
    let clear = mix(vec3f(2.75, 2.35, 1.78), vec3f(3.05, 1.66, 0.80), g.fate.y);
    return mix(clear, vec3f(0.62, 0.70, 0.80), g.fate.z * 0.92) + vec3f(1.1, 1.3, 1.6) * g.fate.w;
}
fn sky(d: vec3f) -> vec3f {
    let t = clamp(d.y, 0.0, 1.0);
    let clear = mix(mix(vec3f(0.78, 0.74, 0.66), vec3f(0.95, 0.52, 0.30), g.fate.y), mix(vec3f(0.22, 0.42, 0.70), vec3f(0.24, 0.30, 0.52), g.fate.y), pow(t, 0.55));
    let cloud = mix(vec3f(0.34, 0.38, 0.42), vec3f(0.15, 0.17, 0.21), pow(t, 0.5)) + vec3f(0.30, 0.34, 0.42) * g.fate.w;
    let base = mix(clear, cloud, g.fate.z);
    let s = max(dot(d, g.sun.xyz), 0.0);
    return base + vec3f(1.0, 0.75, 0.45) * (pow(s, 24.0) * 0.35 + pow(s, 900.0) * 14.0) * (1.0 - g.fate.z);
}
fn world_at(px: vec2f, depth: f32) -> vec3f {
    let ndc = vec2f(px.x * g.screen.z * 2.0 - 1.0, 1.0 - px.y * g.screen.w * 2.0);
    let w = g.inv_vp * vec4f(ndc, depth, 1.0);
    return w.xyz / w.w;
}
