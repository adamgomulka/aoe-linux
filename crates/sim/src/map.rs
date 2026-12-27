//! Terrain, resource nodes, tile occupancy and the map generator.

use crate::math::*;
use serde::{Deserialize, Serialize};

#[derive(Copy, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[repr(u8)]
pub enum Terrain {
    Grass,
    Meadow,
    Dirt,
    Sand,
    Shallow,
    Water,
}

#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum NodeKind {
    Tree,
    Berry,
    ClayPit,
    Vein,
    Carcass,
}
impl NodeKind {
    pub fn res(self) -> crate::Res {
        match self {
            NodeKind::Tree => crate::Res::Timber,
            NodeKind::Berry | NodeKind::Carcass => crate::Res::Food,
            NodeKind::ClayPit => crate::Res::Clay,
            NodeKind::Vein => crate::Res::Metal,
        }
    }
    pub fn amount(self) -> i32 {
        match self {
            NodeKind::Tree => 90,
            NodeKind::Berry => 180,
            NodeKind::ClayPit | NodeKind::Vein => 450,
            NodeKind::Carcass => 130,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            NodeKind::Tree => "Tree",
            NodeKind::Berry => "Berry Thicket",
            NodeKind::ClayPit => "Clay Pit",
            NodeKind::Vein => "Metal Vein",
            NodeKind::Carcass => "Carcass",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Node {
    pub kind: NodeKind,
    pub x: i32,
    pub y: i32,
    /// Zero means exhausted; the slot is never reused.
    pub amount: i32,
}
impl Node {
    pub fn pos(&self) -> V2 {
        V2::tile(self.x, self.y)
    }
    pub fn rect(&self) -> Rect {
        Rect::sized(self.x, self.y, 1)
    }
}

#[derive(Copy, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum MapKind {
    Riverlands,
    OpenSteppe,
    DeepWood,
    LakeCountry,
}
impl MapKind {
    pub const ALL: [MapKind; 4] = [MapKind::Riverlands, MapKind::OpenSteppe, MapKind::DeepWood, MapKind::LakeCountry];
    pub fn name(self) -> &'static str {
        ["Riverlands", "Open Steppe", "Deep Wood", "Lake Country"][self as usize]
    }
    pub fn desc(self) -> &'static str {
        [
            "A river splits the land. Fords decide wars.",
            "Wide grass, few trees, nowhere to hide.",
            "Dense forest with narrow clearings.",
            "Scattered lakes shape every approach.",
        ][self as usize]
    }
}

pub const B_TERRAIN: u8 = 1;
pub const B_NODE: u8 = 2;
pub const B_BUILDING: u8 = 4;
/// Blocked for everyone except the gate's owner.
pub const B_GATE: u8 = 8;
pub const NONE: u32 = u32::MAX;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Map {
    pub n: i32,
    pub kind: MapKind,
    pub terrain: Vec<Terrain>,
    /// Vertex heights, (n+1)^2, in 1/64 tile. Cosmetic.
    pub height: Vec<i16>,
    pub block: Vec<u8>,
    pub gate: Vec<u8>,
    pub node_at: Vec<u32>,
    pub bld_at: Vec<u32>,
    pub nodes: Vec<Node>,
    pub starts: Vec<(i32, i32)>,
    pub elk: Vec<V2>,
    /// Walkable-region label per tile; 0 is blocked. Derived, so not saved.
    #[serde(skip)]
    pub comp: Vec<u16>,
    #[serde(skip)]
    pub comp_ok: bool,
}

impl Map {
    pub fn at(&self, x: i32, y: i32) -> usize {
        (y * self.n + x) as usize
    }
    pub fn inside(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.n && y < self.n
    }
    pub fn passable(&self, x: i32, y: i32, who: u8) -> bool {
        if !self.inside(x, y) {
            return false;
        }
        let i = self.at(x, y);
        let b = self.block[i];
        b == 0 || (b == B_GATE && self.gate[i] == who)
    }
    pub fn buildable(&self, x: i32, y: i32) -> bool {
        if x < 1 || y < 1 || x >= self.n - 1 || y >= self.n - 1 {
            return false;
        }
        let i = self.at(x, y);
        self.block[i] == 0 && self.bld_at[i] == NONE && self.node_at[i] == NONE && (self.terrain[i] as u8) < Terrain::Shallow as u8
    }
    pub fn height_at(&self, p: V2) -> f32 {
        let (x, y) = p.to_f32();
        self.height_f(x, y)
    }
    pub fn height_f(&self, x: f32, y: f32) -> f32 {
        let x = x.clamp(0.0, self.n as f32 - 0.001);
        let y = y.clamp(0.0, self.n as f32 - 0.001);
        let (xi, yi) = (x as usize, y as usize);
        let (fx, fy) = (x - xi as f32, y - yi as f32);
        let s = self.n as usize + 1;
        let h = |a: usize, b: usize| self.height[b * s + a] as f32 / 64.0;
        let top = h(xi, yi) * (1.0 - fx) + h(xi + 1, yi) * fx;
        let bot = h(xi, yi + 1) * (1.0 - fx) + h(xi + 1, yi + 1) * fx;
        top * (1.0 - fy) + bot * fy
    }
    pub fn add_node(&mut self, kind: NodeKind, x: i32, y: i32) -> Option<u32> {
        if !self.inside(x, y) {
            return None;
        }
        let i = self.at(x, y);
        if self.node_at[i] != NONE || self.bld_at[i] != NONE || self.block[i] != 0 {
            return None;
        }
        let id = self.nodes.len() as u32;
        self.nodes.push(Node { kind, x, y, amount: kind.amount() });
        self.node_at[i] = id;
        if kind != NodeKind::Carcass {
            self.block[i] |= B_NODE;
            self.comp_ok = false;
        }
        Some(id)
    }
    pub fn drop_node(&mut self, id: u32) {
        let (x, y) = (self.nodes[id as usize].x, self.nodes[id as usize].y);
        let i = self.at(x, y);
        self.nodes[id as usize].amount = 0;
        self.node_at[i] = NONE;
        self.block[i] &= !B_NODE;
        self.comp_ok = false;
    }
    /// Relabel connected walkable regions if occupancy changed. Gates count as open.
    pub fn refresh_comp(&mut self) {
        if self.comp_ok {
            return;
        }
        let n = self.n;
        self.comp.clear();
        self.comp.resize((n * n) as usize, 0);
        let mut next = 0u16;
        let mut stack = Vec::new();
        for s in 0..(n * n) as usize {
            if self.comp[s] != 0 || self.block[s] & !B_GATE != 0 {
                continue;
            }
            next = next.saturating_add(1);
            self.comp[s] = next;
            stack.push(s as i32);
            while let Some(c) = stack.pop() {
                let (x, y) = (c % n, c / n);
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let (nx, ny) = (x + dx, y + dy);
                    if self.inside(nx, ny) {
                        let i = self.at(nx, ny);
                        if self.comp[i] == 0 && self.block[i] & !B_GATE == 0 {
                            self.comp[i] = next;
                            stack.push(i as i32);
                        }
                    }
                }
            }
        }
        self.comp_ok = true;
    }
    pub fn comp_at(&self, x: i32, y: i32) -> u16 {
        if self.inside(x, y) { self.comp[self.at(x, y)] } else { 0 }
    }
    /// Can someone standing in region `c` touch this rectangle?
    pub fn touches(&self, r: Rect, c: u16) -> bool {
        r.grow(1).tiles().any(|(x, y)| self.comp_at(x, y) == c)
    }
    /// Nearest free tile to (x, y), optionally in a given region.
    pub fn nearest_free(&self, x: i32, y: i32, comp: Option<u16>, max: i32) -> Option<(i32, i32)> {
        let ok = |a: i32, b: i32| self.passable(a, b, 255) && comp.is_none_or(|c| self.comp_at(a, b) == c);
        for r in 0..=max {
            let mut best: Option<(i32, (i32, i32))> = None;
            let mut see = |a: i32, b: i32| {
                if ok(a, b) {
                    let d = (a - x).pow(2) + (b - y).pow(2);
                    if best.is_none_or(|(bd, _)| d < bd) {
                        best = Some((d, (a, b)));
                    }
                }
            };
            for i in -r..=r {
                see(x + i, y - r);
                see(x + i, y + r);
                see(x - r, y + i);
                see(x + r, y + i);
            }
            if let Some((_, t)) = best {
                return Some(t);
            }
        }
        None
    }
}

/// Smooth value noise in 0..1.
struct Noise(u64);
impl Noise {
    fn h(&self, x: i32, y: i32) -> f32 {
        Rng(self.0 ^ (x as u32 as u64) << 32 ^ (y as u32 as u64)).unit()
    }
    fn at(&self, x: f32, y: f32) -> f32 {
        let (xf, yf) = (x.floor(), y.floor());
        let (xi, yi) = (xf as i32, yf as i32);
        let s = |t: f32| t * t * (3.0 - 2.0 * t);
        let (u, v) = (s(x - xf), s(y - yf));
        let a = self.h(xi, yi) * (1.0 - u) + self.h(xi + 1, yi) * u;
        let b = self.h(xi, yi + 1) * (1.0 - u) + self.h(xi + 1, yi + 1) * u;
        a * (1.0 - v) + b * v
    }
    fn fbm(&self, x: f32, y: f32) -> f32 {
        let (mut s, mut a, mut f, mut t) = (0.0, 0.5, 1.0, 0.0);
        for i in 0..4 {
            s += a * self.at(x * f + i as f32 * 17.3, y * f - i as f32 * 9.1);
            t += a;
            a *= 0.5;
            f *= 2.0;
        }
        s / t
    }
}

pub fn generate(kind: MapKind, n: i32, players: usize, seed: u64) -> Map {
    let mut rng = Rng(seed ^ 0xC1A7_C209);
    let nn = (n * n) as usize;
    let mut m = Map {
        n, kind,
        terrain: vec![Terrain::Grass; nn],
        height: vec![0; ((n + 1) * (n + 1)) as usize],
        block: vec![0; nn],
        gate: vec![255; nn],
        node_at: vec![NONE; nn],
        bld_at: vec![NONE; nn],
        nodes: Vec::new(),
        starts: Vec::new(),
        elk: Vec::new(),
        comp: Vec::new(),
        comp_ok: false,
    };
    let (n_wet, n_wood, n_tone, n_hill) = (Noise(rng.next()), Noise(rng.next()), Noise(rng.next()), Noise(rng.next()));

    // Starts sit on a ring so nobody is favoured.
    let turn = rng.unit() * std::f32::consts::TAU;
    let c = n as f32 / 2.0;
    for i in 0..players {
        let a = turn + i as f32 * std::f32::consts::TAU / players as f32;
        let r = c * 0.66;
        let lim = |v: f32| (v as i32).clamp(14, n - 15);
        m.starts.push((lim(c + a.cos() * r), lim(c + a.sin() * r)));
    }
    let start_d = |m: &Map, x: i32, y: i32| {
        m.starts.iter().map(|s| (((s.0 - x).pow(2) + (s.1 - y).pow(2)) as f32).sqrt()).fold(1e9f32, f32::min)
    };

    // A river bends through the middle, across the line between starts.
    let ra = turn + std::f32::consts::PI / players.max(2) as f32;
    let (rx, ry) = (ra.cos(), ra.sin());
    let mut wet = vec![0f32; nn];
    for y in 0..n {
        for x in 0..n {
            let (fx, fy) = (x as f32 - c, y as f32 - c);
            let i = (y * n + x) as usize;
            let mut w = match kind {
                MapKind::Riverlands => {
                    let along = fx * rx + fy * ry;
                    let across = -fx * ry + fy * rx;
                    let bend = (n_wet.at(along * 0.035 + 50.0, 3.0) - 0.5) * 34.0;
                    let width = 3.6 + n_wet.at(along * 0.08, 9.0) * 2.4;
                    1.0 - (across - bend).abs() / width.max(0.1)
                }
                MapKind::LakeCountry => (n_wet.fbm(x as f32 * 0.045, y as f32 * 0.045) - 0.60) * 9.0,
                MapKind::OpenSteppe => (n_wet.fbm(x as f32 * 0.05, y as f32 * 0.05) - 0.74) * 9.0,
                MapKind::DeepWood => (n_wet.fbm(x as f32 * 0.05, y as f32 * 0.05) - 0.70) * 9.0,
            };
            let d = start_d(&m, x, y);
            if d < 17.0 {
                w -= (17.0 - d) * 0.35;
            }
            wet[i] = w;
            let tone = n_tone.fbm(x as f32 * 0.06, y as f32 * 0.06);
            m.terrain[i] = if w > 0.42 {
                Terrain::Water
            } else if w > 0.0 {
                Terrain::Shallow
            } else if w > -0.45 {
                Terrain::Sand
            } else if tone > 0.58 {
                Terrain::Meadow
            } else if tone < 0.36 {
                Terrain::Dirt
            } else {
                Terrain::Grass
            };
        }
    }
    // Fords across the river: turn deep water to shallows in a few bands.
    if kind == MapKind::Riverlands {
        let bands = [-0.52f32, 0.0, 0.52];
        for y in 0..n {
            for x in 0..n {
                let along = (x as f32 - c) * rx + (y as f32 - c) * ry;
                if bands.iter().any(|b| (along - b * c).abs() < 3.6) {
                    let i = (y * n + x) as usize;
                    if m.terrain[i] == Terrain::Water {
                        m.terrain[i] = Terrain::Shallow;
                    }
                }
            }
        }
    }
    // Heights: rolling hills, flattened at starts, dished under water.
    for y in 0..=n {
        for x in 0..=n {
            let hill = n_hill.fbm(x as f32 * 0.04, y as f32 * 0.04) - 0.35;
            let mut h = hill.max(0.0) * 5.5;
            let d = start_d(&m, x, y);
            h *= ((d - 8.0) / 14.0).clamp(0.12, 1.0);
            let w = wet[(y.min(n - 1) * n + x.min(n - 1)) as usize];
            let shore = ((-w - 0.2) / 3.0).clamp(0.0, 1.0);
            h *= shore;
            if w > -0.2 {
                h = -((w + 0.2) * 1.1).min(1.15);
            }
            m.height[(y * (n + 1) + x) as usize] = (h * 64.0) as i16;
        }
    }
    for i in 0..nn {
        if m.terrain[i] == Terrain::Water {
            m.block[i] = B_TERRAIN;
        }
    }

    // Everything each player needs, placed identically by distance.
    for si in 0..m.starts.len() {
        let (sx, sy) = m.starts[si];
        let spin = rng.unit() * std::f32::consts::TAU;
        let spot = |k: f32, r: f32| {
            let a = spin + k * std::f32::consts::TAU;
            (sx + (a.cos() * r) as i32, sy + (a.sin() * r) as i32)
        };
        let clump = |m: &mut Map, rng: &mut Rng, kind: NodeKind, at: (i32, i32), count: i32| {
            let mut placed = 0;
            for r in 0..7 {
                for _ in 0..(r * 8 + 1) {
                    if placed >= count {
                        return;
                    }
                    let (x, y) = (at.0 + rng.range(-r, r), at.1 + rng.range(-r, r));
                    if m.inside(x, y) && (x - sx).abs().max((y - sy).abs()) > 3 && m.buildable(x, y) {
                        m.add_node(kind, x, y);
                        placed += 1;
                    }
                }
            }
            // Crowded or wet ground: take the closest tiles that will do.
            for r in 0..16 {
                for (x, y) in crate::cmd::ring(at.0, at.1, r) {
                    if placed < count && m.inside(x, y) && (x - sx).abs().max((y - sy).abs()) > 3 && m.buildable(x, y) {
                        m.add_node(kind, x, y);
                        placed += 1;
                    }
                }
            }
        };
        clump(&mut m, &mut rng, NodeKind::Berry, spot(0.0, 7.0), 6);
        clump(&mut m, &mut rng, NodeKind::ClayPit, spot(0.30, 9.0), 5);
        clump(&mut m, &mut rng, NodeKind::Vein, spot(0.62, 10.0), 5);
        clump(&mut m, &mut rng, NodeKind::Tree, spot(0.16, 10.0), 18);
        clump(&mut m, &mut rng, NodeKind::Tree, spot(0.46, 11.0), 22);
        clump(&mut m, &mut rng, NodeKind::Tree, spot(0.80, 10.0), 18);
        clump(&mut m, &mut rng, NodeKind::ClayPit, spot(0.95, 21.0), 6);
        clump(&mut m, &mut rng, NodeKind::Vein, spot(0.40, 22.0), 7);
        clump(&mut m, &mut rng, NodeKind::Berry, spot(0.72, 20.0), 6);
        for (k, r) in [(0.88, 13.0), (0.22, 16.0)] {
            let (ex, ey) = spot(k, r);
            for _ in 0..4 {
                let (x, y) = (ex + rng.range(-2, 2), ey + rng.range(-2, 2));
                if m.passable(x, y, 255) {
                    m.elk.push(V2::tile(x, y));
                }
            }
        }
    }
    // Forests.
    let (thresh, freq) = match kind {
        MapKind::Riverlands => (0.575, 0.075),
        MapKind::OpenSteppe => (0.66, 0.09),
        MapKind::DeepWood => (0.475, 0.07),
        MapKind::LakeCountry => (0.57, 0.08),
    };
    for y in 1..n - 1 {
        for x in 1..n - 1 {
            let d = start_d(&m, x, y);
            if d < 13.0 || !m.buildable(x, y) {
                continue;
            }
            let f = n_wood.fbm(x as f32 * freq, y as f32 * freq);
            let edge = (f - thresh) * 14.0;
            if edge > 0.0 && rng.unit() < edge.min(0.86) || rng.unit() < 0.006 {
                m.add_node(NodeKind::Tree, x, y);
            }
        }
    }
    // Contested deposits in the open.
    for _ in 0..n / 14 {
        let (x, y) = (rng.range(6, n - 7), rng.range(6, n - 7));
        if start_d(&m, x, y) < 24.0 {
            continue;
        }
        let kind = [NodeKind::Vein, NodeKind::ClayPit, NodeKind::Berry][rng.below(3) as usize];
        for _ in 0..14 {
            let (a, b) = (x + rng.range(-2, 2), y + rng.range(-2, 2));
            if m.buildable(a, b) {
                m.add_node(kind, a, b);
            }
        }
        if m.passable(x + 4, y, 255) {
            for k in 0..3 {
                m.elk.push(V2::tile(x + 4, y) + V2::new(k * 300, k * 200));
            }
        }
    }
    connect(&mut m);
    m
}

/// Make sure every start can walk to every other: cut a track where it cannot.
fn connect(m: &mut Map) {
    for i in 1..m.starts.len() {
        m.refresh_comp();
        let (a, b) = (m.starts[0], m.starts[i]);
        if m.comp_at(a.0, a.1) == m.comp_at(b.0, b.1) {
            continue;
        }
        let mut moved = Vec::new();
        let steps = (a.0 - b.0).abs().max((a.1 - b.1).abs()).max(1);
        for s in 0..=steps {
            let (x, y) = (a.0 + (b.0 - a.0) * s / steps, a.1 + (b.1 - a.1) * s / steps);
            for (tx, ty) in (Rect { x0: x - 1, y0: y - 1, x1: x + 1, y1: y + 1 }).tiles() {
                if !m.inside(tx, ty) {
                    continue;
                }
                let k = m.at(tx, ty);
                if m.node_at[k] != NONE {
                    let kind = m.nodes[m.node_at[k] as usize].kind;
                    if kind != NodeKind::Tree {
                        moved.push((kind, tx, ty));
                    }
                    m.drop_node(m.node_at[k]);
                }
                if m.terrain[k] == Terrain::Water {
                    m.terrain[k] = Terrain::Shallow;
                    m.block[k] = 0;
                }
            }
        }
        // Deposits in the way shift beside the track instead of vanishing.
        let on_track = |x: i32, y: i32| {
            (0..=steps).any(|s| (a.0 + (b.0 - a.0) * s / steps - x).abs() <= 1 && (a.1 + (b.1 - a.1) * s / steps - y).abs() <= 1)
        };
        for (kind, x, y) in moved {
            let spot = (1..9).flat_map(|r| crate::cmd::ring(x, y, r)).find(|(x, y)| {
                m.inside(*x, *y) && !on_track(*x, *y) && {
                    let k = m.at(*x, *y);
                    m.node_at[k] != NONE && m.nodes[m.node_at[k] as usize].kind == NodeKind::Tree || m.buildable(*x, *y)
                }
            });
            if let Some((x, y)) = spot {
                let k = m.at(x, y);
                if m.node_at[k] != NONE {
                    m.drop_node(m.node_at[k]);
                }
                m.add_node(kind, x, y);
            }
        }
        m.comp_ok = false;
    }
    m.nodes.retain(|n| n.amount > 0);
    m.node_at.fill(NONE);
    for (i, nd) in m.nodes.iter().enumerate() {
        m.node_at[(nd.y * m.n + nd.x) as usize] = i as u32;
    }
    m.comp_ok = false;
    m.refresh_comp();
}
