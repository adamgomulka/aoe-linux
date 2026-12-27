struct Part { pos: vec3f, born: f32, vel: vec3f, life: f32, color: vec4f, size: f32, grow: f32, drag: f32, fall: f32 };
@group(1) @binding(0) var<storage, read> parts: array<Part>;
struct POut { @builtin(position) clip: vec4f, @location(0) uv: vec2f, @location(1) col: vec4f, @location(2) world: vec2f, @location(3) @interpolate(flat) age: vec2f };

@vertex fn vs(@builtin(vertex_index) vi: u32, @builtin(instance_index) id: u32) -> POut {
    let p = parts[id];
    let t = g.cam.w - p.born;
    var o: POut;
    if t < 0.0 || t >= p.life { o.clip = vec4f(0.0, 0.0, -1.0, 1.0); return o; }
    var c = array<vec2f, 6>(vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(-1.0, 1.0), vec2f(-1.0, 1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0));
    let k = t / p.life;
    // Closed-form flight: the CPU never touches a particle again after spawning it.
    let move_ = p.vel * (1.0 - exp(-p.drag * t)) / max(p.drag, 0.001);
    var w = p.pos + move_ + vec3f(0.0, -0.5 * p.fall * t * t, 0.0);
    w.y = max(w.y, ground(w.xz) + 0.02);
    let s = p.size + p.grow * t;
    let flame = p.color.a < 0.0;
    o.age = vec2f(select(-1.0, k, flame), fract(p.born * 7.31 + p.pos.x * 3.7) * 6.28);
    let right = vec3f(g.vp[0][0], g.vp[1][0], g.vp[2][0]);
    let up = vec3f(g.vp[0][1], g.vp[1][1], g.vp[2][1]);
    // A flame stands on its foot and shrinks as it burns out.
    if flame { w += normalize(right) * c[vi].x * s * (1.0 - 0.45 * k) + vec3f(0.0, 1.0, 0.0) * (c[vi].y + 0.8) * s * 1.7 * (1.0 - 0.3 * k); }
    else { w += normalize(right) * c[vi].x * s + normalize(up) * c[vi].y * s; }
    o.clip = g.vp * vec4f(w, 1.0);
    o.uv = c[vi];
    o.world = w.xz;
    o.col = vec4f(p.color.rgb, abs(p.color.a) * (1.0 - k) * min(k * 12.0, 1.0));
    return o;
}
@fragment fn fs(v: POut) -> @location(0) vec4f {
    if v.age.x >= 0.0 {
        let h = v.uv.y * 0.5 + 0.5;
        let sway = sin(h * 5.0 - g.cam.w * 11.0 + v.age.y) * 0.24 * h + sin(h * 9.0 - g.cam.w * 17.0 + v.age.y * 2.0) * 0.10 * h;
        let wide = 0.78 * sqrt(min(h * 5.0, 1.0)) * pow(1.0 - h, 0.65);
        let d = abs(v.uv.x + sway) / max(wide, 0.001);
        let heat = clamp((1.0 - d) * (1.2 - h) * (1.15 - v.age.x), 0.0, 1.0);
        let a = (1.0 - smoothstep(0.45, 1.0, d)) * min(v.col.a * 1.8, 1.0) * smoothstep(0.0, 0.22, h);
        let c = mix(mix(vec3f(1.5, 0.16, 0.02), vec3f(4.2, 1.15, 0.12), smoothstep(0.05, 0.35, heat)), vec3f(6.5, 3.6, 0.9), smoothstep(0.35, 0.85, heat));
        return vec4f(c, a * fog_at(v.world).x);
    }
    let r = length(v.uv);
    let a = v.col.a * (1.0 - smoothstep(0.35, 1.0, r));
    return vec4f(v.col.rgb, a * fog_at(v.world).x);
}
