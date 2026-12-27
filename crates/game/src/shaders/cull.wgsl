struct Args { index_count: u32, instance_count: atomic<u32>, first_index: u32, base_vertex: i32, first_instance: u32 };
@group(1) @binding(0) var<storage, read> insts: array<Inst>;
@group(1) @binding(1) var<storage, read> meshes: array<Mesh>;
@group(1) @binding(2) var<storage, read_write> visible: array<u32>;
@group(1) @binding(3) var<storage, read_write> args: array<Args>;

@compute @workgroup_size(64)
fn cull(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= u32(g.sun.w) { return; }
    let i = insts[id.x];
    if i.scale <= 0.0 { return; }
    let m = meshes[i.mesh];
    let r = m.radius * i.scale;
    let c = i.pos + vec3f(0.0, m.height * 0.5 * i.scale, 0.0);
    for (var k = 0; k < 6; k++) {
        if dot(g.planes[k].xyz, c) + g.planes[k].w < -r { return; }
    }
    if m.max_dist > 0.0 && distance(c, g.cam.xyz) > m.max_dist { return; }
    let n = atomicAdd(&args[i.mesh].instance_count, 1u);
    visible[m.slot + n] = id.x;
}
