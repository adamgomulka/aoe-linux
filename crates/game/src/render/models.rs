//! Every model in the game, built from code.

use super::mesh::*;
use cc_sim::{BuildingKind, NodeKind, ShotKind, Tech, UnitKind};
use glam::{Vec4, Mat4, Vec3, vec3};
use std::f32::consts::FRAC_PI_2;

const fn p(c: u32) -> Paint {
    Paint(c, PLAIN)
}
const TEAMC: Paint = Paint(0xffffff, TEAM);
const BRONZE: Paint = Paint(0xc98a3c, METAL);
const GOLD: Paint = Paint(0xe2b04a, METAL);
const STEEL: Paint = Paint(0xaab0b4, METAL);
const WOOD: Paint = p(0x7a5b3e);
const DARKWOOD: Paint = p(0x543a24);
const PALEWOOD: Paint = p(0xa38660);
const THATCH: Paint = p(0xab8d5f);
const TILE: Paint = p(0xb1502c);
const MUD: Paint = p(0xb3906c);
const PLASTER: Paint = p(0xe3d2b2);
const BRICK: Paint = p(0xa65f3f);
const STONE: Paint = p(0x9a9184);
const DARK: Paint = p(0x2b1f18);
const FIRE: Paint = Paint(0xff8a2a, GLOW);
const SKIN: Paint = p(0xb47a52);
const LEATHER: Paint = p(0x7a4a2a);
const LINEN: Paint = p(0xd9c8a3);
const HAIR: Paint = p(0x2f2119);
const O: Vec3 = Vec3::ZERO;

#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug)]
pub enum Id {
    Unit(UnitKind),
    /// Early or late architecture.
    Building(BuildingKind, bool),
    Scaffold(u8),
    Rubble(u8),
    /// Kind and variant.
    Node(NodeKind, u8),
    Stump,
    Shot(ShotKind),
    Decor(u8),
    Load(u8),
    Prop(Prop),
}
#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug)]
pub enum Prop {
    Food,
    Timber,
    Clay,
    Metal,
    People,
    Hammer,
    Flag,
    Swords,
    Stop,
    Bin,
    Tech(Tech),
    Era(u8),
}

/// All models in a fixed order; the position is the GPU mesh index.
pub fn all() -> Vec<(Id, Model)> {
    let mut v: Vec<(Id, Model)> = Vec::new();
    for u in UnitKind::ALL {
        v.push((Id::Unit(u), unit(u)));
    }
    for b in BuildingKind::ALL {
        for late in [false, true] {
            v.push((Id::Building(b, late), building(b, late)));
        }
    }
    for s in 1..=4 {
        v.push((Id::Scaffold(s), scaffold(s)));
        v.push((Id::Rubble(s), rubble(s)));
    }
    for i in 0..5 {
        v.push((Id::Node(NodeKind::Tree, i), tree(i)));
    }
    for i in 0..2 {
        v.push((Id::Node(NodeKind::Berry, i), berry(i)));
        v.push((Id::Node(NodeKind::ClayPit, i), clay(i)));
        v.push((Id::Node(NodeKind::Vein, i), vein(i)));
    }
    v.push((Id::Node(NodeKind::Carcass, 0), carcass()));
    v.push((Id::Stump, stump()));
    for s in [ShotKind::Arrow, ShotKind::Pebble, ShotKind::Javelin, ShotKind::Boulder] {
        v.push((Id::Shot(s), shot(s)));
    }
    for i in 0..6 {
        let mut m = decor(i);
        if matches!(i, 0 | 1 | 4) {
            // Thin blades take the light of the ground they stand on.
            m.verts.iter_mut().for_each(|v| v.nrm = [0, 127, 0, v.nrm[3]]);
        }
        v.push((Id::Decor(i), m));
    }
    for i in 0..4 {
        v.push((Id::Load(i), load(i)));
    }
    let mut props = vec![Prop::Food, Prop::Timber, Prop::Clay, Prop::Metal, Prop::People, Prop::Hammer, Prop::Flag, Prop::Swords, Prop::Stop, Prop::Bin];
    props.extend(Tech::ALL.map(Prop::Tech));
    props.extend((0..4).map(Prop::Era));
    for q in props {
        v.push((Id::Prop(q), prop(q)));
    }
    v
}

// ---- people ------------------------------------------------------------------------

struct Look {
    tunic: Paint,
    trim: Paint,
    legs: Paint,
    skin: Paint,
}
const FOLK: Look = Look { tunic: TEAMC, trim: LINEN, legs: LEATHER, skin: SKIN };

/// Figure standing at the origin facing +z. `lift` raises it onto a saddle.
fn body(m: &mut Model, k: &Look, lift: f32, seated: bool) {
    m.kind |= 4;
    let up = vec3(0.0, lift, 0.0);
    for (s, leg) in [(-1.0f32, part::LEG_L), (1.0, part::LEG_R)] {
        if seated {
            m.part(part::BODY);
            m.spike(up + vec3(s * 0.07, 0.36, 0.0), up + vec3(s * 0.19, 0.12, 0.10), 0.055, 0.042, k.legs);
            m.cube(up + vec3(s * 0.19, 0.05, 0.13), 0.075, 0.07, 0.14, DARKWOOD);
        } else {
            m.pivot(leg, up + vec3(s * 0.075, 0.36, 0.0));
            m.taper(up + vec3(s * 0.075, 0.05, 0.0), (0.042, 0.047), (0.058, 0.062), 0.33, k.legs);
            m.cube(up + vec3(s * 0.075, 0.0, 0.025), 0.095, 0.065, 0.15, DARKWOOD);
        }
    }
    m.part(part::BODY);
    m.taper(up + vec3(0.0, 0.30, 0.0), (0.155, 0.115), (0.115, 0.085), 0.13, k.tunic);
    m.taper(up + vec3(0.0, 0.42, 0.0), (0.112, 0.082), (0.155, 0.095), 0.24, k.tunic);
    m.cube(up + vec3(0.0, 0.405, 0.0), 0.25, 0.04, 0.19, k.trim);
    m.lathe(up + vec3(0.0, 0.65, 0.0), &[(0.05, 0.0), (0.045, 0.06)], 7, k.skin);
}
fn head(m: &mut Model, skin: Paint, lift: f32, hair: Option<Paint>) {
    m.pivot(part::HEAD, vec3(0.0, lift + 0.68, 0.0));
    m.ball(vec3(0.0, lift + 0.80, 0.0), vec3(0.092, 0.108, 0.098), 9, skin);
    m.cube(vec3(0.0, lift + 0.775, 0.095), 0.028, 0.034, 0.03, skin);
    if let Some(h) = hair {
        m.ball(vec3(0.0, lift + 0.835, -0.018), vec3(0.102, 0.095, 0.10), 9, h);
    }
}
fn arm(m: &mut Model, right: bool, k: &Look, lift: f32, hold: impl FnOnce(&mut Model, Vec3)) {
    let s = if right { 1.0 } else { -1.0 };
    let top = vec3(s * 0.175, lift + 0.63, 0.0);
    m.pivot(if right { part::ARM_R } else { part::ARM_L }, top);
    m.ball(top, vec3(0.056, 0.056, 0.056), 7, k.tunic);
    m.spike(top, top + vec3(s * 0.02, -0.16, 0.0), 0.047, 0.04, k.tunic);
    let hand = top + vec3(s * 0.02, -0.31, 0.035);
    m.spike(top + vec3(s * 0.02, -0.15, 0.0), hand, 0.036, 0.03, k.skin);
    m.ball(hand, Vec3::splat(0.038), 6, k.skin);
    hold(m, hand);
}
fn helmet(m: &mut Model, lift: f32, c: Paint, plume: bool) {
    m.part(part::HEAD);
    m.lathe(vec3(0.0, lift + 0.80, 0.0), &[(0.122, 0.0), (0.116, 0.05), (0.086, 0.105), (0.02, 0.145)], 9, c);
    m.cube(vec3(0.0, lift + 0.72, 0.105), 0.022, 0.10, 0.02, c);
    if plume {
        for i in 0..5 {
            let a = -0.6 + i as f32 * 0.42;
            m.cube(vec3(0.0, lift + 0.905 + 0.035 * a.cos(), -0.12 * a.sin()), 0.028, 0.10, 0.055, TEAMC);
        }
    }
}
fn round_shield(m: &mut Model, at: Vec3, r: f32, c: Paint, rim: Paint) {
    m.with(Mat4::from_translation(at) * Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2), |m| {
        m.lathe(O, &[(r, 0.0), (r, 0.022), (r * 0.82, 0.034)], 12, rim);
        m.lathe(vec3(0.0, 0.030, 0.0), &[(r * 0.80, 0.0), (r * 0.3, 0.018)], 12, c);
        m.ball(vec3(0.0, 0.05, 0.0), vec3(r * 0.24, 0.035, r * 0.24), 7, rim);
    });
}
fn blade(m: &mut Model, hand: Vec3, len: f32, w: f32, c: Paint) {
    m.rod(hand + vec3(0.0, 0.0, -0.05), hand + vec3(0.0, 0.0, 0.05), 0.017, LEATHER);
    m.cube(hand + vec3(0.0, -0.045, 0.055), 0.03, 0.09, 0.02, GOLD);
    m.with(Mat4::from_translation(hand + vec3(0.0, 0.0, 0.06)) * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2), |m| {
        m.taper(O, (0.010, w), (0.008, w * 1.25), len * 0.6, c);
        m.taper(vec3(0.0, len * 0.6, 0.0), (0.008, w * 1.25), (0.001, 0.003), len * 0.4, c);
    });
}
fn bow(m: &mut Model, hand: Vec3, h: f32, c: Paint) {
    let pt = |t: f32| hand + vec3(0.0, -0.10 * (1.0 - t * t) - 0.02, t * h);
    for i in 0..6 {
        let (a, b) = (-1.0 + i as f32 / 3.0, -1.0 + (i + 1) as f32 / 3.0);
        m.rod(pt(a) + vec3(0.0, 0.06, 0.0), pt(b) + vec3(0.0, 0.06, 0.0), 0.014, c);
    }
    m.rod(pt(-1.0) + vec3(0.0, 0.06, 0.0), pt(1.0) + vec3(0.0, 0.06, 0.0), 0.004, LINEN);
}
fn quiver(m: &mut Model, lift: f32) {
    m.part(part::BODY);
    m.with(Mat4::from_translation(vec3(0.05, lift + 0.42, -0.12)) * Mat4::from_rotation_z(0.35), |m| {
        m.lathe(O, &[(0.036, 0.0), (0.045, 0.26)], 7, LEATHER);
        for i in 0..4 {
            m.cube(vec3(-0.02 + 0.013 * i as f32, 0.26, 0.01 * (i % 2) as f32), 0.012, 0.075, 0.012, LINEN);
        }
    });
}
fn horse(m: &mut Model, coat: Paint, mane: Paint, cloth: bool) {
    m.kind |= 4;
    for (x, z, h) in [(-0.10, 0.27, part::HOOF_FL), (0.10, 0.27, part::HOOF_FR), (-0.10, -0.27, part::HOOF_BL), (0.10, -0.27, part::HOOF_BR)] {
        m.pivot(h, vec3(x, 0.40, z));
        m.taper(vec3(x, 0.05, z), (0.030, 0.034), (0.052, 0.066), 0.37, coat);
        m.cube(vec3(x, 0.0, z + 0.008), 0.072, 0.06, 0.085, DARK);
    }
    m.part(part::BODY);
    m.ball(vec3(0.0, 0.50, 0.0), vec3(0.155, 0.165, 0.40), 10, coat);
    m.with(Mat4::from_translation(vec3(0.0, 0.55, 0.30)) * Mat4::from_rotation_x(0.62), |m| {
        m.taper(O, (0.075, 0.115), (0.052, 0.075), 0.36, coat);
        m.cube(vec3(0.0, 0.02, -0.105), 0.03, 0.38, 0.06, mane);
    });
    m.with(Mat4::from_translation(vec3(0.0, 0.86, 0.50)) * Mat4::from_rotation_x(2.1), |m| {
        m.taper(vec3(0.0, -0.05, 0.0), (0.058, 0.07), (0.036, 0.042), 0.27, coat);
    });
    for s in [-1.0, 1.0] {
        m.taper(vec3(s * 0.035, 0.88, 0.46), (0.014, 0.018), (0.003, 0.004), 0.085, coat);
    }
    m.spike(vec3(0.0, 0.58, -0.38), vec3(0.0, 0.22, -0.52), 0.045, 0.018, mane);
    if cloth {
        m.taper(vec3(0.0, 0.40, 0.0), (0.172, 0.15), (0.150, 0.15), 0.255, TEAMC);
        m.cube(vec3(0.0, 0.645, 0.0), 0.17, 0.035, 0.24, LEATHER);
    }
}

fn unit(k: UnitKind) -> Model {
    use UnitKind::*;
    let mut m = Model::default();
    let m0 = &mut m;
    match k {
        Settler => {
            let l = Look { tunic: LINEN, trim: TEAMC, legs: LEATHER, skin: SKIN };
            body(m0, &l, 0.0, false);
            m0.part(part::BODY).cube(vec3(0.0, 0.46, 0.075), 0.12, 0.19, 0.03, TEAMC);
            head(m0, SKIN, 0.0, Some(HAIR));
            m0.part(part::HEAD).lathe(vec3(0.0, 0.855, -0.01), &[(0.20, 0.0), (0.09, 0.04), (0.06, 0.10)], 10, THATCH);
            arm(m0, false, &l, 0.0, |_, _| {});
            arm(m0, true, &l, 0.0, |m, h| {
                m.rod(h + vec3(0.0, 0.0, -0.09), h + vec3(0.0, 0.0, 0.32), 0.015, WOOD);
                m.taper(h + vec3(0.0, -0.07, 0.29), (0.014, 0.022), (0.014, 0.035), 0.13, STEEL);
            });
        }
        Levy => {
            let l = Look { tunic: TEAMC, trim: LEATHER, legs: p(0x8b6a48), skin: SKIN };
            body(m0, &l, 0.0, false);
            m0.part(part::BODY).taper(vec3(0.0, 0.58, -0.01), (0.19, 0.115), (0.12, 0.085), 0.10, p(0x6e5844));
            head(m0, SKIN, 0.0, Some(p(0x4a2f1c)));
            m0.part(part::HEAD).cube(vec3(0.0, 0.82, 0.0), 0.205, 0.028, 0.205, TEAMC);
            arm(m0, false, &l, 0.0, |m, h| round_shield(m, h + vec3(-0.05, 0.05, 0.0), 0.13, WOOD, DARKWOOD));
            arm(m0, true, &l, 0.0, |m, h| {
                m.spike(h + vec3(0.0, 0.0, -0.06), h + vec3(0.0, 0.0, 0.34), 0.018, 0.05, WOOD);
                m.ball(h + vec3(0.0, 0.0, 0.34), Vec3::splat(0.058), 7, DARKWOOD);
            });
        }
        Spearman => {
            body(m0, &FOLK, 0.0, false);
            m0.part(part::BODY).taper(vec3(0.0, 0.46, 0.0), (0.13, 0.10), (0.16, 0.11), 0.18, p(0x96694a));
            head(m0, SKIN, 0.0, Some(HAIR));
            helmet(m0, 0.0, p(0x8a5c38), false);
            arm(m0, false, &FOLK, 0.0, |m, h| {
                m.taper(h + vec3(-0.05, -0.17, 0.02), (0.014, 0.12), (0.014, 0.15), 0.40, TEAMC);
                m.cube(h + vec3(-0.066, 0.0, 0.02), 0.012, 0.05, 0.27, BRONZE);
            });
            arm(m0, true, &FOLK, 0.0, |m, h| {
                m.rod(h + vec3(0.0, 0.0, -0.42), h + vec3(0.0, 0.0, 0.60), 0.014, WOOD);
                m.spike(h + vec3(0.0, 0.0, 0.58), h + vec3(0.0, 0.0, 0.76), 0.034, 0.002, BRONZE);
            });
        }
        Swordsman => {
            body(m0, &FOLK, 0.0, false);
            m0.part(part::BODY).taper(vec3(0.0, 0.44, 0.0), (0.124, 0.096), (0.165, 0.11), 0.21, BRONZE);
            head(m0, SKIN, 0.0, None);
            helmet(m0, 0.0, BRONZE, true);
            arm(m0, false, &FOLK, 0.0, |m, h| round_shield(m, h + vec3(-0.05, 0.06, 0.02), 0.18, TEAMC, BRONZE));
            arm(m0, true, &FOLK, 0.0, |m, h| blade(m, h, 0.44, 0.024, BRONZE));
        }
        RoyalGuard => {
            let l = Look { tunic: TEAMC, trim: GOLD, legs: STEEL, skin: SKIN };
            body(m0, &l, 0.0, false);
            m0.part(part::BODY).taper(vec3(0.0, 0.43, 0.0), (0.135, 0.105), (0.18, 0.12), 0.23, STEEL);
            m0.cube(vec3(0.0, 0.50, 0.112), 0.10, 0.10, 0.02, GOLD);
            for s in [-1.0, 1.0] {
                m0.ball(vec3(s * 0.185, 0.655, 0.0), vec3(0.075, 0.05, 0.085), 7, GOLD);
            }
            m0.part(part::CLOTH);
            let from = m0.verts.len();
            m0.taper(vec3(0.0, 0.12, -0.135), (0.17, 0.008), (0.12, 0.008), 0.53, TEAMC);
            for v in &mut m0.verts[from..] {
                v.col[0] = ((0.65 - v.pos[1]) * 200.0).max(0.0) as u8;
            }
            head(m0, SKIN, 0.0, None);
            helmet(m0, 0.0, STEEL, false);
            m0.part(part::HEAD).around(6, 0.105, 0.0, |m, _| {
                m.taper(vec3(0.0, 0.85, 0.0), (0.028, 0.008), (0.004, 0.004), 0.085, GOLD);
            });
            arm(m0, false, &l, 0.0, |m, h| {
                m.taper(h + vec3(-0.055, -0.22, 0.02), (0.016, 0.09), (0.016, 0.175), 0.34, TEAMC);
                m.taper(h + vec3(-0.055, 0.12, 0.02), (0.016, 0.175), (0.016, 0.12), 0.10, GOLD);
            });
            arm(m0, true, &l, 0.0, |m, h| blade(m, h, 0.56, 0.030, STEEL));
        }
        Slinger => {
            let l = Look { tunic: p(0xc9b184), trim: TEAMC, legs: SKIN, skin: SKIN };
            body(m0, &l, 0.0, false);
            m0.part(part::BODY).cube(vec3(-0.14, 0.33, 0.04), 0.09, 0.12, 0.10, LEATHER);
            head(m0, SKIN, 0.0, Some(HAIR));
            m0.part(part::HEAD).cube(vec3(0.0, 0.83, 0.0), 0.208, 0.03, 0.208, TEAMC);
            arm(m0, false, &l, 0.0, |m, h| round_shield(m, h + vec3(-0.045, 0.05, 0.0), 0.10, TEAMC, WOOD));
            arm(m0, true, &l, 0.0, |m, h| {
                m.rod(h, h + vec3(0.0, -0.02, 0.26), 0.007, LEATHER);
                m.ball(h + vec3(0.0, -0.02, 0.28), vec3(0.036, 0.028, 0.045), 6, STONE);
            });
        }
        Archer | NubianBowman => {
            let reed = k == NubianBowman;
            m0.kind |= 1;
            let l = if reed { Look { tunic: p(0x4f9a8a), trim: TEAMC, legs: LINEN, skin: SKIN } } else { FOLK };
            body(m0, &l, 0.0, false);
            quiver(m0, 0.0);
            head(m0, SKIN, 0.0, Some(HAIR));
            if reed {
                m0.part(part::HEAD).lathe(vec3(0.0, 0.87, 0.0), &[(0.17, 0.0), (0.02, 0.15)], 9, p(0xb8a55a));
                m0.part(part::BODY).cube(vec3(0.0, 0.47, 0.085), 0.09, 0.18, 0.02, TEAMC);
            } else {
                m0.part(part::HEAD).ball(vec3(0.0, 0.825, -0.02), vec3(0.115, 0.11, 0.115), 8, p(0x7c5a38));
            }
            arm(m0, false, &l, 0.0, |m, h| bow(m, h, if reed { 0.40 } else { 0.33 }, if reed { p(0xc9a24e) } else { WOOD }));
            arm(m0, true, &l, 0.0, |m, h| {
                m.rod(h, h + vec3(0.0, -0.24, 0.0), 0.007, PALEWOOD);
            });
        }
        PanoplyBearer => {
            let l = Look { tunic: p(0x3f6b3a), trim: TEAMC, legs: LEATHER, skin: SKIN };
            body(m0, &l, 0.0, false);
            m0.part(part::BODY);
            for s in [-1.0f32, 1.0] {
                for i in 0..3 {
                    m0.spike(vec3(s * 0.16, 0.66 - i as f32 * 0.02, -0.05 + i as f32 * 0.05), vec3(s * 0.27, 0.77, -0.07 + i as f32 * 0.07), 0.02, 0.002, DARKWOOD);
                }
            }
            head(m0, SKIN, 0.0, Some(p(0x5b3a1f)));
            helmet(m0, 0.0, p(0x4d6b3a), false);
            m0.part(part::HEAD);
            for s in [-1.0, 1.0] {
                m0.spike(vec3(s * 0.08, 0.90, 0.0), vec3(s * 0.20, 1.04, -0.02), 0.022, 0.004, PALEWOOD);
            }
            arm(m0, false, &l, 0.0, |m, h| {
                m.taper(h + vec3(-0.055, -0.26, 0.03), (0.020, 0.17), (0.020, 0.19), 0.58, WOOD);
                m.cube(h + vec3(-0.078, -0.16, 0.03), 0.014, 0.36, 0.12, TEAMC);
                for i in 0..4 {
                    m.spike(h + vec3(-0.07, -0.18 + 0.13 * i as f32, 0.12), h + vec3(-0.15, -0.16 + 0.13 * i as f32, 0.13), 0.018, 0.002, DARKWOOD);
                }
            });
            arm(m0, true, &l, 0.0, |m, h| {
                m.rod(h + vec3(0.0, 0.0, -0.08), h + vec3(0.0, 0.0, 0.34), 0.017, WOOD);
                m.taper(h + vec3(0.0, -0.13, 0.29), (0.010, 0.075), (0.012, 0.03), 0.13, BRONZE);
            });
        }
        Sapper => {
            let l = Look { tunic: p(0x5d5148), trim: TEAMC, legs: p(0x4a3a30), skin: SKIN };
            body(m0, &l, 0.0, false);
            m0.part(part::BODY).taper(vec3(0.0, 0.33, 0.09), (0.09, 0.012), (0.10, 0.012), 0.28, LEATHER);
            m0.taper(vec3(0.0, 0.56, 0.0), (0.19, 0.12), (0.14, 0.10), 0.11, STEEL);
            head(m0, SKIN, 0.0, Some(p(0x7a3818)));
            m0.part(part::HEAD).taper(vec3(0.0, 0.62, 0.075), (0.03, 0.02), (0.075, 0.04), 0.15, p(0x7a3818));
            helmet(m0, 0.0, STEEL, false);
            arm(m0, false, &l, 0.0, |m, h| {
                m.ball(h, Vec3::splat(0.05), 6, TEAMC);
            });
            arm(m0, true, &l, 0.0, |m, h| {
                m.rod(h + vec3(-0.02, 0.0, -0.16), h + vec3(-0.02, 0.0, 0.46), 0.020, WOOD);
                m.cube(h + vec3(-0.02, -0.12, 0.46), 0.12, 0.24, 0.13, STEEL);
                m.cube(h + vec3(-0.02, -0.14, 0.46), 0.135, 0.04, 0.145, GOLD);
            });
        }
        Outrunner => {
            horse(m0, p(0x9b6b42), p(0x3a271a), false);
            m0.part(part::BODY).cube(vec3(0.0, 0.63, 0.0), 0.20, 0.03, 0.28, TEAMC);
            let l = Look { tunic: TEAMC, trim: LEATHER, legs: LINEN, skin: SKIN };
            body(m0, &l, 0.30, true);
            head(m0, SKIN, 0.30, Some(HAIR));
            arm(m0, false, &l, 0.30, |_, _| {});
            arm(m0, true, &l, 0.30, |m, h| {
                m.rod(h + vec3(0.0, 0.0, -0.15), h + vec3(0.0, 0.0, 0.42), 0.012, WOOD);
                m.spike(h + vec3(0.0, 0.0, 0.40), h + vec3(0.0, 0.0, 0.52), 0.024, 0.002, STEEL);
            });
        }
        Chariot => {
            horse(m0, p(0x3b2a20), p(0x1c1410), true);
            m0.part(part::BODY).with(Mat4::from_translation(vec3(0.0, 0.88, 0.56)) * Mat4::from_rotation_x(2.1), |m| {
                m.taper(vec3(0.0, -0.06, 0.035), (0.064, 0.02), (0.04, 0.016), 0.22, BRONZE);
            });
            body(m0, &FOLK, 0.30, true);
            m0.part(part::BODY).taper(vec3(0.0, 0.74, 0.0), (0.124, 0.096), (0.165, 0.11), 0.21, BRONZE);
            head(m0, SKIN, 0.30, None);
            helmet(m0, 0.30, BRONZE, true);
            arm(m0, false, &FOLK, 0.30, |m, h| round_shield(m, h + vec3(-0.05, 0.06, 0.0), 0.15, TEAMC, BRONZE));
            arm(m0, true, &FOLK, 0.30, |m, h| {
                m.spike(h + vec3(0.0, 0.0, -0.35), h + vec3(0.0, 0.0, 0.92), 0.022, 0.012, PALEWOOD);
                m.spike(h + vec3(0.0, 0.0, 0.90), h + vec3(0.0, 0.0, 1.08), 0.034, 0.002, STEEL);
            });
        }
        Maryannu => {
            m0.kind |= 1;
            horse(m0, p(0xd6c3a0), p(0xf0e6d0), false);
            m0.part(part::BODY).taper(vec3(0.0, 0.46, -0.02), (0.170, 0.13), (0.152, 0.13), 0.205, TEAMC);
            let l = Look { tunic: p(0xb5622e), trim: TEAMC, legs: LEATHER, skin: SKIN };
            body(m0, &l, 0.30, true);
            quiver(m0, 0.30);
            head(m0, SKIN, 0.30, Some(HAIR));
            m0.part(part::HEAD).lathe(vec3(0.0, 1.13, 0.0), &[(0.13, 0.0), (0.12, 0.05), (0.03, 0.16)], 9, p(0x8a5a34));
            m0.lathe(vec3(0.0, 1.12, 0.0), &[(0.142, 0.0), (0.142, 0.045)], 9, p(0xe6dcc4));
            arm(m0, false, &l, 0.30, |m, h| bow(m, h, 0.26, p(0xc9a24e)));
            arm(m0, true, &l, 0.30, |m, h| {
                m.rod(h, h + vec3(0.0, -0.22, 0.0), 0.007, PALEWOOD);
            });
        }
        Ram => {
            for z in [-0.48, 0.48] {
                for x in [-0.36, 0.36] {
                    m0.pivot(if z < 0.0 { part::AXLE_B } else { part::AXLE_F }, vec3(0.0, 0.17, z));
                    wheel(m0, vec3(x, 0.17, z), 0.17);
                }
            }
            m0.part(part::BODY);
            for x in [-0.30, 0.30] {
                m0.cube(vec3(x, 0.22, 0.0), 0.08, 0.08, 1.35, WOOD);
                for z in [-0.58, 0.0, 0.58] {
                    m0.cube(vec3(x, 0.28, z), 0.06, 0.36, 0.06, DARKWOOD);
                }
            }
            m0.gable(vec3(0.0, 0.62, 0.0), 0.34, 0.66, 0.30, 0.08, 0.05, p(0x8a5f3c), WOOD);
            for i in 0..5 {
                m0.cube(vec3(0.0, 0.94, -0.58 + 0.29 * i as f32), 0.10, 0.06, 0.05, TEAMC);
            }
            m0.pivot(part::LOG, vec3(0.0, 0.44, 0.0));
            m0.rod(vec3(0.0, 0.44, -0.55), vec3(0.0, 0.44, 0.85), 0.095, PALEWOOD);
            m0.spike(vec3(0.0, 0.44, 0.82), vec3(0.0, 0.44, 1.06), 0.125, 0.05, BRONZE);
        }
        SiegeTower => {
            for z in [-0.36, 0.42] {
                for x in [-0.36, 0.36] {
                    m0.pivot(if z < 0.0 { part::AXLE_B } else { part::AXLE_F }, vec3(0.0, 0.18, z));
                    wheel(m0, vec3(x, 0.18, z), 0.18);
                }
            }
            m0.part(part::BODY);
            for x in [-0.26, 0.26] {
                m0.cube(vec3(x, 0.20, 0.0), 0.09, 0.10, 1.25, WOOD);
                m0.rod(vec3(x, 0.28, -0.30), vec3(x, 0.80, 0.08), 0.036, DARKWOOD);
                m0.rod(vec3(x, 0.28, 0.42), vec3(x, 0.80, 0.08), 0.036, DARKWOOD);
            }
            m0.cube(vec3(0.0, 0.22, -0.55), 0.6, 0.07, 0.08, WOOD).cube(vec3(0.0, 0.22, 0.55), 0.6, 0.07, 0.08, WOOD);
            m0.rod(vec3(-0.32, 0.80, 0.08), vec3(0.32, 0.80, 0.08), 0.045, BRONZE);
            m0.cube(vec3(0.0, 0.30, 0.565), 0.34, 0.16, 0.03, TEAMC);
            m0.pivot(part::THROW, vec3(0.0, 0.36, 0.05));
            m0.spike(vec3(0.0, 0.36, 0.05), vec3(0.0, 1.15, 0.05), 0.050, 0.034, PALEWOOD);
            m0.lathe(vec3(0.0, 1.13, 0.02), &[(0.06, 0.0), (0.12, 0.08)], 8, LEATHER);
            m0.ball(vec3(0.0, 1.22, 0.02), Vec3::splat(0.09), 7, STONE);
        }
        Gazelle => {
            horse(m0, p(0x8a6a4a), p(0x4a3728), false);
            m0.part(part::BODY);
            for s in [-1.0f32, 1.0] {
                let b = vec3(s * 0.05, 0.92, 0.44);
                let t = b + vec3(s * 0.20, 0.24, -0.06);
                m0.spike(b, t, 0.016, 0.011, p(0xd8c8a8));
                m0.spike(b.lerp(t, 0.5), b.lerp(t, 0.5) + vec3(s * 0.02, 0.15, 0.08), 0.012, 0.003, p(0xd8c8a8));
                m0.spike(t, t + vec3(-s * 0.03, 0.17, 0.05), 0.011, 0.003, p(0xd8c8a8));
                m0.spike(t, t + vec3(s * 0.12, 0.10, -0.03), 0.011, 0.003, p(0xd8c8a8));
            }
            m0.ball(vec3(0.0, 0.54, -0.36), vec3(0.09, 0.09, 0.06), 7, p(0xe8dcc0));
        }
    }
    m
}

/// Wheel in whatever part is current. Two crossed spokes keep it unchanged by a half turn.
fn wheel(m: &mut Model, at: Vec3, r: f32) {
    m.with(Mat4::from_translation(at + vec3(-0.03, 0.0, 0.0)) * Mat4::from_rotation_z(-std::f32::consts::FRAC_PI_2), |m| {
        m.lathe(O, &[(r, 0.0), (r, 0.06)], 12, DARKWOOD);
        m.lathe(vec3(0.0, -0.012, 0.0), &[(r * 0.78, 0.0), (r * 0.78, 0.084)], 12, WOOD);
        for q in [0.0, FRAC_PI_2] {
            m.with(Mat4::from_rotation_y(q), |m| { m.cube(vec3(0.0, -0.022, 0.0), r * 1.6, 0.104, r * 0.22, PALEWOOD); });
        }
        m.lathe(vec3(0.0, -0.03, 0.0), &[(r * 0.22, 0.0), (r * 0.22, 0.12)], 8, BRONZE);
    });
}

// ---- buildings ---------------------------------------------------------------------

struct Arch {
    wall: Paint,
    base: Paint,
    roof: Paint,
    beam: Paint,
}
fn arch(late: bool) -> Arch {
    if late { Arch { wall: PLASTER, base: BRICK, roof: TILE, beam: DARKWOOD } } else { Arch { wall: MUD, base: STONE, roof: THATCH, beam: WOOD } }
}
/// Painted band of wedges, the shared ornament of every people.
fn frieze(m: &mut Model, a: Vec3, b: Vec3, h: f32, c: Paint) {
    let d = b - a;
    let l = d.length();
    let n = (l / (h * 1.3)).round().max(1.0) as usize;
    let u = d / n as f32;
    let out = d.normalize().cross(Vec3::Y) * 0.012;
    for i in 0..n {
        let s = a + u * i as f32 + out;
        m.face(&[s, s + u, s + u * 0.5 + vec3(0.0, h, 0.0)], c);
    }
}
fn band(m: &mut Model, c: Vec3, hx: f32, hz: f32, h: f32, col: Paint) {
    let q = [vec3(-hx, 0., hz), vec3(hx, 0., hz), vec3(hx, 0., -hz), vec3(-hx, 0., -hz)];
    for i in 0..4 {
        frieze(m, c + q[i], c + q[(i + 1) % 4], h, col);
    }
}
fn door(m: &mut Model, at: Vec3, w: f32, h: f32, beam: Paint) {
    m.cube(at, w, h, 0.05, DARK);
    for s in [-1.0, 1.0] {
        m.cube(at + vec3(s * w / 2.0, 0.0, 0.01), 0.06, h + 0.03, 0.09, beam);
    }
    m.cube(at + vec3(0.0, h, 0.01), w + 0.16, 0.07, 0.10, beam);
}
fn window(m: &mut Model, at: Vec3, yaw: f32, beam: Paint) {
    m.turned(at, yaw, |m| {
        m.cube(O, 0.17, 0.2, 0.03, DARK);
        m.cube(vec3(0.0, -0.03, 0.012), 0.24, 0.035, 0.05, beam);
        m.cube(vec3(0.0, 0.2, 0.012), 0.24, 0.035, 0.05, beam);
    });
}
/// Rounded earthen hut.
fn hut(m: &mut Model, at: Vec3, r: f32, h: f32, k: &Arch) {
    m.at(at, |m| {
        m.lathe(O, &[(r * 1.08, -0.4), (r * 1.06, 0.10)], 14, k.base);
        m.lathe(vec3(0.0, 0.10, 0.0), &[(r, 0.0), (r * 0.93, h - 0.1)], 14, k.wall);
        m.lathe(vec3(0.0, h - 0.05, 0.0), &[(r * 1.24, -0.06), (r * 1.20, 0.03), (r * 0.62, r * 0.62), (r * 0.10, r * 1.02)], 14, k.roof);
        m.ball(vec3(0.0, h + r * 0.98, 0.0), Vec3::splat(r * 0.12), 7, k.beam);
        m.around(9, r * 1.10, 0.0, |m, _| {
            m.rod(vec3(0.0, h - 0.08, 0.10), vec3(0.0, h + 0.06, -0.12), 0.022, k.beam);
        });
    });
}
/// Rectangular house with a gabled roof running along z.
fn house(m: &mut Model, at: Vec3, w: f32, d: f32, h: f32, rh: f32, k: &Arch) {
    m.at(at, |m| {
        m.taper(vec3(0.0, -0.4, 0.0), (w / 2.0 + 0.05, d / 2.0 + 0.05), (w / 2.0 + 0.03, d / 2.0 + 0.03), 0.52, k.base);
        m.taper(vec3(0.0, 0.12, 0.0), (w / 2.0, d / 2.0), (w / 2.0 - 0.02, d / 2.0 - 0.02), h - 0.12, k.wall);
        for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            m.cube(vec3(x * (w / 2.0 - 0.02), 0.1, z * (d / 2.0 - 0.02)), 0.09, h - 0.08, 0.09, k.beam);
        }
        m.gable(vec3(0.0, h, 0.0), w / 2.0 - 0.02, d / 2.0 - 0.02, rh, 0.15, 0.07, k.roof, k.wall);
        m.rod(vec3(0.0, h + rh + 0.05, -d / 2.0 - 0.17), vec3(0.0, h + rh + 0.05, d / 2.0 + 0.17), 0.045, k.beam);
        // Courses across the roof give it scale.
        for i in 1..4 {
            let t = i as f32 / 4.0;
            for s in [-1.0f32, 1.0] {
                let x = s * (w / 2.0 + 0.10) * (1.0 - t);
                let y = h + rh * t + 0.055;
                m.rod(vec3(x, y, -d / 2.0 - 0.15), vec3(x, y, d / 2.0 + 0.15), 0.018, k.beam);
            }
        }
    });
}
fn pots(m: &mut Model, at: Vec3, n: usize, r: f32) {
    for i in 0..n {
        let a = i as f32 * 2.1;
        let c = at + vec3(a.cos() * r, 0.0, a.sin() * r);
        let s = 0.8 + 0.3 * ((i * 7) % 5) as f32 / 5.0;
        m.lathe(c, &[(0.05 * s, 0.0), (0.105 * s, 0.09 * s), (0.10 * s, 0.17 * s), (0.05 * s, 0.22 * s), (0.065 * s, 0.25 * s)], 9, if i % 2 == 0 { BRICK } else { p(0xc77c4e) });
    }
}
fn logs(m: &mut Model, at: Vec3, yaw: f32, len: f32) {
    m.turned(at, yaw, |m| {
        for (x, y) in [(-0.13, 0.065), (0.0, 0.065), (0.13, 0.065), (-0.065, 0.18), (0.065, 0.18)] {
            m.rod(vec3(x, y, -len / 2.0), vec3(x, y, len / 2.0), 0.064, WOOD);
            m.rod(vec3(x, y, -len / 2.0 - 0.004), vec3(x, y, len / 2.0 + 0.004), 0.048, PALEWOOD);
        }
    });
}
fn fence(m: &mut Model, a: Vec3, b: Vec3, h: f32) {
    let n = ((b - a).length() / 0.36).ceil() as usize;
    for i in 0..=n {
        m.post(a.lerp(b, i as f32 / n as f32) - vec3(0.0, 0.2, 0.0), 0.034, h + 0.24, WOOD);
    }
    for y in [0.45, 0.85] {
        m.rod(a + vec3(0.0, h * y, 0.0), b + vec3(0.0, h * y, 0.0), 0.022, PALEWOOD);
    }
}
fn brazier(m: &mut Model, at: Vec3) {
    m.around(3, 0.0, 0.3, |m, _| {
        m.rod(at + vec3(0.0, 0.0, 0.10), at + vec3(0.0, 0.34, 0.03), 0.013, DARKWOOD);
    });
    m.lathe(at + vec3(0.0, 0.30, 0.0), &[(0.05, 0.0), (0.12, 0.08)], 8, BRONZE);
    m.ball(at + vec3(0.0, 0.41, 0.0), vec3(0.075, 0.07, 0.075), 6, FIRE);
}

fn building(kind: BuildingKind, late: bool) -> Model {
    use BuildingKind::*;
    let mut m = Model::default();
    let k = arch(late);
    let b = &mut m;
    match kind {
        Palace => {
            b.lathe(vec3(0.0, -0.4, 0.0), &[(1.92, 0.0), (1.86, 0.52)], 20, k.base);
            b.lathe(vec3(0.0, 0.12, 0.0), &[(1.34, 0.0), (1.26, 0.95)], 18, k.wall);
            // Great round roof with a smoke crown.
            b.lathe(vec3(0.0, 1.0, 0.0), &[(1.62, -0.06), (1.58, 0.05), (1.05, 0.62), (0.52, 1.08)], 18, k.roof);
            b.lathe(vec3(0.0, 2.02, 0.0), &[(0.42, 0.0), (0.42, 0.26)], 12, k.wall);
            b.lathe(vec3(0.0, 2.26, 0.0), &[(0.62, -0.03), (0.60, 0.04), (0.06, 0.40)], 12, k.roof);
            b.ball(vec3(0.0, 2.70, 0.0), Vec3::splat(0.09), 8, if late { GOLD } else { k.beam });
            b.around(12, 1.50, 0.13, |m, _| {
                m.post(vec3(0.0, 0.10, 0.0), 0.052, 0.92, k.beam);
            });
            b.around(18, 1.345, 0.0, |m, _| {
                m.face(&[vec3(-0.16, 0.62, 0.0), vec3(0.16, 0.62, 0.0), vec3(0.0, 0.84, -0.02)], TEAMC);
            });
            // Porch facing the camera side.
            b.cube(vec3(0.0, -0.3, 1.62), 1.0, 0.42, 0.55, k.base);
            b.cube(vec3(0.0, -0.3, 1.92), 0.8, 0.30, 0.2, k.base);
            door(b, vec3(0.0, 0.12, 1.33), 0.46, 0.66, k.beam);
            b.gable(vec3(0.0, 0.98, 1.58), 0.42, 0.34, 0.34, 0.10, 0.06, k.roof, TEAMC);
            for s in [-1.0, 1.0] {
                b.post(vec3(s * 0.40, 0.12, 1.84), 0.05, 0.88, k.beam);
                brazier(b, vec3(s * 0.72, 0.12, 1.70));
            }
            pots(b, vec3(-1.45, 0.12, 0.95), 4, 0.13);
            logs(b, vec3(1.50, 0.12, 0.75), 0.9, 0.6);
            b.banner(vec3(1.15, 0.1, 1.45), 2.0, 0.62, k.beam);
            b.banner(vec3(-1.15, 0.1, 1.45), 2.0, 0.62, k.beam);
            if late {
                b.around(8, 1.70, 0.39, |m, _| {
                    m.cube(vec3(0.0, 0.10, 0.0), 0.18, 0.28, 0.18, BRICK);
                    m.ball(vec3(0.0, 0.44, 0.0), Vec3::splat(0.08), 7, GOLD);
                });
            }
        }
        Dwelling => {
            if late {
                house(b, vec3(-0.1, 0.0, 0.0), 1.05, 1.35, 0.74, 0.48, &k);
                house(b, vec3(0.55, 0.0, 0.18), 0.55, 0.8, 0.5, 0.26, &k);
                door(b, vec3(-0.1, 0.10, 0.67), 0.28, 0.46, k.beam);
                window(b, vec3(-0.63, 0.40, 0.15), -1.57, k.beam);
            } else {
                hut(b, vec3(-0.12, 0.0, -0.06), 0.62, 0.62, &k);
                hut(b, vec3(0.58, 0.0, 0.42), 0.30, 0.42, &k);
                door(b, vec3(-0.12, 0.08, 0.57), 0.26, 0.42, k.beam);
            }
            pots(b, vec3(0.52, 0.0, 0.82), 3, 0.09);
            b.part(part::BODY).cube(vec3(-0.1, if late { 0.57 } else { 0.55 }, if late { 0.70 } else { 0.60 }), 0.42, 0.06, 0.03, TEAMC);
        }
        Granary => {
            for (x, z) in [(-0.42, -0.42), (0.42, -0.42), (0.42, 0.42), (-0.42, 0.42)] {
                b.cube(vec3(x, -0.3, z), 0.16, 0.56, 0.16, k.base);
            }
            b.cube(vec3(0.0, 0.24, 0.0), 1.35, 0.08, 1.35, k.beam);
            b.lathe(vec3(0.0, 0.32, 0.0), &[(0.56, 0.0), (0.64, 0.30), (0.56, 0.62)], 14, k.wall);
            b.lathe(vec3(0.0, 0.92, 0.0), &[(0.80, -0.05), (0.77, 0.03), (0.40, 0.38), (0.05, 0.66)], 14, k.roof);
            b.around(12, 0.635, 0.0, |m, _| {
                m.face(&[vec3(-0.13, 0.55, 0.0), vec3(0.13, 0.55, 0.0), vec3(0.0, 0.73, -0.02)], TEAMC);
            });
            b.rod(vec3(-0.12, 0.0, 0.98), vec3(-0.12, 0.40, 0.60), 0.02, k.beam).rod(vec3(0.12, 0.0, 0.98), vec3(0.12, 0.40, 0.60), 0.02, k.beam);
            for i in 0..4 {
                let t = 0.15 + i as f32 * 0.22;
                b.rod(vec3(-0.12, 0.4 * t, 0.98 - 0.38 * t), vec3(0.12, 0.4 * t, 0.98 - 0.38 * t), 0.014, k.beam);
            }
            for (x, z) in [(0.62, 0.72), (0.80, 0.50), (0.74, 0.80)] {
                b.ball(vec3(x, 0.10, z), vec3(0.12, 0.14, 0.12), 8, p(0xd6bd84));
            }
        }
        Storehouse => {
            house(b, vec3(-0.12, 0.0, -0.22), 1.35, 0.95, 0.66, 0.42, &k);
            b.cube(vec3(-0.12, 0.08, 0.27), 0.85, 0.44, 0.04, DARK);
            for x in [-0.72, 0.48] {
                b.post(vec3(x, -0.2, 0.66), 0.045, 0.80, k.beam);
            }
            b.with(Mat4::from_translation(vec3(-0.12, 0.60, 0.48)) * Mat4::from_rotation_x(0.22), |m| {
                m.cube(O, 1.42, 0.05, 0.62, k.roof);
            });
            b.cube(vec3(-0.12, 0.56, 0.72), 0.8, 0.09, 0.03, TEAMC);
            logs(b, vec3(0.74, 0.0, 0.42), 0.1, 0.62);
            pots(b, vec3(-0.45, 0.0, 0.80), 3, 0.10);
            for i in 0..3 {
                b.taper(vec3(0.12 + 0.13 * i as f32, 0.0, 0.84), (0.055, 0.085), (0.038, 0.066), 0.06, BRONZE);
            }
        }
        Field => {
            let soil = p(0x6b4a2e);
            b.cube(vec3(0.0, -0.18, 0.0), 2.9, 0.20, 2.9, p(0x7a5636));
            for i in 0..9 {
                let x = -1.26 + i as f32 * 0.315;
                b.taper(vec3(x, 0.0, 0.0), (0.12, 1.36), (0.05, 1.32), 0.085, soil);
                b.part(part::LEAF);
                for j in 0..15 {
                    let z = -1.25 + j as f32 * 0.178 + ((i * 5 + j * 3) % 7) as f32 * 0.008;
                    let h = 0.23 + ((i * 7 + j * 11) % 5) as f32 * 0.022;
                    b.with(Mat4::from_translation(vec3(x, 0.07, z)) * Mat4::from_rotation_y((i * 3 + j) as f32), |m| {
                        for a in [0.0f32, 2.1, 4.2] {
                            let d = vec3(a.cos(), 0.0, a.sin());
                            let s = vec3(-d.z, 0.0, d.x) * 0.018;
                            let t = d * 0.075 + vec3(0.0, h, 0.0);
                            m.face(&[s, -s, t], p(0x9aa03c));
                            m.face(&[-s, s, t], p(0x8a9438));
                            m.taper(t - vec3(0.0, 0.02, 0.0), (0.017, 0.017), (0.006, 0.006), 0.085, p(0xdcb350));
                        }
                    });
                }
                b.part(part::BODY);
            }
            for (x, z) in [(-1.42, -1.42), (1.42, -1.42), (1.42, 1.42), (-1.42, 1.42)] {
                b.post(vec3(x, -0.2, z), 0.035, 0.52, WOOD);
                b.ball(vec3(x, 0.34, z), Vec3::splat(0.05), 6, TEAMC);
            }
        }
        MusterYard => {
            b.cube(vec3(0.0, -0.25, 0.0), 2.86, 0.28, 2.86, p(0xb09468));
            house(b, vec3(0.0, 0.0, -0.78), 2.5, 0.95, 0.80, 0.48, &k);
            door(b, vec3(0.0, 0.10, -0.29), 0.36, 0.52, k.beam);
            for s in [-1.0, 1.0] {
                fence(b, vec3(s * 1.34, 0.0, -0.2), vec3(s * 1.34, 0.0, 1.34), 0.42);
                fence(b, vec3(s * 1.34, 0.0, 1.34), vec3(s * 0.42, 0.0, 1.34), 0.42);
                b.banner(vec3(s * 0.42, 0.0, 1.34), 1.35, 0.44, k.beam);
                window(b, vec3(s * 0.8, 0.40, -0.295), 0.0, k.beam);
                // Straw sparring figures.
                let c = vec3(s * 0.74, 0.0, 0.62);
                b.rod(c, c + vec3(0.0, 0.62, 0.0), 0.03, WOOD);
                b.rod(c + vec3(-0.2, 0.44, 0.0), c + vec3(0.2, 0.44, 0.0), 0.026, WOOD);
                b.ball(c + vec3(0.0, 0.38, 0.0), vec3(0.10, 0.15, 0.09), 8, THATCH);
                b.ball(c + vec3(0.0, 0.64, 0.0), Vec3::splat(0.075), 8, THATCH);
            }
            b.rod(vec3(-0.3, 0.05, 1.0), vec3(-0.3, 0.42, 1.0), 0.02, WOOD).rod(vec3(0.3, 0.05, 1.0), vec3(0.3, 0.42, 1.0), 0.02, WOOD).rod(vec3(-0.34, 0.38, 1.0), vec3(0.34, 0.38, 1.0), 0.018, WOOD);
            for i in 0..5 {
                let x = -0.22 + 0.11 * i as f32;
                b.rod(vec3(x, 0.03, 1.10), vec3(x, 0.68, 0.94), 0.010, PALEWOOD);
                b.spike(vec3(x, 0.66, 0.945), vec3(x, 0.79, 0.915), 0.022, 0.002, BRONZE);
            }
        }
        BowLodge => {
            b.cube(vec3(0.0, -0.25, 0.0), 2.86, 0.27, 2.86, p(0x9d9a5c));
            house(b, vec3(-0.75, 0.0, 0.0), 1.05, 2.3, 0.82, 0.50, &k);
            b.turned(vec3(-0.22, 0.10, 0.45), 1.57, |m| door(m, O, 0.32, 0.50, k.beam));
            for (i, z) in [-0.9f32, 0.0, 0.9].into_iter().enumerate() {
                let c = vec3(1.05, 0.0, z);
                b.rod(c + vec3(0.14, 0.0, -0.2), c + vec3(-0.02, 0.72, 0.0), 0.022, WOOD).rod(c + vec3(0.14, 0.0, 0.2), c + vec3(-0.02, 0.72, 0.0), 0.022, WOOD);
                b.with(Mat4::from_translation(c + vec3(0.0, 0.44, 0.0)) * Mat4::from_rotation_z(1.35), |m| {
                    m.lathe(O, &[(0.25, 0.0), (0.25, 0.07)], 14, THATCH);
                    m.lathe(vec3(0.0, 0.07, 0.0), &[(0.19, 0.0), (0.19, 0.006)], 14, TEAMC);
                    m.lathe(vec3(0.0, 0.077, 0.0), &[(0.12, 0.0), (0.12, 0.006)], 14, LINEN);
                    m.lathe(vec3(0.0, 0.084, 0.0), &[(0.05, 0.0), (0.05, 0.006)], 10, TEAMC);
                });
                b.rod(c + vec3(-0.06, 0.46, 0.03 * i as f32), c + vec3(-0.36, 0.52, 0.05 * i as f32), 0.008, PALEWOOD);
            }
            fence(b, vec3(-0.1, 0.0, 1.34), vec3(1.34, 0.0, 1.34), 0.36);
            fence(b, vec3(-0.1, 0.0, -1.34), vec3(1.34, 0.0, -1.34), 0.36);
            b.banner(vec3(-0.05, 0.0, 1.30), 1.4, 0.46, k.beam);
        }
        Stables => {
            b.cube(vec3(0.0, -0.25, 0.0), 2.86, 0.27, 2.86, p(0xb39a62));
            house(b, vec3(-0.35, 0.0, -0.85), 2.0, 0.85, 0.78, 0.46, &k);
            for i in 0..3 {
                b.cube(vec3(-0.95 + 0.6 * i as f32, 0.05, -0.41), 0.40, 0.56, 0.04, DARK);
                b.cube(vec3(-0.95 + 0.6 * i as f32, 0.05, -0.38), 0.44, 0.27, 0.04, k.beam);
            }
            fence(b, vec3(-1.34, 0.0, -0.35), vec3(-1.34, 0.0, 1.34), 0.46);
            fence(b, vec3(-1.34, 0.0, 1.34), vec3(1.34, 0.0, 1.34), 0.46);
            fence(b, vec3(1.34, 0.0, 1.34), vec3(1.34, 0.0, -1.2), 0.46);
            b.cube(vec3(0.75, 0.02, 0.05), 0.80, 0.18, 0.28, WOOD).cube(vec3(0.75, 0.17, 0.05), 0.70, 0.04, 0.19, p(0x4b86a0));
            for (x, z) in [(-0.8, 0.85), (-0.52, 0.98), (-0.62, 0.70)] {
                b.ball(vec3(x, 0.12, z), vec3(0.20, 0.16, 0.18), 8, THATCH);
            }
            b.banner(vec3(1.0, 0.0, -0.95), 1.45, 0.48, k.beam);
        }
        Smithy => {
            b.cube(vec3(0.0, -0.25, 0.0), 2.7, 0.27, 2.7, p(0x8d7a64));
            house(b, vec3(-0.45, 0.0, -0.35), 1.6, 1.5, 0.86, 0.50, &k);
            b.taper(vec3(0.72, -0.2, -0.55), (0.40, 0.40), (0.24, 0.24), 1.15, BRICK);
            b.taper(vec3(0.72, 0.95, -0.55), (0.24, 0.24), (0.17, 0.17), 0.85, BRICK);
            b.cube(vec3(0.72, 1.80, -0.55), 0.42, 0.08, 0.42, STONE);
            b.cube(vec3(0.72, 0.06, -0.12), 0.34, 0.32, 0.10, DARK);
            b.ball(vec3(0.72, 0.15, -0.09), vec3(0.14, 0.10, 0.06), 7, FIRE);
            door(b, vec3(-0.45, 0.10, 0.41), 0.50, 0.55, k.beam);
            b.lathe(vec3(0.45, 0.0, 0.62), &[(0.14, 0.0), (0.12, 0.26)], 8, WOOD);
            b.cube(vec3(0.45, 0.26, 0.62), 0.36, 0.08, 0.15, STEEL);
            b.spike(vec3(0.62, 0.30, 0.62), vec3(0.80, 0.32, 0.62), 0.05, 0.01, STEEL);
            pots(b, vec3(1.0, 0.0, 0.55), 2, 0.12);
            for i in 0..4 {
                b.rod(vec3(-1.05 + 0.13 * i as f32, 0.0, 0.92), vec3(-1.05 + 0.13 * i as f32, 0.55, 0.78), 0.012, PALEWOOD);
                b.taper(vec3(-1.05 + 0.13 * i as f32, 0.52, 0.78), (0.012, 0.03), (0.002, 0.004), 0.16, STEEL);
            }
            b.cube(vec3(-0.45, 0.72, 0.42), 0.7, 0.10, 0.03, TEAMC);
        }
        Exchange => {
            b.cube(vec3(0.0, -0.25, 0.0), 2.8, 0.29, 2.8, k.base);
            for (i, (x, z)) in [(-0.78f32, -0.62f32), (0.78, -0.62), (-0.78, 0.70), (0.78, 0.70)].into_iter().enumerate() {
                let c = vec3(x, 0.04, z);
                for (a, d) in [(-0.44, -0.32), (0.44, -0.32), (0.44, 0.32), (-0.44, 0.32)] {
                    b.post(c + vec3(a, 0.0, d), 0.026, 0.66, k.beam);
                }
                let cloth = [TEAMC, LINEN, LINEN, TEAMC][i];
                b.taper(c + vec3(0.0, 0.62, 0.0), (0.56, 0.44), (0.10, 0.06), 0.26, cloth);
                b.cube(c + vec3(0.0, 0.0, 0.05), 0.78, 0.24, 0.42, WOOD);
                match i {
                    0 => pots(b, c + vec3(0.0, 0.24, 0.05), 4, 0.16),
                    1 => { b.around(7, 0.13, 0.0, |m, _| { m.at(c, |m| { m.ball(vec3(0.0, 0.28, 0.05), Vec3::splat(0.05), 6, p(0xc4472c)); }); }); }
                    2 => { for j in 0..4 { b.taper(c + vec3(-0.24 + 0.16 * j as f32, 0.24, 0.05), (0.06, 0.09), (0.04, 0.07), 0.07, BRONZE); } }
                    _ => { for j in 0..3 { b.rod(c + vec3(-0.2 + 0.2 * j as f32, 0.29, -0.1), c + vec3(-0.2 + 0.2 * j as f32, 0.29, 0.2), 0.055, [TEAMC, p(0xd8a648), p(0x4f9a8a)][j]); } }
                }
            }
            b.lathe(vec3(0.0, 0.04, 0.04), &[(0.22, 0.0), (0.18, 0.12), (0.06, 0.18), (0.05, 0.95)], 10, k.base);
            b.banner(vec3(0.0, 0.9, 0.04), 1.05, 0.5, k.beam);
        }
        SiegeYard => {
            b.cube(vec3(0.0, -0.25, 0.0), 2.86, 0.27, 2.86, p(0xa18a64));
            house(b, vec3(-0.55, 0.0, -0.45), 1.6, 1.8, 1.0, 0.56, &k);
            b.cube(vec3(-0.55, 0.05, 0.46), 0.95, 0.74, 0.04, DARK);
            // Timber crane.
            b.rod(vec3(0.85, 0.0, -0.6), vec3(0.85, 1.85, -0.6), 0.055, k.beam);
            b.rod(vec3(0.45, 1.45, -0.75), vec3(1.2, 1.95, 0.35), 0.045, k.beam);
            b.rod(vec3(1.2, 1.95, 0.35), vec3(1.2, 0.75, 0.35), 0.010, LINEN);
            b.cube(vec3(1.2, 0.55, 0.35), 0.28, 0.2, 0.28, STONE);
            wheel(b, vec3(0.32, 0.22, 0.92), 0.22);
            wheel(b, vec3(0.44, 0.22, 0.98), 0.22);
            logs(b, vec3(0.95, 0.0, 0.95), 1.4, 0.8);
            for (x, z) in [(-0.9, 0.95), (-0.65, 1.05), (-0.78, 0.82)] {
                b.ball(vec3(x, 0.10, z), Vec3::splat(0.12), 7, STONE);
            }
            b.cube(vec3(-0.55, 0.84, 0.48), 1.0, 0.11, 0.03, TEAMC);
        }
        Watchtower => {
            b.taper(vec3(0.0, -0.4, 0.0), (0.82, 0.82), (0.64, 0.64), 0.85, k.base);
            b.taper(vec3(0.0, 0.45, 0.0), (0.60, 0.60), (0.48, 0.48), 1.55, k.wall);
            band(b, vec3(0.0, 1.55, 0.0), 0.515, 0.515, 0.24, TEAMC);
            b.cube(vec3(0.0, 2.0, 0.0), 1.34, 0.10, 1.34, k.beam);
            for i in 0..4 {
                b.with(Mat4::from_rotation_y(i as f32 * FRAC_PI_2), |m| {
                    m.cube(vec3(0.0, 2.10, 0.62), 1.3, 0.26, 0.06, k.beam);
                    m.post(vec3(0.58, 2.1, 0.58), 0.045, 0.72, k.beam);
                    m.rod(vec3(0.0, 1.55, 0.50), vec3(0.0, 2.0, 0.64), 0.035, k.beam);
                });
            }
            b.taper(vec3(0.0, 2.78, 0.0), (0.82, 0.82), (0.05, 0.05), 0.52, k.roof);
            door(b, vec3(0.0, 0.05, 0.66), 0.26, 0.44, k.beam);
            b.banner(vec3(0.0, 3.2, 0.0), 0.62, 0.40, k.beam);
        }
        Palisade => {
            for (i, (x, z)) in [(-0.33f32, -0.02f32), (-0.11, 0.03), (0.11, -0.03), (0.33, 0.02), (-0.02, -0.33), (0.03, 0.33), (-0.03, 0.14), (0.02, -0.15)].into_iter().enumerate() {
                let h = 0.92 + (i * 5 % 4) as f32 * 0.045;
                b.lathe(vec3(x, -0.35, z), &[(0.115, 0.0), (0.105, h + 0.2), (0.012, h + 0.42)], 7, if i % 2 == 0 { WOOD } else { p(0x8c6540) });
            }
            b.cube(vec3(0.0, 0.52, 0.0), 0.96, 0.06, 0.29, DARKWOOD).cube(vec3(0.0, 0.46, 0.0), 0.29, 0.06, 0.96, DARKWOOD);
        }
        Gate => {
            for (x, z) in [(-0.40, -0.40), (0.40, -0.40), (0.40, 0.40), (-0.40, 0.40)] {
                b.post(vec3(x, -0.3, z), 0.085, 1.65, WOOD);
                b.ball(vec3(x, 1.38, z), Vec3::splat(0.10), 7, TEAMC);
            }
            b.cube(vec3(0.0, 1.10, 0.0), 1.02, 0.14, 1.02, DARKWOOD);
            b.gable(vec3(0.0, 1.22, 0.0), 0.44, 0.44, 0.26, 0.10, 0.05, k.roof, TEAMC);
        }
        Monument => {
            for (i, (r, h)) in [(1.92f32, 0.35f32), (1.55, 0.42), (1.18, 0.46)].into_iter().enumerate() {
                let y = [0.0, 0.35, 0.77][i];
                b.taper(vec3(0.0, if i == 0 { -0.4 } else { y }, 0.0), (r, r), (r - 0.10, r - 0.10), h + if i == 0 { 0.4 } else { 0.0 }, if i % 2 == 0 { BRICK } else { PLASTER });
                band(b, vec3(0.0, y + 0.06, 0.0), r - 0.02, r - 0.02, 0.22, if i % 2 == 0 { GOLD } else { TEAMC });
            }
            for i in 0..9 {
                b.cube(vec3(0.0, -0.2 + 0.0, 1.98 - i as f32 * 0.115), 0.62, 0.34 + 0.137 * i as f32, 0.13, STONE);
            }
            b.around(8, 0.78, 0.39, |m, _| {
                m.lathe(vec3(0.0, 1.23, 0.0), &[(0.12, 0.0), (0.085, 0.06), (0.075, 1.0), (0.12, 1.08)], 9, PLASTER);
            });
            b.lathe(vec3(0.0, 2.31, 0.0), &[(0.98, 0.0), (0.98, 0.16)], 20, BRICK);
            b.lathe(vec3(0.0, 1.23, 0.0), &[(0.26, 0.0), (0.22, 0.45)], 10, STONE);
            b.ball(vec3(0.0, 1.84, 0.0), vec3(0.18, 0.2, 0.18), 9, FIRE);
            // The clay crown itself.
            b.lathe(vec3(0.0, 2.47, 0.0), &[(0.74, 0.0), (0.80, 0.34)], 20, GOLD);
            b.around(10, 0.79, 0.0, |m, i| {
                m.taper(vec3(0.0, 2.78, 0.0), (0.17, 0.035), (0.02, 0.02), if i % 2 == 0 { 0.66 } else { 0.42 }, GOLD);
                m.ball(vec3(0.0, 2.64, 0.03), Vec3::splat(0.075), 7, TEAMC);
            });
            for (x, z) in [(-1.6, -1.6), (1.6, -1.6), (1.6, 1.6), (-1.6, 1.6)] {
                b.at(vec3(x, 0.32, z), |m| brazier(m, O));
            }
        }
    }
    m
}

fn scaffold(s: u8) -> Model {
    let mut m = Model::default();
    let h = s as f32 / 2.0 - 0.06;
    let top = 0.5 + s as f32 * 0.28;
    let n = s as usize + 1;
    for i in 0..4 {
        m.with(Mat4::from_rotation_y(i as f32 * FRAC_PI_2), |m| {
            for j in 0..n {
                let x = -h + 2.0 * h * j as f32 / n as f32;
                m.post(vec3(x, -0.2, h), 0.028, top + 0.3, PALEWOOD);
            }
            for y in [0.45, 0.9] {
                m.rod(vec3(-h, top * y, h), vec3(h, top * y, h), 0.02, WOOD);
            }
            m.rod(vec3(-h, 0.0, h), vec3(-h + 2.0 * h / n as f32, top * 0.9, h), 0.016, WOOD);
        });
    }
    m.cube(vec3(0.0, -0.18, 0.0), h * 2.0, 0.20, h * 2.0, p(0x8a6a48));
    m
}
fn rubble(s: u8) -> Model {
    let mut m = Model::default();
    let h = s as f32 / 2.0;
    for i in 0..(s as u32 * s as u32 * 4) {
        let r = |k: u32| cc_sim::Rng((i as u64) << 8 | k as u64).unit() * 2.0 - 1.0;
        let c = vec3(r(1) * h * 0.85, 0.0, r(2) * h * 0.85);
        let z = 0.10 + 0.10 * (r(3) + 1.0);
        let paint = [BRICK, MUD, STONE, DARKWOOD, p(0x3a2c22)][i as usize % 5];
        m.with(Mat4::from_translation(c) * Mat4::from_rotation_y(r(4) * 3.0) * Mat4::from_rotation_z(r(5) * 0.4), |m| {
            m.taper(vec3(0.0, -0.05, 0.0), (z, z * 0.7), (z * 0.7, z * 0.5), z * 0.9, paint);
        });
        if i % 5 == 0 {
            m.rod(c + vec3(-0.3, 0.05, 0.0), c + vec3(0.25, 0.22, r(6) * 0.3), 0.035, DARKWOOD);
        }
    }
    m
}

// ---- nature ------------------------------------------------------------------------

fn leaf(c: u32) -> Paint {
    Paint(c, LEAF)
}
fn tree(i: u8) -> Model {
    let mut m = Model::default();
    let bark = p([0x5f4632, 0x533f2f, 0x716151, 0x5a422e, 0x5f4632][i as usize]);
    let s = i as u32 * 17 + 3;
    match i {
        0 | 3 => {
            m.spike(vec3(0.0, -0.2, 0.0), vec3(0.03, 0.95, 0.0), 0.085, 0.05, bark);
            m.spike(vec3(0.0, 0.5, 0.0), vec3(0.24, 0.95, 0.10), 0.04, 0.02, bark);
            m.part(part::LEAF);
            for (j, (x, y, z, r)) in [(0.0f32, 1.18f32, 0.0f32, 0.42f32), (0.26, 1.02, 0.12, 0.30), (-0.24, 1.00, 0.08, 0.31), (0.05, 1.02, -0.26, 0.30), (-0.04, 1.42, 0.03, 0.27)].into_iter().enumerate() {
                m.blob(vec3(x, y, z), vec3(r, r * 0.82, r), 8, s + j as u32, 0.13, leaf([0x566e36, 0x5f773a, 0x4e6631, 0x597138, 0x677e40][j]));
            }
        }
        1 => {
            m.spike(vec3(0.0, -0.2, 0.0), vec3(0.0, 1.0, 0.0), 0.075, 0.03, bark);
            m.part(part::LEAF);
            for (j, (y, r)) in [(0.42f32, 0.42f32), (0.72, 0.35), (1.02, 0.27), (1.32, 0.18)].into_iter().enumerate() {
                m.lathe(vec3(0.0, y, 0.0), &[(r, 0.0), (r * 0.55, 0.20), (0.03, 0.46)], 9, leaf([0x3c5836, 0x415f3a, 0x48673e, 0x507044][j]));
            }
        }
        2 => {
            // Slim silver tree.
            m.spike(vec3(0.0, -0.2, 0.0), vec3(-0.02, 1.35, 0.02), 0.05, 0.02, p(0xbdb6a7));
            for y in [0.25, 0.5, 0.8] {
                m.cube(vec3(-0.005, y, 0.035), 0.05, 0.018, 0.03, DARK);
            }
            m.part(part::LEAF);
            for (j, (x, y, z, r)) in [(0.0f32, 1.05f32, 0.0f32, 0.26f32), (0.05, 1.36, 0.02, 0.23), (-0.05, 1.62, 0.0, 0.16), (0.12, 0.86, -0.08, 0.17)].into_iter().enumerate() {
                m.blob(vec3(x, y, z), vec3(r, r * 1.05, r), 7, s + j as u32, 0.15, leaf([0x7f8b45, 0x89954b, 0x929c51, 0x798641][j]));
            }
        }
        _ => {
            m.spike(vec3(0.0, -0.2, 0.0), vec3(-0.05, 0.62, 0.02), 0.11, 0.07, bark);
            for a in 0..3 {
                let t = a as f32 * 2.1;
                m.spike(vec3(-0.05, 0.55, 0.02), vec3(t.cos() * 0.34, 0.92, t.sin() * 0.34), 0.05, 0.022, bark);
            }
            m.part(part::LEAF);
            for a in 0..5 {
                let t = a as f32 * 1.257;
                m.blob(vec3(t.cos() * 0.34, 1.02, t.sin() * 0.34), vec3(0.31, 0.21, 0.31), 7, s + a, 0.14, leaf(if a % 2 == 0 { 0x4a6331 } else { 0x536e36 }));
            }
            m.blob(vec3(0.0, 1.20, 0.0), vec3(0.36, 0.22, 0.36), 8, s + 9, 0.12, leaf(0x5c783b));
        }
    }
    m
}
fn berry(i: u8) -> Model {
    let mut m = Model::default();
    m.part(part::LEAF);
    for j in 0..4u32 {
        let a = j as f32 * 1.7 + i as f32;
        let c = vec3(a.cos() * 0.17, 0.22 + 0.03 * j as f32, a.sin() * 0.17);
        m.blob(c, vec3(0.25, 0.22, 0.25), 7, j + 40 + i as u32 * 9, 0.16, leaf(0x4d7433));
        for q in 0..7 {
            let (t, u) = (q as f32 * 0.9 + a, 0.35 + (q % 3) as f32 * 0.3);
            m.ball(c + vec3(t.cos() * 0.235 * u.cos(), 0.21 * u.sin(), t.sin() * 0.235 * u.cos()), Vec3::splat(0.034), 5, p(0xb0263a));
        }
    }
    m
}
fn clay(i: u8) -> Model {
    let mut m = Model::default();
    m.blob(vec3(0.0, 0.02, 0.0), vec3(0.50, 0.17, 0.48), 9, 60 + i as u32, 0.12, p(0xb5663c));
    m.blob(vec3(0.17, 0.12, 0.10), vec3(0.24, 0.15, 0.22), 7, 70 + i as u32, 0.14, p(0xc97a49));
    m.blob(vec3(-0.18, 0.10, -0.12), vec3(0.22, 0.15, 0.24), 7, 80 + i as u32, 0.14, p(0xa6572f));
    m.cube(vec3(-0.12, 0.16, 0.20), 0.16, 0.10, 0.11, p(0xd58b58));
    m
}
fn vein(i: u8) -> Model {
    let mut m = Model::default();
    let k = 90 + i as u32 * 7;
    m.blob(vec3(0.0, 0.10, 0.0), vec3(0.44, 0.32, 0.42), 8, k, 0.16, p(0x6d675f));
    m.blob(vec3(0.20, 0.10, 0.20), vec3(0.24, 0.24, 0.22), 7, k + 1, 0.18, p(0x7d766c));
    m.blob(vec3(-0.22, 0.12, 0.08), vec3(0.22, 0.30, 0.22), 7, k + 2, 0.18, p(0x5e5953));
    for j in 0..7 {
        let a = j as f32 * 0.93 + i as f32;
        m.spike(vec3(a.cos() * 0.24, 0.24, a.sin() * 0.24), vec3(a.cos() * 0.38, 0.44 + 0.03 * (j % 3) as f32, a.sin() * 0.38), 0.055, 0.012, Paint(0x3fa389, METAL));
        m.ball(vec3(a.cos() * 0.16, 0.38, a.sin() * 0.16), vec3(0.06, 0.04, 0.06), 5, BRONZE);
    }
    m
}
fn carcass() -> Model {
    let mut m = Model::default();
    m.ball(vec3(0.0, 0.13, 0.0), vec3(0.17, 0.14, 0.36), 9, p(0x8a6a4a));
    m.spike(vec3(0.0, 0.14, 0.30), vec3(0.10, 0.09, 0.52), 0.08, 0.045, p(0x8a6a4a));
    for z in [-0.22, 0.2] {
        m.spike(vec3(0.05, 0.12, z), vec3(0.36, 0.05, z + 0.05), 0.04, 0.022, p(0x7a5c40));
    }
    for j in 0..4 {
        m.rod(vec3(0.0, 0.26, -0.12 + 0.08 * j as f32), vec3(0.15, 0.12, -0.12 + 0.08 * j as f32), 0.012, p(0xe6d8c0));
    }
    m
}
fn stump() -> Model {
    let mut m = Model::default();
    m.lathe(vec3(0.0, -0.1, 0.0), &[(0.115, 0.0), (0.085, 0.22)], 8, p(0x6b4c33));
    m.lathe(vec3(0.0, 0.12, 0.0), &[(0.07, 0.0), (0.07, 0.006)], 8, PALEWOOD);
    m
}
fn shot(s: ShotKind) -> Model {
    let mut m = Model::default();
    match s {
        ShotKind::Arrow | ShotKind::Javelin => {
            let k = if s == ShotKind::Arrow { 1.0 } else { 1.7 };
            m.rod(vec3(0.0, 0.0, -0.22 * k), vec3(0.0, 0.0, 0.2 * k), 0.011 * k, PALEWOOD);
            m.spike(vec3(0.0, 0.0, 0.2 * k), vec3(0.0, 0.0, 0.29 * k), 0.026, 0.002, STEEL);
            if s == ShotKind::Arrow {
                m.cube(vec3(0.0, -0.03, -0.19), 0.006, 0.06, 0.08, LINEN).cube(vec3(0.0, -0.003, -0.19), 0.06, 0.006, 0.08, LINEN);
            }
        }
        ShotKind::Pebble => { m.ball(O, Vec3::splat(0.05), 6, STONE); }
        ShotKind::Boulder => { m.blob(O, Vec3::splat(0.15), 7, 5, 0.12, STONE); }
    }
    m
}
fn decor(i: u8) -> Model {
    let mut m = Model::default();
    m.max_dist = 34.0;
    let blade = |m: &mut Model, a: f32, r: f32, h: f32, w: f32, c: Paint| {
        let (s, k) = a.sin_cos();
        let b = vec3(k * r, 0.0, s * r);
        let side = vec3(-s, 0.0, k) * w;
        let t = b * 2.2 + vec3(0.0, h, 0.0);
        m.face(&[b + side, b - side, t], c);
        m.face(&[b - side, b + side, t], c);
    };
    match i {
        0 | 1 => {
            m.part(part::LEAF);
            for j in 0..9 {
                blade(&mut m, j as f32 * 0.7, 0.03 + 0.012 * (j % 4) as f32, 0.13 + 0.025 * (j % 3) as f32 + 0.05 * i as f32, 0.014, leaf(if i == 0 { 0x7f8f3a } else { 0xa9a052 }));
            }
        }
        2 => {
            m.part(part::LEAF);
            for j in 0..5 {
                let a = j as f32 * 1.26;
                let c = vec3(a.cos() * 0.09, 0.10 + 0.02 * (j % 3) as f32, a.sin() * 0.09);
                m.rod(vec3(c.x, 0.0, c.z), c, 0.006, p(0x6d8a3a));
                m.ball(c, vec3(0.026, 0.018, 0.026), 5, p([0xe8d9a8, 0xd4643a, 0xe0b040][j % 3]));
            }
        }
        3 => {
            for j in 0..3 {
                let a = j as f32 * 2.3;
                m.blob(vec3(a.cos() * 0.09, 0.015, a.sin() * 0.09), vec3(0.06, 0.04, 0.05), 6, 11 + j, 0.2, p(0x8f887c));
            }
        }
        4 => {
            // Reeds.
            m.part(part::LEAF);
            for j in 0..8 {
                let a = j as f32 * 0.79;
                let (r, h) = (0.05 + 0.02 * (j % 3) as f32, 0.42 + 0.05 * (j % 4) as f32);
                blade(&mut m, a, r, h, 0.014, leaf(0x7d8a3c));
                if j % 2 == 0 {
                    m.rod(vec3(a.cos() * r * 1.8, h * 0.80, a.sin() * r * 1.8), vec3(a.cos() * r * 1.95, h * 1.02, a.sin() * r * 1.95), 0.017, p(0x6b4326));
                }
            }
        }
        _ => {
            m.part(part::LEAF);
            m.blob(vec3(0.0, 0.10, 0.0), vec3(0.17, 0.13, 0.17), 7, 23, 0.2, leaf(0x66803a));
        }
    }
    m
}
fn load(i: u8) -> Model {
    let mut m = Model::default();
    m.max_dist = 60.0;
    let c = vec3(0.0, 0.52, -0.18);
    match i {
        0 => {
            m.lathe(c - vec3(0.0, 0.08, 0.0), &[(0.09, 0.0), (0.12, 0.17)], 8, THATCH);
            m.ball(c + vec3(0.0, 0.09, 0.0), vec3(0.10, 0.05, 0.10), 7, p(0xc4472c));
        }
        1 => { for (x, y) in [(-0.05, 0.0), (0.05, 0.0), (0.0, 0.08)] { m.rod(c + vec3(-0.22, y, x * 1.2), c + vec3(0.22, y, x * 1.2), 0.045, WOOD); } }
        2 => { m.cube(c - vec3(0.0, 0.05, 0.0), 0.20, 0.14, 0.13, p(0xc97a49)); }
        _ => { m.blob(c, vec3(0.10, 0.09, 0.09), 6, 3, 0.15, p(0x5e5953)); m.ball(c + vec3(0.03, 0.07, -0.02), Vec3::splat(0.035), 5, Paint(0x3fa389, METAL)); }
    }
    m
}

// ---- interface props ---------------------------------------------------------------

fn axe(m: &mut Model, c: Paint) {
    m.rod(vec3(-0.25, 0.0, 0.0), vec3(0.22, 0.9, 0.0), 0.04, WOOD);
    m.with(Mat4::from_translation(vec3(0.16, 0.76, 0.0)) * Mat4::from_rotation_z(-0.5), |m| {
        m.with(Mat4::from_rotation_z(-FRAC_PI_2), |m| {
            m.taper(vec3(0.0, 0.0, 0.0), (0.09, 0.035), (0.22, 0.006), 0.30, c);
        });
    });
}
fn sword(m: &mut Model, lean: f32, c: Paint) {
    m.with(Mat4::from_rotation_z(lean), |m| {
        m.rod(vec3(0.0, 0.0, 0.0), vec3(0.0, 0.22, 0.0), 0.035, LEATHER);
        m.ball(vec3(0.0, 0.0, 0.0), Vec3::splat(0.055), 7, GOLD);
        m.cube(vec3(0.0, 0.21, 0.0), 0.28, 0.05, 0.07, GOLD);
        m.taper(vec3(0.0, 0.26, 0.0), (0.055, 0.018), (0.065, 0.014), 0.55, c);
        m.taper(vec3(0.0, 0.81, 0.0), (0.065, 0.014), (0.004, 0.004), 0.18, c);
    });
}
/// Cuirass.
fn plate(m: &mut Model, c: Paint) {
    m.taper(vec3(0.0, 0.06, 0.0), (0.25, 0.14), (0.22, 0.12), 0.10, c);
    m.taper(vec3(0.0, 0.16, 0.0), (0.20, 0.11), (0.30, 0.16), 0.34, c);
    m.taper(vec3(0.0, 0.50, 0.0), (0.30, 0.16), (0.15, 0.10), 0.16, c);
    m.cube(vec3(0.0, 0.135, 0.0), 0.44, 0.05, 0.26, DARKWOOD);
    for s in [-1.0f32, 1.0] {
        m.ball(vec3(s * 0.33, 0.52, 0.0), vec3(0.12, 0.10, 0.14), 8, c);
        m.ball(vec3(s * 0.12, 0.40, 0.13), vec3(0.11, 0.09, 0.06), 8, c);
    }
}
fn jar(m: &mut Model, c: Paint) {
    m.lathe(O, &[(0.13, 0.0), (0.28, 0.24), (0.27, 0.46), (0.13, 0.62), (0.17, 0.72)], 14, c);
    m.around(12, 0.283, 0.0, |m, _| {
        m.face(&[vec3(-0.07, 0.28, 0.0), vec3(0.07, 0.28, 0.0), vec3(0.0, 0.42, 0.0)], DARK);
    });
}
fn sheaf(m: &mut Model) {
    for i in 0..9 {
        let a = i as f32 * 0.70;
        let (x, z) = (a.cos() * 0.10, a.sin() * 0.10);
        m.rod(vec3(x * 0.8, 0.0, z * 0.8), vec3(x * 2.3, 0.62, z * 2.3), 0.016, p(0xc8a04a));
        m.taper(vec3(x * 2.3, 0.58, z * 2.3), (0.045, 0.045), (0.012, 0.012), 0.26, p(0xe6bb55));
    }
    m.lathe(vec3(0.0, 0.24, 0.0), &[(0.135, 0.0), (0.135, 0.08)], 9, BRICK);
}
fn prop(q: Prop) -> Model {
    let mut m = Model::default();
    let b = &mut m;
    match q {
        Prop::Food => sheaf(b),
        Prop::Timber => logs(b, vec3(0.0, 0.0, 0.0), 0.7, 0.62),
        Prop::Clay => jar(b, p(0xc96f3f)),
        Prop::Metal => {
            for (x, y, z) in [(-0.15, 0.0, 0.0), (0.15, 0.0, 0.0), (0.0, 0.13, 0.0)] {
                b.taper(vec3(x, y, z), (0.135, 0.24), (0.095, 0.19), 0.125, BRONZE);
            }
        }
        Prop::People => {
            body(b, &FOLK, 0.0, false);
            head(b, SKIN, 0.0, Some(HAIR));
            arm(b, false, &FOLK, 0.0, |_, _| {});
            arm(b, true, &FOLK, 0.0, |_, _| {});
        }
        Prop::Hammer => {
            b.with(Mat4::from_rotation_z(0.6), |m| {
                m.rod(O, vec3(0.0, 0.85, 0.0), 0.045, WOOD);
                m.cube(vec3(0.0, 0.72, 0.0), 0.46, 0.20, 0.20, STEEL);
            });
        }
        Prop::Flag => { b.banner(vec3(-0.3, 0.0, 0.0), 1.0, 0.65, WOOD); }
        Prop::Swords => {
            b.at(vec3(-0.32, 0.0, 0.03), |m| sword(m, -0.7, BRONZE));
            b.at(vec3(0.32, 0.0, -0.03), |m| sword(m, 0.7, STEEL));
        }
        Prop::Stop => {
            b.with(Mat4::from_rotation_x(1.2), |m| {
                m.lathe(O, &[(0.42, 0.0), (0.42, 0.10)], 8, p(0xb03a24));
                m.cube(vec3(0.0, 0.10, 0.0), 0.55, 0.03, 0.14, LINEN);
            });
        }
        Prop::Bin => {
            b.lathe(O, &[(0.20, 0.0), (0.30, 0.55)], 10, p(0x6a5a4c));
            for s in [-1.0f32, 1.0] {
                b.with(Mat4::from_translation(vec3(0.0, 0.62, 0.0)) * Mat4::from_rotation_z(s * 0.785), |m| { m.cube(vec3(0.0, -0.28, 0.2), 0.10, 0.62, 0.06, p(0xc4472c)); });
            }
        }
        Prop::Era(e) => match e {
            0 => {
                b.around(6, 0.26, 0.0, |m, _| { m.blob(vec3(0.0, 0.05, 0.0), vec3(0.12, 0.09, 0.10), 6, 4, 0.1, STONE); });
                b.rod(vec3(-0.2, 0.05, -0.1), vec3(0.2, 0.14, 0.1), 0.05, WOOD).rod(vec3(-0.2, 0.05, 0.12), vec3(0.2, 0.14, -0.1), 0.05, WOOD);
                b.ball(vec3(0.0, 0.26, 0.0), vec3(0.15, 0.2, 0.15), 8, FIRE);
                b.taper(vec3(0.0, 0.36, 0.0), (0.09, 0.09), (0.005, 0.005), 0.34, FIRE);
            }
            1 => jar(b, p(0xd0743f)),
            2 => {
                plate(b, BRONZE);
                b.at(vec3(0.42, 0.0, 0.18), |m| sword(m, -0.25, BRONZE));
            }
            _ => {
                b.lathe(vec3(0.0, 0.1, 0.0), &[(0.32, 0.0), (0.35, 0.18)], 16, GOLD);
                b.around(8, 0.345, 0.0, |m, _| {
                    m.taper(vec3(0.0, 0.26, 0.0), (0.10, 0.02), (0.01, 0.01), 0.30, GOLD);
                    m.ball(vec3(0.0, 0.19, 0.02), Vec3::splat(0.045), 6, p(0xb03a24));
                });
            }
        },
        Prop::Tech(t) => match t {
            Tech::Irrigation => {
                jar(b, p(0x4b86a0));
                for i in 0..4 { b.ball(vec3(0.30 + 0.06 * i as f32, 0.62 - 0.16 * i as f32, 0.1), vec3(0.04, 0.06, 0.04), 6, p(0x6fb2cc)); }
            }
            Tech::SeedStores => {
                b.lathe(O, &[(0.26, 0.0), (0.32, 0.2), (0.24, 0.45), (0.11, 0.55), (0.17, 0.66)], 10, p(0xcdb27a));
                b.lathe(vec3(0.0, 0.51, 0.0), &[(0.13, 0.0), (0.13, 0.05)], 10, BRICK);
            }
            Tech::SharpAxes => axe(b, STEEL),
            Tech::KilnWorks => {
                b.lathe(O, &[(0.38, 0.0), (0.36, 0.3), (0.16, 0.6), (0.14, 0.78)], 14, BRICK);
                b.ball(vec3(0.0, 0.14, 0.33), vec3(0.13, 0.13, 0.08), 7, FIRE);
            }
            Tech::DeepShafts => {
                b.rod(vec3(-0.28, 0.0, 0.0), vec3(0.18, 0.82, 0.0), 0.04, WOOD);
                b.spike(vec3(0.18, 0.80, 0.0), vec3(-0.26, 0.82, 0.0), 0.06, 0.005, STEEL).spike(vec3(0.14, 0.80, 0.0), vec3(0.48, 0.46, 0.0), 0.06, 0.005, STEEL);
            }
            Tech::OxCarts => {
                b.taper(vec3(0.0, 0.22, 0.0), (0.30, 0.20), (0.38, 0.26), 0.24, WOOD);
                wheel(b, vec3(0.30, 0.18, 0.0), 0.20);
                wheel(b, vec3(-0.30, 0.18, 0.0), 0.20);
                b.rod(vec3(0.0, 0.26, 0.15), vec3(0.0, 0.40, 0.62), 0.03, PALEWOOD);
                b.ball(vec3(0.0, 0.46, 0.0), vec3(0.28, 0.13, 0.18), 8, THATCH);
            }
            Tech::ForgedBlades => sword(b, -0.45, BRONZE),
            Tech::TinBronze => {
                b.at(vec3(-0.1, 0.0, 0.0), |m| sword(m, -0.45, STEEL));
                b.at(vec3(0.25, 0.0, -0.06), |m| sword(m, 0.35, STEEL));
            }
            Tech::HideArmour => plate(b, LEATHER),
            Tech::ScaleArmour => {
                plate(b, STEEL);
                for y in 0..3 { for x in 0..3 { b.cube(vec3(-0.13 + 0.13 * x as f32, 0.20 + 0.10 * y as f32, 0.13 + 0.02 * y as f32), 0.10, 0.08, 0.06, BRONZE); } }
            }
            Tech::ReedArrows => {
                b.with(Mat4::from_rotation_z(-0.7) * Mat4::from_rotation_x(-FRAC_PI_2) * Mat4::from_scale(Vec3::splat(2.0)), |m| {
                    m.rod(vec3(0.0, 0.0, -0.22), vec3(0.0, 0.0, 0.2), 0.014, PALEWOOD).spike(vec3(0.0, 0.0, 0.2), vec3(0.0, 0.0, 0.31), 0.04, 0.002, STEEL);
                    m.cube(vec3(0.0, -0.05, -0.17), 0.008, 0.10, 0.11, TEAMC).cube(vec3(0.0, -0.004, -0.17), 0.10, 0.008, 0.11, TEAMC);
                });
            }
            Tech::CompositeBows => {
                b.with(Mat4::from_translation(vec3(0.0, 0.45, 0.0)) * Mat4::from_rotation_z(-0.45) * Mat4::from_cols(Vec4::X * 0.0 + Vec4::Z, Vec4::X, Vec4::Y, Vec4::W), |m| {
                    for i in 0..10 {
                        let at = |t: f32| vec3(0.0, 0.34 * (1.0 - t * t) - 0.1, t * 0.5);
                        m.rod(at(i as f32 / 5.0 - 1.0), at((i + 1) as f32 / 5.0 - 1.0), 0.035, p(0xc09552));
                    }
                    m.rod(vec3(0.0, -0.1, -0.5), vec3(0.0, -0.1, 0.5), 0.010, LINEN);
                    m.rod(vec3(0.0, 0.18, 0.0), vec3(0.0, -0.32, 0.0), 0.016, PALEWOOD).spike(vec3(0.0, 0.24, 0.0), vec3(0.0, 0.40, 0.0), 0.05, 0.003, STEEL);
                });
            }
            Tech::StoneFootings => {
                for (x, y) in [(-0.17, 0.0), (0.17, 0.0), (0.0, 0.17), (-0.34, 0.17), (0.34, 0.17), (-0.17, 0.34), (0.17, 0.34)] { b.cube(vec3(x, y, 0.0), 0.31, 0.145, 0.22, if (x * 10.0) as i32 % 2 == 0 { BRICK } else { p(0xc0714a) }); }
            }
            Tech::HorseBreeding => horse(b, p(0x9b6b42), p(0x3a271a), false),
        },
    }
    m
}
