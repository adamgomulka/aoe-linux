//! Every model in the game, built from code.

use super::mesh::*;
use cc_sim::{BuildingKind, Civ, NodeKind, ShotKind, Tech, UnitKind};
use glam::{Vec4, Mat4, Vec3, vec3};
use std::f32::consts::FRAC_PI_2;

const fn p(c: u32) -> Paint {
    Paint(c, PLAIN)
}
const TEAMC: Paint = Paint(0xffffff, TEAM);
const BRONZE: Paint = Paint(0xc98a3c, METAL);
const COPPER: Paint = Paint(0xbf6238, METAL);
const GOLD: Paint = Paint(0xe2b04a, METAL);
/// Bronze rich in tin, paler and harder than the common sort.
const PALE: Paint = Paint(0xd8c083, METAL);
const CEDAR: Paint = p(0x8c5a38);
const PITCH: Paint = p(0x2e2620);
const OCHRE_WOOD: Paint = p(0xb08a4a);
const TUSK: Paint = p(0xe8dfc4);
const WOOD: Paint = p(0x7a5b3e);
const DARKWOOD: Paint = p(0x543a24);
const PALEWOOD: Paint = p(0xa38660);
const THATCH: Paint = p(0xab8d5f);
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
const EARTH: Paint = p(0xb9a07a);
const O: Vec3 = Vec3::ZERO;

#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug)]
pub enum Id {
    Unit(UnitKind),
    /// A Chariot Warrior who has stepped down to fight.
    Afoot,
    /// Egypt's Royal Guard: Sherden taken into the king's service.
    Sherden,
    /// A king in the dress of his own people.
    King(Civ),
    /// Early or late architecture.
    Building(BuildingKind, bool),
    Scaffold(u8),
    Rubble(u8),
    /// A length of the shield wall round an Egyptian camp, facing +z.
    Shields,
    /// Kind and variant.
    Node(NodeKind, u8),
    Stump,
    Shot(ShotKind),
    Decor(u8),
    Load(u8),
    /// Goods on the backs of a caravan's donkeys.
    Freight(u8),
    /// Where a road leaves the land, by its goods, and whether ships take it.
    Way(u8, bool),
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
    Explore,
    Unload,
    Patrol,
    Hold,
    /// The alarm.
    Horn,
    /// Way out of a building.
    Doors,
    /// A letter between kings, pressed into clay.
    Tablet,
    Tech(Tech),
    Era(u8),
}

impl Id {
    /// How a unit looks among this people. Raiders belong to none.
    pub fn of(k: UnitKind, civ: Option<Civ>) -> Id {
        match (k, civ) {
            (UnitKind::RoyalGuard, Some(Civ::Egypt)) => Id::Sherden,
            (UnitKind::King, Some(c)) if DRESSED.contains(&c) => Id::King(c),
            _ => Id::Unit(k),
        }
    }
}

/// Peoples whose kings have a look of their own; the rest wear a cap and a long mantle.
const DRESSED: [Civ; 3] = [Civ::Egypt, Civ::Canaan, Civ::Assyria];

/// All models in a fixed order; the position is the GPU mesh index.
pub fn all() -> Vec<(Id, Model)> {
    let mut v: Vec<(Id, Model)> = Vec::new();
    for u in UnitKind::ALL {
        v.push((Id::Unit(u), unit(u)));
    }
    let mut m = Model::default();
    aegean_chariot(&mut m, true);
    v.push((Id::Afoot, m));
    let mut m = Model::default();
    sherden(&mut m, true);
    v.push((Id::Sherden, m));
    for c in DRESSED {
        v.push((Id::King(c), king(c)));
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
    v.push((Id::Shields, shields()));
    for i in 0..5 {
        v.push((Id::Node(NodeKind::Tree, i), tree(i)));
    }
    for i in 0..2 {
        v.push((Id::Node(NodeKind::Berry, i), berry(i)));
        v.push((Id::Node(NodeKind::ClayPit, i), clay(i)));
        v.push((Id::Node(NodeKind::Vein, i), vein(i)));
        v.push((Id::Node(NodeKind::Fish, i), shoal(i)));
    }
    v.push((Id::Node(NodeKind::Carcass, 0), carcass()));
    v.push((Id::Stump, stump()));
    for s in [ShotKind::Arrow, ShotKind::Pebble, ShotKind::Javelin] {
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
        v.push((Id::Freight(i), freight(i)));
        v.push((Id::Way(i, false), way(i, false)));
        v.push((Id::Way(i, true), way(i, true)));
    }
    let mut props = vec![Prop::Food, Prop::Timber, Prop::Clay, Prop::Metal, Prop::People, Prop::Hammer, Prop::Flag, Prop::Swords, Prop::Stop, Prop::Bin, Prop::Explore, Prop::Unload, Prop::Patrol, Prop::Hold, Prop::Horn, Prop::Doors, Prop::Tablet];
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
    m.kind |= 4 | 16;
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

/// Heavy and low, with a dewlap and wide horns.
fn ox(m: &mut Model, coat: Paint) {
    m.kind |= 4 | 16;
    for (x, z, h) in [(-0.11, 0.25, part::HOOF_FL), (0.11, 0.25, part::HOOF_FR), (-0.11, -0.27, part::HOOF_BL), (0.11, -0.27, part::HOOF_BR)] {
        m.pivot(h, vec3(x, 0.34, z));
        m.taper(vec3(x, 0.05, z), (0.036, 0.040), (0.062, 0.078), 0.31, coat);
        m.cube(vec3(x, 0.0, z + 0.008), 0.080, 0.06, 0.090, DARK);
    }
    m.part(part::BODY);
    m.ball(vec3(0.0, 0.47, -0.02), vec3(0.185, 0.185, 0.42), 10, coat).ball(vec3(0.0, 0.58, 0.24), vec3(0.120, 0.120, 0.17), 8, coat);
    m.spike(vec3(0.0, 0.52, 0.34), vec3(0.0, 0.62, 0.60), 0.115, 0.080, coat);
    m.cube(vec3(0.0, 0.33, 0.40), 0.030, 0.17, 0.16, coat);
    m.spike(vec3(0.0, 0.66, 0.56), vec3(0.0, 0.50, 0.79), 0.080, 0.055, coat).ball(vec3(0.0, 0.50, 0.79), vec3(0.052, 0.046, 0.040), 7, p(0x3b332c));
    for s in [-1.0f32, 1.0] {
        m.spike(vec3(s * 0.05, 0.71, 0.56), vec3(s * 0.19, 0.76, 0.58), 0.024, 0.017, p(0xe6dcc4));
        m.spike(vec3(s * 0.19, 0.76, 0.58), vec3(s * 0.23, 0.90, 0.60), 0.017, 0.004, p(0xe6dcc4));
        m.spike(vec3(s * 0.07, 0.66, 0.54), vec3(s * 0.17, 0.62, 0.50), 0.026, 0.010, coat);
    }
    m.spike(vec3(0.0, 0.56, -0.42), vec3(0.0, 0.18, -0.50), 0.022, 0.012, coat).ball(vec3(0.0, 0.17, -0.50), Vec3::splat(0.030), 6, DARK);
}

/// Someone who stands their ground aboard a chariot, tower or ship. An arm given no hand is left for `arm`.
fn crew(m: &mut Model, at: Vec3, yaw: f32, k: &Look, hands: [Option<Vec3>; 2], gear: impl FnOnce(&mut Model)) {
    m.part(part::BODY).turned(at, yaw, |m| {
        for s in [-1.0f32, 1.0] {
            m.spike(vec3(s * 0.08, 0.0, 0.0), vec3(s * 0.065, 0.36, 0.0), 0.044, 0.058, k.legs);
        }
        m.taper(vec3(0.0, 0.28, 0.0), (0.150, 0.112), (0.115, 0.085), 0.15, k.tunic);
        m.taper(vec3(0.0, 0.42, 0.0), (0.112, 0.082), (0.155, 0.095), 0.24, k.tunic);
        m.cube(vec3(0.0, 0.405, 0.0), 0.25, 0.04, 0.19, k.trim);
        m.ball(vec3(0.0, 0.80, 0.0), vec3(0.092, 0.108, 0.098), 8, k.skin);
        m.ball(vec3(0.0, 0.835, -0.018), vec3(0.102, 0.095, 0.10), 8, HAIR);
        for (s, h) in [(-1.0f32, hands[0]), (1.0, hands[1])] {
            if let Some(h) = h {
                m.spike(vec3(s * 0.175, 0.63, 0.0), h, 0.045, 0.030, k.skin);
                m.ball(h, Vec3::splat(0.036), 6, k.skin);
            }
        }
        gear(m);
    });
}
/// Two horses and a light car whose floor lies at 0.27, with its axle at `axle`.
fn car(m: &mut Model, coat: Paint, mane: Paint, axle: f32, half: f32) {
    for x in [-0.19, 0.19] {
        m.with(Mat4::from_translation(vec3(x, 0.0, 0.52)) * Mat4::from_scale(Vec3::splat(0.86)), |m| {
            horse(m, coat, mane, false);
            m.part(part::BODY).taper(vec3(0.0, 0.47, -0.04), (0.166, 0.16), (0.146, 0.16), 0.20, TEAMC);
        });
    }
    m.pivot(part::AXLE_B, vec3(0.0, 0.23, axle));
    for s in [-1.0, 1.0] {
        wheel(m, vec3(s * (half + 0.06), 0.23, axle), 0.23);
    }
    m.part(part::BODY).rod(vec3(-half - 0.08, 0.23, axle), vec3(half + 0.08, 0.23, axle), 0.020, WOOD);
    m.rod(vec3(0.0, 0.25, -0.30), vec3(0.0, 0.58, 0.66), 0.020, WOOD).rod(vec3(-0.27, 0.58, 0.66), vec3(0.27, 0.58, 0.66), 0.020, WOOD);
    m.cube(vec3(0.0, 0.24, -0.42), half * 2.0, 0.035, 0.46, LEATHER);
    m.cube(vec3(0.0, 0.27, -0.185), half * 2.0, 0.30, 0.025, TEAMC);
    m.rod(vec3(-half, 0.575, -0.185), vec3(half, 0.575, -0.185), 0.016, GOLD);
    for s in [-1.0, 1.0] {
        m.cube(vec3(s * half, 0.27, -0.34), 0.022, 0.22, 0.30, LEATHER);
        m.rod(vec3(s * half, 0.56, -0.19), vec3(s * half, 0.30, -0.63), 0.014, WOOD);
        m.rod(vec3(s * 0.05, 0.62, -0.05), vec3(s * 0.19, 0.72, 0.86), 0.005, LEATHER);
    }
}
/// Rings of boar's tusk, laid in turn to either side, up to a team-coloured crest.
fn tusks(m: &mut Model) {
    for i in 0..3 {
        let r = 0.126 - 0.026 * i as f32;
        m.lathe(vec3(0.0, 0.80 + 0.048 * i as f32, 0.0), &[(r, 0.0), (r - 0.020, 0.046)], 11, if i % 2 == 0 { TUSK } else { p(0xd6caa6) });
    }
    m.cube(vec3(0.0, 0.93, -0.03), 0.03, 0.13, 0.12, TEAMC);
}
/// Car of Mycenae and Crete, which takes its warrior to the fight. Late vases from Tiryns and
/// Mycenae give the round shield, helmet, spear and leggings, and nobody fighting from the car.
fn aegean_chariot(m0: &mut Model, afoot: bool) {
    let l = Look { tunic: p(0xc9b184), trim: TEAMC, legs: LINEN, skin: SKIN };
    m0.with(Mat4::from_scale(Vec3::splat(0.88)), |m| {
        car(m, p(0x8a5a3a), p(0x2a1a12), -0.50, 0.25);
        // Panels of hide curve out behind the box.
        for s in [-1.0f32, 1.0] {
            m.part(part::BODY).with(Mat4::from_translation(vec3(s * 0.26, 0.36, -0.60)) * Mat4::from_rotation_z(-s * FRAC_PI_2), |m| { m.lathe(O, &[(0.13, 0.0), (0.12, 0.02), (0.02, 0.026)], 10, TEAMC); });
        }
        crew(m, vec3(-0.12, 0.27, -0.30), 0.0, &Look { tunic: LINEN, trim: TEAMC, legs: SKIN, skin: SKIN }, [Some(vec3(-0.12, 0.42, 0.26)), Some(vec3(0.10, 0.42, 0.26))], |_| {});
        if !afoot {
            crew(m, vec3(0.11, 0.27, -0.46), 0.0, &l, [Some(vec3(-0.20, 0.40, 0.10)), Some(vec3(0.21, 0.42, 0.12))], |m| {
                m.taper(vec3(0.0, 0.43, 0.0), (0.126, 0.096), (0.168, 0.110), 0.22, BRONZE);
                tusks(m);
                m.rod(vec3(0.21, 0.02, 0.08), vec3(0.22, 1.12, 0.18), 0.013, WOOD).spike(vec3(0.22, 1.10, 0.178), vec3(0.222, 1.28, 0.195), 0.032, 0.002, BRONZE);
                round_shield(m, vec3(0.19, 0.50, -0.04), 0.15, TEAMC, BRONZE);
            });
        }
    });
    if afoot {
        // Beside the horses, on the side away from the driver.
        m0.at(vec3(0.56, 0.0, 0.42), |m| {
            body(m, &l, 0.0, false);
            m.part(part::BODY).taper(vec3(0.0, 0.43, 0.0), (0.126, 0.096), (0.168, 0.110), 0.22, BRONZE);
            head(m, SKIN, 0.0, None);
            tusks(m.part(part::HEAD));
            arm(m, false, &l, 0.0, |m, h| round_shield(m, h + vec3(-0.05, 0.06, 0.02), 0.17, TEAMC, BRONZE));
            arm(m, true, &l, 0.0, |m, h| {
                m.rod(h + vec3(0.0, 0.0, -0.42), h + vec3(0.0, 0.0, 0.62), 0.014, WOOD);
                m.spike(h + vec3(0.0, 0.0, 0.60), h + vec3(0.0, 0.0, 0.80), 0.034, 0.002, BRONZE);
            });
        });
    }
}
/// A king in his chariot. The plumes on the horses' heads are his alone: in Egyptian battle
/// scenes nobody else's teams wear them.
fn king(c: Civ) -> Model {
    let mut m0 = Model::default();
    m0.kind |= 1;
    const BLUE: Paint = p(0x2f5f9e);
    let (coat, mane) = match c {
        Civ::Egypt => (p(0xd9cdb8), p(0xf0e8d8)),
        Civ::Canaan => (p(0xb08a5c), p(0x3a271a)),
        Civ::Assyria => (p(0x3a2a20), p(0x14100c)),
        _ => (p(0x7a4a30), p(0x2a1810)),
    };
    m0.with(Mat4::from_scale(Vec3::splat(0.94)), |m| {
        car(m, coat, mane, -0.56, 0.26);
        m.part(part::BODY);
        // Sheets of gold on the front of the box, and a trapping across the horses' chests.
        m.cube(vec3(0.0, 0.31, -0.168), 0.44, 0.20, 0.016, GOLD);
        m.ball(vec3(0.0, 0.41, -0.158), vec3(0.075, 0.075, 0.014), 10, TEAMC);
        for x in [-0.19f32, 0.19] {
            m.cube(vec3(x, 0.44, 0.846), 0.13, 0.05, 0.02, GOLD);
            for i in 0..5 {
                let a = (i as f32 - 2.0) * 0.020;
                m.spike(vec3(x + a * 0.4, 0.79, 0.90), vec3(x + a * 1.9, 1.00 - a.abs() * 1.2, 0.86), 0.010, 0.017, if i % 2 == 0 { TEAMC } else { LINEN });
            }
        }
        let driver = Look { tunic: LINEN, trim: TEAMC, legs: SKIN, skin: SKIN };
        crew(m, vec3(-0.13, 0.27, -0.29), 0.0, &driver, [Some(vec3(-0.12, 0.42, 0.26)), Some(vec3(0.10, 0.42, 0.26))], |m| {
            if c == Civ::Egypt {
                // His shield: straight below, round at the top.
                m.taper(vec3(-0.17, 0.16, 0.10), (0.012, 0.10), (0.012, 0.11), 0.30, TEAMC);
                m.taper(vec3(-0.17, 0.46, 0.10), (0.012, 0.11), (0.012, 0.05), 0.09, GOLD);
            }
        });
        let l = match c {
            Civ::Egypt => Look { tunic: GOLD, trim: BLUE, legs: SKIN, skin: SKIN },
            Civ::Canaan => Look { tunic: p(0x7a2f4e), trim: GOLD, legs: LINEN, skin: SKIN },
            Civ::Assyria => Look { tunic: p(0x8c2f28), trim: GOLD, legs: p(0x8c2f28), skin: SKIN },
            _ => Look { tunic: p(0x5a3f6b), trim: GOLD, legs: p(0x5a3f6b), skin: SKIN },
        };
        m.at(vec3(0.10, 0.29, -0.50), |m| {
            crew(m, O, 0.0, &l, [None, None], |m| match c {
                Civ::Egypt => {
                    // The blue crown, tall and rounded, with a rearing cobra at the brow.
                    m.taper(vec3(0.0, 0.20, 0.0), (0.150, 0.112), (0.118, 0.088), 0.20, LINEN);
                    m.with(Mat4::from_translation(vec3(0.0, 0.79, 0.0)) * Mat4::from_rotation_x(-0.30), |m| {
                        m.lathe(O, &[(0.112, 0.0), (0.128, 0.10), (0.122, 0.17), (0.080, 0.235), (0.02, 0.255)], 12, BLUE);
                        m.lathe(vec3(0.0, -0.005, 0.0), &[(0.116, 0.0), (0.119, 0.030)], 12, GOLD);
                    });
                    m.spike(vec3(0.0, 0.83, 0.115), vec3(0.0, 0.93, 0.135), 0.016, 0.008, GOLD);
                    m.lathe(vec3(0.0, 0.625, 0.0), &[(0.125, 0.0), (0.075, 0.045)], 12, BLUE);
                }
                Civ::Canaan => {
                    // A tall smooth cap and a robe with a thick rolled hem.
                    m.taper(vec3(0.0, 0.04, 0.0), (0.150, 0.115), (0.118, 0.090), 0.36, p(0x7a2f4e));
                    m.taper(vec3(0.0, 0.04, 0.0), (0.160, 0.124), (0.158, 0.122), 0.045, GOLD);
                    m.spike(vec3(-0.14, 0.64, 0.09), vec3(0.12, 0.43, 0.10), 0.034, 0.030, GOLD);
                    m.lathe(vec3(0.0, 0.82, 0.0), &[(0.106, 0.0), (0.100, 0.12), (0.070, 0.21), (0.015, 0.25)], 11, LINEN);
                    m.lathe(vec3(0.0, 0.82, 0.0), &[(0.112, 0.0), (0.111, 0.03)], 11, GOLD);
                    m.taper(vec3(0.0, 0.62, 0.070), (0.020, 0.012), (0.070, 0.038), 0.14, HAIR);
                }
                Civ::Assyria => {
                    // A flat-topped cap with a point, a long square beard and a fringed robe.
                    m.taper(vec3(0.0, 0.03, 0.0), (0.160, 0.122), (0.118, 0.090), 0.37, p(0x8c2f28));
                    for y in [0.03f32, 0.17] {
                        m.taper(vec3(0.0, y, 0.0), (0.168 - 0.10 * y, 0.130 - 0.08 * y), (0.164 - 0.10 * y, 0.126 - 0.08 * y), 0.035, LINEN);
                    }
                    m.spike(vec3(0.14, 0.64, 0.09), vec3(-0.12, 0.43, 0.10), 0.034, 0.030, GOLD);
                    m.lathe(vec3(0.0, 0.83, 0.0), &[(0.116, 0.0), (0.092, 0.15), (0.03, 0.158)], 11, LINEN);
                    m.lathe(vec3(0.0, 0.83, 0.0), &[(0.121, 0.0), (0.116, 0.035)], 11, GOLD);
                    m.spike(vec3(0.0, 0.98, 0.0), vec3(0.0, 1.05, 0.0), 0.022, 0.004, GOLD);
                    m.taper(vec3(0.0, 0.54, 0.085), (0.055, 0.018), (0.074, 0.040), 0.22, HAIR);
                }
                _ => {
                    // A close round cap and a long mantle over one shoulder.
                    m.taper(vec3(0.0, 0.03, 0.0), (0.156, 0.120), (0.118, 0.090), 0.37, p(0x5a3f6b));
                    m.spike(vec3(-0.15, 0.64, 0.07), vec3(0.13, 0.36, 0.10), 0.050, 0.044, TEAMC);
                    m.taper(vec3(0.0, 0.10, -0.125), (0.13, 0.010), (0.12, 0.010), 0.54, TEAMC);
                    m.lathe(vec3(0.0, 0.81, 0.0), &[(0.112, 0.0), (0.108, 0.06), (0.070, 0.115), (0.01, 0.13)], 11, OCHRE_WOOD);
                    m.lathe(vec3(0.0, 0.81, 0.0), &[(0.118, 0.0), (0.117, 0.032)], 11, GOLD);
                }
            });
            arm(m, false, &l, 0.0, |m, h| bow(m, h, 0.36, GOLD));
            arm(m, true, &l, 0.0, |m, h| { m.rod(h, h + vec3(0.0, -0.24, 0.0), 0.007, PALEWOOD); });
        });
        m.part(part::BODY).with(Mat4::from_translation(vec3(0.295, 0.27, -0.44)) * Mat4::from_rotation_x(0.55), |m| {
            m.lathe(O, &[(0.040, 0.0), (0.054, 0.34)], 7, GOLD);
            m.cube(vec3(0.0, 0.33, 0.0), 0.05, 0.11, 0.05, LINEN);
        });
        // His standard, so that friend and foe can find him.
        m.rod(vec3(-0.26, 0.28, -0.62), vec3(-0.27, 1.30, -0.68), 0.013, WOOD);
        m.with(Mat4::from_translation(vec3(-0.27, 1.38, -0.68)) * Mat4::from_rotation_x(FRAC_PI_2), |m| { m.lathe(vec3(0.0, -0.012, 0.0), &[(0.085, 0.0), (0.085, 0.024)], 14, GOLD); });
        m.part(part::CLOTH);
        let from = m.verts.len();
        m.cube(vec3(-0.27, 1.00, -0.85), 0.010, 0.26, 0.30, TEAMC);
        for v in &mut m.verts[from..] {
            v.col[0] = ((-0.70 - v.pos[2]) * 160.0).max(0.0) as u8;
        }
    });
    m0
}
/// Stiff feathers, or reeds, standing up from a band.
fn feathers(m: &mut Model, n: usize) {
    m.cube(vec3(0.0, 0.825, 0.0), 0.215, 0.055, 0.215, BRONZE);
    for i in 0..n {
        let (s, c) = (i as f32 / n as f32 * std::f32::consts::TAU).sin_cos();
        m.spike(vec3(s * 0.095, 0.875, c * 0.095), vec3(s * 0.140, 1.045, c * 0.140), 0.032, 0.022, if i % 2 == 0 { p(0xd9cba4) } else { p(0x8d3f2b) });
    }
}
/// A pointed cap with two short horns that curve up from the brow, and for the king's guard a disc between them.
fn horns(m: &mut Model, disc: bool) {
    m.lathe(vec3(0.0, 0.80, 0.0), &[(0.140, 0.0), (0.134, 0.05), (0.096, 0.115), (0.012, 0.175)], 10, BRONZE);
    m.lathe(vec3(0.0, 0.795, 0.0), &[(0.146, 0.0), (0.146, 0.022)], 10, p(0x8a5c38));
    for s in [-1.0f32, 1.0] {
        let pts = [vec3(s * 0.100, 0.875, 0.02), vec3(s * 0.165, 0.915, 0.025), vec3(s * 0.185, 0.985, 0.025), vec3(s * 0.160, 1.060, 0.020)];
        for (i, r) in [0.028, 0.023, 0.016].into_iter().enumerate() {
            m.spike(pts[i], pts[i + 1], r, r * if i == 2 { 0.15 } else { 0.76 }, TUSK);
        }
    }
    if disc {
        m.rod(vec3(0.0, 0.95, 0.0), vec3(0.0, 1.035, 0.0), 0.011, GOLD);
        m.ball(vec3(0.0, 1.075, 0.0), vec3(0.050, 0.050, 0.020), 9, GOLD);
    }
}
/// Body armour in bands that dip towards the middle, as the reliefs draw it.
fn corselet(m: &mut Model, a: Paint, b: Paint) {
    m.part(part::BODY);
    for i in 0..5 {
        let (y, c) = (0.485 + 0.036 * i as f32, if i % 2 == 0 { a } else { b });
        for s in [-1.0f32, 1.0] {
            m.rod(vec3(s * (0.118 + 0.007 * i as f32), y, 0.082), vec3(0.0, y - 0.045, 0.096), 0.014, c);
            m.rod(vec3(s * (0.118 + 0.007 * i as f32), y, -0.082), vec3(0.0, y, -0.092), 0.014, c);
        }
    }
}
/// A Sherden, as a raider or as one of the Pharaoh's own guard.
fn sherden(m0: &mut Model, guard: bool) {
    let (kilt, hem, bands) = if guard { (LINEN, TEAMC, (PALE, GOLD)) } else { (p(0xc2a878), p(0x6b3a2a), (p(0x8f5a38), BRONZE)) };
    let l = Look { tunic: if guard { TEAMC } else { p(0x9a7a56) }, trim: if guard { GOLD } else { TEAMC }, legs: SKIN, skin: SKIN };
    body(m0, &l, 0.0, false);
    corselet(m0, bands.0, bands.1);
    m0.taper(vec3(0.0, 0.17, 0.0), (0.150, 0.115), (0.118, 0.090), 0.22, kilt);
    m0.taper(vec3(0.0, 0.165, 0.0), (0.154, 0.119), (0.149, 0.114), 0.030, hem);
    head(m0, SKIN, 0.0, None);
    horns(m0.part(part::HEAD), guard);
    arm(m0, false, &l, 0.0, |m, h| round_shield(m, h + vec3(-0.05, 0.05, 0.03), 0.23, if guard { TEAMC } else { p(0x7a4a2a) }, if guard { GOLD } else { BRONZE }));
    arm(m0, true, &l, 0.0, |m, h| blade(m, h, 0.60, if guard { 0.032 } else { 0.028 }, if guard { PALE } else { BRONZE }));
}
/// Wachsmann's reading of the five ships at Medinet Habu: a galley of the Aegean kind, open along
/// the rowers' gallery, with a light screen above it, a deck down the middle and a castle at
/// either end. The same bird's head looks out from both. No oars are shown in the relief.
fn raiders_ship(m0: &mut Model, horned: bool) {
    const LEN: f32 = 0.96;
    const BEAM: f32 = 0.29;
    m0.kind |= 8;
    hull(m0, LEN, BEAM, 0.18, 0.14, PITCH, DARKWOOD);
    m0.part(part::BODY);
    let half = |z: f32| BEAM * (1.0 - (z.abs() / LEN).powf(2.6)).max(0.03);
    let both = |m: &mut Model, mut q: [Vec3; 4], c: Paint| {
        m.face(&q, c);
        q.reverse();
        m.face(&q, c);
    };
    // Gallery and screen amidships.
    let hide = p(0xa98a5e);
    for s in [-1.0f32, 1.0] {
        for i in 0..6 {
            let (a, b) = (-0.48 + 0.16 * i as f32, -0.48 + 0.16 * (i + 1) as f32);
            let at = |z: f32, y: f32| vec3(s * half(z), y, z);
            m0.rod(at(a, 0.30), at(b, 0.30), 0.013, WOOD);
            both(m0, [at(a, 0.31), at(b, 0.31), at(b, 0.40), at(a, 0.40)], if i % 2 == 0 { hide } else { p(0x9a7b52) });
            m0.rod(at(a, 0.17), at(a, 0.40), 0.010, WOOD);
        }
    }
    m0.cube(vec3(0.0, 0.275, 0.0), 0.22, 0.025, 1.00, PALEWOOD);
    for i in 0..5 {
        m0.cube(vec3(0.0, 0.255, -0.40 + 0.20 * i as f32), 0.50, 0.020, 0.030, WOOD);
    }
    for z in [-1.0f32, 1.0] {
        // Castle: a raised floor within planked sides that rise towards the post.
        let steps = [0.48f32, 0.60, 0.72, 0.84, 0.94];
        for (a, b) in steps.iter().zip(&steps[1..]).map(|(a, b)| (*a, *b)) {
            let top = |t: f32| 0.43 + 0.30 * (t - 0.48).powi(2) + 0.05;
            both(m0, [vec3(-half(a), 0.29, z * a), vec3(-half(b), 0.29, z * b), vec3(half(b), 0.29, z * b), vec3(half(a), 0.29, z * a)], PALEWOOD);
            for s in [-1.0f32, 1.0] {
                let at = |t: f32, y: f32| vec3(s * half(t) * 1.02, y, z * t);
                both(m0, [at(a, 0.17), at(b, 0.17), at(b, top(b)), at(a, top(a))], WOOD);
                m0.rod(at(a, top(a)), at(b, top(b)), 0.012, TEAMC);
            }
        }
        m0.spike(vec3(0.0, 0.10, z * 0.93), vec3(0.0, 0.78, z * 0.99), 0.060, 0.040, DARKWOOD);
        m0.ball(vec3(0.0, 0.83, z * 1.02), vec3(0.055, 0.062, 0.095), 8, p(0x6b4630));
        m0.spike(vec3(0.0, 0.83, z * 1.08), vec3(0.0, 0.79, z * 1.27), 0.034, 0.006, OCHRE_WOOD);
    }
    let l = Look { tunic: if horned { p(0x9a7a56) } else { p(0x7d4a35) }, trim: TEAMC, legs: SKIN, skin: SKIN };
    for (i, (x, z, yaw)) in [(0.0, 0.66f32, 0.0), (0.02, 0.30, -0.5), (-0.02, -0.26, 0.6), (0.0, -0.64, 0.2)].into_iter().enumerate() {
        crew(m0, vec3(x, 0.29, z), yaw, &l, [Some(vec3(-0.20, 0.46, 0.14)), Some(vec3(0.20, 0.50, 0.12))], |m| {
            corselet(m, if horned { p(0x8f5a38) } else { LINEN }, BRONZE);
            if horned { horns(m, false) } else { feathers(m, 8) }
            if i % 3 == 0 {
                round_shield(m, vec3(-0.22, 0.50, 0.14), if horned { 0.19 } else { 0.16 }, p(0x4a3326), BRONZE);
            }
            m.spike(vec3(0.20, 0.50, 0.12), vec3(0.24, 1.02, 0.22), 0.026, 0.004, BRONZE);
        });
    }
    rig(m0, 1.40, 0.52, 0.52, true);
    steer(m0, 0.27, -0.78);
}
/// Planked hull with its waterline at the origin: half length, half beam, height of the side, rise at the ends.
fn hull(m: &mut Model, len: f32, beam: f32, side: f32, rise: f32, skin: Paint, deck: Paint) {
    m.part(part::BODY);
    const N: usize = 12;
    let ring = |i: usize| {
        let t = i as f32 / N as f32 * 2.0 - 1.0;
        let w = beam * (1.0 - t.abs().powf(2.6)).max(0.03);
        let top = side + rise * t.abs().powi(3);
        let keel = -0.16 + 0.20 * t.abs().powi(4);
        (t * len, w, top, keel)
    };
    for i in 0..N {
        let (a, b) = (ring(i), ring(i + 1));
        for s in [-1.0f32, 1.0] {
            // From the keel to the turn of the bilge, the side, and a rail of its own colour.
            let at = |r: (f32, f32, f32, f32), k: usize| {
                let (z, w, top, keel) = r;
                match k {
                    0 => vec3(0.0, keel, z),
                    1 => vec3(s * w * 0.74, keel + (top - keel) * 0.38, z),
                    2 => vec3(s * w * 0.98, top - 0.05, z),
                    _ => vec3(s * w, top, z),
                }
            };
            for k in 0..3 {
                let mut q = [at(a, k), at(a, k + 1), at(b, k + 1), at(b, k)];
                let c = if k == 2 { TEAMC } else { skin };
                if s < 0.0 {
                    q.reverse();
                }
                m.face(&q, c);
                if k == 2 {
                    q.reverse();
                    m.face(&q, deck);
                }
            }
            // Inner side, down to the deck.
            let low = |r: (f32, f32, f32, f32)| vec3(s * r.1 * 0.94, r.2 - 0.12, r.0);
            let mut q = [low(a), at(a, 2), at(b, 2), low(b)];
            if s > 0.0 {
                q.reverse();
            }
            m.face(&q, deck);
        }
        let y = |r: (f32, f32, f32, f32)| r.2 - 0.12;
        m.face(&[vec3(-a.1, y(a), a.0), vec3(-b.1, y(b), b.0), vec3(b.1, y(b), b.0), vec3(a.1, y(a), a.0)], deck);
    }
}
/// Mast and a square sail with a free foot, gathered by brails. A lookout's top if `top`.
fn rig(m: &mut Model, h: f32, half: f32, drop: f32, top: bool) {
    m.part(part::BODY).spike(vec3(0.0, 0.05, 0.0), vec3(0.0, h, 0.0), 0.034, 0.022, WOOD);
    let y = h - if top { 0.16 } else { 0.07 };
    for s in [-1.0f32, 1.0] {
        m.spike(vec3(0.0, y + 0.02, 0.03), vec3(s * (half + 0.06), y - 0.05, 0.03), 0.020, 0.010, PALEWOOD);
        m.rod(vec3(0.0, h - 0.02, 0.0), vec3(0.0, 0.18, s * 0.78), 0.005, p(0xcbb98e));
    }
    if top {
        m.lathe(vec3(0.0, h - 0.05, 0.0), &[(0.055, 0.0), (0.095, 0.13)], 9, THATCH);
    }
    m.part(part::CLOTH);
    let (nx, ny) = (6, 4);
    let at = |i: usize, j: usize| {
        let (u, v) = (i as f32 / nx as f32 * 2.0 - 1.0, j as f32 / ny as f32);
        // Bellied forward, the foot curving up between the corners.
        let foot = drop * (1.0 - 0.20 * (1.0 - u * u));
        vec3(u * half * (1.0 - 0.06 * v), y - 0.03 * u.abs() - foot * v, 0.05 + 0.20 * (1.0 - u * u) * (v * std::f32::consts::PI * 0.80).sin())
    };
    for i in 0..nx {
        for j in 0..ny {
            let c = if i == 2 || i == 3 { TEAMC } else { p(0xe4d9bd) };
            let q = [at(i, j + 1), at(i + 1, j + 1), at(i + 1, j), at(i, j)];
            m.face(&q, c);
            m.face(&[q[3], q[2], q[1], q[0]], c);
        }
    }
    m.part(part::BODY);
}
fn oars(m: &mut Model, n: usize, x: f32, y: f32, len: f32) {
    m.part(part::LEG_L);
    for i in 0..n {
        let z = (i as f32 - (n as f32 - 1.0) / 2.0) * 0.17;
        for s in [-1.0f32, 1.0] {
            let (a, b) = (vec3(s * x * 0.8, y + 0.05, z), vec3(s * (x + len), -0.07, z - 0.04));
            m.rod(a, b, 0.010, PALEWOOD);
            m.taper(a.lerp(b, 0.86) - vec3(0.0, 0.018, 0.0), (0.05, 0.020), (0.05, 0.020), 0.016, PALEWOOD);
        }
    }
    m.part(part::BODY);
}
/// Steering oar on the quarter.
fn steer(m: &mut Model, x: f32, z: f32) {
    m.part(part::BODY).rod(vec3(x * 0.7, 0.62, z + 0.12), vec3(x + 0.06, -0.12, z - 0.16), 0.014, PALEWOOD);
    m.taper(vec3(x + 0.055, -0.16, z - 0.15), (0.010, 0.045), (0.010, 0.035), 0.20, PALEWOOD);
}
/// Copper cast in the shape of a stretched hide.
fn ingot(m: &mut Model, at: Vec3, r: f32) {
    m.taper(at, (r, r * 0.62), (r * 0.96, r * 0.58), 0.040, COPPER);
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        m.cube(at + vec3(x * r * 1.02, 0.0, z * r * 0.66), r * 0.36, 0.040, r * 0.32, COPPER);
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
                m.taper(h + vec3(0.0, -0.07, 0.29), (0.014, 0.022), (0.014, 0.035), 0.13, PALE);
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
        SeaRaider => {
            // After the reliefs at Medinet Habu: a crown of stiff feathers, a round shield,
            // a kilt with a pointed hem and a long blade made for slashing.
            let l = Look { tunic: p(0x7d4a35), trim: TEAMC, legs: SKIN, skin: SKIN };
            body(m0, &l, 0.0, false);
            corselet(m0, LINEN, BRONZE);
            m0.taper(vec3(0.0, 0.17, 0.0), (0.155, 0.118), (0.118, 0.090), 0.22, p(0xa9773f));
            for s in [-1.0f32, 1.0] {
                m0.taper(vec3(s * 0.08, 0.10, 0.10), (0.004, 0.006), (0.055, 0.012), 0.10, TEAMC);
            }
            head(m0, SKIN, 0.0, None);
            feathers(m0.part(part::HEAD), 12);
            arm(m0, false, &l, 0.0, |m, h| round_shield(m, h + vec3(-0.05, 0.05, 0.02), 0.19, p(0x4a3326), BRONZE));
            arm(m0, true, &l, 0.0, |m, h| blade(m, h, 0.56, 0.026, BRONZE));
        }
        HornedRaider => sherden(m0, false),
        LandRaider => {
            // Nobody drew them for certain. This is how Egyptians drew their neighbours to the
            // north-east: a long robe, a beard, and long hair held by a band.
            let l = Look { tunic: p(0xa8895f), trim: p(0x6e2f2a), legs: SKIN, skin: SKIN };
            body(m0, &l, 0.0, false);
            m0.part(part::BODY).taper(vec3(0.0, 0.10, 0.0), (0.165, 0.128), (0.118, 0.090), 0.30, p(0xa8895f));
            for (y, c) in [(0.10, TEAMC), (0.21, p(0x6e2f2a))] {
                let k = (y - 0.10) / 0.30;
                m0.taper(vec3(0.0, y, 0.0), (0.169 - 0.047 * k, 0.132 - 0.038 * k), (0.163 - 0.047 * k, 0.127 - 0.038 * k), 0.035, c);
            }
            m0.spike(vec3(-0.14, 0.64, 0.085), vec3(0.12, 0.43, 0.095), 0.035, 0.030, TEAMC);
            head(m0, SKIN, 0.0, Some(HAIR));
            m0.part(part::HEAD).taper(vec3(0.0, 0.615, 0.070), (0.018, 0.012), (0.070, 0.040), 0.15, HAIR);
            m0.taper(vec3(0.0, 0.60, -0.070), (0.100, 0.030), (0.098, 0.045), 0.24, HAIR);
            m0.lathe(vec3(0.0, 0.835, 0.0), &[(0.112, 0.0), (0.112, 0.028)], 10, TEAMC);
            arm(m0, false, &l, 0.0, |m, h| round_shield(m, h + vec3(-0.05, 0.05, 0.02), 0.15, p(0x9c8058), DARKWOOD));
            arm(m0, true, &l, 0.0, |m, h| {
                m.rod(h + vec3(0.0, 0.0, -0.40), h + vec3(0.0, 0.0, 0.56), 0.014, WOOD);
                m.spike(h + vec3(0.0, 0.0, 0.54), h + vec3(0.0, 0.0, 0.70), 0.032, 0.002, BRONZE);
            });
        }
        RaiderShip => raiders_ship(m0, false),
        HornedShip => raiders_ship(m0, true),
        Swordsman => {
            body(m0, &FOLK, 0.0, false);
            m0.part(part::BODY).taper(vec3(0.0, 0.44, 0.0), (0.124, 0.096), (0.165, 0.11), 0.21, BRONZE);
            head(m0, SKIN, 0.0, None);
            helmet(m0, 0.0, BRONZE, true);
            arm(m0, false, &FOLK, 0.0, |m, h| round_shield(m, h + vec3(-0.05, 0.06, 0.02), 0.18, TEAMC, BRONZE));
            arm(m0, true, &FOLK, 0.0, |m, h| blade(m, h, 0.44, 0.024, BRONZE));
        }
        RoyalGuard => {
            let l = Look { tunic: TEAMC, trim: GOLD, legs: PALE, skin: SKIN };
            body(m0, &l, 0.0, false);
            m0.part(part::BODY).taper(vec3(0.0, 0.43, 0.0), (0.135, 0.105), (0.18, 0.12), 0.23, PALE);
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
            helmet(m0, 0.0, PALE, false);
            m0.part(part::HEAD).around(6, 0.105, 0.0, |m, _| {
                m.taper(vec3(0.0, 0.85, 0.0), (0.028, 0.008), (0.004, 0.004), 0.085, GOLD);
            });
            arm(m0, false, &l, 0.0, |m, h| {
                m.taper(h + vec3(-0.055, -0.22, 0.02), (0.016, 0.09), (0.016, 0.175), 0.34, TEAMC);
                m.taper(h + vec3(-0.055, 0.12, 0.02), (0.016, 0.175), (0.016, 0.12), 0.10, GOLD);
            });
            arm(m0, true, &l, 0.0, |m, h| blade(m, h, 0.56, 0.030, PALE));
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
            let dark = p(0x5c3b29);
            let l = if reed { Look { tunic: dark, trim: TEAMC, legs: dark, skin: dark } } else { FOLK };
            body(m0, &l, 0.0, false);
            quiver(m0, 0.0);
            head(m0, l.skin, 0.0, Some(HAIR));
            if reed {
                // Headband with a feather, linen kilt and a crossed strap.
                m0.part(part::HEAD).cube(vec3(0.0, 0.83, 0.0), 0.208, 0.028, 0.208, TEAMC);
                m0.taper(vec3(0.03, 0.90, -0.07), (0.022, 0.006), (0.010, 0.004), 0.22, LINEN);
                m0.part(part::BODY).taper(vec3(0.0, 0.24, 0.0), (0.165, 0.125), (0.120, 0.090), 0.18, LINEN);
                m0.spike(vec3(-0.13, 0.45, 0.09), vec3(0.12, 0.66, 0.09), 0.022, 0.022, TEAMC);
            } else {
                m0.part(part::HEAD).ball(vec3(0.0, 0.825, -0.02), vec3(0.115, 0.11, 0.115), 8, p(0x7c5a38));
            }
            arm(m0, false, &l, 0.0, |m, h| bow(m, h, if reed { 0.40 } else { 0.33 }, if reed { p(0xc9a24e) } else { WOOD }));
            arm(m0, true, &l, 0.0, |m, h| {
                m.rod(h, h + vec3(0.0, -0.24, 0.0), 0.007, PALEWOOD);
            });
        }
        PanoplyBearer => {
            // The plate armour found at Dendra, with a helmet of boar's tusks.
            let l = Look { tunic: BRONZE, trim: BRONZE, legs: LINEN, skin: SKIN };
            body(m0, &l, 0.0, false);
            m0.part(part::BODY);
            for (y, r) in [(0.20, 0.200), (0.28, 0.185), (0.36, 0.170)] {
                m0.lathe(vec3(0.0, y, 0.0), &[(r, 0.0), (r - 0.022, 0.095)], 10, BRONZE);
            }
            m0.lathe(vec3(0.0, 0.44, 0.0), &[(0.150, 0.0), (0.178, 0.12), (0.150, 0.22)], 10, BRONZE);
            m0.lathe(vec3(0.0, 0.63, 0.0), &[(0.118, 0.0), (0.126, 0.115)], 10, PALE);
            for s in [-1.0, 1.0] {
                m0.ball(vec3(s * 0.185, 0.64, 0.0), vec3(0.098, 0.085, 0.110), 8, BRONZE);
            }
            m0.cube(vec3(0.0, 0.47, 0.165), 0.12, 0.12, 0.02, TEAMC);
            head(m0, SKIN, 0.0, None);
            m0.part(part::HEAD);
            tusks(m0);
            arm(m0, false, &l, 0.0, |m, h| blade(m, h, 0.34, 0.022, BRONZE));
            arm(m0, true, &l, 0.0, |m, h| {
                m.rod(h + vec3(0.0, 0.0, -0.40), h + vec3(0.0, 0.0, 0.66), 0.015, WOOD);
                m.taper(h + vec3(0.0, -0.035, 0.64), (0.008, 0.02), (0.008, 0.02), 0.07, BRONZE);
                m.spike(h + vec3(0.0, 0.0, 0.64), h + vec3(0.0, 0.0, 0.86), 0.036, 0.002, BRONZE);
            });
        }
        Sapper => {
            let l = Look { tunic: p(0x6b4a35), trim: TEAMC, legs: p(0x4a3a30), skin: SKIN };
            body(m0, &l, 0.0, false);
            // Long coat sewn with scales, pointed helmet, full beard.
            m0.part(part::BODY).taper(vec3(0.0, 0.18, 0.0), (0.165, 0.130), (0.125, 0.095), 0.25, BRONZE);
            m0.taper(vec3(0.0, 0.43, 0.0), (0.125, 0.095), (0.168, 0.108), 0.22, BRONZE);
            m0.cube(vec3(0.0, 0.40, 0.0), 0.29, 0.05, 0.23, TEAMC);
            head(m0, SKIN, 0.0, Some(HAIR));
            m0.part(part::HEAD).taper(vec3(0.0, 0.60, 0.075), (0.045, 0.02), (0.078, 0.04), 0.17, HAIR);
            m0.lathe(vec3(0.0, 0.83, 0.0), &[(0.120, 0.0), (0.108, 0.05), (0.055, 0.15), (0.004, 0.27)], 10, BRONZE);
            arm(m0, false, &l, 0.0, |m, h| {
                m.taper(h + vec3(-0.055, -0.24, 0.02), (0.018, 0.15), (0.018, 0.16), 0.56, THATCH);
                m.cube(h + vec3(-0.078, -0.02, 0.02), 0.012, 0.09, 0.31, TEAMC);
            });
            arm(m0, true, &l, 0.0, |m, h| {
                m.rod(h + vec3(0.0, 0.0, -0.14), h + vec3(0.0, 0.0, 0.42), 0.019, WOOD);
                m.spike(h + vec3(0.0, 0.03, 0.40), h + vec3(0.0, -0.24, 0.36), 0.036, 0.004, PALE);
                m.spike(h + vec3(0.0, -0.02, 0.40), h + vec3(0.0, 0.14, 0.40), 0.034, 0.018, PALE);
            });
        }
        Physician => {
            // How such a man dressed is not recorded; a long fringed robe and a beard are a guess
            // from Babylonian figures in general. Bandages in the bag, salve in the jar.
            const ROBE: Paint = p(0xd8c69c);
            let l = Look { tunic: ROBE, trim: TEAMC, legs: SKIN, skin: SKIN };
            body(m0, &l, 0.0, false);
            m0.part(part::BODY).taper(vec3(0.0, 0.05, 0.0), (0.162, 0.126), (0.118, 0.090), 0.36, ROBE);
            for (y, c) in [(0.05, TEAMC), (0.16, LINEN), (0.26, TEAMC)] {
                let k = (y - 0.05) / 0.36;
                m0.taper(vec3(0.0, y, 0.0), (0.167 - 0.044 * k, 0.131 - 0.036 * k), (0.162 - 0.044 * k, 0.126 - 0.036 * k), 0.032, c);
            }
            m0.spike(vec3(-0.15, 0.64, 0.075), vec3(0.12, 0.42, 0.095), 0.046, 0.040, TEAMC);
            // Satchel on a strap.
            m0.spike(vec3(0.12, 0.66, 0.06), vec3(-0.16, 0.42, 0.06), 0.012, 0.012, LEATHER);
            m0.cube(vec3(-0.19, 0.27, 0.0), 0.075, 0.16, 0.19, LEATHER).cube(vec3(-0.19, 0.38, 0.0), 0.085, 0.055, 0.20, DARKWOOD);
            for z in [-0.045f32, 0.035] {
                m0.with(Mat4::from_translation(vec3(-0.19, 0.44, z)) * Mat4::from_rotation_z(FRAC_PI_2), |m| { m.lathe(vec3(0.0, -0.03, 0.0), &[(0.030, 0.0), (0.030, 0.06)], 8, LINEN); });
            }
            head(m0, SKIN, 0.0, None);
            m0.part(part::HEAD).taper(vec3(0.0, 0.585, 0.078), (0.040, 0.016), (0.074, 0.040), 0.185, HAIR);
            arm(m0, false, &l, 0.0, |_, _| {});
            arm(m0, true, &l, 0.0, |m, h| {
                m.lathe(h + vec3(0.0, -0.055, 0.05), &[(0.028, 0.0), (0.058, 0.045), (0.050, 0.095), (0.026, 0.115), (0.036, 0.135)], 9, p(0xb5673d));
                m.lathe(h + vec3(0.0, 0.080, 0.05), &[(0.038, 0.0), (0.020, 0.018)], 8, LINEN);
            });
        }
        Outrunner => {
            // After Egyptian pictures of mounted scouts: a cloth for a saddle, a quiver, a mace.
            horse(m0, p(0x9b6b42), p(0x3a271a), false);
            m0.part(part::BODY).cube(vec3(0.0, 0.63, 0.0), 0.20, 0.03, 0.28, TEAMC);
            let l = Look { tunic: TEAMC, trim: LEATHER, legs: LINEN, skin: SKIN };
            body(m0, &l, 0.30, true);
            quiver(m0, 0.30);
            head(m0, SKIN, 0.30, Some(HAIR));
            arm(m0, false, &l, 0.30, |_, _| {});
            arm(m0, true, &l, 0.30, |m, h| {
                m.rod(h + vec3(0.0, 0.0, -0.10), h + vec3(0.0, 0.0, 0.26), 0.013, WOOD);
                m.ball(h + vec3(0.0, 0.0, 0.28), Vec3::splat(0.046), 8, STONE);
            });
        }
        Chariot => {
            m0.kind |= 1;
            m0.with(Mat4::from_scale(Vec3::splat(0.88)), |m| {
                car(m, p(0x5a3a26), p(0x1c1410), -0.56, 0.24);
                crew(m, vec3(-0.11, 0.27, -0.30), 0.0, &FOLK, [Some(vec3(-0.12, 0.42, 0.26)), Some(vec3(0.10, 0.42, 0.26))], |_| {});
                let l = Look { tunic: BRONZE, trim: TEAMC, legs: LEATHER, skin: SKIN };
                m.at(vec3(0.10, 0.27, -0.50), |m| {
                    crew(m, O, 0.0, &l, [None, None], |m| { m.lathe(vec3(0.0, 0.80, 0.0), &[(0.126, 0.0), (0.124, 0.07), (0.090, 0.13), (0.02, 0.18)], 9, BRONZE); });
                    arm(m, false, &l, 0.0, |m, h| bow(m, h, 0.34, WOOD));
                    arm(m, true, &l, 0.0, |m, h| { m.rod(h, h + vec3(0.0, -0.24, 0.0), 0.007, PALEWOOD); });
                });
                // Bow case and quiver crossed on the side of the car.
                m.part(part::BODY);
                for (x, z, tilt) in [(0.275, -0.46, 0.55f32), (0.305, -0.24, -0.55)] {
                    m.with(Mat4::from_translation(vec3(x, 0.27, z)) * Mat4::from_rotation_x(tilt), |m| {
                        m.lathe(O, &[(0.036, 0.0), (0.050, 0.34)], 7, p(0xa8553a)).lathe(vec3(0.0, 0.31, 0.0), &[(0.056, 0.0), (0.056, 0.035)], 7, GOLD);
                        for (x, z) in [(-0.022, -0.016), (0.022, -0.012), (0.0, 0.022)] {
                            m.cube(vec3(x, 0.33, z), 0.016, 0.12, 0.016, LINEN);
                        }
                    });
                }
            });
        }
        HeavyChariot => {
            // After the reliefs of Seti I and Ramses II: long robes of scales in coloured bands on
            // men and horses, a shield with hollow sides, spears upright at the back.
            m0.kind |= 1;
            const BLUE: Paint = p(0x3d5a78);
            let bands = [BRONZE, TEAMC, BLUE, OCHRE_WOOD];
            m0.with(Mat4::from_scale(Vec3::splat(0.92)), |m| {
                car(m, p(0x2f221a), p(0x120d0a), -0.42, 0.30);
                for x in [-0.19, 0.19] {
                    m.with(Mat4::from_translation(vec3(x, 0.0, 0.52)) * Mat4::from_scale(Vec3::splat(0.86)), |m| {
                        for i in 0..6 {
                            let (a, b) = (i as f32 / 6.0, (i + 1) as f32 / 6.0);
                            let half = |k: f32| (0.178 - 0.050 * k * k, 0.285);
                            m.taper(vec3(0.0, 0.33 + 0.36 * a, -0.05), half(a), half(b), 0.062, bands[i % 4]);
                        }
                    });
                }
                let l = Look { tunic: BRONZE, trim: LEATHER, legs: BRONZE, skin: SKIN };
                let robe = |m: &mut Model| {
                    for i in 0..5 {
                        let k = i as f32 / 5.0;
                        m.taper(vec3(0.0, 0.05 + 0.072 * i as f32, 0.0), (0.158 - 0.034 * k, 0.124 - 0.030 * k), (0.151 - 0.034 * k, 0.118 - 0.030 * k), 0.070, bands[(i + 1) % 4]);
                    }
                    for i in 0..3 {
                        let k = i as f32 / 3.0;
                        m.taper(vec3(0.0, 0.445 + 0.070 * i as f32, 0.0), (0.122 + 0.040 * k, 0.090 + 0.014 * k), (0.134 + 0.040 * k, 0.095 + 0.014 * k), 0.066, bands[(i + 2) % 4]);
                    }
                    m.lathe(vec3(0.0, 0.81, 0.0), &[(0.126, 0.0), (0.122, 0.07), (0.080, 0.13), (0.015, 0.20)], 9, BRONZE);
                    m.cube(vec3(0.0, 0.70, -0.13), 0.05, 0.22, 0.03, HAIR);
                };
                crew(m, vec3(-0.15, 0.27, -0.28), 0.0, &l, [Some(vec3(-0.10, 0.42, 0.26)), Some(vec3(0.12, 0.42, 0.26))], robe);
                crew(m, vec3(0.16, 0.27, -0.30), 0.0, &l, [Some(vec3(-0.10, 0.44, 0.18)), Some(vec3(0.16, 0.46, 0.20))], |m| {
                    robe(m);
                    m.taper(vec3(0.06, 0.26, 0.24), (0.15, 0.016), (0.15, 0.016), 0.13, TEAMC);
                    m.taper(vec3(0.06, 0.39, 0.24), (0.105, 0.016), (0.105, 0.016), 0.10, TEAMC);
                    m.taper(vec3(0.06, 0.49, 0.24), (0.15, 0.016), (0.13, 0.016), 0.13, TEAMC);
                });
                m.at(vec3(0.0, 0.27, -0.56), |m| {
                    crew(m, O, 0.0, &l, [None, None], robe);
                    quiver(m, 0.0);
                    arm(m, false, &l, 0.0, |m, h| bow(m, h, 0.34, WOOD));
                    arm(m, true, &l, 0.0, |m, h| { m.rod(h, h + vec3(0.0, -0.24, 0.0), 0.007, PALEWOOD); });
                });
                m.part(part::BODY);
                for x in [-0.27, 0.27] {
                    m.rod(vec3(x, 0.28, -0.60), vec3(x * 1.06, 1.30, -0.70), 0.012, WOOD);
                    m.spike(vec3(x * 1.06, 1.28, -0.70), vec3(x * 1.08, 1.45, -0.716), 0.028, 0.002, BRONZE);
                }
            });
        }
        ChariotWarrior => aegean_chariot(m0, false),
        GreatShield => {
            // From seals and frescoes: a shield shaped like an eight that hides the bearer from
            // chin to shin, a helmet of boar's tusks, a short kilt and a very long spear.
            let l = Look { tunic: SKIN, trim: GOLD, legs: SKIN, skin: SKIN };
            body(m0, &l, 0.0, false);
            m0.part(part::BODY).taper(vec3(0.0, 0.25, 0.0), (0.150, 0.115), (0.118, 0.090), 0.17, TEAMC);
            m0.cube(vec3(0.0, 0.25, 0.0), 0.312, 0.022, 0.242, LINEN);
            head(m0, SKIN, 0.0, Some(HAIR));
            m0.part(part::HEAD).taper(vec3(0.0, 0.58, -0.080), (0.060, 0.016), (0.085, 0.030), 0.24, HAIR);
            tusks(m0);
            // Dappled hide, bound at the waist, with a rib down the middle.
            m0.part(part::BODY).with(Mat4::from_translation(vec3(-0.06, 0.12, 0.215)) * Mat4::from_rotation_y(-0.18), |m| {
                for (y, r) in [(0.17, 0.205), (0.49, 0.185)] {
                    m.ball(vec3(0.0, y, 0.0), vec3(r, r + 0.01, 0.075), 12, p(0xe0cfae));
                    for (dx, dy, s) in [(-0.09, 0.05, 0.050), (0.08, -0.04, 0.056), (0.05, 0.10, 0.034), (-0.05, -0.10, 0.040)] {
                        m.ball(vec3(dx, y + dy, 0.052), vec3(s, s * 0.8, 0.018), 7, p(0x6d4327));
                    }
                }
                m.cube(vec3(0.0, 0.295, 0.0), 0.27, 0.05, 0.165, TEAMC);
                m.rod(vec3(0.0, 0.03, 0.070), vec3(0.0, 0.33, 0.092), 0.017, TEAMC).rod(vec3(0.0, 0.33, 0.092), vec3(0.0, 0.62, 0.068), 0.017, TEAMC);
            });
            arm(m0, false, &l, 0.0, |_, _| {});
            arm(m0, true, &l, 0.0, |m, h| {
                m.rod(h + vec3(0.0, 0.0, -0.50), h + vec3(0.0, 0.0, 0.80), 0.014, WOOD);
                m.spike(h + vec3(0.0, 0.0, 0.78), h + vec3(0.0, 0.0, 1.00), 0.034, 0.002, BRONZE);
            });
        }
        Maryannu => {
            m0.kind |= 1;
            m0.with(Mat4::from_scale(Vec3::splat(0.86)), |m| {
                car(m, p(0xc9b48e), p(0xe9dfc8), -0.54, 0.24);
                crew(m, vec3(-0.12, 0.27, -0.30), 0.0, &FOLK, [Some(vec3(-0.12, 0.42, 0.26)), Some(vec3(0.10, 0.42, 0.26))], |_| {});
                let l = Look { tunic: p(0x7a2f4e), trim: GOLD, legs: LINEN, skin: SKIN };
                m.at(vec3(0.10, 0.27, -0.50), |m| {
                    crew(m, O, 0.0, &l, [None, None], |m| { m.lathe(vec3(0.0, 0.84, 0.0), &[(0.108, 0.0), (0.108, 0.035)], 9, GOLD); });
                    arm(m, false, &l, 0.0, |m, h| bow(m, h, 0.30, p(0xc9a24e)));
                    arm(m, true, &l, 0.0, |m, h| { m.rod(h, h + vec3(0.0, -0.22, 0.0), 0.007, PALEWOOD); });
                });
                m.part(part::BODY).with(Mat4::from_translation(vec3(0.27, 0.34, -0.34)) * Mat4::from_rotation_x(0.5), |m| { m.lathe(O, &[(0.05, 0.0), (0.06, 0.34)], 7, TEAMC); });
            });
        }
        King => *m0 = king(Civ::Hatti),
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
            for z in [-0.36, 0.36] {
                for x in [-0.38, 0.38] {
                    m0.pivot(if z < 0.0 { part::AXLE_B } else { part::AXLE_F }, vec3(0.0, 0.18, z));
                    wheel(m0, vec3(x, 0.18, z), 0.18);
                }
            }
            m0.part(part::BODY).cube(vec3(0.0, 0.20, 0.0), 0.72, 0.10, 0.96, DARKWOOD);
            // Timber frame under raw hides.
            m0.taper(vec3(0.0, 0.30, 0.0), (0.32, 0.38), (0.25, 0.29), 1.22, p(0x8b6a4c));
            for i in 0..4 {
                let y = 0.36 + 0.30 * i as f32;
                let k = 1.0 - (y - 0.30) / 1.22 * 0.22;
                m0.cube(vec3(0.0, y, 0.0), 0.68 * k, 0.05, 0.80 * k, if i == 2 { TEAMC } else { WOOD });
            }
            m0.cube(vec3(0.0, 0.62, 0.345), 0.10, 0.12, 0.04, DARK).cube(vec3(0.0, 0.95, 0.325), 0.10, 0.12, 0.04, DARK);
            m0.cube(vec3(0.0, 1.50, 0.0), 0.74, 0.06, 0.80, WOOD);
            for (x, z, w, d) in [(0.0, 0.38, 0.74, 0.04), (0.0, -0.38, 0.74, 0.04), (0.35, 0.0, 0.04, 0.80), (-0.35, 0.0, 0.04, 0.80)] {
                m0.cube(vec3(x, 1.56, z), w, 0.20, d, p(0x9a7450));
            }
            for x in [-0.16, 0.16] {
                crew(m0, vec3(x, 1.52, 0.06 - x * 0.5), 0.0, &FOLK, [Some(vec3(-0.10, 0.60, 0.30)), Some(vec3(0.12, 0.58, 0.10))], |m| {
                    m.with(Mat4::from_translation(vec3(-0.10, 0.60, 0.30)) * Mat4::from_rotation_x(-FRAC_PI_2), |m| bow(m, O, 0.30, WOOD));
                });
            }
            m0.banner(vec3(-0.30, 1.56, -0.34), 0.95, 0.38, WOOD);
        }
        Gazelle => {
            m0.with(Mat4::from_scale(vec3(0.62, 0.72, 0.66)), |m| {
                horse(m, p(0xb98b58), p(0x6d4a2c), false);
                m.part(part::BODY).ball(vec3(0.0, 0.44, 0.0), vec3(0.135, 0.125, 0.36), 9, p(0xefe6d2));
                for s in [-1.0f32, 1.0] {
                    let (a, b, c) = (vec3(s * 0.04, 0.93, 0.42), vec3(s * 0.11, 1.12, 0.32), vec3(s * 0.07, 1.30, 0.34));
                    m.spike(a, b, 0.020, 0.014, p(0x3a2c22)).spike(b, c, 0.014, 0.003, p(0x3a2c22));
                }
            });
        }
        FishingBoat => {
            m0.kind |= 8;
            hull(m0, 0.56, 0.21, 0.13, 0.14, CEDAR, WOOD);
            let l = Look { tunic: LINEN, trim: TEAMC, legs: SKIN, skin: SKIN };
            crew(m0, vec3(0.0, 0.05, -0.12), 0.0, &l, [Some(vec3(-0.22, 0.46, 0.16)), Some(vec3(0.24, 0.50, 0.14))], |m| {
                m.lathe(vec3(0.0, 0.855, 0.0), &[(0.19, 0.0), (0.08, 0.04), (0.05, 0.09)], 10, THATCH);
                m.rod(vec3(0.24, 0.10, 0.14), vec3(0.24, 1.05, 0.14), 0.013, PALEWOOD);
            });
            m0.part(part::BODY).lathe(vec3(0.0, 0.06, 0.20), &[(0.09, 0.0), (0.12, 0.13)], 9, THATCH);
            for i in 0..4 {
                m0.ball(vec3(-0.05 + 0.035 * i as f32, 0.20, 0.17 + 0.03 * (i % 2) as f32), vec3(0.022, 0.018, 0.06), 6, Paint(0xb8c4c4, METAL));
            }
            // Net over the side.
            for i in 0..5 {
                m0.rod(vec3(-0.19, 0.17, -0.30 + 0.09 * i as f32), vec3(-0.30, -0.06, -0.32 + 0.10 * i as f32), 0.007, p(0xcbb98e));
            }
            for y in [0.12, 0.03] {
                m0.rod(vec3(-0.20 - (0.17 - y) * 0.45, y, -0.31), vec3(-0.20 - (0.17 - y) * 0.45, y, 0.08), 0.007, p(0xcbb98e));
            }
            oars(m0, 1, 0.20, 0.10, 0.30);
        }
        Caravan => {
            // Two donkeys in line with a driver between them, their packs roped over a cloth.
            for at in DONKEYS {
                m0.with(Mat4::from_translation(at) * Mat4::from_scale(Vec3::splat(0.68)), |m| {
                    horse(m, p(0x8d8073), p(0x3b332c), false);
                    m.part(part::BODY);
                    for s in [-1.0f32, 1.0] {
                        // Long ears and a pale muzzle.
                        m.spike(vec3(s * 0.035, 0.90, 0.45), vec3(s * 0.085, 1.12, 0.40), 0.030, 0.010, p(0x8d8073));
                        // A basket on each flank.
                        m.taper(vec3(s * 0.235, 0.36, -0.02), (0.075, 0.15), (0.090, 0.18), 0.26, THATCH);
                        m.taper(vec3(s * 0.235, 0.61, -0.02), (0.096, 0.19), (0.096, 0.19), 0.025, DARKWOOD);
                    }
                    m.ball(vec3(0.0, 0.795, 0.755), vec3(0.040, 0.044, 0.05), 7, p(0xcfc3b2));
                    m.taper(vec3(0.0, 0.52, -0.02), (0.165, 0.23), (0.140, 0.23), 0.155, TEAMC);
                });
            }
            let l = Look { tunic: p(0xc2a878), trim: TEAMC, legs: SKIN, skin: SKIN };
            m0.at(vec3(0.36, 0.0, 0.18), |m| {
                body(m, &l, 0.0, false);
                m.part(part::BODY).taper(vec3(0.0, 0.16, 0.0), (0.160, 0.122), (0.118, 0.090), 0.25, p(0xc2a878));
                head(m, SKIN, 0.0, Some(HAIR));
                m.part(part::HEAD).lathe(vec3(0.0, 0.83, 0.0), &[(0.112, 0.0), (0.112, 0.035)], 10, TEAMC);
                m.taper(vec3(0.0, 0.615, 0.072), (0.020, 0.012), (0.068, 0.040), 0.14, HAIR);
                arm(m, false, &l, 0.0, |_, _| {});
                arm(m, true, &l, 0.0, |m, h| { m.rod(h + vec3(0.0, -0.34, 0.03), h + vec3(0.0, 0.62, 0.0), 0.013, WOOD); });
            });
        }
        OxCart => {
            // Two oxen under one yoke, a bed of planks on solid wheels, and a household in it.
            for (x, coat) in [(-0.21f32, p(0xb08a5e)), (0.21, p(0x8a5f3f))] {
                m0.with(Mat4::from_translation(vec3(x, 0.0, 0.50)) * Mat4::from_scale(Vec3::splat(0.86)), |m| ox(m, coat));
            }
            m0.part(part::BODY).rod(vec3(-0.36, 0.60, 0.78), vec3(0.36, 0.60, 0.78), 0.028, WOOD).rod(vec3(0.0, 0.30, -0.30), vec3(0.0, 0.58, 0.80), 0.026, WOOD);
            m0.pivot(part::AXLE_B, vec3(0.0, 0.24, -0.50));
            for s in [-1.0f32, 1.0] {
                m0.with(Mat4::from_translation(vec3(s * 0.40 - 0.03, 0.24, -0.50)) * Mat4::from_rotation_z(-FRAC_PI_2), |m| {
                    m.lathe(O, &[(0.24, 0.0), (0.24, 0.06)], 14, WOOD);
                    for q in [-0.09, 0.09] {
                        m.cube(vec3(q, -0.012, 0.0), 0.045, 0.084, 0.40, DARKWOOD);
                    }
                    m.lathe(vec3(0.0, -0.03, 0.0), &[(0.045, 0.0), (0.045, 0.12)], 8, DARKWOOD);
                });
            }
            let m = m0.part(part::BODY);
            m.rod(vec3(-0.46, 0.24, -0.50), vec3(0.46, 0.24, -0.50), 0.026, DARKWOOD);
            m.cube(vec3(0.0, 0.29, -0.50), 0.66, 0.045, 0.98, WOOD);
            // Sides of wattle between posts.
            for (a, b) in [(vec3(-0.33, 0.33, -0.99), vec3(-0.33, 0.33, -0.01)), (vec3(0.33, 0.33, -0.99), vec3(0.33, 0.33, -0.01)), (vec3(-0.33, 0.33, -0.01), vec3(0.33, 0.33, -0.01)), (vec3(-0.33, 0.33, -0.99), vec3(0.33, 0.33, -0.99))] {
                for k in 0..4 {
                    let y = Vec3::Y * (0.03 + 0.065 * k as f32);
                    m.rod(a + y, b + y, 0.030, if k % 2 == 0 { THATCH } else { p(0xa98a54) });
                }
                for t in [0.0, 0.33, 0.67, 1.0] {
                    let q = a.lerp(b, t);
                    m.rod(q - Vec3::Y * 0.04, q + Vec3::Y * 0.30, 0.020, DARKWOOD);
                }
            }
            // Bedding, a jar, and those who sit among it.
            m.ball(vec3(0.17, 0.46, -0.82), vec3(0.14, 0.13, 0.14), 8, p(0x9c4a3a)).ball(vec3(-0.18, 0.44, -0.84), vec3(0.13, 0.11, 0.13), 8, LINEN);
            m.lathe(vec3(-0.20, 0.34, -0.14), &[(0.05, 0.0), (0.10, 0.12), (0.09, 0.22), (0.045, 0.28), (0.06, 0.31)], 10, BRICK);
            for (at, size, robe) in [(vec3(0.12, 0.16, -0.24), 0.84, p(0xb9a27a)), (vec3(-0.12, 0.16, -0.52), 0.84, TEAMC), (vec3(0.15, 0.24, -0.55), 0.56, p(0xcfb98c))] {
                m.with(Mat4::from_translation(at) * Mat4::from_scale(Vec3::splat(size)), |m| {
                    let l = Look { tunic: robe, trim: LINEN, legs: robe, skin: SKIN };
                    crew(m, O, 0.0, &l, [Some(vec3(-0.10, 0.48, 0.16)), Some(vec3(0.10, 0.48, 0.16))], |m| {
                        m.taper(vec3(0.0, 0.58, -0.075), (0.085, 0.035), (0.095, 0.045), 0.24, HAIR);
                    });
                });
            }
        }
        Merchantman | IngotShip => {
            // Broad and high-sided, after the wreck at Uluburun and the ships in the tomb of Kenamun.
            let copper = k == IngotShip;
            m0.kind |= 8;
            hull(m0, if copper { 0.98 } else { 0.92 }, 0.36, 0.26, 0.16, if copper { p(0x7c4a2c) } else { CEDAR }, WOOD);
            m0.part(part::BODY);
            for z in [-0.90, 0.90] {
                m0.taper(vec3(0.0, 0.10, z), (0.035, 0.05), (0.025, 0.035), 0.62, DARKWOOD);
            }
            // Wickerwork screen along the rails.
            for s in [-1.0f32, 1.0] {
                for i in 0..9 {
                    let z = -0.56 + 0.14 * i as f32;
                    let x = s * 0.36 * (1.0 - (z.abs() / 0.92).powf(2.6)) * 0.97;
                    m0.rod(vec3(x, 0.24, z), vec3(x, 0.42, z), 0.012, PALEWOOD);
                }
                m0.rod(vec3(s * 0.33, 0.41, -0.56), vec3(s * 0.33, 0.41, 0.56), 0.014, PALEWOOD);
                m0.rod(vec3(s * 0.33, 0.33, -0.56), vec3(s * 0.33, 0.33, 0.56), 0.012, PALEWOOD);
            }
            for (x, z) in [(-0.12, 0.42), (0.06, 0.48), (0.16, 0.34), (-0.02, 0.32)] {
                m0.lathe(vec3(x, 0.16, z), &[(0.02, 0.0), (0.065, 0.09), (0.060, 0.17), (0.028, 0.21), (0.034, 0.24)], 8, p(0xb9744a));
            }
            if copper {
                // Rows of ingots laid like shingles from end to end, as they lay at Uluburun.
                for (z, n) in [(-0.36, 5), (-0.12, 6), (0.14, 6)] {
                    for i in 0..n {
                        for x in [-0.12f32, 0.12] {
                            ingot(m0, vec3(x, 0.16 + 0.043 * i as f32, z + 0.012 * (i % 2) as f32), 0.105);
                        }
                    }
                }
                m0.spike(vec3(0.0, 0.70, 0.90), vec3(0.0, 0.92, 0.98), 0.040, 0.016, GOLD);
            } else {
                for i in 0..3 {
                    ingot(m0, vec3(0.0, 0.16 + 0.05 * i as f32, -0.34), 0.13);
                }
            }
            crew(m0, vec3(0.14, 0.16, -0.62), 0.0, &FOLK, [Some(vec3(-0.14, 0.40, 0.14)), Some(vec3(0.20, 0.46, 0.02))], |_| {});
            rig(m0, 1.45, 0.56, 0.74, false);
            steer(m0, 0.34, -0.72);
        }
        Galley => {
            // Long, low and open, like the ships painted at Kynos: a bird's head on the stem.
            m0.kind |= 8;
            hull(m0, 1.02, 0.23, 0.17, 0.20, PITCH, WOOD);
            m0.part(part::BODY).taper(vec3(0.0, 0.12, 0.98), (0.030, 0.05), (0.022, 0.035), 0.50, DARKWOOD);
            m0.ball(vec3(0.0, 0.66, 1.00), vec3(0.05, 0.06, 0.08), 8, TEAMC);
            m0.spike(vec3(0.0, 0.66, 1.05), vec3(0.0, 0.73, 1.22), 0.028, 0.004, TEAMC);
            m0.spike(vec3(0.0, 0.15, -0.94), vec3(0.0, 0.56, -1.12), 0.045, 0.025, DARKWOOD);
            for s in [-1.0f32, 1.0] {
                m0.rod(vec3(s * 0.21, 0.30, -0.62), vec3(s * 0.21, 0.30, 0.62), 0.014, TEAMC);
                for i in 0..8 {
                    m0.rod(vec3(s * 0.21, 0.15, -0.60 + 0.17 * i as f32), vec3(s * 0.21, 0.30, -0.60 + 0.17 * i as f32), 0.010, WOOD);
                }
            }
            m0.cube(vec3(0.0, 0.17, 0.70), 0.26, 0.05, 0.30, WOOD);
            for (x, z, yaw) in [(0.0, 0.70, 0.0), (-0.08, 0.34, -0.5), (0.09, -0.36, 0.6)] {
                crew(m0, vec3(x, if z > 0.6 { 0.22 } else { 0.11 }, z), yaw, &FOLK, [Some(vec3(-0.10, 0.60, 0.30)), Some(vec3(0.12, 0.58, 0.10))], |m| {
                    m.lathe(vec3(0.0, 0.82, 0.0), &[(0.115, 0.0), (0.10, 0.06), (0.02, 0.12)], 8, LEATHER);
                    m.with(Mat4::from_translation(vec3(-0.10, 0.60, 0.30)) * Mat4::from_rotation_x(-FRAC_PI_2), |m| bow(m, O, 0.27, WOOD));
                });
            }
            rig(m0, 1.25, 0.48, 0.56, true);
            oars(m0, 7, 0.22, 0.15, 0.46);
            steer(m0, 0.22, -0.84);
        }
        BoardingShip => {
            // The king's ships at Medinet Habu: high bulwarks and a lion's head on the prow.
            m0.kind |= 8;
            hull(m0, 1.00, 0.30, 0.27, 0.12, p(0x9b6a3f), WOOD);
            m0.part(part::BODY);
            for s in [-1.0f32, 1.0] {
                for i in 0..6 {
                    let z = -0.50 + 0.20 * i as f32;
                    let x = s * 0.30 * (1.0 - (z.abs() / 1.00).powf(2.6));
                    m0.taper(vec3(x + s * 0.012, 0.17, z), (0.014, 0.075), (0.014, 0.075), 0.14, TEAMC);
                    m0.taper(vec3(x + s * 0.012, 0.31, z), (0.014, 0.075), (0.012, 0.035), 0.06, TEAMC);
                }
            }
            m0.spike(vec3(0.0, 0.24, 0.90), vec3(0.0, 0.42, 1.10), 0.075, 0.065, CEDAR);
            m0.ball(vec3(0.0, 0.46, 1.13), vec3(0.10, 0.10, 0.11), 9, GOLD);
            m0.cube(vec3(0.0, 0.40, 1.23), 0.08, 0.07, 0.07, GOLD);
            for s in [-1.0, 1.0] {
                m0.ball(vec3(s * 0.075, 0.55, 1.09), Vec3::splat(0.028), 6, GOLD);
            }
            m0.spike(vec3(0.0, 0.24, -0.90), vec3(0.0, 0.52, -1.10), 0.055, 0.030, CEDAR);
            // Raised fighting platforms fore and aft.
            for z in [-0.68, 0.66] {
                m0.cube(vec3(0.0, 0.18, z), 0.36, 0.14, 0.30, WOOD);
            }
            let l = Look { tunic: LINEN, trim: TEAMC, legs: SKIN, skin: SKIN };
            for (x, z, yaw) in [(-0.10, -0.30, -0.6), (0.11, -0.12, 0.7), (-0.11, 0.24, -0.4)] {
                crew(m0, vec3(x, 0.16, z), yaw, &l, [Some(vec3(-0.18, 0.44, 0.14)), Some(vec3(0.20, 0.50, 0.12))], |m| {
                    m.rod(vec3(0.20, 0.05, 0.12), vec3(0.20, 1.20, 0.16), 0.012, PALEWOOD).spike(vec3(0.20, 1.18, 0.16), vec3(0.20, 1.34, 0.165), 0.026, 0.002, BRONZE);
                    m.taper(vec3(-0.20, 0.24, 0.17), (0.11, 0.014), (0.11, 0.014), 0.26, LINEN);
                    m.taper(vec3(-0.20, 0.50, 0.17), (0.11, 0.014), (0.05, 0.012), 0.09, LINEN);
                });
            }
            // The one with the grappling hook.
            m0.at(vec3(0.0, 0.32, 0.66), |m| {
                crew(m, O, 0.0, &l, [Some(vec3(-0.16, 0.42, 0.18)), None], |_| {});
                arm(m, true, &l, 0.0, |m, h| {
                    m.rod(h, h + vec3(0.0, 0.0, 0.40), 0.009, p(0xcbb98e));
                    for a in 0..4 {
                        let (s, c) = (a as f32 * FRAC_PI_2).sin_cos();
                        let e = h + vec3(0.0, 0.0, 0.40);
                        m.spike(e, e + vec3(s * 0.08, c * 0.08, -0.05), 0.013, 0.003, BRONZE);
                    }
                });
            });
            rig(m0, 1.35, 0.54, 0.60, true);
            oars(m0, 5, 0.28, 0.14, 0.44);
            steer(m0, 0.28, -0.80);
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
    if late { Arch { wall: PLASTER, base: BRICK, roof: p(0xc79a62), beam: DARKWOOD } } else { Arch { wall: MUD, base: STONE, roof: THATCH, beam: WOOD } }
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
/// Flat-roofed house of mud brick.
fn house(m: &mut Model, at: Vec3, w: f32, d: f32, h: f32, rh: f32, k: &Arch) {
    m.at(at, |m| {
        m.taper(vec3(0.0, -0.4, 0.0), (w / 2.0 + 0.05, d / 2.0 + 0.05), (w / 2.0 + 0.03, d / 2.0 + 0.03), 0.52, k.base);
        m.taper(vec3(0.0, 0.12, 0.0), (w / 2.0, d / 2.0), (w / 2.0 - 0.02, d / 2.0 - 0.02), h - 0.12, k.wall);
        for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            m.cube(vec3(x * (w / 2.0 - 0.02), 0.1, z * (d / 2.0 - 0.02)), 0.09, h - 0.08, 0.09, k.beam);
        }
        // Flat roof of beaten earth on poles, behind a low parapet.
        m.cube(vec3(0.0, h - 0.02, 0.0), w - 0.04, 0.05, d - 0.04, EARTH);
        let (hx, hz) = (w / 2.0, d / 2.0);
        for s in [-1.0f32, 1.0] {
            m.cube(vec3(s * (hx - 0.035), h, 0.0), 0.09, 0.15, d + 0.02, k.wall);
            m.cube(vec3(0.0, h, s * (hz - 0.035)), w + 0.02, 0.15, 0.09, k.wall);
            m.cube(vec3(s * (hx - 0.035), h + 0.15, 0.0), 0.11, 0.025, d + 0.04, k.base);
            m.cube(vec3(0.0, h + 0.15, s * (hz - 0.035)), w + 0.04, 0.025, 0.11, k.base);
        }
        let n = (w / 0.24) as i32;
        for i in 0..=n {
            let x = -hx + 0.08 + (w - 0.16) * i as f32 / n as f32;
            m.rod(vec3(x, h - 0.07, -hz - 0.07), vec3(x, h - 0.07, hz + 0.07), 0.022, k.beam);
        }
        // A room or an awning on the roof, where people slept in summer.
        if rh > 0.44 {
            let (rw, rd) = (w * 0.42, (d * 0.42).min(0.8));
            let c = vec3(-w * 0.20, h, -d * 0.18);
            m.cube(c, rw, rh * 0.86, rd, k.wall);
            m.cube(c + vec3(0.0, rh * 0.86, 0.0), rw + 0.07, 0.05, rd + 0.07, k.base);
            m.cube(c + vec3(0.0, 0.03, rd / 2.0), 0.14, rh * 0.55, 0.02, DARK);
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
            // Storeyed blocks round a pillared porch, on a stone terrace.
            b.taper(vec3(0.0, -0.4, 0.0), (1.90, 1.90), (1.84, 1.84), 0.52, k.base);
            house(b, vec3(-0.72, 0.08, -0.62), 1.95, 1.95, 1.22, 0.62, &k);
            house(b, vec3(0.96, 0.08, -0.80), 1.35, 1.60, 0.92, 0.30, &k);
            house(b, vec3(-0.80, 1.22, -0.80), 1.15, 1.10, 0.66, 0.30, &k);
            band(b, vec3(-0.72, 1.00, -0.62), 0.985, 0.985, 0.16, TEAMC);
            // Porch: red columns that taper downward, as in the palaces of Crete.
            b.cube(vec3(0.0, -0.3, 1.86), 1.3, 0.30, 0.24, k.base);
            for i in 0..4 {
                let x = -0.75 + 0.5 * i as f32;
                b.lathe(vec3(x, 0.10, 0.98), &[(0.085, 0.0), (0.060, 0.05), (0.082, 0.74), (0.120, 0.80), (0.120, 0.86)], 10, p(0x9c3b26));
            }
            b.cube(vec3(0.0, 0.95, 0.68), 1.95, 0.10, 0.80, k.beam);
            b.cube(vec3(0.0, 1.05, 0.68), 2.02, 0.08, 0.86, k.wall);
            b.cube(vec3(0.0, 0.96, 1.085), 1.9, 0.09, 0.02, TEAMC);
            door(b, vec3(-0.25, 0.12, 0.38), 0.46, 0.64, k.beam);
            for (x, z) in [(0.62, 0.02), (1.30, 0.02)] {
                window(b, vec3(x, 0.52, z), 0.0, k.beam);
            }
            for s in [-1.0, 1.0] {
                brazier(b, vec3(s * 1.05, 0.12, 1.45));
            }
            pots(b, vec3(-1.45, 0.12, 0.95), 4, 0.13);
            pots(b, vec3(1.40, 0.12, 0.55), 5, 0.17);
            b.banner(vec3(1.30, 0.1, 1.30), 2.0, 0.62, k.beam);
            b.banner(vec3(-1.55, 0.1, 1.55), 2.0, 0.62, k.beam);
            if late {
                // Stone horns along the edge of the roof.
                for x in [-1.42, -0.72, -0.02] {
                    b.cube(vec3(x, 1.47, 0.32), 0.26, 0.05, 0.10, PLASTER);
                    for s in [-1.0, 1.0] {
                        b.taper(vec3(x + s * 0.095, 1.50, 0.32), (0.035, 0.045), (0.008, 0.02), 0.19, PLASTER);
                    }
                }
            }
        }
        Dwelling => {
            if late {
                house(b, vec3(-0.1, 0.0, -0.08), 1.15, 1.30, 0.80, 0.66, &k);
                house(b, vec3(0.62, 0.0, 0.10), 0.50, 0.86, 0.5, 0.26, &k);
                door(b, vec3(-0.1, 0.10, 0.57), 0.28, 0.46, k.beam);
                window(b, vec3(0.30, 0.52, 0.57), 0.0, k.beam);
            } else {
                house(b, vec3(-0.12, 0.0, -0.16), 1.20, 1.00, 0.62, 0.0, &k);
                door(b, vec3(-0.30, 0.08, 0.34), 0.26, 0.42, k.beam);
                window(b, vec3(0.18, 0.36, 0.34), 0.0, k.beam);
                // Reed awning over the yard.
                for x in [-0.02, 0.70] {
                    b.post(vec3(x, -0.2, 0.88), 0.030, 0.66, k.beam);
                }
                b.with(Mat4::from_translation(vec3(0.34, 0.50, 0.62)) * Mat4::from_rotation_x(0.16), |m| { m.cube(O, 0.86, 0.035, 0.62, THATCH); });
            }
            pots(b, vec3(0.44, 0.0, 0.70), 3, 0.09);
            // A clay oven by the wall.
            b.lathe(vec3(-0.76, 0.0, 0.62), &[(0.17, 0.0), (0.17, 0.10), (0.10, 0.22), (0.06, 0.24)], 9, p(0xa8683f));
            b.cube(vec3(if late { -0.1 } else { -0.30 }, if late { 0.57 } else { 0.53 }, if late { 0.60 } else { 0.37 }), 0.38, 0.06, 0.03, TEAMC);
        }
        Granary => {
            // Beehive silos filled from the top and emptied by a hatch, as Egyptian tomb models show.
            b.taper(vec3(0.0, -0.4, 0.0), (0.98, 0.98), (0.94, 0.94), 0.46, k.base);
            for (x, z) in [(-0.44, -0.44), (0.44, -0.44), (-0.44, 0.40), (0.44, 0.40)] {
                b.lathe(vec3(x, 0.06, z), &[(0.41, 0.0), (0.42, 0.26), (0.37, 0.58), (0.25, 0.86), (0.13, 0.99), (0.10, 1.00)], 14, k.wall);
                b.lathe(vec3(x, 1.05, z), &[(0.13, 0.0), (0.13, 0.05)], 10, k.beam);
                b.lathe(vec3(x, 0.60, z), &[(0.385, 0.0), (0.375, 0.07)], 14, TEAMC);
                if z > 0.0 {
                    b.cube(vec3(x, 0.10, z + 0.40), 0.20, 0.24, 0.05, k.beam).cube(vec3(x, 0.13, z + 0.42), 0.14, 0.17, 0.05, DARK);
                }
            }
            b.rod(vec3(-0.10, 0.06, 0.92), vec3(-0.10, 1.02, 0.30), 0.02, k.beam).rod(vec3(0.10, 0.06, 0.92), vec3(0.10, 1.02, 0.30), 0.02, k.beam);
            for i in 0..6 {
                let t = 0.10 + i as f32 * 0.16;
                b.rod(vec3(-0.10, 0.06 + 0.96 * t, 0.92 - 0.62 * t), vec3(0.10, 0.06 + 0.96 * t, 0.92 - 0.62 * t), 0.014, k.beam);
            }
            for (x, z) in [(0.76, 0.86), (0.90, 0.70), (-0.80, 0.88)] {
                b.ball(vec3(x, 0.14, z), vec3(0.10, 0.12, 0.10), 8, p(0xd6bd84));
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
            b.cube(vec3(0.45, 0.26, 0.62), 0.36, 0.08, 0.15, PALE);
            b.spike(vec3(0.62, 0.30, 0.62), vec3(0.80, 0.32, 0.62), 0.05, 0.01, PALE);
            pots(b, vec3(1.0, 0.0, 0.55), 2, 0.12);
            for i in 0..4 {
                b.rod(vec3(-1.05 + 0.13 * i as f32, 0.0, 0.92), vec3(-1.05 + 0.13 * i as f32, 0.55, 0.78), 0.012, PALEWOOD);
                b.taper(vec3(-1.05 + 0.13 * i as f32, 0.52, 0.78), (0.012, 0.03), (0.002, 0.004), 0.16, PALE);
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
            b.rod(vec3(0.85, 0.72, 0.35), vec3(1.55, 0.72, 0.35), 0.07, WOOD);
            wheel(b, vec3(0.32, 0.22, 0.92), 0.22);
            wheel(b, vec3(0.44, 0.22, 0.98), 0.22);
            logs(b, vec3(0.95, 0.0, 0.95), 1.4, 0.8);
            // A ram's bronze-shod head on trestles, and a hide stretched to dry.
            for x in [-1.15, -0.55] {
                b.cube(vec3(x, 0.0, 0.92), 0.08, 0.22, 0.30, k.beam);
            }
            b.rod(vec3(-1.35, 0.29, 0.92), vec3(-0.30, 0.29, 0.92), 0.085, WOOD);
            b.spike(vec3(-0.32, 0.29, 0.92), vec3(-0.02, 0.29, 0.92), 0.105, 0.03, BRONZE);
            for x in [-1.32, -0.88] {
                b.post(vec3(x, -0.1, 1.28), 0.022, 0.78, k.beam);
            }
            b.cube(vec3(-1.10, 0.16, 1.28), 0.36, 0.44, 0.02, p(0x8b6a4c));
            b.cube(vec3(-0.55, 0.84, 0.48), 1.0, 0.11, 0.03, TEAMC);
        }
        Harbour => {
            // Floor at the origin, a little above the water; the quay faces +z.
            b.taper(vec3(0.0, -1.1, -0.66), (1.46, 0.78), (1.42, 0.74), 1.12, k.base);
            house(b, vec3(-0.62, 0.0, -0.78), 1.45, 1.05, 0.78, 0.46, &k);
            door(b, vec3(-0.62, 0.02, -0.25), 0.44, 0.52, k.beam);
            for (x, w) in [(0.0f32, 0.92f32), (1.12, 0.52)] {
                for i in 0..8 {
                    b.cube(vec3(x, -0.03, 0.18 + 0.175 * i as f32), w, 0.06, 0.155, if i % 2 == 0 { WOOD } else { PALEWOOD });
                }
                for z in [0.35, 0.90, 1.40] {
                    for s in [-1.0, 1.0] {
                        b.post(vec3(x + s * w / 2.0, -1.0, z), 0.050, 1.16, k.beam);
                    }
                }
            }
            for (x, z) in [(0.46, 1.40), (-0.46, 1.40)] {
                b.lathe(vec3(x, 0.14, z), &[(0.060, 0.0), (0.060, 0.05)], 8, LINEN);
            }
            // Cargo: jars, copper and a net hung to dry.
            pots(b, vec3(0.42, 0.02, -0.55), 5, 0.17);
            for i in 0..3 {
                ingot(b, vec3(0.98, 0.02 + 0.045 * i as f32, -0.42), 0.16);
            }
            for x in [-1.32, -0.56] {
                b.rod(vec3(x, -0.6, 0.42), vec3(x, 0.66, 0.42), 0.026, k.beam);
            }
            b.rod(vec3(-1.36, 0.62, 0.42), vec3(-0.52, 0.62, 0.42), 0.018, k.beam);
            for i in 0..8 {
                b.rod(vec3(-1.30 + 0.10 * i as f32, 0.61, 0.42), vec3(-1.27 + 0.10 * i as f32, 0.12, 0.46), 0.006, p(0xcbb98e));
            }
            for y in [0.50, 0.38, 0.26] {
                b.rod(vec3(-1.30, y, 0.44), vec3(-0.58, y, 0.44), 0.006, p(0xcbb98e));
            }
            b.cube(vec3(-0.62, 0.66, -0.235), 0.8, 0.09, 0.03, TEAMC);
            b.banner(vec3(1.30, 0.0, -1.25), 1.75, 0.55, k.beam);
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
            // The god's house: a sealed room behind a porch, under a flaring cornice.
            b.taper(vec3(0.0, 1.23, -0.22), (0.84, 0.66), (0.80, 0.62), 0.98, PLASTER);
            band(b, vec3(0.0, 1.98, -0.22), 0.815, 0.635, 0.14, TEAMC);
            b.taper(vec3(0.0, 2.21, -0.22), (0.80, 0.62), (0.93, 0.75), 0.17, BRICK);
            b.cube(vec3(0.0, 2.38, -0.22), 1.90, 0.05, 1.54, PLASTER);
            b.cube(vec3(0.0, 1.23, 0.42), 0.40, 0.66, 0.05, DARK);
            b.ball(vec3(0.0, 1.42, 0.45), vec3(0.09, 0.13, 0.05), 8, FIRE);
            for s in [-1.0, 1.0] {
                b.cube(vec3(s * 0.25, 1.23, 0.44), 0.10, 0.74, 0.08, BRICK);
                b.lathe(vec3(s * 0.56, 1.23, 0.72), &[(0.11, 0.0), (0.075, 0.05), (0.070, 0.80), (0.115, 0.92)], 9, PLASTER);
            }
            b.cube(vec3(0.0, 1.97, 0.42), 0.64, 0.07, 0.10, BRICK);
            b.cube(vec3(0.0, 2.15, 0.62), 1.46, 0.10, 0.46, BRICK);
            // Winged sun disc: a sign that Egypt, Hatti and Assyria all used.
            b.with(Mat4::from_translation(vec3(0.0, 2.52, 0.60)) * Mat4::from_rotation_x(FRAC_PI_2 - 0.35), |m| { m.lathe(O, &[(0.23, 0.0), (0.23, 0.06)], 18, GOLD); });
            for s in [-1.0f32, 1.0] {
                for i in 0..3 {
                    let f = i as f32;
                    b.spike(vec3(s * 0.20, 2.56 - 0.07 * f, 0.61), vec3(s * (0.84 - 0.17 * f), 2.62 - 0.13 * f, 0.55), 0.052, 0.020, GOLD);
                }
                // Horned corners.
                for z in [-0.90, 0.46] {
                    b.taper(vec3(s * 0.86, 2.42, z), (0.08, 0.08), (0.02, 0.02), 0.26, PLASTER);
                }
            }
            for (x, z) in [(-1.6, -1.6), (1.6, -1.6), (1.6, 1.6), (-1.6, 1.6)] {
                b.at(vec3(x, 0.32, z), |m| brazier(m, O));
            }
        }
        Tent => {
            // The king's tent stands in the middle of the camp, a long room and a porch.
            let cloth = p(0xd8c49a);
            b.taper(vec3(0.0, 0.0, -0.25), (0.98, 0.72), (0.95, 0.69), 0.66, cloth);
            for i in 0..7 {
                b.cube(vec3(-0.84 + 0.28 * i as f32, 0.0, 0.455), 0.10, 0.66, 0.03, TEAMC);
                b.cube(vec3(-0.84 + 0.28 * i as f32, 0.0, -0.955), 0.10, 0.66, 0.03, TEAMC);
            }
            for s in [-1.0f32, 1.0] {
                for i in 0..4 {
                    b.cube(vec3(s * 0.965, 0.0, -0.75 + 0.33 * i as f32), 0.03, 0.66, 0.10, TEAMC);
                }
            }
            // Roof in two pitches, with a scalloped edge and gilded poles.
            b.taper(vec3(0.0, 0.64, -0.25), (1.14, 0.88), (0.80, 0.40), 0.34, TEAMC);
            b.taper(vec3(0.0, 0.98, -0.25), (0.80, 0.40), (0.60, 0.03), 0.34, cloth);
            b.taper(vec3(0.0, 0.60, -0.25), (1.15, 0.89), (1.15, 0.89), 0.055, GOLD);
            for x in [-0.60, 0.60] {
                b.rod(vec3(x, 1.2, -0.25), vec3(x, 1.52, -0.25), 0.020, WOOD);
                b.ball(vec3(x, 1.55, -0.25), Vec3::splat(0.055), 8, GOLD);
            }
            b.cube(vec3(0.0, 0.0, 0.475), 0.44, 0.58, 0.03, DARK);
            b.spike(vec3(-0.20, 0.56, 0.50), vec3(-0.30, 0.04, 0.52), 0.05, 0.03, cloth).spike(vec3(0.20, 0.56, 0.50), vec3(0.30, 0.04, 0.52), 0.05, 0.03, cloth);
            // Porch on four poles.
            for (x, z) in [(-0.52, 1.18), (0.52, 1.18), (-0.52, 0.62), (0.52, 0.62)] {
                b.post(vec3(x, -0.1, z), 0.030, 0.86, GOLD);
            }
            b.taper(vec3(0.0, 0.74, 0.88), (0.64, 0.44), (0.58, 0.36), 0.09, TEAMC);
            b.taper(vec3(0.0, 0.72, 0.88), (0.65, 0.45), (0.65, 0.45), 0.03, GOLD);
            // A carpet to the door and a chair on it.
            b.cube(vec3(0.0, -0.02, 0.92), 0.70, 0.045, 0.90, p(0x8c2f28));
            b.cube(vec3(0.0, -0.02, 0.92), 0.54, 0.052, 0.76, p(0xc08a3e));
            b.cube(vec3(0.0, 0.02, 0.72), 0.24, 0.22, 0.22, GOLD).cube(vec3(0.0, 0.24, 0.63), 0.24, 0.24, 0.04, GOLD);
            // Ropes and pegs.
            for s in [-1.0f32, 1.0] {
                for z in [-0.95, -0.25, 0.45] {
                    b.rod(vec3(s * 1.12, 0.64, z), vec3(s * 1.42, 0.0, z * 1.15), 0.010, LEATHER);
                    b.post(vec3(s * 1.42, -0.1, z * 1.15), 0.022, 0.20, WOOD);
                }
                brazier(b, vec3(s * 0.92, 0.0, 1.14));
            }
            b.banner(vec3(-1.28, 0.0, 1.05), 1.7, 0.55, WOOD);
            b.banner(vec3(1.28, 0.0, 1.05), 1.7, 0.55, WOOD);
            pots(b, vec3(1.18, 0.0, -1.18), 3, 0.12);
            if late {
                logs(b, vec3(-1.15, 0.0, -1.20), 1.2, 0.5);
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
/// Egyptian shields set up side by side: straight below, round at the top, faced with hide.
fn shields() -> Model {
    let mut m = Model::default();
    let hides = [p(0xe2d3b4), p(0x8a5a36), p(0xc9b48c), p(0x5a3b28)];
    m.rod(vec3(-0.5, 0.42, -0.10), vec3(0.5, 0.42, -0.10), 0.025, DARKWOOD);
    for (i, x) in [-0.375f32, -0.125, 0.125, 0.375].into_iter().enumerate() {
        m.rod(vec3(x, -0.25, -0.30), vec3(x, 0.50, -0.08), 0.02, WOOD);
        let hide = hides[i];
        let spots = hides[(i + 1) % 4];
        m.with(Mat4::from_translation(vec3(x, -0.03, 0.02 * (i % 2) as f32)) * Mat4::from_rotation_x(-0.13), |m| {
            m.with(Mat4::from_translation(vec3(0.0, 0.52, 0.0)) * Mat4::from_rotation_x(FRAC_PI_2), |m| {
                m.lathe(vec3(0.0, -0.02, 0.0), &[(0.128, 0.0), (0.128, 0.035), (0.11, 0.045)], 14, TEAMC);
                m.lathe(vec3(0.0, 0.012, 0.0), &[(0.106, 0.0), (0.100, 0.022)], 14, hide);
            });
            m.taper(vec3(0.0, 0.0, 0.0), (0.105, 0.018), (0.128, 0.020), 0.53, TEAMC);
            m.taper(vec3(0.0, 0.025, 0.014), (0.084, 0.018), (0.105, 0.018), 0.50, hide);
            for (a, b, r) in [(-0.03f32, 0.14f32, 0.040f32), (0.045, 0.30, 0.034), (-0.04, 0.42, 0.030)] {
                m.ball(vec3(a, b, 0.030), vec3(r, r * 1.3, 0.006), 8, spots);
            }
            m.ball(vec3(0.0, 0.52, 0.030), vec3(0.028, 0.028, 0.014), 8, BRONZE);
        });
    }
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
/// Fish breaking the surface, with gulls above to show where they are.
fn shoal(i: u8) -> Model {
    let mut m = Model::default();
    m.kind = 8;
    let silver = Paint(0xb4c6c8, METAL);
    for j in 0..9 {
        let a = j as f32 * 2.39 + i as f32;
        let r = 0.10 + 0.036 * j as f32;
        let leap = if j % 3 == 0 { 0.10 } else { 0.012 };
        m.with(Mat4::from_translation(vec3(a.cos() * r, leap, a.sin() * r)) * Mat4::from_rotation_y(a * 1.3) * Mat4::from_rotation_x(if j % 3 == 0 { -0.5 } else { 0.0 }), |m| {
            m.ball(O, vec3(0.026, 0.034, 0.105), 7, silver);
            m.taper(vec3(0.0, -0.035, -0.12), (0.005, 0.026), (0.005, 0.036), 0.07, p(0x6f8a92));
        });
        m.around(7, 0.0, a, |m, k| {
            if (k + j) % 3 != 0 {
                m.at(vec3(a.cos() * r, 0.004, a.sin() * r), |m| { m.with(Mat4::from_rotation_y(k as f32 * 0.9), |m| { m.cube(vec3(0.0, 0.0, 0.10), 0.055, 0.006, 0.010, p(0xdfe9e8)); }); });
            }
        });
    }
    m.part(part::CLOTH);
    for (j, (x, y, z)) in [(-0.22f32, 0.78f32, 0.10f32), (0.24, 0.98, -0.16)].into_iter().enumerate() {
        m.turned(vec3(x, y, z), j as f32 * 2.2 + i as f32, |m| {
            for s in [-1.0f32, 1.0] {
                let q = [vec3(0.0, 0.0, 0.03), vec3(0.0, 0.0, -0.03), vec3(s * 0.15, 0.05, -0.03)];
                m.face(&q, p(0xf0f0ea));
                m.face(&[q[2], q[1], q[0]], p(0xf0f0ea));
            }
            m.ball(vec3(0.0, -0.005, 0.0), vec3(0.018, 0.018, 0.055), 6, p(0xf0f0ea));
        });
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
            m.spike(vec3(0.0, 0.0, 0.2 * k), vec3(0.0, 0.0, 0.29 * k), 0.026, 0.002, PALE);
            if s == ShotKind::Arrow {
                m.cube(vec3(0.0, -0.03, -0.19), 0.006, 0.06, 0.08, LINEN).cube(vec3(0.0, -0.003, -0.19), 0.06, 0.006, 0.08, LINEN);
            }
        }
        ShotKind::Pebble => { m.ball(O, Vec3::splat(0.05), 6, STONE); }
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
/// Where a caravan's donkeys stand.
const DONKEYS: [Vec3; 2] = [vec3(-0.10, 0.0, 0.46), vec3(0.06, 0.0, -0.44)];

/// A heap of what a road is known for, about half a tile across.
fn goods(m: &mut Model, at: Vec3, i: u8) {
    match i {
        0 => {
            for (x, z, r) in [(-0.15, 0.0, 0.13), (0.13, 0.05, 0.14), (0.0, -0.17, 0.12)] {
                m.lathe(at + vec3(x, 0.0, z), &[(r * 0.8, 0.0), (r, r * 0.8), (r * 0.85, r * 1.7), (r * 0.3, r * 2.0), (r * 0.42, r * 2.25)], 9, LINEN);
            }
            m.lathe(at + vec3(0.02, 0.0, 0.22), &[(0.11, 0.0), (0.14, 0.12)], 10, THATCH).ball(at + vec3(0.02, 0.11, 0.22), vec3(0.12, 0.06, 0.12), 9, p(0xd9ad45));
        }
        1 => {
            for (x, y) in [(-0.13, 0.05), (0.0, 0.05), (0.13, 0.05), (-0.065, 0.16), (0.065, 0.16), (0.0, 0.27)] {
                m.rod(at + vec3(x, y, -0.36), at + vec3(x, y, 0.36), 0.058, CEDAR);
            }
        }
        2 => {
            for (x, z) in [(-0.13, 0.0), (0.11, 0.05), (0.0, -0.18)] {
                m.lathe(at + vec3(x, 0.0, z), &[(0.03, 0.0), (0.10, 0.13), (0.09, 0.26), (0.04, 0.32), (0.05, 0.36)], 9, p(0xb9744a));
            }
        }
        _ => {
            for j in 0..6 {
                ingot(m, at + vec3(-0.12, 0.045 * j as f32, 0.02 * (j % 2) as f32), 0.13);
            }
            // Tin is paler.
            for j in 0..3 {
                m.taper(at + vec3(0.17, 0.06 * j as f32, 0.02), (0.11 - 0.012 * j as f32, 0.09), (0.09 - 0.012 * j as f32, 0.07), 0.055, Paint(0x8f9a9e, METAL));
            }
        }
    }
}
fn freight(i: u8) -> Model {
    let mut m = Model::default();
    m.max_dist = 60.0;
    for at in DONKEYS {
        m.with(Mat4::from_translation(at + vec3(0.0, 0.455, -0.01)) * Mat4::from_scale(Vec3::splat(0.60)), |m| goods(m, O, i));
    }
    m
}
/// The end of a road: a standing stone, or a foreign trader lying at anchor, with goods laid out.
fn way(i: u8, sea: bool) -> Model {
    let mut m = Model::default();
    let pole = if sea {
        m.kind |= 8;
        hull(&mut m, 0.80, 0.32, 0.22, 0.18, PITCH, WOOD);
        m.part(part::BODY);
        m.with(Mat4::from_translation(vec3(0.0, 0.13, -0.10)) * Mat4::from_scale(Vec3::splat(0.95)), |m| goods(m, O, i));
        m.rod(vec3(0.0, 0.34, 0.74), vec3(0.0, -0.20, 1.20), 0.009, p(0xcbb98e));
        vec3(0.0, 0.05, 0.50)
    } else {
        m.taper(vec3(-0.30, 0.0, -0.05), (0.20, 0.11), (0.165, 0.085), 0.92, STONE);
        m.lathe(vec3(-0.30, 0.86, -0.05), &[(0.0, -0.01), (0.12, 0.0), (0.085, 0.09), (0.01, 0.13)], 9, STONE);
        for y in [0.30f32, 0.44, 0.58] {
            m.cube(vec3(-0.30, y, 0.055), 0.22, 0.028, 0.02, p(0x6f675c));
        }
        m.ball(vec3(-0.30, 0.76, 0.045), vec3(0.055, 0.055, 0.02), 10, p(0x6f675c));
        for (x, z, r) in [(-0.56, 0.12, 0.10), (-0.10, -0.24, 0.12), (-0.50, -0.22, 0.09), (0.62, -0.20, 0.08)] {
            m.blob(vec3(x, r * 0.3, z), vec3(r, r * 0.7, r), 6, i as u32 + 5, 0.18, STONE);
        }
        goods(&mut m, vec3(0.30, 0.0, 0.18), i);
        vec3(0.12, 0.0, -0.22)
    };
    m.part(part::BODY).rod(pole, pole + vec3(0.0, 1.55, 0.0), 0.018, WOOD);
    m.part(part::CLOTH);
    let from = m.verts.len();
    m.cube(pole + vec3(0.0, 1.22, -0.21), 0.010, 0.30, 0.38, TEAMC);
    for v in &mut m.verts[from..] {
        v.col[0] = ((pole.z - 0.02 - v.pos[2]) * 160.0).max(0.0) as u8;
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
            // Tipped up, so that the four corners of the hide show.
            b.with(Mat4::from_rotation_x(0.55), |m| {
                for (y, c) in [(0.0, p(0x8f4526)), (0.085, p(0xb35a31))] {
                    m.taper(vec3(0.0, y, 0.0), (0.33, 0.17), (0.32, 0.16), 0.075, c);
                    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                        m.cube(vec3(sx * 0.33, y, sz * 0.21), 0.15, 0.075, 0.13, c);
                    }
                }
            });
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
                m.cube(vec3(0.0, 0.72, 0.0), 0.46, 0.20, 0.20, PALE);
            });
        }
        Prop::Flag => { b.banner(vec3(-0.3, 0.0, 0.0), 1.0, 0.65, WOOD); }
        Prop::Swords => {
            b.at(vec3(-0.32, 0.0, 0.03), |m| sword(m, -0.7, BRONZE));
            b.at(vec3(0.32, 0.0, -0.03), |m| sword(m, 0.7, PALE));
        }
        Prop::Tablet => {
            // Stood up toward the eye, with rows of wedges pressed into its face.
            b.with(Mat4::from_translation(vec3(0.0, 0.06, 0.0)) * Mat4::from_rotation_x(-0.42), |m| {
                m.taper(vec3(0.0, 0.0, 0.0), (0.27, 0.075), (0.30, 0.09), 0.40, p(0xc08a58));
                m.taper(vec3(0.0, 0.40, 0.0), (0.30, 0.09), (0.26, 0.07), 0.38, p(0xc08a58));
                for row in 0..6 {
                    let y = 0.09 + row as f32 * 0.115;
                    for k in 0..5 {
                        let x = -0.20 + k as f32 * 0.10 + if row % 2 == 0 { 0.0 } else { 0.03 };
                        let tall = (row * 3 + k * 2) % 5 < 2;
                        m.cube(vec3(x, y, 0.088), if tall { 0.022 } else { 0.062 }, if tall { 0.066 } else { 0.022 }, 0.02, p(0x5f3a20));
                    }
                }
            });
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
        Prop::Explore => {
            // An open eye.
            b.with(Mat4::from_rotation_x(-0.45), |m| {
                m.ball(vec3(0.0, 0.35, 0.0), vec3(0.44, 0.23, 0.13), 14, LINEN);
                m.ball(vec3(0.0, 0.35, 0.09), vec3(0.17, 0.17, 0.08), 12, p(0x2f7f86));
                m.ball(vec3(0.0, 0.35, 0.145), vec3(0.08, 0.08, 0.05), 10, DARK);
                for i in 0..8 {
                    let at = |t: f32| vec3(t * 0.50, 0.35 + 0.30 * (1.0 - t * t), 0.05);
                    m.rod(at(i as f32 / 4.0 - 1.0), at((i + 1) as f32 / 4.0 - 1.0), 0.040, DARK);
                }
            });
        }
        Prop::Patrol => {
            // Two arrows, one there and one back.
            b.with(Mat4::from_rotation_x(-0.45), |m| {
                for (s, y, c) in [(1.0f32, 0.52, TEAMC), (-1.0, 0.18, PALEWOOD)] {
                    m.rod(vec3(-0.44 * s, y, 0.0), vec3(0.18 * s, y, 0.0), 0.060, c);
                    m.with(Mat4::from_translation(vec3(0.16 * s, y, 0.0)) * Mat4::from_rotation_z(-FRAC_PI_2 * s), |m| { m.lathe(O, &[(0.17, 0.0), (0.005, 0.30)], 10, c); });
                }
            });
        }
        Prop::Hold => {
            // A tall shield planted in the ground, and a spear beside it.
            b.rod(vec3(0.34, 0.0, -0.04), vec3(0.34, 0.92, -0.04), 0.028, WOOD).spike(vec3(0.34, 0.90, -0.04), vec3(0.34, 1.12, -0.04), 0.06, 0.004, BRONZE);
            b.with(Mat4::from_translation(vec3(-0.08, 0.02, 0.05)) * Mat4::from_rotation_x(-0.18), |m| {
                m.cube(vec3(0.0, 0.32, 0.0), 0.56, 0.64, 0.07, LEATHER);
                m.with(Mat4::from_translation(vec3(0.0, 0.62, -0.035)) * Mat4::from_rotation_x(FRAC_PI_2), |m| { m.lathe(O, &[(0.28, 0.0), (0.28, 0.07)], 18, LEATHER); });
                m.cube(vec3(0.0, 0.40, 0.045), 0.40, 0.12, 0.02, TEAMC);
                m.ball(vec3(0.0, 0.60, 0.05), vec3(0.09, 0.09, 0.05), 10, BRONZE);
            });
        }
        Prop::Horn => {
            // A curved horn with a bronze mouth and rim.
            b.with(Mat4::from_translation(vec3(-0.02, 0.02, 0.0)), |m| {
                let at = |t: f32| vec3(-0.44 + 0.80 * t, 0.62 - 1.75 * t * (1.0 - t) + 0.12 * t, 0.0);
                for i in 0..10 {
                    let (a, z) = (i as f32 / 10.0, (i + 1) as f32 / 10.0);
                    m.spike(at(a), at(z), 0.035 + 0.13 * a * a, 0.035 + 0.13 * z * z, if i % 4 == 3 { p(0xb89b6c) } else { p(0xe2cfa4) });
                }
                m.spike(at(0.96), at(1.05), 0.165, 0.215, BRONZE);
                m.spike(at(-0.06), at(0.03), 0.050, 0.040, BRONZE);
            });
        }
        Prop::Doors => {
            // A doorway with an arrow leading out of it.
            for x in [-0.30f32, 0.30] { b.cube(vec3(x, 0.40, -0.12), 0.14, 0.80, 0.16, BRICK); }
            b.cube(vec3(0.0, 0.86, -0.12), 0.86, 0.14, 0.20, WOOD).cube(vec3(0.0, 0.40, -0.18), 0.48, 0.80, 0.03, DARK);
            b.with(Mat4::from_translation(vec3(0.0, 0.46, 0.0)) * Mat4::from_rotation_x(std::f32::consts::PI - 0.35), |m| {
                m.rod(vec3(0.0, -0.16, 0.0), vec3(0.0, 0.14, 0.0), 0.060, TEAMC);
                m.lathe(vec3(0.0, 0.12, 0.0), &[(0.17, 0.0), (0.005, 0.28)], 10, TEAMC);
            });
        }
        Prop::Unload => {
            b.turned(vec3(-0.12, 0.16, 0.0), FRAC_PI_2, |m| hull(m, 0.42, 0.17, 0.16, 0.14, CEDAR, WOOD));
            b.with(Mat4::from_translation(vec3(0.42, 0.62, 0.06)) * Mat4::from_rotation_x(std::f32::consts::PI), |m| {
                m.rod(vec3(0.0, -0.12, 0.0), vec3(0.0, 0.18, 0.0), 0.055, TEAMC);
                m.lathe(vec3(0.0, 0.18, 0.0), &[(0.15, 0.0), (0.005, 0.24)], 10, TEAMC);
            });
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
            Tech::SharpAxes => axe(b, PALE),
            Tech::KilnWorks => {
                b.lathe(O, &[(0.38, 0.0), (0.36, 0.3), (0.16, 0.6), (0.14, 0.78)], 14, BRICK);
                b.ball(vec3(0.0, 0.14, 0.33), vec3(0.13, 0.13, 0.08), 7, FIRE);
            }
            Tech::DeepShafts => {
                b.rod(vec3(-0.28, 0.0, 0.0), vec3(0.18, 0.82, 0.0), 0.04, WOOD);
                b.spike(vec3(0.18, 0.80, 0.0), vec3(-0.26, 0.82, 0.0), 0.06, 0.005, PALE).spike(vec3(0.14, 0.80, 0.0), vec3(0.48, 0.46, 0.0), 0.06, 0.005, PALE);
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
                b.at(vec3(-0.1, 0.0, 0.0), |m| sword(m, -0.45, PALE));
                b.at(vec3(0.25, 0.0, -0.06), |m| sword(m, 0.35, PALE));
            }
            Tech::HideArmour => plate(b, LEATHER),
            Tech::ScaleArmour => {
                plate(b, PALE);
                for y in 0..3 { for x in 0..3 { b.cube(vec3(-0.13 + 0.13 * x as f32, 0.20 + 0.10 * y as f32, 0.13 + 0.02 * y as f32), 0.10, 0.08, 0.06, BRONZE); } }
            }
            Tech::ReedArrows => {
                b.with(Mat4::from_rotation_z(-0.7) * Mat4::from_rotation_x(-FRAC_PI_2) * Mat4::from_scale(Vec3::splat(2.0)), |m| {
                    m.rod(vec3(0.0, 0.0, -0.22), vec3(0.0, 0.0, 0.2), 0.014, PALEWOOD).spike(vec3(0.0, 0.0, 0.2), vec3(0.0, 0.0, 0.31), 0.04, 0.002, PALE);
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
                    m.rod(vec3(0.0, 0.18, 0.0), vec3(0.0, -0.32, 0.0), 0.016, PALEWOOD).spike(vec3(0.0, 0.24, 0.0), vec3(0.0, 0.40, 0.0), 0.05, 0.003, PALE);
                });
            }
            Tech::StoneFootings => {
                for (x, y) in [(-0.17, 0.0), (0.17, 0.0), (0.0, 0.17), (-0.34, 0.17), (0.34, 0.17), (-0.17, 0.34), (0.17, 0.34)] { b.cube(vec3(x, y, 0.0), 0.31, 0.145, 0.22, if (x * 10.0) as i32 % 2 == 0 { BRICK } else { p(0xc0714a) }); }
            }
            Tech::HorseBreeding => horse(b, p(0x9b6b42), p(0x3a271a), false),
            Tech::DragNets => {
                for i in 0..7 {
                    let f = i as f32 / 6.0 - 0.5;
                    b.rod(vec3(f * 0.86, 0.80, 0.0), vec3(f * 0.60, 0.10, 0.06), 0.012, p(0xd8c79c));
                    b.rod(vec3(-0.43 + 0.02 * i as f32, 0.80 - 0.11 * i as f32, 0.02), vec3(0.43 - 0.02 * i as f32, 0.80 - 0.11 * i as f32, 0.02), 0.012, p(0xd8c79c));
                }
                b.rod(vec3(-0.50, 0.81, 0.0), vec3(0.50, 0.81, 0.0), 0.030, WOOD);
                b.with(Mat4::from_translation(vec3(0.0, 0.34, 0.10)) * Mat4::from_rotation_y(FRAC_PI_2), |m| { m.ball(O, vec3(0.05, 0.085, 0.24), 9, Paint(0xb4c6c8, METAL)); m.taper(vec3(0.0, -0.09, -0.27), (0.01, 0.06), (0.01, 0.08), 0.18, p(0x6f8a92)); });
            }
            Tech::CedarHulls => { b.turned(vec3(0.0, 0.25, 0.0), 1.1, |m| hull(m, 0.56, 0.22, 0.20, 0.20, CEDAR, WOOD)); }
            Tech::BrailedSails => { b.with(Mat4::from_scale(Vec3::splat(0.85)), |m| rig(m, 1.0, 0.44, 0.60, false)); }
        },
    }
    m
}
