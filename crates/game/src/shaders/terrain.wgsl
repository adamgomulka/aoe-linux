struct TOut { @builtin(position) clip: vec4f, @location(0) world: vec3f };
@vertex fn vs(@location(0) p: vec3f) -> TOut {
    var o: TOut;
    o.world = p;
    o.clip = g.vp * vec4f(p, 1.0);
    return o;
}
@vertex fn vs_sun(@location(0) p: vec3f) -> @builtin(position) vec4f { return g.sun_vp * vec4f(p, 1.0); }

@fragment fn fs_pre(v: TOut) -> @location(0) vec4f { return vec4f(ground_normal(v.world.xz) * 0.5 + 0.5, 1.0); }

fn nz(p: vec2f) -> vec4f { return textureSample(t_noise, s_rep, p); }

@fragment fn fs(v: TOut) -> @location(0) vec4f {
    let p = v.world.xz;
    let big = nz(p * 0.011);
    let mid = nz(p * 0.063);
    let fine = nz(p * 0.42);
    let tiny = nz(p * 1.7);
    let wob = (vec2f(mid.r, fine.g) - 0.5) * 1.5;
    var s = textureSample(t_splat, s_clamp, (p + wob) / g.map.x);
    // Sharpen the blend with texture so borders look grown, not airbrushed.
    s = smoothstep(vec4f(0.28), vec4f(0.72), s + (fine.b - 0.5) * 0.5);
    let blade = fine.r * 0.55 + tiny.g * 0.45;
    var grass = mix(vec3f(0.120, 0.145, 0.052), vec3f(0.205, 0.200, 0.088), big.g * 0.6 + mid.b * 0.4) * (0.50 + 1.0 * blade);
    let lush = mix(vec3f(0.074, 0.122, 0.042), vec3f(0.125, 0.172, 0.062), mid.g) * (0.50 + 1.0 * blade);
    let dirt = mix(vec3f(0.205, 0.130, 0.070), vec3f(0.310, 0.215, 0.125), mid.r) * (0.72 + 0.56 * fine.g);
    let sand = mix(vec3f(0.420, 0.320, 0.185), vec3f(0.530, 0.425, 0.270), mid.b) * (0.84 + 0.32 * tiny.r);
    let worn = mix(vec3f(0.250, 0.170, 0.100), vec3f(0.340, 0.245, 0.150), fine.b) * (0.80 + 0.40 * tiny.b);
    var c = mix(grass, lush, s.r);
    // Drought: green goes first where it was thinnest.
    let straw = mix(vec3f(0.245, 0.190, 0.092), vec3f(0.330, 0.262, 0.140), mid.b) * (0.55 + 0.9 * blade);
    c = mix(c, straw, smoothstep(0.0, 1.0, g.fate.x * 1.5 - s.r * 0.35 - (big.g - 0.3) * 0.5) * 0.85);
    c = mix(c, dirt, s.g);
    c = mix(c, sand, s.b);
    c = mix(c, worn, s.a);
    let wl = g.map.y;
    let wet = 1.0 - smoothstep(wl - 0.02, wl + 0.16, v.world.y + (fine.r - 0.5) * 0.08);
    c = mix(c, c * vec3f(0.46, 0.44, 0.42), max(wet, min(g.fate.z * 1.1, 0.5)));
    var n = ground_normal(p);
    let b = vec2f(fine.r - nz(p * 0.42 + vec2f(0.012, 0.0)).r, fine.r - nz(p * 0.42 + vec2f(0.0, 0.012)).r);
    n = normalize(n + vec3f(b.x, 0.0, b.y) * 0.9);
    let steep = smoothstep(0.80, 0.62, n.y);
    c = mix(c, vec3f(0.23, 0.18, 0.14) * (0.7 + 0.6 * fine.g), steep);
    c = shade(c, n, light_at(v.clip, v.world, n));
    if g.mood.w > 0.5 {
        let f = abs(fract(p) - 0.5);
        let line = smoothstep(0.5 - fwidth(p.x) * 1.4, 0.5, f.x) + smoothstep(0.5 - fwidth(p.y) * 1.4, 0.5, f.y);
        c = mix(c, c * 1.6 + 0.04, clamp(line, 0.0, 1.0) * 0.35);
    }
    return vec4f(apply_fog(c, p), 1.0);
}
