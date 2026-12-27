//#if RT
@group(3) @binding(0) var tl_static: acceleration_structure;
@group(3) @binding(1) var<storage, read> r_verts: array<u32>;
@group(3) @binding(2) var<storage, read> r_index: array<u32>;
@group(3) @binding(3) var<storage, read> r_mesh: array<Mesh>;
//#endif

struct WOut { @builtin(position) clip: vec4f, @location(0) world: vec3f };
@vertex fn vs(@builtin(vertex_index) i: u32) -> WOut {
    var c = array<vec2f, 6>(vec2f(0.0, 0.0), vec2f(0.0, 1.0), vec2f(1.0, 0.0), vec2f(1.0, 0.0), vec2f(0.0, 1.0), vec2f(1.0, 1.0));
    let p = c[i] * g.map.x;
    var o: WOut;
    o.world = vec3f(p.x, g.map.y, p.y);
    o.clip = g.vp * vec4f(o.world, 1.0);
    return o;
}

fn ripple(p: vec2f, t: f32) -> vec2f {
    let a = textureSample(t_noise, s_rep, p * 0.085 + vec2f(t * 0.012, t * 0.008)).rg - 0.5;
    let b = textureSample(t_noise, s_rep, p * 0.21 - vec2f(t * 0.018, -t * 0.013)).gb - 0.5;
    let c = textureSample(t_noise, s_rep, p * 0.6 + vec2f(-t * 0.03, t * 0.026)).br - 0.5;
    return a * 0.5 + b * 0.32 + c * 0.18;
}
/// Waves driven by a storm: their slope, and how much of the crest is breaking.
fn waves(p: vec2f, t: f32) -> vec3f {
    let wind = vec2f(0.83, 0.56);
    let bend = textureSample(t_noise, s_rep, p * 0.045 + vec2f(-t * 0.004, t * 0.003)).r;
    let fine = textureSample(t_noise, s_rep, p * 0.33 - wind * t * 0.02).g;
    let gust = textureSample(t_noise, s_rep, p * 0.03 - wind * t * 0.012).b;
    let x = dot(p, wind);
    let a = x * 1.9 - t * 2.3 + bend * 17.0;
    let b = (x * 0.8 + dot(p, vec2f(0.50, -0.86)) * 0.45) * 3.1 - t * 2.9 - bend * 13.0;
    let slope = wind * (cos(a) * 0.32 + cos(b) * 0.16);
    let foam = smoothstep(0.70, 1.1, sin(a) * 0.8 + sin(b) * 0.28 + (fine - 0.5) * 1.1) * smoothstep(0.42, 0.62, gust + (fine - 0.5) * 0.3);
    return vec3f(slope, foam);
}

fn mirror(o: vec3f, d: vec3f) -> vec3f {
    let s = sky(d);
//#if RT
    if g.map.w > 0.5 {
        var rq: ray_query;
        rayQueryInitialize(&rq, tl_static, RayDesc(1u, 0x1u, 0.02, 30.0, o, d));
        rayQueryProceed(&rq);
        let h = rayQueryGetCommittedIntersection(&rq);
        if h.kind != RAY_QUERY_INTERSECTION_NONE {
            let mesh = h.instance_custom_data & 0xffffu;
            if mesh == 0xffffu { return vec3f(0.10, 0.12, 0.04); }
            let m = r_mesh[mesh];
            let v = m.base_vertex + r_index[m.first_index + h.primitive_index * 3u];
            let nn = unpack4x8snorm(r_verts[v * 5u + 3u]).xyz;
            let col = unpack4x8unorm(r_verts[v * 5u + 4u]);
            var a = lin(col.rgb);
            if u32(col.a * 255.0 + 0.5) == 1u { a = team_color(h.instance_custom_data >> 16u); }
            let wn = normalize((h.object_to_world * vec4f(normalize(nn), 0.0)).xyz);
            return a * (sunlight() * 0.87 * max(dot(wn, g.sun.xyz), 0.0) + vec3f(0.32, 0.38, 0.46));
        }
    }
//#endif
    return s;
}

@fragment fn fs(v: WOut) -> @location(0) vec4f {
    let p = v.world.xz;
    let t = g.cam.w;
    let depth = g.map.y - ground(p);
    if depth < -0.03 { discard; }
    let r = ripple(p, t);
    let storm = g.fate.z;
    let big = waves(p, t) * storm * smoothstep(0.05, 0.6, depth);
    let n = normalize(vec3f(r.x * (0.36 + 0.3 * storm) + big.x, 1.0, r.y * (0.36 + 0.3 * storm) + big.y));
    let e = normalize(g.cam.xyz - v.world);
    let fres = 0.03 + 0.97 * pow(1.0 - max(dot(n, e), 0.0), 5.0);
    var d = reflect(-e, n);
    d.y = abs(d.y) + 0.02;
    let refl = mirror(v.world, normalize(d));
    let l = light_at(v.clip, v.world, vec3f(0.0, 1.0, 0.0));
    let deep = clamp(depth / 0.85, 0.0, 1.0);
    let body = mix(vec3f(0.115, 0.235, 0.205), vec3f(0.018, 0.075, 0.095), deep) * (0.45 + 0.75 * l.x);
    var c = mix(body, refl, clamp(fres * 1.5 + 0.06, 0.0, 1.0));
    let h = normalize(e + g.sun.xyz);
    c += sunlight() * 0.37 * pow(max(dot(n, h), 0.0), 420.0) * 7.0 * l.x;
    // White horses on the crests.
    c = mix(c, vec3f(0.62, 0.68, 0.70) * (0.55 + 0.6 * l.x), big.z * 0.7);
    // Foam laps the bank.
    let lap = sin(depth * 26.0 - t * 1.5 + r.x * 9.0) * 0.5 + 0.5;
    let foam = (1.0 - smoothstep(0.0, 0.16, depth)) * smoothstep(0.45, 0.9, lap + r.y * 0.9);
    c = mix(c, vec3f(0.78, 0.80, 0.74) * (0.5 + 0.8 * l.x), foam * 0.55);
    let a = clamp(0.42 + deep * 0.52 + fres * 0.5 + foam * 0.3, 0.0, 0.97) * smoothstep(-0.03, 0.03, depth);
    return vec4f(apply_fog(c, p), a);
}
