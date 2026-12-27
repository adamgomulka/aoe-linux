@group(1) @binding(0) var t_raw: texture_2d<f32>;
@group(1) @binding(1) var t_depth: texture_depth_2d;
@group(1) @binding(2) var t_nrm: texture_2d<f32>;
@group(1) @binding(3) var out: texture_storage_2d<rgba8unorm, write>;

@compute @workgroup_size(8, 8)
fn denoise(@builtin(global_invocation_id) id: vec3u) {
    if any(id.xy >= vec2u(g.screen.xy)) { return; }
    let c = vec2i(id.xy);
    let hi = vec2i(g.screen.xy) - 1;
    let d = textureLoad(t_depth, c, 0);
    let n = textureLoad(t_nrm, c, 0).xyz * 2.0 - 1.0;
    var s = vec2f(0.0);
    var w = 0.0;
    for (var y = -2; y < 2; y++) {
        for (var x = -2; x < 2; x++) {
            let q = clamp(c + vec2i(x, y), vec2i(0), hi);
            let dd = abs(textureLoad(t_depth, q, 0) - d) / max(d, 1e-6);
            let nn = max(dot(n, textureLoad(t_nrm, q, 0).xyz * 2.0 - 1.0), 0.0);
            let k = step(dd, 0.012) * nn * nn + 1e-4;
            s += textureLoad(t_raw, q, 0).rg * k;
            w += k;
        }
    }
    textureStore(out, id.xy, vec4f(s / w, 0.0, 1.0));
}
