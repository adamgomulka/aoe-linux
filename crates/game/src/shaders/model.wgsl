@group(1) @binding(0) var<storage, read> insts: array<Inst>;
@group(1) @binding(1) var<storage, read> visible: array<u32>;
@group(1) @binding(2) var<storage, read> meshes: array<Mesh>;

struct VIn {
    @location(0) pos: vec3f,
    @location(1) nrm: vec4<i32>,
    @location(2) col: vec4f,
    @builtin(instance_index) slot: u32,
};
struct VOut {
    @builtin(position) clip: vec4f,
    @location(0) world: vec3f,
    @location(1) nrm: vec3f,
    @location(2) col: vec3f,
    @location(3) @interpolate(flat) mat: u32,
    @location(4) local: vec3f,
    @location(5) @interpolate(flat) id: u32,
};

fn rx(p: vec3f, a: f32) -> vec3f { let s = sin(a); let c = cos(a); return vec3f(p.x, p.y * c - p.z * s, p.y * s + p.z * c); }
fn ry(p: vec3f, a: f32) -> vec3f { let s = sin(a); let c = cos(a); return vec3f(p.x * c + p.z * s, p.y, -p.x * s + p.z * c); }
fn rz(p: vec3f, a: f32) -> vec3f { let s = sin(a); let c = cos(a); return vec3f(p.x * c - p.y * s, p.x * s + p.y * c, p.z); }

// Anim ids match `Anim` in scene.rs.
const STAND = 0u; const WALK = 1u; const FIGHT = 2u; const CHOP = 3u; const DIG = 4u; const PICK = 5u; const HAMMER = 6u; const DIE = 7u;

/// Rotation about X for one body part.
fn swing(part: u32, anim: u32, ph: f32, kind: u32) -> f32 {
    let t = ph * 6.2831853;
    let idle = sin(g.cam.w * 1.6 + ph * 40.0) * 0.04;
    switch part {
        case 1u, 7u, 8u: { if anim == WALK { return sin(t) * 0.75; } return 0.0; }
        case 2u, 6u, 9u: { if anim == WALK { return -sin(t) * 0.75; } return 0.0; }
        case 3u: {
            if anim == WALK { return -sin(t) * 0.5; }
            if anim == FIGHT && (kind & 1u) != 0u { return -1.5; }
            if anim == PICK { return -0.9 + sin(t) * 0.35; }
            if anim == DIG || anim == CHOP { return -0.8 - 0.7 * sin(t); }
            return idle;
        }
        case 4u: {
            if anim == WALK { return sin(t) * 0.5; }
            if anim == FIGHT {
                if (kind & 1u) != 0u { return -1.5 + 0.55 * smoothstep(0.25, 0.9, ph); }
                // Fast strike, slow recovery.
                let hit = smoothstep(0.0, 0.14, ph);
                let back = smoothstep(0.35, 1.0, ph);
                return mix(mix(-2.3, -0.35, hit), -2.3, back);
            }
            if anim == PICK { return -0.9 - sin(t) * 0.35; }
            if anim == CHOP || anim == DIG { let k = fract(ph); return -2.2 + 1.9 * smoothstep(0.55, 0.72, k) * (1.0 - smoothstep(0.80, 1.0, k)); }
            if anim == HAMMER { let k = fract(ph); return -1.9 + 1.3 * smoothstep(0.5, 0.65, k) * (1.0 - smoothstep(0.75, 1.0, k)); }
            return -idle;
        }
        case 5u: { if anim == PICK { return 0.35; } return idle * 0.5; }
        case 10u, 11u: { if anim == WALK { return t * 0.5; } return 0.0; }
        default: { return 0.0; }
    }
}

fn place(v: VIn, i: Inst) -> VOut {
    let m = meshes[i.mesh];
    let part = u32(v.nrm.w);
    let anim = (i.flags >> 8u) & 0xffu;
    var p = v.pos;
    var n = normalize(vec3f(v.nrm.xyz));
    if part == 1u && (m.kind & 8u) != 0u {
        // Oars sweep along the hull and lift on the way back.
        if anim == WALK {
            let r = max(abs(v.pos.x) - 0.2, 0.0);
            p.z -= cos(i.phase * 6.2831853) * r * 0.6;
            p.y += max(sin(i.phase * 6.2831853), 0.0) * r * 0.55;
        }
    } else if part > 0u && part != 12u && part != 13u {
        let c = m.pivots[part].xyz;
        let a = swing(part, anim, i.phase, m.kind);
        p = rx(p - c, a) + c;
        n = rx(n, a);
        if part == 15u && anim == FIGHT { p.z += 0.42 * smoothstep(0.0, 0.10, i.phase) * (1.0 - smoothstep(0.2, 0.8, i.phase)) - 0.12; }
    }
    let bodily = m.kind & 4u;
    if anim == WALK && bodily != 0u { p.y += abs(sin(i.phase * 6.2831853)) * 0.035; }
    if anim == PICK && bodily != 0u && part != 1u && part != 2u {
        let c = vec3f(0.0, 0.34, 0.0);
        p = rx(p - c, 0.45) + c; n = rx(n, 0.45);
    }
    if anim == DIE {
        let k = clamp(i.phase, 0.0, 1.0);
        if (m.kind & 20u) == 4u {
            let a = -1.5 * k * k;
            p = rx(p, a); n = rx(n, a);
        } else {
            // Whatever has wheels or hooves rolls onto its side.
            let a = -1.42 * k * k;
            let c = vec3f(0.36, 0.0, 0.0);
            p = rz(p - c, a) + c; n = rz(n, a);
        }
        p.y -= max(i.phase - 2.5, 0.0) * 0.12;
    }
    var out: VOut;
    out.local = p;
    p *= i.scale;
    if i.pitch != 0.0 { p = rx(p, i.pitch); n = rx(n, i.pitch); }
    p = ry(p, i.yaw);
    n = ry(n, i.yaw);
    var w = p + i.pos;
    let t = g.cam.w;
    if part == 12u {
        // Leaves lean and flutter with a travelling breeze.
        let h = max(v.pos.y - 0.3, 0.0) * i.scale;
        let gust = sin(t * 0.9 + w.x * 0.21 + w.z * 0.17) * 0.5 + 0.5;
        w += vec3f(sin(t * 1.7 + w.z * 0.6), 0.0, cos(t * 1.4 + w.x * 0.7)) * h * (0.012 + 0.03 * gust);
    }
    if part == 13u {
        let far = select(v.col.r, 0.3, (m.kind & 8u) != 0u);
        w += (n * 0.09 + vec3f(0.0, 0.02, 0.0)) * sin(t * 4.2 - far * 5.0 + i.pos.x * 3.0 + v.pos.x) * far;
    }
    out.world = w;
    out.clip = g.vp * vec4f(w, 1.0);
    out.nrm = n;
    let mat = u32(v.col.a * 255.0 + 0.5);
    var c = lin(v.col.rgb);
    let tint = unpack_rgb(i.tint);
    if mat == 1u { c = team_color(i.flags & 0xffu); }
    else if mat == 4u { c *= tint * 2.0; c = mix(c, dot(c, vec3f(0.35, 0.55, 0.10)) * vec3f(1.75, 1.22, 0.55), g.fate.x * 0.55); }
    out.col = c;
    out.mat = mat;
    out.id = u32(i.progress * 1000.0) | (u32(clamp(i.fade, 0.0, 1.0) * 255.0) << 16u) | (((i.flags >> 16u) & 7u) << 24u);
    out.local.y = out.local.y / max(m.height, 0.01);
    return out;
}

@vertex fn vs(v: VIn) -> VOut { return place(v, insts[visible[v.slot]]); }

@vertex fn vs_sun(v: VIn) -> @builtin(position) vec4f {
    let o = place(v, insts[visible[v.slot]]);
    return g.sun_vp * vec4f(o.world, 1.0);
}

fn dither(p: vec2f) -> f32 { return fract(52.9829189 * fract(dot(floor(p), vec2f(0.06711056, 0.00583715)))); }
fn cut(v: VOut) {
    let prog = f32(v.id & 0xffffu) / 1000.0;
    if prog < 0.999 && v.local.y > prog + 0.02 { discard; }
    if dither(v.clip.xy) > f32((v.id >> 16u) & 0xffu) / 255.0 { discard; }
}

struct Pre { @location(0) nrm: vec4f };
@fragment fn fs_pre(v: VOut) -> Pre {
    cut(v);
    return Pre(vec4f(normalize(v.nrm) * 0.5 + 0.5, 1.0));
}

@fragment fn fs(v: VOut) -> @location(0) vec4f {
    cut(v);
    let n = normalize(v.nrm);
    let l = light_at(v.clip, v.world, n);
    // A little unevenness so flat faces read as hand-worked material.
    let q = v.world * 1.3;
    let grain = textureSample(t_noise, s_rep, q.xz * 0.35 + q.y * 0.27).r * 0.5 + textureSample(t_noise, s_rep, q.xy * 0.9 + q.z * 0.4).g * 0.5;
    var a = v.col * (0.78 + 0.44 * grain);
    // Fire blackens a building from the roof down, in patches.
    let soot = f32(v.id >> 24u) / 7.0;
    if soot > 0.0 {
        let black = smoothstep(1.02 - soot, 1.42 - soot, grain * 0.75 + clamp(v.local.y, 0.0, 1.0) * 0.45);
        a = mix(a, vec3f(0.018, 0.015, 0.013) + a * 0.05, black * 0.94);
    }
    var c = shade(a, n, l);
    let e = normalize(g.cam.xyz - v.world);
    if v.mat == 2u {
        let h = normalize(e + g.sun.xyz);
        c += vec3f(1.0, 0.86, 0.6) * (pow(max(dot(n, h), 0.0), 40.0) * 2.2 * l.x) + a * sky(reflect(-e, n)) * 0.55;
    } else if v.mat == 4u {
        // Sun through leaves.
        c += a * vec3f(1.0, 0.95, 0.4) * pow(max(dot(-e, g.sun.xyz), 0.0), 3.0) * l.x * 1.2;
    } else if v.mat == 3u {
        c = v.col * (3.2 + sin(g.cam.w * 9.0 + v.world.x * 5.0) * 0.8);
    }
    c += a * pow(1.0 - max(dot(n, e), 0.0), 4.0) * 0.35 * l.y;
    if g.map.z < -0.5 { return vec4f(c, 1.0); }
    return vec4f(apply_fog(c, v.world.xz), 1.0);
}
