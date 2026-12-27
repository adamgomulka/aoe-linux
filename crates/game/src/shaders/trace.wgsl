@group(1) @binding(0) var tl_static: acceleration_structure;
@group(1) @binding(1) var tl_dyn: acceleration_structure;
@group(1) @binding(2) var t_depth: texture_depth_2d;
@group(1) @binding(3) var t_nrm: texture_2d<f32>;
@group(1) @binding(4) var out: texture_storage_2d<rgba8unorm, write>;

fn hit(o: vec3f, d: vec3f, far: f32) -> bool {
    // Opaque, stop at the first thing found.
    var rq: ray_query;
    rayQueryInitialize(&rq, tl_static, RayDesc(5u, 0xffu, 0.0, far, o, d));
    rayQueryProceed(&rq);
    if rayQueryGetCommittedIntersection(&rq).kind != RAY_QUERY_INTERSECTION_NONE { return true; }
    var r2: ray_query;
    rayQueryInitialize(&r2, tl_dyn, RayDesc(5u, 0xffu, 0.0, far, o, d));
    rayQueryProceed(&r2);
    return rayQueryGetCommittedIntersection(&r2).kind != RAY_QUERY_INTERSECTION_NONE;
}
fn basis(n: vec3f) -> mat3x3f {
    let s = select(-1.0, 1.0, n.z >= 0.0);
    let a = -1.0 / (s + n.z);
    let b = n.x * n.y * a;
    return mat3x3f(vec3f(1.0 + s * n.x * n.x * a, s * b, -s * n.x), vec3f(b, s + n.y * n.y * a, -n.y), n);
}

@compute @workgroup_size(8, 8)
fn trace(@builtin(global_invocation_id) id: vec3u) {
    if any(id.xy >= vec2u(g.screen.xy)) { return; }
    let d = textureLoad(t_depth, id.xy, 0);
    if d <= 0.0 { textureStore(out, id.xy, vec4f(1.0)); return; }
    let seen = world_at(vec2f(id.xy) + 0.5, d);
    let w = surfaced(seen);
    let n = select(vec3f(0.0, 1.0, 0.0), normalize(textureLoad(t_nrm, id.xy, 0).xyz * 2.0 - 1.0), all(w == seen));
    let far = distance(w, g.cam.xyz);
    let o = w + n * (0.012 + far * 0.0004);
    // 4x4 stratified pattern; the filter pass averages exactly one full pattern.
    var bayer = array<f32, 16>(0., 8., 2., 10., 12., 4., 14., 6., 3., 11., 1., 9., 15., 7., 13., 5.);
    let k = (id.y & 3u) * 4u + (id.x & 3u);
    let u = (bayer[k] + 0.5) / 16.0;
    let v = fract(u * 7.0 + 0.31 * f32(k));
    var sun = 0.0;
    if dot(n, g.sun.xyz) > 0.0 {
        let a = u * 6.2831853;
        let r = sqrt(v) * 0.028;
        let b = basis(g.sun.xyz);
        let dir = normalize(b * vec3f(cos(a) * r, sin(a) * r, 1.0));
        sun = select(1.0, 0.0, hit(o, dir, 60.0));
    }
    let a = v * 6.2831853;
    let r = sqrt(u);
    let dir = basis(n) * vec3f(cos(a) * r, sin(a) * r, sqrt(max(1.0 - u, 0.02)));
    let ao = select(1.0, 0.0, hit(o, dir, 1.3));
    textureStore(out, id.xy, vec4f(sun, ao, 0.0, 1.0));
}
