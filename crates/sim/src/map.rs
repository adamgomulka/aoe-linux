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
    Fish,
}
impl NodeKind {
    pub fn res(self) -> crate::Res {
        match self {
            NodeKind::Tree => crate::Res::Timber,
            NodeKind::Berry | NodeKind::Carcass | NodeKind::Fish => crate::Res::Food,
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
            NodeKind::Fish => 320,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            NodeKind::Tree => "Tree",
            NodeKind::Berry => "Berry Thicket",
            NodeKind::ClayPit => "Clay Pit",
            NodeKind::Vein => "Copper Vein",
            NodeKind::Carcass => "Carcass",
            NodeKind::Fish => "Fish Shoal",
        }
    }
    /// Lies in open water, out of reach on foot.
    pub fn sea(self) -> bool {
        self == NodeKind::Fish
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
    MiddleSea,
    BrokenIsles,
}
impl MapKind {
    pub const ALL: [MapKind; 6] =
        [MapKind::Riverlands, MapKind::OpenSteppe, MapKind::DeepWood, MapKind::LakeCountry, MapKind::MiddleSea, MapKind::BrokenIsles];
    pub fn name(self) -> &'static str {
        ["Riverlands", "Open Steppe", "Deep Wood", "Lake Country", "Middle Sea", "Broken Isles"][self as usize]
    }
    pub fn desc(self) -> &'static str {
        [
            "A river splits the land. Fords decide wars.",
            "Wide grass, few trees, nowhere to hide.",
            "Dense forest with narrow clearings.",
            "Scattered lakes shape every approach.",
            "One great water with every people on its shore, and a strait that leads out. March around or sail across.",
            "Each people has an island of its own. Nobody arrives except by ship.",
        ][self as usize]
    }
}

pub const B_TERRAIN: u8 = 1;
pub const B_NODE: u8 = 2;
pub const B_BUILDING: u8 = 4;
/// Blocked for everyone except the gate's owner and their allies.
pub const B_GATE: u8 = 8;
pub const NONE: u32 = u32::MAX;
/// Smallest water worth a harbour, in tiles.
pub const SEA_MIN: u32 = 40;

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
    pub herd: Vec<V2>,
    /// Walkable-region label per tile; 0 is blocked. Derived, so not saved.
    #[serde(skip)]
    pub comp: Vec<u16>,
    #[serde(skip)]
    pub comp_ok: bool,
    /// Water with room for a hull: no dry land beside it. Derived.
    #[serde(skip)]
    pub sail: Vec<bool>,
    /// Like `comp`, for ships.
    #[serde(skip)]
    pub sea: Vec<u16>,
    /// Tiles in each sea region.
    #[serde(skip)]
    pub sea_size: Vec<u32>,
    #[serde(skip)]
    pub sea_ok: bool,
    /// Copy of `World::pacts`: whose gates open for whom.
    #[serde(skip)]
    pub pacts: [u8; 8],
}

/// Room a ship keeps from the next one along a shore.
const BERTH: i32 = ONE * 9 / 4;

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
        b == 0 || (b == B_GATE && crate::world::allied(&self.pacts, self.gate[i], who))
    }
    /// Water, deep or not. Beyond the edge there is none.
    pub fn wet(&self, x: i32, y: i32) -> bool {
        self.inside(x, y) && self.terrain[self.at(x, y)] as u8 >= Terrain::Shallow as u8
    }
    /// Open to a unit that walks, or to one that sails.
    pub fn free(&self, sea: bool, x: i32, y: i32, who: u8) -> bool {
        if !sea {
            return self.passable(x, y, who);
        }
        self.inside(x, y) && {
            let i = self.at(x, y);
            self.sail[i] && self.block[i] & !B_TERRAIN == 0
        }
    }
    /// Room for a building that stands with its feet in the water: some shore a settler
    /// can reach on one side, and water big enough to be worth launching into.
    pub fn moorable(&self, r: Rect) -> bool {
        let mut wet = 0;
        for (x, y) in r.tiles() {
            if x < 1 || y < 1 || x >= self.n - 1 || y >= self.n - 1 {
                return false;
            }
            let i = self.at(x, y);
            if self.block[i] & !B_TERRAIN != 0 || self.bld_at[i] != NONE || self.node_at[i] != NONE {
                return false;
            }
            wet += self.wet(x, y) as i32;
        }
        let near = r.grow(1);
        wet * 9 >= r.tiles().count() as i32 * 4
            && near.tiles().any(|(x, y)| self.passable(x, y, 255) && !self.wet(x, y))
            && near.tiles().any(|(x, y)| self.sea_size_at(x, y) >= SEA_MIN)
    }
    /// Room for this building here, whatever it stands on.
    pub fn fits(&self, k: crate::BuildingKind, r: Rect) -> bool {
        if k == crate::BuildingKind::Harbour { self.moorable(r) } else { r.tiles().all(|(x, y)| self.buildable(x, y)) }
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
        let open = if kind.sea() { self.free(true, x, y, 255) } else { self.block[i] == 0 };
        if self.node_at[i] != NONE || self.bld_at[i] != NONE || !open {
            return None;
        }
        let id = self.nodes.len() as u32;
        self.nodes.push(Node { kind, x, y, amount: kind.amount() });
        self.node_at[i] = id;
        if !matches!(kind, NodeKind::Carcass | NodeKind::Fish) {
            self.block[i] |= B_NODE;
            self.comp_ok = false;
        }
        Some(id)
    }
    /// Lay `count` deposits close together, on the nearest ground that will take them.
    pub fn patch(&mut self, kind: NodeKind, x: i32, y: i32, count: usize) {
        let spots: Vec<(i32, i32)> = (0..14)
            .flat_map(|r| crate::cmd::ring(x, y, r))
            .filter(|(a, b)| if kind.sea() { (a + b) % 2 == 0 && self.free(true, *a, *b, 255) } else { self.buildable(*a, *b) })
            .take(count)
            .collect();
        for (a, b) in spots {
            self.add_node(kind, a, b);
        }
    }
    /// Take away whatever grows or lies on some ground.
    pub fn clear(&mut self, r: Rect) {
        for (x, y) in r.tiles() {
            if self.inside(x, y) && self.node_at[self.at(x, y)] != NONE {
                self.drop_node(self.node_at[self.at(x, y)]);
            }
        }
    }
    pub fn drop_node(&mut self, id: u32) {
        let (x, y) = (self.nodes[id as usize].x, self.nodes[id as usize].y);
        let i = self.at(x, y);
        self.nodes[id as usize].amount = 0;
        self.node_at[i] = NONE;
        if self.block[i] & B_NODE != 0 {
            self.block[i] &= !B_NODE;
            self.comp_ok = false;
        }
    }
    /// Relabel connected regions of land and sea if occupancy changed. Gates count as open.
    pub fn refresh_comp(&mut self) {
        let nn = (self.n * self.n) as usize;
        if self.sail.len() != nn {
            self.sail = (0..nn as i32)
                .map(|i| {
                    let r = Rect::sized(i % self.n, i / self.n, 1).grow(1);
                    r.tiles().all(|(x, y)| !self.inside(x, y) || self.wet(x, y))
                })
                .collect();
            self.sea_ok = false;
        }
        if !self.sea_ok {
            let mut l = std::mem::take(&mut self.sea);
            self.sea_size = label(self.n, &mut l, |i| self.sail[i] && self.block[i] & !B_TERRAIN == 0);
            self.sea = l;
            self.sea_ok = true;
        }
        if !self.comp_ok {
            let mut l = std::mem::take(&mut self.comp);
            label(self.n, &mut l, |i| self.block[i] & !B_GATE == 0);
            self.comp = l;
            self.comp_ok = true;
        }
    }
    pub fn region(&self, sea: bool, x: i32, y: i32) -> u16 {
        if !self.inside(x, y) {
            return 0;
        }
        if sea { self.sea[self.at(x, y)] } else { self.comp[self.at(x, y)] }
    }
    pub fn sea_size_at(&self, x: i32, y: i32) -> u32 {
        self.sea_size[self.region(true, x, y) as usize]
    }
    pub fn comp_at(&self, x: i32, y: i32) -> u16 {
        if self.inside(x, y) { self.comp[self.at(x, y)] } else { 0 }
    }
    /// Can someone standing in region `c` touch this rectangle?
    pub fn touches(&self, r: Rect, c: u16) -> bool {
        self.borders(false, r, c)
    }
    pub fn borders(&self, sea: bool, r: Rect, c: u16) -> bool {
        c != 0 && r.grow(1).tiles().any(|(x, y)| self.region(sea, x, y) == c)
    }
    /// Where a ship in sea region `s` can set people down in land region `c`, as close to
    /// `near` as possible: the ship's tile and the landing tile.
    pub fn landing(&self, s: u16, c: u16, near: V2) -> Option<((i32, i32), (i32, i32))> {
        self.berth(s, c, near, &[], self.n)
    }
    /// The same, clear of ships that already lie somewhere, looking no further than `max` tiles.
    pub fn berth(&self, s: u16, c: u16, near: V2, taken: &[V2], max: i32) -> Option<((i32, i32), (i32, i32))> {
        if s == 0 || c == 0 {
            return None;
        }
        let (nx, ny) = (near.tx(), near.ty());
        let clear = |x: i32, y: i32| taken.iter().all(|t| t.dist(V2::tile(x, y)) >= BERTH);
        for r in 0..max {
            let best = crate::cmd::ring(nx, ny, r)
                .filter(|(x, y)| self.comp_at(*x, *y) == c)
                .filter_map(|(x, y)| {
                    let hull = Rect::sized(x, y, 1).grow(2);
                    let t = hull.tiles().filter(|(a, b)| self.region(true, *a, *b) == s && clear(*a, *b)).min_by_key(|(a, b)| ((a - x).pow(2) + (b - y).pow(2), *a, *b))?;
                    Some((V2::tile(x, y).dist2(near), t, (x, y)))
                })
                .min();
            if let Some((_, t, l)) = best {
                return Some((t, l));
            }
        }
        None
    }
    /// Nearest free tile to (x, y), optionally in a given region.
    pub fn nearest_free(&self, x: i32, y: i32, comp: Option<u16>, max: i32) -> Option<(i32, i32)> {
        self.nearest(false, x, y, comp, max)
    }
    pub fn nearest(&self, sea: bool, x: i32, y: i32, comp: Option<u16>, max: i32) -> Option<(i32, i32)> {
        let ok = |a: i32, b: i32| self.free(sea, a, b, 255) && comp.is_none_or(|c| self.region(sea, a, b) == c);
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

/// Number the regions of open tiles that hang together, from 1 in reading order. Returns the
/// size of each. Works on whole runs of open tiles, for it follows every wall and felled tree.
fn label(n: i32, out: &mut Vec<u16>, open: impl Fn(usize) -> bool) -> Vec<u32> {
    fn root(up: &mut [u32], mut i: u32) -> u32 {
        while up[i as usize] != i {
            up[i as usize] = up[up[i as usize] as usize];
            i = up[i as usize];
        }
        i
    }
    let n = n as usize;
    out.clear();
    out.resize(n * n, 0);
    // Runs as (first tile, end), and for each an earlier run of its region or itself.
    let (mut runs, mut up): (Vec<(usize, usize)>, Vec<u32>) = (Vec::new(), Vec::new());
    let mut above = 0..0;
    for y in 0..n {
        let (begin, end) = (runs.len(), (y + 1) * n);
        let mut i = y * n;
        while i < end {
            if !open(i) {
                i += 1;
                continue;
            }
            let a = i;
            while i < end && open(i) {
                i += 1;
            }
            let me = up.len() as u32;
            runs.push((a, i));
            up.push(me);
            // Runs of the row above that end before this one begins are done with.
            while !above.is_empty() && runs[above.start].1 + n <= a {
                above.start += 1;
            }
            for k in above.clone().take_while(|k| runs[*k].0 + n < i) {
                let (p, q) = (root(&mut up, k as u32), root(&mut up, me));
                up[p.max(q) as usize] = p.min(q);
            }
        }
        above = begin..runs.len();
    }
    let (mut sizes, mut names) = (vec![0u32], vec![0u16; runs.len()]);
    for (k, (a, b)) in runs.iter().enumerate() {
        // The first run of a region is its root, so it comes before all others.
        let r = root(&mut up, k as u32) as usize;
        if r == k {
            if sizes.len() < u16::MAX as usize {
                sizes.push(0);
            }
            names[k] = (sizes.len() - 1) as u16;
        }
        sizes[names[r] as usize] += (b - a) as u32;
        out[*a..*b].fill(names[r]);
    }
    sizes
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

fn blank(kind: MapKind, n: i32) -> Map {
    let nn = (n * n) as usize;
    Map {
        n, kind,
        terrain: vec![Terrain::Grass; nn],
        height: vec![0; ((n + 1) * (n + 1)) as usize],
        block: vec![0; nn],
        gate: vec![255; nn],
        node_at: vec![NONE; nn],
        bld_at: vec![NONE; nn],
        nodes: Vec::new(),
        starts: Vec::new(),
        herd: Vec::new(),
        comp: Vec::new(),
        comp_ok: false,
        sail: Vec::new(),
        sea: Vec::new(),
        sea_size: Vec::new(),
        sea_ok: false,
        pacts: [0; 8],
    }
}

/// Ground for a wetness (0 is the waterline, 0.42 the edge of the deep) and a tone from bare to lush.
fn soil(w: f32, tone: f32) -> Terrain {
    if w > 0.42 {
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
    }
}

/// A land drawn by hand. Each function takes a place in tiles.
pub struct Plan<'a> {
    /// Tiles inside the waterline, negative on dry land.
    pub wet: &'a dyn Fn(f32, f32) -> f32,
    /// Shallows that can be waded, whatever the depth around them.
    pub fords: &'a [(f32, f32, f32)],
    /// Height of the hills, in tiles.
    pub hill: &'a dyn Fn(f32, f32) -> f32,
    /// 0 for open ground to 1 for thick forest.
    pub wood: &'a dyn Fn(f32, f32) -> f32,
    /// 0 for desert, 0.5 for grassland, 1 for meadows.
    pub lush: &'a dyn Fn(f32, f32) -> f32,
}

/// Distance from a point to a line through several.
pub fn away(x: f32, y: f32, line: &[(f32, f32)]) -> f32 {
    line.windows(2)
        .map(|s| {
            let ((ax, ay), (bx, by)) = (s[0], s[1]);
            let (dx, dy) = (bx - ax, by - ay);
            let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
            ((x - ax - dx * t).powi(2) + (y - ay - dy * t).powi(2)).sqrt()
        })
        .fold(f32::MAX, f32::min)
}

/// Turn a plan into a land. Banks and woods wander a little, so nothing looks ruled.
pub fn draw(kind: MapKind, n: i32, seed: u64, plan: &Plan) -> Map {
    let mut rng = Rng(seed ^ 0xD4A_317E);
    let mut m = blank(kind, n);
    let (n_x, n_y, n_wood, n_tone, n_hill) = (Noise(rng.next()), Noise(rng.next()), Noise(rng.next()), Noise(rng.next()), Noise(rng.next()));
    let wet = |x: f32, y: f32| {
        let (dx, dy) = ((n_x.fbm(x * 0.11, y * 0.11) - 0.5) * 5.0, (n_y.fbm(x * 0.11, y * 0.11) - 0.5) * 5.0);
        let w = (plan.wet)(x + dx, y + dy);
        // Banks shelve quickly: half a tile of shallows, then the deep.
        let w = if w > 0.0 { w * 0.8 } else { w * 0.5 };
        let ford = plan.fords.iter().any(|f| (x - f.0).powi(2) + (y - f.1).powi(2) < f.2 * f.2);
        if ford { w.min(0.3) } else { w }
    };
    for y in 0..n {
        for x in 0..n {
            let (i, fx, fy) = ((y * n + x) as usize, x as f32 + 0.5, y as f32 + 0.5);
            let tone = (n_tone.fbm(fx * 0.06, fy * 0.06) - 0.5) * 0.7 + 0.25 + 0.44 * (plan.lush)(fx, fy);
            m.terrain[i] = soil(wet(fx, fy), tone);
            if m.terrain[i] == Terrain::Water {
                m.block[i] = B_TERRAIN;
            }
        }
    }
    for y in 0..=n {
        for x in 0..=n {
            let (fx, fy) = (x as f32, y as f32);
            let w = wet(fx, fy);
            let roll = (n_hill.fbm(fx * 0.07, fy * 0.07) - 0.35).max(0.0) * 1.6;
            let rise = (plan.hill)(fx, fy).max(0.0);
            let h = (roll + rise * (0.75 + 0.5 * n_hill.fbm(fx * 0.15 + 40.0, fy * 0.15))) * ((-w - 0.2) / 2.4).clamp(0.0, 1.0);
            let h = if w > -0.2 { -((w + 0.2) * 1.1).min(1.15) } else { h };
            m.height[(y * (n + 1) + x) as usize] = (h * 64.0) as i16;
        }
    }
    for y in 1..n - 1 {
        for x in 1..n - 1 {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let d = (plan.wood)(fx, fy);
            if d > 0.0 && m.buildable(x, y) {
                let edge = (n_wood.fbm(fx * 0.09, fy * 0.09) - (0.86 - 0.62 * d)) * 12.0;
                if edge > 0.0 && rng.unit() < edge.min(0.62 + 0.36 * d) {
                    m.add_node(NodeKind::Tree, x, y);
                }
            }
        }
    }
    m.refresh_comp();
    m
}

pub fn generate(kind: MapKind, n: i32, players: usize, seed: u64) -> Map {
    let mut rng = Rng(seed ^ 0xC1A7_C209);
    let nn = (n * n) as usize;
    let mut m = blank(kind, n);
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

    let isles = if kind == MapKind::BrokenIsles { islands(&m, &mut rng) } else { Vec::new() };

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
                MapKind::MiddleSea => {
                    // The shore keeps about the same distance from every start on any size.
                    let wob = 0.84 + 0.34 * n_wet.fbm(x as f32 * 0.07, y as f32 * 0.07);
                    let (d, r) = ((fx * fx + fy * fy).sqrt(), (c * 0.66 - 9.0) * wob);
                    let sea = (r - d) / 4.5;
                    let sea = if r > 22.0 { sea.min((d - r * 0.24) / 3.0) } else { sea };
                    // A strait leads out between two of the peoples.
                    let (along, across) = (fx * rx + fy * ry, -fx * ry + fy * rx);
                    let bend = (n_wet.at(along * 0.05 + 70.0, 5.0) - 0.5) * 9.0;
                    if along > r * 0.6 { sea.max((3.6 - (across - bend).abs()) / 1.6) } else { sea }
                }
                MapKind::BrokenIsles => {
                    let wob = 0.84 + 0.34 * n_wet.fbm(x as f32 * 0.09, y as f32 * 0.09);
                    let land = isles.iter().map(|i| (i.2 * wob - ((x as f32 - i.0).powi(2) + (y as f32 - i.1).powi(2)).sqrt()) / 3.6);
                    // Open water all along the rim, so no bay is ever cut off.
                    let rim = x.min(y).min(n - 1 - x).min(n - 1 - y) as f32;
                    (-land.fold(-9.0f32, f32::max)).max((3.0 + 4.0 * n_wet.at(x as f32 * 0.13 + 90.0, y as f32 * 0.13) - rim) / 1.8)
                }
            };
            let d = start_d(&m, x, y);
            if d < 17.0 && kind != MapKind::BrokenIsles {
                w -= (17.0 - d) * 0.35;
            }
            wet[i] = w;
            let tone = n_tone.fbm(x as f32 * 0.06, y as f32 * 0.06);
            m.terrain[i] = soil(w, tone);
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
        if kind == MapKind::BrokenIsles {
            // No forest to walk to, so an island brings its own.
            clump(&mut m, &mut rng, NodeKind::Tree, spot(0.08, 14.0), 26);
            clump(&mut m, &mut rng, NodeKind::Tree, spot(0.56, 14.0), 26);
        }
        for (k, r) in [(0.88, 13.0), (0.22, 16.0)] {
            let (ex, ey) = spot(k, r);
            for _ in 0..4 {
                let (x, y) = (ex + rng.range(-2, 2), ey + rng.range(-2, 2));
                if m.passable(x, y, 255) {
                    m.herd.push(V2::tile(x, y));
                }
            }
        }
    }
    // Forests.
    let (thresh, freq) = match kind {
        MapKind::Riverlands => (0.575, 0.075),
        MapKind::OpenSteppe => (0.66, 0.09),
        MapKind::DeepWood => (0.475, 0.07),
        MapKind::LakeCountry | MapKind::MiddleSea => (0.57, 0.08),
        MapKind::BrokenIsles => (0.50, 0.09),
    };
    for y in 1..n - 1 {
        for x in 1..n - 1 {
            let d = start_d(&m, x, y);
            if d < 13.0 || !m.buildable(x, y) {
                continue;
            }
            // Seafarers need open beaches.
            if matches!(kind, MapKind::MiddleSea | MapKind::BrokenIsles) && wet[(y * n + x) as usize] > -0.95 {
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
                m.herd.push(V2::tile(x + 4, y) + V2::new(k * 300, k * 200));
            }
        }
    }
    // Small islands are worth the voyage.
    for (i, isle) in isles.iter().enumerate().skip(players) {
        let kinds = if i % 2 == 0 { [NodeKind::Vein, NodeKind::Berry] } else { [NodeKind::ClayPit, NodeKind::Vein] };
        for (k, count) in kinds.into_iter().zip([9, 5]) {
            let (a, mut left) = (rng.unit() * std::f32::consts::TAU, count);
            let at = ((isle.0 + a.cos() * isle.2 * 0.4) as i32, (isle.1 + a.sin() * isle.2 * 0.4) as i32);
            for (x, y) in (0..5).flat_map(|r| crate::cmd::ring(at.0, at.1, r)) {
                if left > 0 && m.inside(x, y) && m.buildable(x, y) {
                    m.add_node(k, x, y);
                    left -= 1;
                }
            }
        }
    }
    if kind == MapKind::MiddleSea {
        // The rock in the middle holds metal for whoever gets there.
        let mut left = 10;
        for (x, y) in (0..6).flat_map(|r| crate::cmd::ring(n / 2, n / 2, r)) {
            if left > 0 && m.buildable(x, y) {
                m.add_node(NodeKind::Vein, x, y);
                left -= 1;
            }
        }
    }
    if kind != MapKind::BrokenIsles {
        connect(&mut m);
    }
    m.refresh_comp();
    if matches!(kind, MapKind::MiddleSea | MapKind::BrokenIsles) {
        open_shores(&mut m);
    }
    stock_fish(&mut m, &mut rng);
    m
}

/// Centres and sizes: one island for each start, then as many small ones as fit.
fn islands(m: &Map, rng: &mut Rng) -> Vec<(f32, f32, f32)> {
    let gap = |a: (f32, f32), b: (f32, f32)| ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
    let at: Vec<(f32, f32)> = m.starts.iter().map(|s| (s.0 as f32, s.1 as f32)).collect();
    let mut close = f32::MAX;
    for i in 0..at.len() {
        for j in 0..i {
            close = close.min(gap(at[i], at[j]));
        }
    }
    let n = m.n as f32;
    let r = (n * 0.215).min(close * 0.5 - 4.0).min(27.0);
    let mut out: Vec<(f32, f32, f32)> = at.iter().map(|a| (a.0, a.1, r)).collect();
    for _ in 0..160 {
        let size = 5.5 + rng.unit() * 4.0;
        let edge = size + 3.0;
        let p = (edge + rng.unit() * (n - 2.0 * edge), edge + rng.unit() * (n - 2.0 * edge));
        if out.len() < at.len() + (m.n / 14) as usize && out.iter().all(|o| gap((o.0, o.1), p) > o.2 + size + 6.5) {
            out.push((p.0, p.1, size));
        }
    }
    out
}

/// Fell a way through the trees from any start that cannot walk to a shore fit for a harbour.
fn open_shores(m: &mut Map) {
    let main = (0..m.sea_size.len()).max_by_key(|i| (m.sea_size[*i], *i)).unwrap_or(0) as u16;
    for s in m.starts.clone() {
        m.refresh_comp();
        let home = m.comp_at(s.0, s.1);
        let spots: Vec<Rect> = (4..m.n / 2)
            .flat_map(|r| crate::cmd::ring(s.0, s.1, r))
            .map(|(x, y)| Rect::sized(x, y, 3))
            .filter(|r| m.moorable(*r) && m.borders(true, *r, main))
            .collect();
        if spots.iter().any(|r| m.touches(*r, home)) {
            continue;
        }
        let Some(r) = spots.first() else { continue };
        let (tx, ty) = (r.center().tx(), r.center().ty());
        let steps = (tx - s.0).abs().max((ty - s.1).abs()).max(1);
        for k in 0..=steps {
            let (x, y) = (s.0 + (tx - s.0) * k / steps, s.1 + (ty - s.1) * k / steps);
            for (a, b) in Rect::sized(x, y, 1).grow(1).tiles() {
                if m.inside(a, b) && m.node_at[m.at(a, b)] != NONE {
                    m.drop_node(m.node_at[m.at(a, b)]);
                }
            }
        }
    }
    m.nodes.retain(|n| n.amount > 0);
    m.node_at.fill(NONE);
    for (i, nd) in m.nodes.iter().enumerate() {
        m.node_at[(nd.y * m.n + nd.x) as usize] = i as u32;
    }
    m.comp_ok = false;
    m.refresh_comp();
}

/// Shoals in every water big enough to sail: some near each start, the rest anywhere.
fn stock_fish(m: &mut Map, rng: &mut Rng) {
    let open: Vec<(i32, i32)> = (0..m.n * m.n).map(|i| (i % m.n, i / m.n)).filter(|(x, y)| m.sea_size_at(*x, *y) >= SEA_MIN).collect();
    let shoal = |m: &mut Map, rng: &mut Rng, at: (i32, i32), count: i32| {
        let mut left = count;
        for _ in 0..40 {
            let (x, y) = (at.0 + rng.range(-3, 3), at.1 + rng.range(-3, 3));
            // Spaced out, so boats can work side by side.
            let crowded = Rect::sized(x, y, 1).grow(1).tiles().any(|(a, b)| m.inside(a, b) && m.node_at[m.at(a, b)] != NONE);
            if left > 0 && !crowded && m.add_node(NodeKind::Fish, x, y).is_some() {
                left -= 1;
            }
        }
    };
    for s in m.starts.clone() {
        for (lo, hi) in [(9.0, 23.0), (17.0, 32.0)] {
            let near: Vec<(i32, i32)> = open
                .iter()
                .copied()
                .filter(|t| {
                    let d = |s: &(i32, i32)| (((s.0 - t.0).pow(2) + (s.1 - t.1).pow(2)) as f32).sqrt();
                    d(&s) > lo && d(&s) < hi && m.starts.iter().all(|o| *o == s || d(o) > d(&s) + 4.0)
                })
                .collect();
            if !near.is_empty() {
                let at = near[rng.below(near.len() as i32) as usize];
                shoal(m, rng, at, 4);
            }
        }
    }
    for _ in 0..open.len() / 260 {
        let at = open[rng.below(open.len() as i32) as usize];
        if m.starts.iter().all(|s| (s.0 - at.0).pow(2) + (s.1 - at.1).pow(2) > 26 * 26) {
            shoal(m, rng, at, 4);
        }
    }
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
    // Fords may have changed what can be sailed.
    m.sail.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Regions must be told apart, numbered and measured as a plain flood fill would.
    #[test]
    fn regions_are_what_can_be_walked() {
        let mut dice = Rng(3);
        for round in 0..200 {
            let n = dice.range(1, 40);
            let thick = dice.range(5, 95);
            let open: Vec<bool> = (0..n * n).map(|_| dice.below(100) < thick).collect();
            let (mut want, mut sizes) = (vec![0u16; (n * n) as usize], vec![0u32]);
            for s in 0..n * n {
                if want[s as usize] != 0 || !open[s as usize] {
                    continue;
                }
                let (l, mut todo) = (sizes.len() as u16, vec![s]);
                sizes.push(0);
                want[s as usize] = l;
                while let Some(c) = todo.pop() {
                    sizes[l as usize] += 1;
                    let (x, y) = (c % n, c / n);
                    for (x, y) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                        let i = (y * n + x) as usize;
                        if x >= 0 && y >= 0 && x < n && y < n && open[i] && want[i] == 0 {
                            want[i] = l;
                            todo.push(i as i32);
                        }
                    }
                }
            }
            let mut got = vec![9; 7];
            assert_eq!(label(n, &mut got, |i| open[i]), sizes, "round {round}");
            assert_eq!(got, want, "round {round}");
        }
    }
}
