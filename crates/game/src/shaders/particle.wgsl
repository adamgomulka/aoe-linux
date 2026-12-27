struct Part { pos: vec3f, born: f32, vel: vec3f, life: f32, color: vec4f, size: f32, grow: f32, drag: f32, fall: f32 };
@group(1) @binding(0) var<storage, read> parts: array<Part>;
struct POut { @builtin(position) clip: vec4f, @location(0) uv: vec2f, @location(1) col: vec4f, @location(2) world: vec2f };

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
    let right = vec3f(g.vp[0][0], g.vp[1][0], g.vp[2][0]);
    let up = vec3f(g.vp[0][1], g.vp[1][1], g.vp[2][1]);
    w += normalize(right) * c[vi].x * s + normalize(up) * c[vi].y * s;
    o.clip = g.vp * vec4f(w, 1.0);
    o.uv = c[vi];
    o.world = w.xz;
    o.col = vec4f(p.color.rgb, abs(p.color.a) * (1.0 - k) * min(k * 12.0, 1.0));
    return o;
}
@fragment fn fs(v: POut) -> @location(0) vec4f {
    let r = length(v.uv);
    let a = v.col.a * (1.0 - smoothstep(0.35, 1.0, r));
    return vec4f(v.col.rgb, a * fog_at(v.world).x);
}
