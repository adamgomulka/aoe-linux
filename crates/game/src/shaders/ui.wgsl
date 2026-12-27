struct U { size: vec2f, time: f32, pad: f32 };
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var s: sampler;
@group(0) @binding(2) var t_font: texture_2d<f32>;
@group(0) @binding(3) var t_icon: texture_2d<f32>;
@group(0) @binding(4) var t_mini: texture_2d<f32>;
struct I { @location(0) pos: vec2f, @location(1) uv: vec2f, @location(2) col: vec4f, @location(3) col2: vec4f, @location(4) half_: vec2f, @location(5) par: vec2f, @location(6) kind: u32 };
struct O {
    @builtin(position) clip: vec4f, @location(0) uv: vec2f, @location(1) col: vec4f, @location(2) col2: vec4f,
    @location(3) @interpolate(flat) half_: vec2f, @location(4) @interpolate(flat) par: vec2f, @location(5) @interpolate(flat) kind: u32,
};
@vertex fn vs(i: I) -> O {
    var o: O;
    o.clip = vec4f(i.pos / u.size * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0);
    o.uv = i.uv; o.col = i.col; o.col2 = i.col2; o.half_ = i.half_; o.par = i.par; o.kind = i.kind;
    return o;
}
fn box(p: vec2f, h: vec2f, r: f32) -> f32 { let q = abs(p) - h + r; return length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - r; }
@fragment fn fs(v: O) -> @location(0) vec4f {
    switch v.kind {
        case 0u: { // rounded box, optional border in col2
            let d = box(v.uv, v.half_, v.par.x);
            let a = 1.0 - smoothstep(-0.7, 0.7, d);
            var c = v.col;
            if v.par.y > 0.0 { c = mix(c, v.col2, smoothstep(-v.par.y - 0.7, -v.par.y + 0.7, d)); }
            return vec4f(c.rgb, c.a * a);
        }
        case 1u: { return vec4f(v.col.rgb, v.col.a * textureSampleLevel(t_font, s, v.uv, 0.0).r); }
        case 2u: { let c = textureSampleLevel(t_icon, s, v.uv, 0.0); return vec4f(c.rgb * v.col.rgb, c.a * v.col.a); }
        case 3u: { return vec4f(textureSampleLevel(t_mini, s, v.uv, 0.0).rgb * v.col.rgb, v.col.a); }
        case 4u: { // painted band: triangles over a row of dots
            let k = v.par.x;
            let p = vec2f(v.uv.x + v.half_.x, v.uv.y + v.half_.y) / k;
            let f = abs(fract(p.x) - 0.5) * 2.0;
            let tri = smoothstep(-0.06, 0.06, (1.0 - f) * 0.62 - (1.0 - p.y) + 0.30);
            let dot_ = 1.0 - smoothstep(0.09, 0.14, length(vec2f(fract(p.x + 0.5) - 0.5, p.y - 0.24)));
            return mix(v.col, v.col2, clamp(max(tri, dot_), 0.0, 1.0));
        }
        case 5u: { // vertical gradient
            let t = v.uv.y / v.half_.y * 0.5 + 0.5;
            return mix(v.col, v.col2, t);
        }
        case 6u: { // smooth line; uv.y runs across it in pixels
            return vec4f(v.col.rgb, v.col.a * (1.0 - smoothstep(v.par.x - 0.5, v.par.x + 0.5, abs(v.uv.y))));
        }
        default: { return v.col; }
    }
}
