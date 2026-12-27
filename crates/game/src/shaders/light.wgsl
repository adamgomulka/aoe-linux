@group(2) @binding(0) var t_mask: texture_2d<f32>;
@group(2) @binding(1) var t_pre: texture_depth_2d;
@group(2) @binding(2) var t_shadow: texture_depth_2d;
@group(2) @binding(3) var s_cmp: sampler_comparison;

/// x: sun visibility, y: ambient visibility
fn light_at(frag: vec4f, w: vec3f, n: vec3f) -> vec2f {
    if g.map.w > 0.5 {
        // Pick the traced pixel whose depth matches, so edges stay crisp under MSAA.
        let c = vec2i(frag.xy);
        let hi = vec2i(g.screen.xy) - 1;
        var best = 1e9;
        var m = vec2f(1.0);
        for (var i = 0; i < 5; i++) {
            var o = array<vec2i, 5>(vec2i(0, 0), vec2i(1, 0), vec2i(-1, 0), vec2i(0, 1), vec2i(0, -1));
            let q = clamp(c + o[i], vec2i(0), hi);
            let d = abs(textureLoad(t_pre, q, 0) - frag.z);
            if d < best * 0.8 {
                best = d;
                m = textureLoad(t_mask, q, 0).rg;
            }
        }
        return m;
    }
    // Reversed depth: nearer the sun is larger, so the bias is added.
    let p = g.sun_vp * vec4f(surfaced(w) + n * 0.05, 1.0);
    let uv = p.xy * vec2f(0.5, -0.5) + 0.5;
    if any(uv < vec2f(0.0)) || any(uv > vec2f(1.0)) || g.mood.x < 0.5 { return vec2f(1.0); }
    let t = 1.0 / vec2f(textureDimensions(t_shadow));
    var s = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            s += textureSampleCompareLevel(t_shadow, s_cmp, uv + vec2f(f32(x), f32(y)) * t * 1.2, p.z + 0.0005);
        }
    }
    return vec2f(s / 9.0, 1.0);
}

fn shade(albedo: vec3f, n: vec3f, l: vec2f) -> vec3f {
    let sun = max(dot(n, g.sun.xyz), 0.0) * l.x;
    let up = n.y * 0.5 + 0.5;
    let amb = mix(vec3f(0.26, 0.20, 0.15), mix(vec3f(0.40, 0.50, 0.66), vec3f(0.42, 0.40, 0.56), g.fate.y), up) * (0.30 + 0.70 * l.y) * (1.0 - 0.22 * g.fate.z);
    let bounce = vec3f(0.30, 0.22, 0.12) * max(-n.y * 0.4 + 0.35, 0.0) * l.y * 0.5;
    return albedo * (sunlight() * sun * g.mood.y + (amb + bounce) * g.mood.z);
}
