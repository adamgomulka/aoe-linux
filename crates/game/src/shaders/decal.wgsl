struct Decal { pos: vec2f, size: vec2f, color: vec4f, kind: u32, a: f32, b: f32, c: f32 };
@group(1) @binding(0) var<storage, read> decals: array<Decal>;
struct DOut { @builtin(position) clip: vec4f, @location(0) uv: vec2f, @location(1) @interpolate(flat) id: u32, @location(2) world: vec3f };

@vertex fn vs(@builtin(vertex_index) vi: u32, @builtin(instance_index) id: u32) -> DOut {
    // An 8x8 patch draped over the ground.
    let cell = vi / 6u;
    var c = array<vec2f, 6>(vec2f(0.0, 0.0), vec2f(0.0, 1.0), vec2f(1.0, 0.0), vec2f(1.0, 0.0), vec2f(0.0, 1.0), vec2f(1.0, 1.0));
    let q = (vec2f(f32(cell % 8u), f32(cell / 8u)) + c[vi % 6u]) / 8.0 * 2.0 - 1.0;
    let d = decals[id];
    let p = d.pos + q * d.size;
    var o: DOut;
    o.uv = q;
    o.id = id;
    let y = max(ground(p), g.map.y) + 0.035 + d.c;
    o.world = vec3f(p.x, y, p.y);
    let to = normalize(g.cam.xyz - o.world);
    o.clip = g.vp * vec4f(o.world + to * 0.12, 1.0);
    return o;
}
@fragment fn fs(v: DOut) -> @location(0) vec4f {
    let d = decals[v.id];
    let r = length(v.uv);
    let w = fwidth(r) * 1.3;
    var a = 0.0;
    switch d.kind {
        case 0u: { // selection ring
            a = smoothstep(0.86 - w, 0.86, r) * (1.0 - smoothstep(0.95, 0.95 + w, r)) * 0.85;
            a = max(a, smoothstep(0.35, 0.95, r) * (1.0 - smoothstep(0.95, 0.95 + w, r)) * 0.14);
        }
        case 1u: { // square outline with cut corners
            let q = abs(v.uv);
            let m = max(q.x, q.y);
            let ww = fwidth(m) * 1.3;
            let thick = d.a / d.size.x;
            a = smoothstep(1.0 - thick - ww, 1.0 - thick, m) * step(min(q.x, q.y), 0.72 + step(0.5, d.b));
            a = max(a, d.b * 0.32);
        }
        case 2u: { // order marker: converging wedges
            let t = d.a;
            let ang = atan2(v.uv.y, v.uv.x);
            let k = abs(fract(ang / 1.5707963 + 0.5) - 0.5) * 2.0;
            let rr = mix(0.95, 0.25, t);
            a = step(abs(r - rr), 0.16) * step(k + (r - rr) * 2.2, 0.42) * (1.0 - t);
        }
        case 3u: { // soft blob
            a = (1.0 - smoothstep(0.1, 1.0, r));
        }
        default: {}
    }
    return vec4f(d.color.rgb, d.color.a * a);
}
