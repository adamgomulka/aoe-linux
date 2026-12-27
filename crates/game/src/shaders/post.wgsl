@group(0) @binding(0) var t_src: texture_2d<f32>;
@group(0) @binding(1) var t_bloom: texture_2d<f32>;
@group(0) @binding(2) var s: sampler;
struct POut { @builtin(position) clip: vec4f, @location(0) uv: vec2f };
@vertex fn vs(@builtin(vertex_index) i: u32) -> POut {
    let uv = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return POut(vec4f(uv * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0), uv);
}
@fragment fn down(v: POut) -> @location(0) vec4f {
    let t = 1.0 / vec2f(textureDimensions(t_src));
    var c = textureSampleLevel(t_src, s, v.uv, 0.0).rgb * 4.0;
    c += textureSampleLevel(t_src, s, v.uv + t * vec2f(1.0, 1.0), 0.0).rgb;
    c += textureSampleLevel(t_src, s, v.uv + t * vec2f(-1.0, 1.0), 0.0).rgb;
    c += textureSampleLevel(t_src, s, v.uv + t * vec2f(1.0, -1.0), 0.0).rgb;
    c += textureSampleLevel(t_src, s, v.uv + t * vec2f(-1.0, -1.0), 0.0).rgb;
    return vec4f(min(c / 8.0, vec3f(24.0)), 1.0);
}
@fragment fn up(v: POut) -> @location(0) vec4f {
    let t = 1.0 / vec2f(textureDimensions(t_src));
    var c = vec3f(0.0);
    for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
        c += textureSampleLevel(t_src, s, v.uv + vec2f(f32(x), f32(y)) * t, 0.0).rgb * f32((2 - abs(x)) * (2 - abs(y)));
    } }
    return vec4f(c / 16.0, 0.5);
}
fn film(x: vec3f) -> vec3f {
    let c = (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14);
    return clamp(c, vec3f(0.0), vec3f(1.0));
}
fn srgb(c: vec3f) -> vec3f { return select(1.055 * pow(c, vec3f(1.0 / 2.4)) - 0.055, c * 12.92, c < vec3f(0.0031308)); }
@fragment fn tone(v: POut) -> @location(0) vec4f {
    var c = textureSampleLevel(t_src, s, v.uv, 0.0).rgb;
    let b = textureSampleLevel(t_bloom, s, v.uv, 0.0).rgb;
    c = mix(c, b, 0.055);
    let q = v.uv - 0.5;
    c *= 1.0 - dot(q, q) * 0.45;
    // Curve half by brightness, half by channel: keeps hue without neon highlights.
    c *= 0.66;
    let y = max(dot(c, vec3f(0.2126, 0.7152, 0.0722)), 1e-4);
    let whole = c * (film(vec3f(y)).x / y);
    c = mix(film(c), whole, 0.5);
    let l = dot(c, vec3f(0.3, 0.59, 0.11));
    c = mix(vec3f(l), c, 0.86);
    // One bit of ordered noise hides banding on an 8-bit panel.
    let nz = fract(52.9829189 * fract(dot(floor(v.clip.xy), vec2f(0.06711056, 0.00583715)))) - 0.5;
    return vec4f(srgb(clamp(c, vec3f(0.0), vec3f(1.0))) + nz / 255.0, 1.0);
}
@fragment fn icon(v: POut) -> @location(0) vec4f {
    let c = textureSampleLevel(t_src, s, v.uv, 0.0);
    return vec4f(srgb(film(c.rgb / max(c.a, 0.001) * 0.74)), c.a);
}
