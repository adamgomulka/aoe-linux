//! Turns the simulation into things to draw: interpolation, animation, effects.

use std::f32::consts::TAU;
use crate::audio::{Audio, Sfx};
use crate::render::gpu::Gpu;
use crate::render::models::Id as M;
use crate::render::world::*;
use cc_sim::units::{Order, Pose, Unit};
use cc_sim::*;
use glam::{Vec3, vec3};
use rayon::prelude::*;

#[derive(Copy, Clone)]
struct Vis {
    id: Id,
    yaw: f32,
    stride: f32,
    seen: bool,
}
struct Corpse {
    inst: Inst,
    t: f32,
}
struct Felled {
    pos: Vec3,
    mesh: u32,
    yaw: f32,
    scale: f32,
    tint: u32,
    t: f32,
}
/// A ship going down.
struct Sunk {
    inst: Inst,
    t: f32,
}
struct Ruin {
    x: f32,
    z: f32,
    size: u8,
    t: f32,
}

/// Room for ground cover, trees and stones; the rest of the list is for buildings.
const MAX_FIXED: usize = 54_000;
const EMPTY: Inst = Inst { pos: [0.0; 3], yaw: 0.0, mesh: 0, flags: 7, phase: 0.0, scale: 0.0, progress: 1.0, tint: 0, pitch: 0.0, fade: 0.0 };

pub struct Scene {
    vis: Vec<Option<Vis>>,
    corpses: Vec<Corpse>,
    felled: Vec<Felled>,
    ruins: Vec<Ruin>,
    sunk: Vec<Sunk>,
    pub moving: Vec<Inst>,
    pub decals: Vec<Decal>,
    parts: Vec<Particle>,
    fog: Vec<u8>,
    town: u64,
    wild: u64,
    worn: Vec<u8>,
    /// Ground cover with its tile, and whether it shows.
    cover: Vec<(u32, Inst, bool)>,
    /// How each tree, bush and stone of the map stands: 0 gone, 1 there, 2 a stump.
    stand: Vec<u8>,
    rng: Rng,
    clock: f32,
    mini_at: f32,
    /// Recent fighting near the camera, for the music.
    pub heat: f32,
}

fn hash(x: i32, y: i32, k: u32) -> u64 {
    Rng((x as u32 as u64) << 32 | (y as u32 as u64) ^ (k as u64) << 20).next()
}
fn unit_f(h: u64) -> f32 {
    (h >> 40) as f32 / (1u64 << 24) as f32
}
pub fn ground(map: &Map, x: f32, z: f32) -> f32 {
    map.height_f(x, z)
}
/// Walkers wade rather than sink.
pub fn footing(map: &Map, x: f32, z: f32) -> f32 {
    ground(map, x, z).max(WATER - 0.24)
}
/// Height at which a unit is drawn: hulls float, feet stand.
pub fn level(map: &Map, k: UnitKind, x: f32, z: f32) -> f32 {
    if k.sea() { WATER } else { footing(map, x, z) }
}
/// Height of a building's floor. A Harbour stands on piles over the water.
fn floor(map: &Map, k: BuildingKind, x: f32, z: f32) -> f32 {
    if k == BuildingKind::Harbour { WATER + 0.30 } else { ground(map, x, z) }
}
pub fn yaw_of(v: V2) -> f32 {
    (v.x as f32).atan2(v.y as f32)
}

impl Scene {
    pub fn new(n: i32) -> Scene {
        Scene {
            vis: Vec::new(), corpses: Vec::new(), felled: Vec::new(), ruins: Vec::new(), sunk: Vec::new(), moving: Vec::new(), decals: Vec::new(), parts: Vec::new(),
            fog: vec![0; (n * n * 2) as usize], town: 0, wild: 0, worn: Vec::new(), cover: Vec::new(), stand: Vec::new(), rng: Rng(4), clock: 0.0, mini_at: 0.0, heat: 0.0,
        }
    }

    fn tree_look(x: i32, y: i32) -> (u8, f32, f32, u32) {
        let h = hash(x, y, 1);
        // Species keep to their own patches of forest.
        let patch = hash(x / 9, y / 9, 2) % 5;
        let v = if h % 5 < 3 { patch } else { h / 7 % 5 } as u8;
        let s = 1.0 + 0.45 * unit_f(h.rotate_left(17));
        let warm = (unit_f(h.rotate_left(31)) - 0.5) * 50.0;
        let tint = 0xff00_0000 | ((132.0 + warm) as u32) << 16 | 128 << 8 | ((118.0 - warm * 0.4) as u32);
        (v, unit_f(h.rotate_left(7)) * TAU, s, tint)
    }

    /// Rebuild the slow-changing instances when anything in them changed.
    pub fn refresh_fixed(&mut self, g: &Gpu, r: &mut World3d, w: &World, me: u8, force: bool) {
        let mix = |st: u64, v: u64| (st ^ v).wrapping_mul(0x0100_0000_01b3).rotate_left(5);
        let mut town = w.players.iter().fold(1u64, |st, p| mix(st, p.era as u64));
        for b in w.bldgs.iter().filter(|b| b.done && w.seen_building(me, b)) {
            town = mix(town, b.id.0 as u64);
        }
        for q in w.ghosts.iter().filter(|q| q.who >> me & 1 != 0) {
            town = mix(town, (q.x * 512 + q.y) as u64 + 7);
        }
        let wild = mix(w.map.nodes.len() as u64, w.map.nodes.iter().filter(|n| n.amount > 0).count() as u64);
        let built = town != self.town || force;
        if !built && wild == self.wild {
            let homes = w.bldgs.iter().filter(|b| b.done && w.seen_building(me, b));
            r.mark_fixed(self.cover.len() + self.stand.len(), homes.map(|b| b.owner as u32 | soot(b) << 16));
            return;
        }
        (self.town, self.wild) = (town, wild);
        let m = &w.map;
        if built {
            self.worn.clear();
            self.worn.resize((m.n * m.n) as usize, 0);
        }
        // What comes and goes is laid out anew each time, after all that keeps its place.
        let mut tail: Vec<Inst> = Vec::new();
        let homes = w.bldgs.iter().filter(|b| b.done && w.seen_building(me, b)).map(|b| (b.kind, b.owner, b.x, b.y, soot(b)));
        let gone = w.ghosts.iter().filter(|q| q.who >> me & 1 != 0).map(|q| (q.kind, q.owner, q.x, q.y, 0));
        for (kind, owner, x, y, soot) in homes.chain(gone) {
            let s = kind.def().size;
            let mut i = building_inst(r, w, kind, owner, x as f32 + s as f32 / 2.0, y as f32 + s as f32 / 2.0, 1.0);
            i.flags |= soot << 16;
            tail.push(i);
            if built && !matches!(kind, BuildingKind::Field | BuildingKind::Palisade) {
                for (grow, amount) in [(0, 255u8), (1, 170)] {
                    for (tx, ty) in cc_sim::math::Rect::sized(x, y, s).grow(grow).tiles().filter(|t| m.inside(t.0, t.1)) {
                        let i = m.at(tx, ty);
                        self.worn[i] = self.worn[i].max(amount);
                    }
                }
            }
        }
        if built {
            r.set_splat(g, m, &self.worn);
        }
        let worn = &self.worn;
        let shows = |tile: u32| m.bld_at[tile as usize] == map::NONE && worn[tile as usize] <= 200;
        let how = |nd: &map::Node| match nd.kind {
            _ if nd.amount > 0 => 1,
            NodeKind::Tree if m.bld_at[m.at(nd.x, nd.y)] == map::NONE => 2,
            _ => 0,
        };
        if force {
            self.cover = Self::strew(r, m);
            self.cover.truncate(MAX_FIXED.saturating_sub(m.nodes.len()));
            self.cover.iter_mut().for_each(|c| c.2 = shows(c.0));
            self.stand = m.nodes.iter().map(how).collect();
            let r_ = &*r;
            let mut v: Vec<Inst> = self.cover.iter().map(|c| if c.2 { c.1 } else { EMPTY }).collect();
            v.par_extend(m.nodes.par_iter().zip(&self.stand).map(|(nd, s)| Self::node_inst(r_, m, nd, *s)));
            v.extend(tail);
            r.set_fixed(self.cover.len(), v);
            return;
        }
        let mut changes: Vec<(u32, Inst)> = Vec::new();
        for (k, c) in self.cover.iter_mut().enumerate() {
            if c.2 != shows(c.0) {
                c.2 = !c.2;
                changes.push((k as u32, if c.2 { c.1 } else { EMPTY }));
            }
        }
        let first = self.cover.len();
        for (k, (nd, was)) in m.nodes.iter().zip(&mut self.stand).enumerate() {
            let now = how(nd);
            if now != *was {
                *was = now;
                changes.push(((first + k) as u32, Self::node_inst(r, m, nd, now)));
            }
        }
        // Game brought down since the match began.
        tail.extend(m.nodes[self.stand.len()..].iter().map(|nd| Self::node_inst(r, m, nd, how(nd))));
        r.mend_fixed(&changes, first + self.stand.len(), &tail, built);
    }

    /// Look over everything that rarely moves at the next picture.
    #[cfg(test)]
    pub fn look_again(&mut self) {
        self.town = 0;
    }

    fn node_inst(r: &World3d, m: &Map, nd: &map::Node, how: u8) -> Inst {
        if how == 0 {
            return EMPTY;
        }
        let (fx, fz) = (nd.x as f32 + 0.5, nd.y as f32 + 0.5);
        let h = hash(nd.x, nd.y, 3);
        if nd.kind == NodeKind::Tree {
            let jit = |k: u32| (unit_f(h.rotate_left(k)) - 0.5) * 0.42;
            let (var, yaw, scale, tint) = Self::tree_look(nd.x, nd.y);
            let (x, z) = (fx + jit(9), fz + jit(21));
            let pos = [x, ground(m, x, z), z];
            return if how == 1 {
                Inst { pos, yaw, mesh: r.mesh(M::Node(NodeKind::Tree, var)), scale, tint, ..Default::default() }
            } else {
                Inst { pos, yaw, mesh: r.mesh(M::Stump), scale: scale * 0.9, ..Default::default() }
            };
        }
        let var = if nd.kind == NodeKind::Carcass { 0 } else { (h % 2) as u8 };
        let y = if nd.kind == NodeKind::Fish { WATER } else { ground(m, fx, fz) };
        Inst { pos: [fx, y, fz], yaw: unit_f(h) * TAU, mesh: r.mesh(M::Node(nd.kind, var)), scale: 1.02, ..Default::default() }
    }

    /// Loose ground cover, thinner on big maps to stay within the instance budget.
    fn strew(r: &World3d, m: &Map) -> Vec<(u32, Inst, bool)> {
        let thin = (128.0 * 128.0) / (m.n * m.n) as f32;
        (0..m.n * m.n).into_par_iter().flat_map_iter(|i| {
            let (x, y, i) = (i % m.n, i / m.n, i as usize);
            let base = match m.terrain[i] {
                Terrain::Grass => 1.15,
                Terrain::Meadow => 1.7,
                Terrain::Dirt => 0.4,
                Terrain::Sand => 0.45,
                Terrain::Shallow => 0.5,
                Terrain::Water => 0.0,
            } * thin.min(1.0);
            (0..2u32).filter_map(move |k| {
                let h = hash(x, y, 10 + k);
                if unit_f(h) > base * 0.5 {
                    return None;
                }
                let q = h % 100;
                let kind = match m.terrain[i] {
                    Terrain::Sand => if q < 45 { 3 } else { 1 },
                    Terrain::Shallow => 4,
                    Terrain::Dirt => if q < 40 { 3 } else { 1 },
                    Terrain::Meadow => if q < 22 { 2 } else if q < 27 { 5 } else { 0 },
                    _ => if q < 6 { 2 } else if q < 9 { 5 } else if q < 12 { 3 } else if q < 40 { 1 } else { 0 },
                };
                let (fx, fz) = (x as f32 + unit_f(h.rotate_left(13)), y as f32 + unit_f(h.rotate_left(29)));
                let gy = ground(m, fx, fz);
                if kind == 4 && gy < WATER - 0.22 {
                    return None;
                }
                Some((i as u32, Inst { pos: [fx, gy, fz], yaw: unit_f(h.rotate_left(41)) * TAU, mesh: r.mesh(M::Decor(kind)), scale: 0.8 + 0.6 * unit_f(h.rotate_left(50)), ..Default::default() }, true))
            })
        }).collect()
    }

    pub fn puff(&mut self, at: Vec3, n: usize, color: [f32; 4], size: f32, speed: f32, life: f32, up: f32, fall: f32, now: f32) {
        for _ in 0..n {
            let a = self.rng.unit() * TAU;
            let s = speed * (0.4 + 0.6 * self.rng.unit());
            let j = 0.75 + 0.5 * self.rng.unit();
            self.parts.push(Particle {
                pos: (at + vec3(a.cos(), 0.0, a.sin()) * size * 0.8).to_array(), born: now - 0.001, vel: [a.cos() * s, up * (0.5 + self.rng.unit()), a.sin() * s],
                life: life * j, color, size: size * j, grow: size * 0.7, drag: 2.2, fall,
            });
        }
    }

    /// A building on fire: smoke first, then flames on a few spots of the roof, more and
    /// taller the worse it gets, and their light on the ground.
    fn burn(&mut self, at: Vec3, s: f32, tall: f32, bad: f32, id: u32, dt: f32, now: f32) {
        let area = s.min(4.0) * s.min(4.0);
        let spots = (s * 2.0) as u32 + 1;
        let mut some = |rate: f32| (rate * dt + self.rng.unit()) as usize;
        let (smoke, fire, sparks) = (some((1.0 + 6.0 * bad) * s), some(((bad - 0.25) * 1.4).clamp(0.0, 1.0) * (6.0 + 5.0 * area)), some((bad - 0.4).max(0.0) * area * 0.8));
        for k in 0..smoke + fire + sparks {
            // Fire keeps to its places, and takes new ones as it grows.
            let lit = 1 + (bad * spots as f32) as u32;
            let h = hash(id as i32, (self.rng.unit() * lit as f32) as i32, 77);
            let (dx, dz) = ((unit_f(h) - 0.5) * 0.66, (unit_f(h.rotate_left(23)) - 0.5) * 0.66);
            let roof = tall * (0.62 - 0.5 * dx.abs().max(dz.abs()));
            let mut p = at + vec3(dx * s + (self.rng.unit() - 0.5) * 0.36, roof, dz * s + (self.rng.unit() - 0.5) * 0.36);
            if k < smoke {
                p.y += 0.35;
                let g = 0.05 + 0.05 * self.rng.unit();
                self.puff(p, 1, [g, g * 0.92, g * 0.88, 0.30 + 0.30 * bad], 0.17 + 0.14 * bad, 0.22, 2.6 + 2.2 * bad, 1.5, -0.34 - 0.22 * bad, now);
            } else if k < smoke + fire {
                self.puff(p, 1, [1.0, 1.0, 1.0, -0.85], 0.17 + 0.17 * bad, 0.05, 0.75, 0.32, 0.0, now);
            } else {
                self.puff(p, 1, [6.0, 2.2, 0.4, 0.9], 0.018, 0.7, 1.5, 1.9, -0.3, now);
            }
        }
        if bad > 0.3 {
            let flicker = 0.8 + 0.12 * (now * 13.0 + id as f32).sin() + 0.08 * (now * 23.0 + id as f32 * 2.0).sin();
            let r = s * (0.8 + 0.5 * bad);
            self.decals.push(Decal { pos: [at.x, at.z], size: [r, r], color: [1.5, 0.48, 0.07, (bad - 0.3) * 0.42 * flicker], kind: 3, a: 0.0, b: 0.0, c: 0.0 });
        }
    }

    /// Sounds and effects for what just happened.
    pub fn react(&mut self, w: &World, me: u8, cam: &Camera, r: &World3d, now: f32, audio: &mut Audio) {
        let place = |p: V2| {
            let (x, z) = p.to_f32();
            let d = vec3(x - cam.at.x, 0.0, z - cam.at.z);
            let (s, c) = cam.yaw.sin_cos();
            let side = d.x * c - d.z * s;
            let near = (1.0 - d.length() / (cam.dist * 1.1 + 6.0)).clamp(0.0, 1.0);
            let zoom = (22.0 / cam.dist).clamp(0.45, 1.0);
            ((0.5 + side / cam.dist * 0.7).clamp(0.05, 0.95), near.sqrt() * zoom)
        };
        const FOAM: [f32; 4] = [0.80, 0.88, 0.88, 0.45];
        const DUST: [f32; 4] = [0.50, 0.40, 0.28, 0.35];
        for e in &w.events {
            let at3 = |p: V2, up: f32| {
                let (x, z) = p.to_f32();
                vec3(x, ground(&w.map, x, z).max(WATER) + up, z)
            };
            let sees = |p: V2| w.visible(me, p);
            let mut snd = |s: Sfx, p: V2, v: f32| {
                let (pan, vol) = place(p);
                audio.play_at(s, pan, vol * v);
            };
            match e {
                Event::Hit { at, blade } if sees(*at) => {
                    snd(if *blade { Sfx::Clash } else { Sfx::Thud }, *at, 0.45);
                    self.puff(at3(*at, 0.5), 2, [2.4, 1.7, 0.8, 0.7], 0.03, 1.4, 0.22, 1.2, 5.0, now);
                    self.heat = (self.heat + 0.05).min(1.0);
                }
                Event::Loose { at, .. } if sees(*at) => snd(Sfx::Loose, *at, 0.4),
                Event::Land { at, .. } if sees(*at) => {
                    snd(Sfx::Stick, *at, 0.35);
                    self.heat = (self.heat + 0.03).min(1.0);
                }
                Event::Work { at, pose } if sees(*at) => {
                    let (s, c) = match pose {
                        Pose::Chop => (Sfx::Chop, [0.52, 0.36, 0.18, 0.9]),
                        Pose::Dig => (Sfx::Dig, [0.42, 0.33, 0.26, 0.5]),
                        _ => (Sfx::Hammer, [0.55, 0.45, 0.32, 0.4]),
                    };
                    snd(s, *at, 0.4);
                    self.puff(at3(*at, 0.4), 3, c, 0.035, 0.9, 0.45, 1.1, 4.5, now);
                }
                Event::Sold { at, owner, .. } if *owner == me => snd(Sfx::Trade, *at, 0.7),
                Event::Robbed { at, by, .. } if sees(*at) || *by == me => snd(Sfx::Trade, *at, 0.9),
                Event::Boarded { at, .. } | Event::Landed { at, .. } if sees(*at) => snd(Sfx::Heave, *at, 0.35),
                Event::Died { kind, owner, at, face } if kind.sea() && (sees(*at) || *owner == me) => {
                    snd(Sfx::Splash, *at, 1.0);
                    let (x, z) = at.to_f32();
                    self.sunk.push(Sunk { inst: Inst { pos: [x, WATER, z], yaw: yaw_of(*face), mesh: r.mesh(M::Unit(*kind)), flags: tint_of(w, *owner), ..Default::default() }, t: 0.0 });
                    self.puff(at3(*at, 0.05), 18, FOAM, 0.16, 1.6, 1.3, 1.1, 2.0, now);
                }
                Event::Died { kind, owner, at, face } if sees(*at) || *owner == me => {
                    snd(Sfx::Fall, *at, 0.5);
                    let (x, z) = at.to_f32();
                    if *kind != UnitKind::Gazelle {
                        self.corpses.push(Corpse { inst: Inst { pos: [x, footing(&w.map, x, z), z], yaw: yaw_of(*face), mesh: r.mesh(M::of(*kind, civ_of(w, *owner))), flags: tint_of(w, *owner) | 7 << 8, scale: 0.9, ..Default::default() }, t: 0.0 });
                    }
                    self.puff(at3(*at, 0.2), 4, DUST, 0.12, 0.7, 0.7, 0.4, 0.0, now);
                }
                Event::Fell { kind, at, .. } if sees(*at) => {
                    let s = kind.def().size;
                    snd(if s > 1 { Sfx::Collapse } else { Sfx::Thud }, *at, 1.0);
                    self.puff(at3(*at, 0.2), 14 * s as usize, DUST, 0.16 * s as f32 + 0.12, 1.1 * s as f32, 2.2, 1.2, 0.0, now);
                    let (x, z) = at.to_f32();
                    if *kind != BuildingKind::Field {
                        self.ruins.push(Ruin { x, z, size: s.clamp(1, 4) as u8, t: 0.0 });
                    }
                }
                Event::Built { at, kind, owner } if sees(*at) => {
                    if *owner == me && *kind != BuildingKind::Palisade {
                        audio.play_at(Sfx::Built, 0.5, 0.6);
                    }
                    self.puff(at3(*at, 0.1), 6 * kind.def().size as usize, DUST, 0.14, 1.5, 0.9, 0.5, 0.0, now);
                }
                Event::Founded { at, .. } if sees(*at) => self.puff(at3(*at, 0.05), 5, DUST, 0.12, 0.9, 0.6, 0.3, 0.0, now),
                Event::Trained { owner, .. } if *owner == me => audio.play_at(Sfx::Ready, 0.5, 0.5),
                Event::Learned { owner, .. } if *owner == me => audio.play_at(Sfx::Learned, 0.5, 0.7),
                Event::NewEra { owner, .. } if *owner == me => audio.play(Sfx::Era),
                Event::Alarm { owner, .. } if *owner == me => audio.play_at(Sfx::Alarm, 0.5, 0.6),
                Event::Woe { woe: Woe::Quake, owner, at } => {
                    if *owner == me {
                        audio.play(Sfx::Quake);
                    } else if sees(*at) {
                        snd(Sfx::Quake, *at, 0.8);
                    }
                    // Dust jumps out of every wall nearby.
                    for b in w.bldgs.iter().filter(|b| b.owner == *owner && b.rect().dist(*at) < 11 * ONE && b.kind != BuildingKind::Field) {
                        let c = b.rect().center();
                        if sees(c) {
                            let s = b.kind.def().size;
                            self.puff(at3(c, 0.3), 8 * s as usize, DUST, 0.14 * s as f32 + 0.05, 1.3 * s as f32, 1.8, 1.0, 0.0, now);
                        }
                    }
                }
                Event::Woe { woe: Woe::Omens | Woe::Drought, .. } => audio.play(Sfx::Omen),
                Event::Woe { woe: Woe::Raiders(_), .. } => audio.play(Sfx::Alarm),
                Event::Woe { woe: Woe::Revolt, owner, .. } if *owner == me => audio.play(Sfx::Alarm),
                Event::NodeGone { node } => {
                    let n = &w.map.nodes[*node as usize];
                    if n.kind == NodeKind::Tree && sees(n.pos()) {
                        let (var, yaw, scale, tint) = Self::tree_look(n.x, n.y);
                        self.felled.push(Felled { pos: at3(n.pos(), 0.0), mesh: r.mesh(M::Node(NodeKind::Tree, var)), yaw, scale, tint, t: 0.0 });
                    }
                }
                _ => {}
            }
        }
    }

    fn unit_inst(&mut self, r: &World3d, w: &World, u: &Unit, alpha: f32, dt: f32) {
        let i = u.id.idx();
        if self.vis.len() <= i {
            self.vis.resize(i + 1, None);
        }
        let (ax, az) = u.was.to_f32();
        let (bx, bz) = u.pos.to_f32();
        let (x, z) = (ax + (bx - ax) * alpha, az + (bz - az) * alpha);
        let want = yaw_of(u.face);
        let mut v = match self.vis[i] {
            Some(v) if v.id == u.id && v.seen => v,
            _ => Vis { id: u.id, yaw: want, stride: (u.id.0 % 7) as f32 * 0.14, seen: true },
        };
        let mut d = want - v.yaw;
        d -= (d / std::f32::consts::TAU).round() * std::f32::consts::TAU;
        v.yaw += d * (1.0 - (-dt * 13.0).exp());
        let def = u.kind.def();
        let mounted = def.class == Class::Rider || u.kind == UnitKind::Gazelle;
        let speed = ((bx - ax).powi(2) + (bz - az).powi(2)).sqrt() * TPS as f32;
        v.stride = (v.stride + speed * dt * if mounted { 0.85 } else { 1.25 }).fract();
        self.vis[i] = Some(v);
        let t = w.tick as f32 + alpha;
        let (anim, phase) = match u.pose {
            Pose::Stand => (0, (u.id.0 % 97) as f32 / 97.0),
            Pose::Walk => (1, v.stride),
            Pose::Fight => (2, ((u.swing as f32 + alpha) / def.reload as f32).min(1.0)),
            Pose::Chop => (3, ((t + i as f32) / 28.0 + 0.72).fract()),
            Pose::Dig => (4, ((t + i as f32) / 28.0 + 0.72).fract()),
            Pose::Pick => (5, ((t + i as f32 * 3.0) / 34.0).fract()),
            Pose::Hammer => (6, ((t + u.id.0 as f32) / 24.0 + 0.65).fract()),
        };
        let sea = u.kind.sea();
        // Hulls ride a slow swell, each in its own time.
        let own = (u.id.0 % 31) as f32;
        let swell = if sea { (self.clock * 1.3 + own).sin() * 0.018 + (self.clock * 2.3 + own).sin() * 0.05 * w.storm() } else { 0.0 };
        let y = level(&w.map, u.kind, x, z) + swell;
        let owner = tint_of(w, u.owner);
        let big = match def.class { Class::Siege => 1.05, Class::Ship => 1.0, _ => 0.9 };
        let look = if u.kind == UnitKind::ChariotWarrior && u.pose == Pose::Fight { M::Afoot } else { M::of(u.kind, civ_of(w, u.owner)) };
        let inst = Inst { pos: [x, y, z], yaw: v.yaw, mesh: r.mesh(look), flags: owner | anim << 8, phase, scale: big, pitch: swell * 1.6, ..Default::default() };
        self.moving.push(inst);
        if sea && speed > 0.2 && self.rng.unit() < dt * 14.0 {
            // Wake off the stern.
            let (s, c) = v.yaw.sin_cos();
            let back = def.radius as f32 / ONE as f32 * 0.9;
            let now = self.clock;
            self.puff(vec3(x - s * back, WATER + 0.02, z - c * back), 1, [0.78, 0.87, 0.88, 0.26], 0.13, 0.22, 1.3, 0.02, 0.0, now);
        }
        if u.carry > 0 && u.kind == UnitKind::Settler {
            self.moving.push(Inst { mesh: r.mesh(M::Load(u.carry_res as u8)), flags: owner, phase: 0.0, ..inst });
        }
        if u.carry > 0 && u.kind == UnitKind::Caravan {
            self.moving.push(Inst { mesh: r.mesh(M::Freight(u.carry_res as u8)), flags: owner, phase: 0.0, ..inst });
        }
        // A shimmer over a patient while someone is seeing to him.
        if let Order::Tend { who, .. } = u.order && u.pose == Pose::Pick && self.rng.unit() < dt * 6.0 && let Some(t) = w.units.get(who) {
            let (x, z) = t.pos.to_f32();
            let now = self.clock;
            self.puff(vec3(x, ground(&w.map, x, z) + 0.35, z), 1, [0.75, 1.5, 0.55, 0.75], 0.030, 0.16, 1.0, 0.55, 0.0, now);
        }
        // Hooves raise dust.
        if mounted && u.pose == Pose::Walk && self.rng.unit() < dt * 5.0 && y > WATER {
            let now = self.clock;
            self.puff(vec3(x, y + 0.05, z), 1, [0.50, 0.40, 0.28, 0.22], 0.10, 0.3, 0.7, 0.3, 0.0, now);
        }
    }

    /// Everything that moves this frame.
    pub fn build(&mut self, r: &World3d, w: &World, me: u8, alpha: f32, dt: f32, now: f32) {
        self.moving.clear();
        self.heat *= (-dt * 0.25).exp();
        self.clock = now;
        for v in self.vis.iter_mut().flatten() {
            v.seen = v.seen && w.units.get(v.id).is_some();
        }
        for u in w.units.iter() {
            if u.owner == me || w.visible(me, u.pos) {
                self.unit_inst(r, w, u, alpha, dt);
            } else if let Some(Some(v)) = self.vis.get_mut(u.id.idx()) {
                v.seen = false;
            }
        }
        for q in &w.roads {
            for (sea, at) in [(false, q.end(false)), (true, q.end(true))].into_iter().filter_map(|(s, e)| Some((s, e?))) {
                let (x, z) = at.to_f32();
                let swell = if sea { (now * 1.1 + x).sin() * 0.015 } else { 0.0 };
                let y = if sea { WATER + swell } else { ground(&w.map, x, z) };
                // Seen from the land, the stone's face and the ship's side.
                let mid = w.map.n as f32 / 2.0;
                let yaw = (mid - x).atan2(mid - z) + if sea { 1.2 } else { 0.0 };
                self.moving.push(Inst { pos: [x, y, z], yaw, mesh: r.mesh(M::Way(q.gives as u8, sea)), flags: tint_of(w, GAIA), pitch: swell * 1.6, scale: 1.0, ..Default::default() });
            }
        }
        for b in w.bldgs.iter().filter(|b| !b.done && w.seen_building(me, b)) {
            let s = b.kind.def().size;
            let c = b.rect().center().to_f32();
            let p = b.progress();
            self.moving.push(building_inst(r, w, b.kind, b.owner, c.0, c.1, p));
            if b.kind != BuildingKind::Field {
                self.moving.push(Inst { pos: [c.0, floor(&w.map, b.kind, c.0, c.1), c.1], mesh: r.mesh(M::Scaffold(s.clamp(1, 4) as u8)), scale: 1.0, ..Default::default() });
            }
        }
        for b in w.bldgs.iter().filter(|b| b.done && w.building_visible(me, b)) {
            let (x, z) = b.rect().center().to_f32();
            let y = floor(&w.map, b.kind, x, z);
            let hurt = b.hp as f32 / b.max_hp as f32;
            let s = b.kind.def().size as f32;
            let roll = self.rng.unit();
            if hurt < 0.6 && b.kind != BuildingKind::Field {
                let m = if shield_wall(w, b.kind, b.owner) { M::Shields } else { M::Building(b.kind, w.players[b.owner as usize].era >= Era::Late) };
                self.burn(vec3(x, y, z), s, r.height_of(m), 1.0 - hurt / 0.6, b.id.0, dt, now);
            } else if roll < dt * 1.6 {
                match b.kind {
                    BuildingKind::Palace => self.puff(vec3(x - 0.8, y + 2.05, z - 0.8), 1, [0.60, 0.57, 0.54, 0.20], 0.16, 0.05, 3.6, 0.55, -0.06, now),
                    BuildingKind::Smithy => self.puff(vec3(x + 0.72, y + 1.9, z - 0.55), 1, [0.22, 0.20, 0.19, 0.35], 0.13, 0.05, 3.0, 0.6, -0.08, now),
                    _ => {}
                }
            }
        }
        let t = w.tick as f32 + alpha;
        for s in &w.shots {
            let (ax, az) = s.from.to_f32();
            let (bx, bz) = s.to.to_f32();
            if !w.visible(me, s.to) && !w.visible(me, s.from) {
                continue;
            }
            let k = ((t - s.born as f32) / (s.lands - s.born) as f32).clamp(0.0, 1.0);
            let len = ((bx - ax).powi(2) + (bz - az).powi(2)).sqrt();
            let (h0, h1) = (ground(&w.map, ax, az).max(WATER) + if s.blow.from.is_none() { 2.2 } else { 0.62 }, ground(&w.map, bx, bz).max(WATER) + 0.4);
            let arc = len * 0.10;
            let (x, z) = (ax + (bx - ax) * k, az + (bz - az) * k);
            let y = h0 + (h1 - h0) * k + arc * 4.0 * k * (1.0 - k);
            let slope = ((h1 - h0) + arc * 4.0 * (1.0 - 2.0 * k)) / len.max(0.1);
            self.moving.push(Inst { pos: [x, y, z], yaw: (bx - ax).atan2(bz - az), pitch: -slope.atan(), mesh: r.mesh(M::Shot(s.kind)), scale: 1.15, ..Default::default() });
        }
        for c in &mut self.corpses {
            c.t += dt;
            c.inst.phase = c.t * 1.9;
            c.inst.fade = (1.0 - (c.t - 9.0) / 2.0).clamp(0.0, 1.0);
            self.moving.push(c.inst);
        }
        self.corpses.retain(|c| c.t < 11.0);
        for s in &mut self.sunk {
            s.t += dt;
            let k = (s.t / 5.0).min(1.0);
            let mut i = s.inst;
            i.pos[1] -= 1.5 * k * k;
            i.pitch = 0.55 * k;
            self.moving.push(i);
        }
        self.sunk.retain(|s| s.t < 5.0);
        for f in &mut self.felled {
            f.t += dt;
            let k = (f.t / 1.1).min(1.0);
            self.moving.push(Inst { pos: f.pos.to_array(), yaw: f.yaw, pitch: 1.5 * k * k, mesh: f.mesh, scale: f.scale, tint: f.tint, fade: (1.0 - (f.t - 1.6) / 0.8).clamp(0.0, 1.0), ..Default::default() });
        }
        self.felled.retain(|f| f.t < 2.4);
        for q in &mut self.ruins {
            q.t += dt;
            self.moving.push(Inst { pos: [q.x, ground(&w.map, q.x, q.z).max(WATER - 0.10), q.z], mesh: r.mesh(M::Rubble(q.size)), fade: (1.0 - (q.t - 38.0) / 4.0).clamp(0.0, 1.0), ..Default::default() });
        }
        self.ruins.retain(|q| q.t < 42.0);
    }

    pub fn flush(&mut self, g: &Gpu, r: &mut World3d) {
        r.emit(g, &self.parts);
        self.parts.clear();
    }

    /// Ease the fog texture toward what is visible.
    pub fn fog(&mut self, g: &Gpu, r: &World3d, w: &World, me: u8, dt: f32) {
        let step = ((dt * 620.0) as i32).clamp(1, 255);
        let mut changed = false;
        for (px, s) in self.fog.chunks_exact_mut(2).zip(&w.players[me as usize].sight) {
            for (c, on) in [(0, *s == 2), (1, *s > 0)] {
                let want = if on { 255i32 } else { 0 };
                let v = px[c] as i32;
                if v != want {
                    px[c] = (v + (want - v).clamp(-step, step)) as u8;
                    changed = true;
                }
            }
        }
        if changed {
            r.set_fog(g, &self.fog);
        }
    }
    pub fn minimap(&mut self, w: &World, me: u8, now: f32) -> Option<Vec<u8>> {
        if (now - self.mini_at).abs() < 0.2 {
            return None;
        }
        self.mini_at = now;
        let m = &w.map;
        let sight = &w.players[me as usize].sight;
        let mut px = vec![255u8; (m.n * m.n * 4) as usize];
        px.par_chunks_exact_mut(4).with_min_len(2048).enumerate().for_each(|(i, out)| {
            let c = match m.terrain[i] {
                Terrain::Grass => [104, 112, 52],
                Terrain::Meadow => [78, 108, 48],
                Terrain::Dirt => [136, 104, 70],
                Terrain::Sand => [184, 158, 110],
                Terrain::Shallow => [84, 140, 140],
                Terrain::Water => [36, 84, 108],
            };
            let c = match m.node_at[i] {
                map::NONE => c,
                k => match m.nodes[k as usize].kind {
                    NodeKind::Tree => [48, 74, 36],
                    NodeKind::Berry | NodeKind::Carcass => [190, 60, 70],
                    NodeKind::ClayPit => [206, 118, 66],
                    NodeKind::Vein => [80, 200, 170],
                    NodeKind::Fish => [196, 214, 208],
                },
            };
            let (n, d) = match sight[i] {
                0 => (0, 1),
                1 => (5, 10),
                _ => (1, 1),
            };
            out[..3].copy_from_slice(&[(c[0] * n / d + 10) as u8, (c[1] * n / d + 8) as u8, (c[2] * n / d + 9) as u8]);
        });
        let mut dot = |x: i32, y: i32, c: [u8; 3]| {
            if m.inside(x, y) {
                px[m.at(x, y) * 4..][..3].copy_from_slice(&c);
            }
        };
        for b in w.bldgs.iter().filter(|b| w.seen_building(me, b)) {
            for (x, y) in b.rect().tiles() {
                dot(x, y, team_rgb(b.owner));
            }
        }
        for u in w.units.iter().filter(|u| u.owner != GAIA && (u.owner == me || w.visible(me, u.pos))) {
            let c = if u.owner == w.raiders() { [12, 8, 16] } else { team_rgb(u.owner).map(|v| v.saturating_add(40)) };
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                dot(u.pos.tx() + dx, u.pos.ty() + dy, c);
            }
        }
        Some(px)
    }
}

/// The people of a player. Raiders and beasts have none.
pub fn civ_of(w: &World, owner: u8) -> Option<Civ> {
    (owner < w.peoples()).then(|| w.players[owner as usize].civ)
}
/// Row of the palette in common.wgsl: the wild come sixth and the raiders last.
pub fn tint_of(w: &World, owner: u8) -> u32 {
    if owner == GAIA { 6 } else if owner == w.raiders() { 7 } else { owner as u32 }
}
pub fn team_rgb(p: u8) -> [u8; 3] {
    [[222, 92, 58], [70, 140, 214], [72, 184, 152], [236, 188, 62], [172, 100, 190], [220, 222, 216]][p as usize % 6]
}

/// How black a building is, 0 to 7.
fn soot(b: &Building) -> u32 {
    let hurt = b.hp as f32 / b.max_hp as f32;
    if b.kind == BuildingKind::Field { 0 } else { ((0.62 - hurt).max(0.0) * 12.0).min(7.0) as u32 }
}
pub fn building_inst(r: &World3d, w: &World, kind: BuildingKind, owner: u8, x: f32, z: f32, progress: f32) -> Inst {
    let late = w.players[owner as usize].era >= Era::Late;
    if shield_wall(w, kind, owner) {
        return Inst { pos: [x, floor(&w.map, kind, x, z), z], yaw: outward(w, owner, x, z), mesh: r.mesh(M::Shields), flags: owner as u32, progress, ..Default::default() };
    }
    let yaw = if kind == BuildingKind::Harbour { seaward(&w.map, x, z) } else { 0.0 };
    Inst { pos: [x, floor(&w.map, kind, x, z), z], yaw, mesh: r.mesh(M::Building(kind, late)), flags: owner as u32, progress, ..Default::default() }
}
/// At Qadesh the king's camp was fenced with shields, not stakes.
pub fn shield_wall(w: &World, kind: BuildingKind, owner: u8) -> bool {
    kind == BuildingKind::Palisade && owner == 0 && w.story.as_ref().is_some_and(|s| s.tale == cc_sim::story::Tale::Qadesh)
}
/// The turn that makes a length of a camp's wall face away from the tent.
fn outward(w: &World, owner: u8, x: f32, z: f32) -> f32 {
    let Some(c) = w.bldgs.iter().find(|b| b.owner == owner && b.kind == BuildingKind::Tent).map(|b| b.rect().center()) else { return 0.0 };
    let (dx, dz) = (x - c.x as f32 / ONE as f32, z - c.y as f32 / ONE as f32);
    let wall = |dx: i32, dz: i32| {
        let (a, b) = (x.floor() as i32 + dx, z.floor() as i32 + dz);
        w.map.inside(a, b) && w.bldgs.iter().any(|q| q.kind == BuildingKind::Palisade && (q.x, q.y) == (a, b))
    };
    let (along_x, along_z) = (wall(1, 0) || wall(-1, 0), wall(0, 1) || wall(0, -1));
    match (along_x, along_z) {
        (true, false) => if dz > 0.0 { 0.0 } else { std::f32::consts::PI },
        (false, true) => std::f32::consts::FRAC_PI_2 * dx.signum(),
        _ => dx.signum().atan2(dz.signum()),
    }
}
/// The quarter turn that points a Harbour's quay at the most open water.
fn seaward(m: &Map, x: f32, z: f32) -> f32 {
    let wet = |q: usize| {
        let (dx, dz) = [(0, 1), (1, 0), (0, -1), (-1, 0)][q];
        let (cx, cz) = (x.floor() as i32, z.floor() as i32);
        (1..=4).flat_map(|d| (-1..=1).map(move |s| (cx + dx * d + dz * s, cz + dz * d + dx * s))).filter(|(a, b)| m.inside(*a, *b) && m.wet(*a, *b)).count()
    };
    let best = (0..4).max_by_key(|q| (wet(*q), 4 - q)).unwrap();
    best as f32 * std::f32::consts::FRAC_PI_2
}
