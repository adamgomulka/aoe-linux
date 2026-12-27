//! World state and the tick.

use crate::ai::Ai;
use crate::cmd::Cmd;
use crate::court::{Court, Letter};
use crate::defs::*;
use crate::fall::{Fall, Triumph, Woe};
use crate::map::{self, B_BUILDING, B_GATE, Map, MapKind, NodeKind, Terrain};
use crate::math::*;
use crate::pool::{Id, Pool};
use crate::story::{Mark, Story};
use crate::trade::Road;
use crate::units::*;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

pub const GAIA: u8 = 200;
pub const MAX_PLAYERS: usize = 6;
pub const POP_LIMIT: i32 = 200;
pub const QUEUE_MAX: usize = 10;
pub(crate) const GRID: i32 = ONE * 2;
pub(crate) const PATHS_PER_TICK: usize = 96;
const MONUMENT_TICKS: u32 = 8 * 60 * crate::TPS;

/// How a save of this version begins. Change it whenever `World` changes shape, except by new
/// fields at its end that start out as zero bytes: `World::load` supplies those to older saves.
pub const SAVE_TAG: &[u8; 8] = b"CCSAVE04";

#[derive(Copy, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Difficulty {
    Gentle,
    Steady,
    Fierce,
}
impl Difficulty {
    pub const ALL: [Difficulty; 3] = [Difficulty::Gentle, Difficulty::Steady, Difficulty::Fierce];
    pub fn name(self) -> &'static str {
        ["Gentle", "Steady", "Fierce"][self as usize]
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Seat {
    pub civ: Civ,
    /// None is a person.
    pub ai: Option<Difficulty>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Config {
    pub seed: u64,
    pub map: MapKind,
    pub size: i32,
    pub seats: Vec<Seat>,
    /// Whole map explored and visible to everyone.
    pub reveal: bool,
    /// The troubles of the twelfth century come once someone reaches the last era.
    pub collapse: bool,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Work {
    Train(UnitKind),
    Tech(Tech),
    Era(Era),
}
#[derive(Copy, Clone, Debug, Serialize, Deserialize)]
pub struct Job {
    pub what: Work,
    /// What was paid, so that a change of heart returns exactly that.
    pub cost: Cost,
    pub left: u32,
    pub total: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Building {
    pub id: Id,
    pub kind: BuildingKind,
    pub owner: u8,
    pub x: i32,
    pub y: i32,
    pub hp: i32,
    pub max_hp: i32,
    pub done: bool,
    /// Construction done, in thousandths of a builder-tick.
    pub work: i32,
    pub mend: i32,
    /// Builders seen this tick.
    pub crew: u8,
    pub queue: VecDeque<Job>,
    pub rally: Option<(V2, u32)>,
    pub cooldown: u16,
    pub food: i32,
    pub worker: Id,
    /// Bit per player who has laid eyes on it.
    pub seen: u8,
    pub hurt_at: u32,
}
impl Building {
    pub fn rect(&self) -> Rect {
        Rect::sized(self.x, self.y, self.kind.def().size)
    }
    pub fn progress(&self) -> f32 {
        if self.done { 1.0 } else { (self.work as f32 / (self.kind.def().build as f32 * 1000.0)).min(1.0) }
    }
}

/// What a player remembers of a building that fell out of sight.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Ghost {
    pub kind: BuildingKind,
    pub owner: u8,
    pub x: i32,
    pub y: i32,
    pub who: u8,
}

#[derive(Copy, Clone, Debug, Serialize, Deserialize)]
pub enum Bonus {
    Of(UnitKind),
    None,
}
#[derive(Copy, Clone, Debug, Serialize, Deserialize)]
pub struct Blow {
    pub atk: i32,
    pub dmg: Dmg,
    pub bonus: Bonus,
    pub owner: u8,
    pub from: Option<Id>,
}
/// Percent of a building's cost that Assyrians carry off when they destroy it.
const PLUNDER: i32 = 30;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Shot {
    pub kind: ShotKind,
    pub from: V2,
    pub to: V2,
    pub born: u32,
    pub lands: u32,
    pub target: Target,
    pub blow: Blow,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct Stats {
    pub gathered: [u32; 4],
    pub trained: u32,
    pub kills: u32,
    pub losses: u32,
    pub razed: u32,
    /// (tick, settlers, soldiers, score), sampled every 30 s.
    pub history: Vec<(u32, u16, u16, u32)>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Player {
    pub civ: Civ,
    pub era: Era,
    pub stock: Cost,
    pub techs: u32,
    pub pop: i32,
    pub pop_cap: i32,
    pub defeated: bool,
    /// Exchange price drift per resource.
    pub glut: [i32; 4],
    /// Per tile: 0 unexplored, 1 explored, 2 in sight.
    pub sight: Vec<u8>,
    pub start: (i32, i32),
    pub stats: Stats,
    pub alarm_at: u32,
    /// Merchants bring tin: a Merchants' Quarter stands.
    pub tin: bool,
    /// How near the people are to rising against the palace.
    pub unrest: u8,
}
impl Player {
    pub fn has(&self, t: Tech) -> bool {
        self.techs & (1 << t as u32) != 0
    }
}

/// Things that happened this tick, for sound and effects. Not part of the state.
#[derive(Clone, Debug)]
pub enum Event {
    Hit { at: V2, blade: bool },
    Loose { kind: ShotKind, at: V2 },
    Land { kind: ShotKind, at: V2 },
    Work { at: V2, pose: Pose },
    Died { kind: UnitKind, owner: u8, at: V2, face: V2 },
    Fell { kind: BuildingKind, owner: u8, at: V2 },
    Founded { owner: u8, at: V2 },
    Built { kind: BuildingKind, owner: u8, at: V2 },
    Trained { kind: UnitKind, owner: u8, at: V2 },
    Learned { tech: Tech, owner: u8 },
    NewEra { era: Era, owner: u8 },
    Alarm { owner: u8, at: V2 },
    NodeGone { node: u32 },
    Monument { owner: u8 },
    Defeated { owner: u8 },
    Won { owner: u8 },
    /// An explorer has nothing left to find.
    Explored { owner: u8, at: V2 },
    Boarded { owner: u8, at: V2 },
    /// A merchant brought goods home, or lost them on the way.
    Sold { owner: u8, at: V2, res: Res, n: i32 },
    Robbed { owner: u8, by: u8, at: V2, res: Res, n: i32 },
    Landed { owner: u8, at: V2 },
    Woe { woe: Woe, owner: u8, at: V2 },
    /// Someone in a story speaks: which of its lines.
    Herald { line: u8 },
    Goal { goal: u8, mark: Mark },
    /// An envoy from one king to another.
    Letter { from: u8, to: u8, what: Letter },
    Regent { owner: u8 },
}

/// Seats that stand together. Everyone is their own ally.
pub fn allied(pacts: &[u8; 8], a: u8, b: u8) -> bool {
    a == b || a < 8 && b < 8 && pacts[a as usize] & 1 << b != 0
}

#[derive(Default, Debug, Clone)]
pub struct Grid {
    pub w: i32,
    pub head: Vec<u32>,
    pub next: Vec<u32>,
}
#[derive(Clone, Debug)]
pub struct Drop {
    pub id: Id,
    pub owner: u8,
    pub mask: u8,
    pub rect: Rect,
    /// Regions it can be reached from, padded with 0.
    pub land: [u16; 4],
    pub sea: [u16; 4],
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct World {
    pub cfg: Config,
    pub tick: u32,
    pub rng: Rng,
    pub map: Map,
    pub players: Vec<Player>,
    pub units: Pool<Unit>,
    pub bldgs: Pool<Building>,
    pub shots: Vec<Shot>,
    pub ghosts: Vec<Ghost>,
    pub ais: Vec<Option<Ai>>,
    pub winner: Option<u8>,
    /// Tick at which a standing Monument wins, and whose it is.
    pub monument: Option<(u8, u32)>,
    pub fall: Option<Fall>,
    pub how: Option<Triumph>,
    /// A bit for each ally of each seat.
    pub pacts: [u8; 8],
    /// The story being told, if this is not an open match.
    pub story: Option<Story>,
    /// Ways to lands beyond the map.
    pub roads: Vec<Road>,
    /// Merchants out of the land, and the tick on which each comes back.
    pub abroad: Vec<(u32, Unit)>,
    pub court: Court,
    /// People indoors, and where.
    pub within: Vec<(Id, Unit)>,
    #[serde(skip)]
    pub(crate) entering: Vec<(Id, Id)>,
    #[serde(skip)]
    pub(crate) leaving: Vec<Id>,
    #[serde(skip)]
    pub events: Vec<Event>,
    #[serde(skip)]
    pub grid: Grid,
    #[serde(skip)]
    pub drops: Vec<Drop>,
    /// People who reached their ship this tick.
    #[serde(skip)]
    pub(crate) boarding: Vec<(Id, Id)>,
    /// Who keeps whose merchants out, and until when.
    pub embargo: Vec<crate::court::Errand>,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum No {
    Era(Era),
    People,
    Blocked,
    Inland,
    Unexplored,
    Housing,
    Known,
    Needs(Tech),
    Buildings,
    Busy,
    Last,
    /// No road leads abroad from here.
    Roads,
    /// No envoys go there.
    Envoys,
    /// Envoys travel with merchants, and there are none.
    Quarter,
    /// Already bound by a treaty, or they are.
    Sworn,
    Taken,
    /// Nobody would be left to stand against.
    Alone,
    /// It takes a brother.
    Brother,
    /// The roads are closed to somebody already.
    Shut,
}

impl World {
    pub fn new(cfg: Config) -> World {
        assert!((1..=MAX_PLAYERS).contains(&cfg.seats.len()), "1 to {MAX_PLAYERS} players");
        let map = map::generate(cfg.map, cfg.size, cfg.seats.len(), cfg.seed);
        let mut w = World::bare(cfg, map);
        for p in 0..w.peoples() {
            let (sx, sy) = w.players[p as usize].start;
            w.found(p, BuildingKind::Palace, sx - 2, sy - 2, true);
            for (dx, dy) in [(-3, 1), (-3, 3), (3, 0), (3, 2), (0, 4)] {
                w.spawn_near(p, UnitKind::Settler, sx + dx, sy + dy);
            }
            w.spawn_near(p, UnitKind::Outrunner, sx + 4, sy - 3);
        }
        for e in w.map.herd.clone() {
            w.spawn(GAIA, UnitKind::Gazelle, e);
        }
        w.settle();
        w.lay_roads();
        w
    }

    /// A land with its seats taken and nothing on it yet.
    pub(crate) fn bare(cfg: Config, map: Map) -> World {
        let nn = (map.n * map.n) as usize;
        // The raiders have a seat of their own, after everyone else's.
        let seats = cfg.seats.iter().map(|s| s.civ).zip(map.starts.iter().copied()).chain([(Civ::Babylon, (0, 0))]);
        let players = seats.enumerate().map(|(i, (civ, start))| Player {
            civ, era: Era::Early, stock: [220, 220, 120, 0], techs: 0, pop: 0, pop_cap: 0, defeated: false, glut: [0; 4],
            sight: vec![if cfg.reveal || i == cfg.seats.len() { 2 } else { 0 }; nn], start, stats: Stats::default(), alarm_at: 0,
            tin: false, unrest: 0,
        });
        World {
            players: players.collect(),
            fall: None, how: None, pacts: [0; 8], story: None, roads: Vec::new(), abroad: Vec::new(), court: Court::default(), within: Vec::new(), entering: Vec::new(), leaving: Vec::new(),
            ais: cfg.seats.iter().enumerate().map(|(i, s)| s.ai.map(|d| Ai::new(i as u8, d))).collect(),
            rng: Rng(cfg.seed ^ 0x5EED), tick: 0, map, units: Pool::default(), bldgs: Pool::default(), shots: Vec::new(),
            ghosts: Vec::new(), winner: None, monument: None, events: Vec::new(), grid: Grid::default(), drops: Vec::new(), boarding: Vec::new(), embargo: Vec::new(), cfg,
        }
    }

    /// Bring everything derived up to date once a new land has been furnished.
    pub(crate) fn settle(&mut self) {
        self.map.pacts = self.pacts;
        self.map.refresh_comp();
        self.recount();
        self.index_units();
        self.look();
        self.events.clear();
    }

    // ---- queries -------------------------------------------------------------------

    pub fn friends(&self, a: u8, b: u8) -> bool {
        allied(&self.pacts, a, b)
    }
    /// Would these two fight on sight? The wild is nobody's enemy.
    pub fn foes(&self, a: u8, b: u8) -> bool {
        a != GAIA && b != GAIA && !self.friends(a, b)
    }
    /// Make two seats allies, each opening its gates and sharing what it sees.
    pub fn ally(&mut self, a: u8, b: u8) {
        for (a, b) in [(a, b), (b, a)] {
            self.pacts[a as usize] |= 1 << b;
        }
        self.map.pacts = self.pacts;
    }
    /// Undo that.
    pub(crate) fn part(&mut self, a: u8, b: u8) {
        for (a, b) in [(a, b), (b, a)] {
            self.pacts[a as usize] &= !(1 << b);
        }
        self.map.pacts = self.pacts;
    }
    pub fn visible(&self, p: u8, at: V2) -> bool {
        let (x, y) = (at.tx(), at.ty());
        self.map.inside(x, y) && self.players.get(p as usize).is_some_and(|pl| pl.sight[self.map.at(x, y)] == 2)
    }
    pub fn explored(&self, p: u8, x: i32, y: i32) -> bool {
        self.map.inside(x, y) && self.players[p as usize].sight[self.map.at(x, y)] > 0
    }
    pub fn seen_building(&self, p: u8, b: &Building) -> bool {
        b.owner == p || b.seen & (1 << p) != 0
    }
    pub fn building_visible(&self, p: u8, b: &Building) -> bool {
        b.owner == p || b.rect().tiles().any(|(x, y)| self.players[p as usize].sight[self.map.at(x, y)] == 2)
    }
    pub fn target_owner(&self, t: Target) -> Option<u8> {
        match t {
            Target::Unit(i) => self.units.get(i).map(|u| u.owner),
            Target::Building(i) => self.bldgs.get(i).map(|b| b.owner),
        }
    }
    pub fn target_seen(&self, p: u8, t: Target) -> bool {
        match t {
            Target::Unit(i) => self.units.get(i).is_some_and(|u| self.visible(p, u.pos)),
            Target::Building(i) => self.bldgs.get(i).is_some_and(|b| self.seen_building(p, b)),
        }
    }
    pub fn building_at(&self, x: i32, y: i32) -> Option<&Building> {
        if !self.map.inside(x, y) {
            return None;
        }
        let b = self.map.bld_at[self.map.at(x, y)];
        if b == map::NONE { None } else { self.bldgs.get(Id(b)) }
    }
    pub fn afford(&self, p: u8, c: Cost) -> bool {
        self.players[p as usize].stock.iter().zip(c).all(|(s, c)| *s >= c)
    }
    pub fn pay(&mut self, p: u8, c: Cost) {
        for (s, c) in self.players[p as usize].stock.iter_mut().zip(c) {
            *s -= c;
        }
    }
    pub fn refund(&mut self, p: u8, c: Cost, pct: i32) {
        for (s, c) in self.players[p as usize].stock.iter_mut().zip(c) {
            *s += c * pct / 100;
        }
    }
    pub fn unit_cost(&self, p: u8, k: UnitKind) -> Cost {
        let pct = match self.players[p as usize].civ {
            Civ::Hatti if k.def().class == Class::Rider => 75,
            Civ::Mycenae if k.sea() => 85,
            _ => 100,
        };
        self.in_bronze(p, k.def().cost.map(|v| v * pct / 100))
    }
    fn in_bronze(&self, p: u8, mut c: Cost) -> Cost {
        c[Res::Metal as usize] = c[Res::Metal as usize] * self.bronze_price(p) / 100;
        c
    }
    pub fn building_cost(&self, p: u8, k: BuildingKind) -> Cost {
        let half = self.players[p as usize].civ == Civ::Crete && k == BuildingKind::Harbour;
        k.def().cost.map(|v| if half { v / 2 } else { v })
    }
    pub fn tech_cost(&self, p: u8, t: Tech) -> Cost {
        let less = self.players[p as usize].civ == Civ::Cyprus && t.def().at == BuildingKind::Smithy;
        self.in_bronze(p, t.def().cost.map(|v| if less { v * 3 / 4 } else { v }))
    }
    pub fn train_time(&self, p: u8, k: UnitKind) -> u32 {
        let t = k.def().train;
        if self.players[p as usize].civ == Civ::Hatti && k.def().from == BuildingKind::Stables { t * 2 / 3 } else { t }
    }
    pub fn tech_time(&self, p: u8, t: Tech) -> u32 {
        if self.players[p as usize].civ == Civ::Babylon { t.def().time * 7 / 10 } else { t.def().time }
    }
    pub fn job_cost(&self, p: u8, w: Work) -> Cost {
        match w {
            Work::Train(k) => self.unit_cost(p, k),
            Work::Tech(t) => self.tech_cost(p, t),
            Work::Era(e) => e.advance().0,
        }
    }
    pub fn unit_attack(&self, p: u8, k: UnitKind) -> i32 {
        let d = k.def();
        let Some(pl) = self.players.get(p as usize) else { return d.atk };
        let mut a = d.atk;
        match d.class {
            Class::Siege | Class::Worker | Class::Beast => {}
            Class::Ship if d.dmg != Dmg::Pierce => {}
            _ if k.archery() => a += pl.has(Tech::ReedArrows) as i32 + pl.has(Tech::CompositeBows) as i32,
            _ => a += pl.has(Tech::ForgedBlades) as i32 + 2 * pl.has(Tech::TinBronze) as i32,
        }
        a
    }
    pub fn unit_range(&self, p: u8, k: UnitKind) -> i32 {
        let d = k.def();
        let Some(pl) = self.players.get(p as usize) else { return d.range };
        d.range + if k.archery() { (pl.has(Tech::ReedArrows) as i32 + pl.has(Tech::CompositeBows) as i32) * ONE / 2 } else { 0 }
    }
    pub fn unit_armor(&self, p: u8, k: UnitKind) -> [i32; 2] {
        let d = k.def();
        let Some(pl) = self.players.get(p as usize) else { return d.armor };
        let mut a = d.armor;
        if matches!(d.class, Class::Infantry | Class::Spear | Class::Archer | Class::Rider) {
            let (h, s) = (pl.has(Tech::HideArmour) as i32, pl.has(Tech::ScaleArmour) as i32);
            a[0] += h + s;
            a[1] += h + 2 * s;
        }
        if pl.civ == Civ::Assyria && matches!(d.class, Class::Infantry | Class::Spear) {
            a[0] += 1;
            a[1] += 1;
        }
        a
    }
    pub fn unit_hp(&self, p: u8, k: UnitKind) -> i32 {
        let Some(pl) = self.players.get(p as usize) else { return k.def().hp };
        match k.def().class {
            Class::Rider if pl.has(Tech::HorseBreeding) => k.def().hp + 15,
            Class::Ship if pl.has(Tech::CedarHulls) => k.def().hp * 5 / 4,
            _ => k.def().hp,
        }
    }
    pub fn unit_speed(&self, p: u8, k: UnitKind) -> i32 {
        let s = k.def().speed;
        let Some(pl) = self.players.get(p as usize) else { return s };
        let pct = if k == UnitKind::Settler {
            10 * pl.has(Tech::OxCarts) as i32
        } else if k.sea() {
            15 * pl.has(Tech::BrailedSails) as i32 + 15 * (pl.civ == Civ::Crete) as i32
        } else {
            0
        };
        s * (100 + pct) / 100
    }
    pub fn building_hp(&self, p: u8, k: BuildingKind) -> i32 {
        let h = k.def().hp;
        if self.players[p as usize].has(Tech::StoneFootings) { h * 5 / 4 } else { h }
    }
    pub fn carry_cap(&self, p: u8, k: UnitKind) -> i32 {
        if k == UnitKind::FishingBoat {
            return if self.players[p as usize].has(Tech::DragNets) { 30 } else { 20 };
        }
        if self.players[p as usize].has(Tech::OxCarts) { 15 } else { 10 }
    }
    pub fn field_food(&self, p: u8) -> i32 {
        let pl = &self.players[p as usize];
        let mut f = 260;
        if pl.has(Tech::SeedStores) {
            f = f * 3 / 2;
        }
        if matches!(pl.civ, Civ::Egypt | Civ::Babylon) { f * 7 / 5 } else { f }
    }
    /// Thousandths of a resource per tick.
    pub fn gather_rate(&self, p: u8, r: Res, from: Option<NodeKind>) -> i32 {
        let pl = &self.players[p as usize];
        let mut pct = 100;
        let base = match r {
            Res::Food if from == Some(NodeKind::Carcass) => 27,
            Res::Food if from == Some(NodeKind::Fish) => 26,
            Res::Food => 21,
            Res::Timber => 21,
            Res::Clay => 20,
            Res::Metal => 19,
        };
        match r {
            Res::Food if from == Some(NodeKind::Fish) => pct += 15 * (pl.civ == Civ::Egypt) as i32 + 25 * (pl.civ == Civ::Crete) as i32 + 25 * pl.has(Tech::DragNets) as i32,
            Res::Food => pct += 15 * (pl.civ == Civ::Egypt) as i32 + 15 * pl.has(Tech::Irrigation) as i32,
            Res::Timber => pct += 20 * (pl.civ == Civ::Canaan) as i32 + 20 * pl.has(Tech::SharpAxes) as i32,
            Res::Clay => pct += 20 * pl.has(Tech::KilnWorks) as i32,
            Res::Metal => pct += 25 * (pl.civ == Civ::Cyprus) as i32 + 20 * pl.has(Tech::DeepShafts) as i32,
        }
        // Fish do not mind a drought.
        let dry = if r == Res::Food && from != Some(NodeKind::Fish) { self.harvest(p) } else { 100 };
        base * pct * dry / 10_000
    }
    /// How much of `buy` 100 of `sell` fetches at an Exchange.
    pub fn trade_rate(&self, p: u8, sell: Res, buy: Res) -> i32 {
        let pl = &self.players[p as usize];
        let g = &pl.glut;
        let par = if matches!(pl.civ, Civ::Cyprus | Civ::Canaan) { 84 } else { 72 } - if self.sky().tin_cut { 12 + 3 * pl.civ.fragility() } else { 0 };
        ((par - g[sell as usize] + g[buy as usize]) * [100, 100, 95, 85][buy as usize] / 100).clamp(14, 110)
    }
    pub fn can_train(&self, p: u8, k: UnitKind) -> Result<(), No> {
        let (d, pl) = (k.def(), &self.players[p as usize]);
        if !k.open_to(pl.civ) {
            return Err(No::People);
        }
        if k == UnitKind::Caravan && !self.road_for(k) {
            return Err(No::Roads);
        }
        if pl.era < d.era { Err(No::Era(d.era)) } else { Ok(()) }
    }
    pub fn can_research(&self, p: u8, t: Tech) -> Result<(), No> {
        let (d, pl) = (t.def(), &self.players[p as usize]);
        if pl.has(t) {
            return Err(No::Known);
        }
        if pl.era < d.era {
            return Err(No::Era(d.era));
        }
        if let Some(n) = d.needs
            && !pl.has(n)
        {
            return Err(No::Needs(n));
        }
        if self.bldgs.iter().any(|b| b.owner == p && b.queue.iter().any(|j| j.what == Work::Tech(t))) {
            return Err(No::Busy);
        }
        Ok(())
    }
    /// Distinct completed building types counting toward the next era.
    pub fn era_buildings(&self, p: u8) -> usize {
        let era = self.players[p as usize].era;
        let mut kinds = 0u32;
        for b in self.bldgs.iter() {
            let k = b.kind;
            let minor = matches!(k, BuildingKind::Palisade | BuildingKind::Gate | BuildingKind::Field | BuildingKind::Palace | BuildingKind::Dwelling);
            if b.owner == p && b.done && k.def().era == era && !minor {
                kinds |= 1 << k as u32;
            }
        }
        kinds.count_ones() as usize
    }
    pub fn era_needs(&self, p: u8) -> usize {
        if self.players[p as usize].era == Era::Late { 1 } else { 2 }
    }
    pub fn can_advance(&self, p: u8) -> Result<Era, No> {
        let next = self.players[p as usize].era.next().ok_or(No::Last)?;
        if self.bldgs.iter().any(|b| b.owner == p && b.queue.iter().any(|j| matches!(j.what, Work::Era(_)))) {
            return Err(No::Busy);
        }
        if self.era_buildings(p) < self.era_needs(p) { Err(No::Buildings) } else { Ok(next) }
    }
    pub fn can_place(&self, p: u8, k: BuildingKind, x: i32, y: i32) -> Result<(), No> {
        if self.players[p as usize].era < k.def().era {
            return Err(No::Era(k.def().era));
        }
        if !k.built() {
            return Err(No::People);
        }
        let r = Rect::sized(x, y, k.def().size);
        if r.tiles().any(|(tx, ty)| self.map.inside(tx, ty) && !self.explored(p, tx, ty)) {
            return Err(No::Unexplored);
        }
        // Nobody may close a road for good.
        let open = r.grow(1);
        if self.roads.iter().filter_map(|q| q.land).any(|(tx, ty)| open.tiles().any(|t| t == (tx, ty))) {
            return Err(No::Blocked);
        }
        if self.map.fits(k, r) {
            Ok(())
        } else if k == BuildingKind::Harbour && r.tiles().all(|(tx, ty)| self.map.inside(tx, ty) && self.map.block[self.map.at(tx, ty)] & !map::B_TERRAIN == 0) {
            Err(No::Inland)
        } else {
            Err(No::Blocked)
        }
    }

    // ---- changes -------------------------------------------------------------------

    pub fn spawn(&mut self, owner: u8, kind: UnitKind, pos: V2) -> Id {
        let hp = self.unit_hp(owner, kind);
        self.units.insert_with(|id| Unit::new(id, kind, owner, pos, hp))
    }
    fn spawn_near(&mut self, owner: u8, kind: UnitKind, x: i32, y: i32) -> Id {
        let (tx, ty) = self.map.nearest_free(x, y, None, 12).unwrap_or((x, y));
        self.spawn(owner, kind, V2::tile(tx, ty))
    }
    /// Lay a building's footprint. The caller has checked and paid.
    pub fn found(&mut self, p: u8, kind: BuildingKind, x: i32, y: i32, done: bool) -> Id {
        let hp = self.building_hp(p, kind);
        let food = if kind == BuildingKind::Field { self.field_food(p) } else { 0 };
        let id = self.bldgs.insert_with(|id| Building {
            id, kind, owner: p, x, y, hp: if done { hp } else { 1 + hp / 20 }, max_hp: hp, done, work: 0, mend: 0, crew: 0,
            queue: VecDeque::new(), rally: None, cooldown: 0, food, worker: Id::NONE, seen: 1 << p, hurt_at: 0,
        });
        let r = Rect::sized(x, y, kind.def().size);
        for (tx, ty) in r.tiles() {
            let i = self.map.at(tx, ty);
            self.map.bld_at[i] = id.0;
            if kind == BuildingKind::Gate {
                self.map.block[i] |= B_GATE;
                self.map.gate[i] = p;
            } else if !kind.walkable() {
                self.map.block[i] |= B_BUILDING;
            }
        }
        self.map.comp_ok = false;
        self.map.sea_ok &= kind != BuildingKind::Harbour;
        self.events.push(Event::Founded { owner: p, at: r.center() });
        id
    }

    pub(crate) fn shoot(&mut self, kind: ShotKind, from: V2, target: Target, at: V2, blow: Blow) {
        let t = (from.dist(at) / (ONE * 14 / 20)).max(2) as u32;
        self.events.push(Event::Loose { kind, at: from });
        self.shots.push(Shot { kind, from, to: at, born: self.tick, lands: self.tick + t, target, blow });
    }

    pub(crate) fn strike(&mut self, t: Target, b: Blow) {
        match t {
            Target::Unit(id) => {
                let Some(u) = self.units.get(id) else { return };
                let (k, owner, at) = (u.kind, u.owner, u.pos);
                let arm = self.unit_armor(owner, k);
                let extra = bonus(b.bonus, k.def().class);
                let base = match b.dmg {
                    Dmg::Blade => b.atk - arm[0],
                    Dmg::Pierce => b.atk - arm[1],
                    Dmg::Siege => b.atk,
                };
                let dmg = (base.max(1) + extra).max(1);
                let u = self.units.get_mut(id).unwrap();
                if u.hp <= 0 {
                    return;
                }
                u.hp -= dmg;
                let dead = u.hp <= 0;
                let aboard = u.cargo.len() as u32;
                // Strike back, or bolt.
                if !dead && let Some(f) = b.from {
                    if u.owner == GAIA {
                        let away = self.units.get(f).map(|a| at - a.pos).unwrap_or_default();
                        let to = at + away.with_len(ONE * 5);
                        let to = V2::new(to.x.clamp(ONE, (self.map.n - 1) * ONE), to.y.clamp(ONE, (self.map.n - 1) * ONE));
                        let u = self.units.get_mut(id).unwrap();
                        u.nav = Nav::Rest;
                        u.head(crate::path::Goal::Point(to));
                    } else if u.order == Order::Idle
                        && (k.military() || k == UnitKind::Settler)
                        && let Some(a) = self.units.get(f).map(|a| a.pos)
                        && self.engages(self.units.get(id).unwrap(), Rect::sized(a.tx(), a.ty(), 1))
                    {
                        let u = self.units.get_mut(id).unwrap();
                        u.order = Order::Attack { target: Target::Unit(f), home: Some(at) };
                        u.halt();
                    }
                }
                if dead && b.owner != GAIA && owner != GAIA {
                    self.players[b.owner as usize].stats.kills += 1 + aboard;
                    let u = self.units.get(id).unwrap();
                    let laden = k.trades() && u.carry > 0;
                    if laden {
                        // Robbers keep what the merchant was bringing home.
                        let (res, n) = (u.carry_res, u.carry);
                        self.players[b.owner as usize].stock[res as usize] += n;
                        self.events.push(Event::Robbed { owner, by: b.owner, at, res, n });
                    }
                    self.feel(owner, b.owner, if laden { -12 } else { -2 });
                }
                self.alarm(owner, at);
            }
            Target::Building(id) => {
                let extra = bonus(b.bonus, Class::Building);
                let tick = self.tick;
                let Some(t) = self.bldgs.get_mut(id).filter(|t| t.hp > 0) else { return };
                let arm = t.kind.def().armor;
                let base = match b.dmg {
                    Dmg::Blade => b.atk - arm[0],
                    Dmg::Pierce => b.atk - arm[1],
                    Dmg::Siege => b.atk,
                };
                t.hp -= (base.max(1) + extra).max(1);
                t.hurt_at = tick;
                let (kind, owner, at, dead) = (t.kind, t.owner, t.rect().center(), t.hp <= 0);
                if dead {
                    let cost = self.building_cost(owner, kind);
                    self.feel(owner, b.owner, -6);
                    let pl = &mut self.players[b.owner as usize];
                    pl.stats.razed += 1;
                    if pl.civ == Civ::Assyria && b.owner != owner {
                        for (s, c) in pl.stock.iter_mut().zip(cost) {
                            *s += c * PLUNDER / 100;
                        }
                    }
                }
                self.alarm(owner, at);
            }
        }
    }

    fn alarm(&mut self, p: u8, at: V2) {
        let Some(pl) = self.players.get_mut(p as usize) else { return };
        if self.tick > pl.alarm_at {
            pl.alarm_at = self.tick + 12 * crate::TPS;
            self.events.push(Event::Alarm { owner: p, at });
        }
    }

    pub(crate) fn defeat(&mut self, p: u8) {
        if self.players[p as usize].defeated {
            return;
        }
        self.players[p as usize].defeated = true;
        self.events.push(Event::Defeated { owner: p });
        for u in self.units.iter_mut().filter(|u| u.owner == p) {
            u.hp = 0;
        }
        for (_, u) in self.abroad.extract_if(.., |a| a.1.owner == p) {
            self.units.forget(u.id);
        }
        for (_, u) in self.within.extract_if(.., |w| w.1.owner == p) {
            self.units.forget(u.id);
        }
        for b in self.bldgs.iter_mut().filter(|b| b.owner == p) {
            b.hp = 0;
        }
    }

    /// Advance one step. `cmds` are (player, command) in a fixed order.
    pub fn step(&mut self, cmds: &[(u8, Cmd)]) {
        self.events.clear();
        self.tick += 1;
        self.map.refresh_comp();
        self.index_units();
        self.list_drops();
        for (p, c) in cmds {
            self.apply(*p, c.clone());
        }
        for i in 0..self.ais.len() {
            if self.winner.is_some() || self.players[i].defeated {
                continue;
            }
            if let Some(mut ai) = self.ais[i].take() {
                for c in ai.think(self) {
                    self.apply(i as u8, c);
                }
                self.ais[i] = Some(ai);
            }
        }
        for b in self.bldgs.iter_mut() {
            b.crew = 0;
        }
        self.step_units();
        self.step_buildings();
        self.step_fall();
        self.step_shots();
        self.bury();
        self.recount();
        if self.tick % 5 == 0 {
            self.look();
        }
        if self.tick % 100 == 0 {
            for p in &mut self.players {
                for g in &mut p.glut {
                    *g -= g.signum();
                }
            }
        }
        if self.tick.is_multiple_of(30 * crate::TPS) {
            self.sample();
        }
        self.step_story();
        self.step_court();
        self.judge();
    }

    fn list_drops(&mut self) {
        self.drops.clear();
        for b in self.bldgs.iter() {
            if b.done && b.kind.def().drop != 0 {
                let r = b.rect();
                let regions = |sea: bool| {
                    let (mut out, mut n) = ([0u16; 4], 0);
                    for (x, y) in r.grow(1).tiles() {
                        let c = self.map.region(sea, x, y);
                        if c != 0 && n < 4 && !out.contains(&c) {
                            out[n] = c;
                            n += 1;
                        }
                    }
                    out
                };
                let sea = if b.kind == BuildingKind::Harbour { regions(true) } else { [0; 4] };
                self.drops.push(Drop { id: b.id, owner: b.owner, mask: b.kind.def().drop, rect: r, land: regions(false), sea });
            }
        }
    }

    fn step_buildings(&mut self) {
        for i in 0..self.bldgs.cap() {
            let Some(mut b) = self.bldgs.take(i) else { continue };
            self.run_building(&mut b);
            self.bldgs.put(i, b);
        }
    }

    fn run_building(&mut self, b: &mut Building) {
        if b.hp <= 0 {
            return;
        }
        let d = b.kind.def();
        if !b.done {
            if b.crew > 0 {
                // Health rises with the walls; damage taken meanwhile stays taken.
                let total = d.build as i64 * 1000;
                let before = (b.work as i64 - 1000).max(0).min(total);
                let now = (b.work as i64).min(total);
                let span = b.max_hp as i64 * 19 / 20;
                b.hp = (b.hp as i64 + span * now / total - span * before / total).min(b.max_hp as i64) as i32;
                if b.work as i64 >= total {
                    b.done = true;
                    b.hp = b.hp.max(b.max_hp * 9 / 10);
                    if b.hp > b.max_hp * 98 / 100 {
                        b.hp = b.max_hp;
                    }
                    self.events.push(Event::Built { kind: b.kind, owner: b.owner, at: b.rect().center() });
                    if b.kind == BuildingKind::Monument && self.monument.is_none() {
                        self.monument = Some((b.owner, self.tick + MONUMENT_TICKS));
                        self.events.push(Event::Monument { owner: b.owner });
                    }
                }
            }
            return;
        }
        b.cooldown = b.cooldown.saturating_sub(1);
        if d.atk > 0 && b.cooldown == 0 && self.tick % 4 == 0 {
            let c = b.rect().center();
            let pl = &self.players[b.owner as usize];
            let up = pl.has(Tech::ReedArrows) as i32 + pl.has(Tech::CompositeBows) as i32;
            let range = d.range + up * ONE / 2 + d.size * ONE / 2;
            let mut foes: Vec<(i64, Id, V2)> = Vec::new();
            self.near(c, range, |u| {
                if self.foes(b.owner, u.owner) && u.hp > 0 && u.kind != UnitKind::OxCart {
                    foes.push((u.pos.dist2(c), u.id, u.pos));
                }
            });
            if !foes.is_empty() {
                foes.sort_by_key(|f| (f.0, f.1));
                b.cooldown = 32;
                let blow = Blow { atk: d.atk + up, dmg: Dmg::Pierce, bonus: Bonus::None, owner: b.owner, from: None };
                // The nearest first, and round again if there are arrows left.
                for k in 0..self.volley(b) {
                    let (_, id, at) = foes[k % foes.len()];
                    let from = c + V2::new([0, 500, -500, 250, -250, 700, -700, 0][k % 8], [0, 250, -250, -500, 500, 0, 0, 700][k % 8]);
                    self.shoot(ShotKind::Arrow, from, Target::Unit(id), at, blow);
                }
            }
        }
        if b.kind == BuildingKind::Tent && self.tick.is_multiple_of(20) {
            // The camp's physicians see to whoever rests beside the tent.
            let mut hurt = Vec::new();
            self.near(b.rect().center(), 6 * ONE, |u| {
                if self.friends(u.owner, b.owner) && !u.kind.sea() && u.kind.def().class != Class::Siege && u.hp > 0 && u.hp < u.max_hp && u.pose != Pose::Fight {
                    hurt.push(u.id);
                }
            });
            for id in hurt {
                let u = self.units.get_mut(id).unwrap();
                u.hp = (u.hp + 2).min(u.max_hp);
            }
        }
        if b.kind == BuildingKind::Harbour && self.tick.is_multiple_of(20) {
            // Ships lying close by are patched up for nothing.
            let mut hurt = Vec::new();
            self.near(b.rect().center(), 5 * ONE, |u| {
                if self.friends(u.owner, b.owner) && u.kind.sea() && u.hp > 0 && u.hp < u.max_hp && u.pose != Pose::Fight {
                    hurt.push(u.id);
                }
            });
            for id in hurt {
                let u = self.units.get_mut(id).unwrap();
                u.hp = (u.hp + 4).min(u.max_hp);
            }
        }
        if let Some(j) = b.queue.front().copied() {
            let mut j = j;
            if j.left > 0 {
                j.left -= 1;
                b.queue[0] = j;
            }
            if j.left == 0 {
                match j.what {
                    Work::Train(k) => {
                        let pl = &self.players[b.owner as usize];
                        // Full houses hold the unit at the door.
                        if pl.pop + k.def().pop <= pl.pop_cap.min(POP_LIMIT) && let Some(at) = self.exit_tile(b, k.sea()) {
                            b.queue.pop_front();
                            let id = self.spawn(b.owner, k, at);
                            self.players[b.owner as usize].pop += k.def().pop;
                            self.players[b.owner as usize].stats.trained += 1;
                            self.rally(id, b.rally);
                            self.events.push(Event::Trained { kind: k, owner: b.owner, at });
                        }
                    }
                    Work::Tech(t) => {
                        b.queue.pop_front();
                        self.learn(b, t);
                    }
                    Work::Era(e) => {
                        b.queue.pop_front();
                        self.players[b.owner as usize].era = e;
                        self.events.push(Event::NewEra { era: e, owner: b.owner });
                    }
                }
            }
        }
    }

    fn learn(&mut self, at: &mut Building, t: Tech) {
        let p = at.owner;
        self.players[p as usize].techs |= 1 << t as u32;
        self.events.push(Event::Learned { tech: t, owner: p });
        let grow = |b: &mut Building| {
            let m = b.kind.def().hp * 5 / 4;
            b.hp = (b.hp as i64 * m as i64 / b.max_hp as i64) as i32;
            b.max_hp = m;
        };
        match t {
            Tech::StoneFootings => {
                grow(at);
                self.bldgs.iter_mut().filter(|b| b.owner == p).for_each(grow);
            }
            Tech::HorseBreeding => {
                for u in self.units.iter_mut().filter(|u| u.owner == p) {
                    let ride = |u: &mut Unit| {
                        if u.kind.def().class == Class::Rider {
                            u.hp += 15;
                            u.max_hp += 15;
                        }
                    };
                    u.cargo.iter_mut().for_each(ride);
                    ride(u);
                }
            }
            Tech::CedarHulls => {
                for u in self.units.iter_mut().filter(|u| u.owner == p && u.kind.sea()) {
                    let more = u.kind.def().hp / 4;
                    u.hp += more;
                    u.max_hp += more;
                }
            }
            _ => {}
        }
    }

    pub(crate) fn exit_tile(&self, b: &Building, sea: bool) -> Option<V2> {
        let r = b.rect();
        let toward = b.rally.map(|r| r.0).unwrap_or(V2::new(r.center().x, (r.y1 + 3) * ONE));
        for g in 1..4 {
            let ring = r.grow(g);
            let best = ring
                .tiles()
                .filter(|(x, y)| *x == ring.x0 || *x == ring.x1 || *y == ring.y0 || *y == ring.y1)
                .filter(|(x, y)| self.map.free(sea, *x, *y, b.owner))
                .min_by_key(|(x, y)| (V2::tile(*x, *y).dist2(toward), *x, *y));
            if let Some((x, y)) = best {
                return Some(V2::tile(x, y));
            }
        }
        None
    }

    fn step_shots(&mut self) {
        let mut shots = std::mem::take(&mut self.shots);
        for s in &mut shots {
            if let Target::Unit(id) = s.target
                && let Some(u) = self.units.get(id)
            {
                s.to = u.pos;
            }
            if self.tick < s.lands {
                continue;
            }
            self.events.push(Event::Land { kind: s.kind, at: s.to });
            self.strike(s.target, s.blow);
        }
        shots.retain(|s| self.tick < s.lands);
        shots.append(&mut self.shots);
        self.shots = shots;
    }

    fn bury(&mut self) {
        for i in 0..self.units.cap() {
            let Some(u) = self.units.at(i).filter(|u| u.hp <= 0) else { continue };
            let (id, kind, owner, at, face) = (u.id, u.kind, u.owner, u.pos, u.face);
            let lost = self.units.remove(id).unwrap().cargo;
            for c in &lost {
                self.units.forget(c.id);
            }
            self.events.push(Event::Died { kind, owner, at, face });
            if kind == UnitKind::Gazelle {
                if let Some((x, y)) = self.map.nearest_free(at.tx(), at.ty(), None, 2) {
                    self.map.add_node(NodeKind::Carcass, x, y);
                }
            } else if let Some(p) = self.players.get_mut(owner as usize) {
                p.stats.losses += 1 + lost.len() as u32;
            }
        }
        for i in 0..self.bldgs.cap() {
            let Some(b) = self.bldgs.at(i).filter(|b| b.hp <= 0) else { continue };
            let (id, kind, owner, r, seen, x, y) = (b.id, b.kind, b.owner, b.rect(), b.seen, b.x, b.y);
            let mut who = 0;
            for p in 0..self.players.len() as u8 {
                if p != owner && seen & (1 << p) != 0 && !self.building_visible(p, b) {
                    who |= 1 << p;
                }
            }
            if who != 0 {
                self.ghosts.push(Ghost { kind, owner, x, y, who });
            }
            for (tx, ty) in r.tiles() {
                let i = self.map.at(tx, ty);
                self.map.bld_at[i] = map::NONE;
                self.map.block[i] &= !(B_BUILDING | B_GATE);
                self.map.gate[i] = 255;
            }
            self.map.comp_ok = false;
            self.map.sea_ok &= kind != BuildingKind::Harbour;
            // Whoever was inside gets out, the worse for it.
            self.within.iter_mut().filter(|w| w.0 == id).for_each(|w| w.1.hp = (w.1.hp * 2 / 3).max(1));
            self.empty(id);
            self.bldgs.remove(id);
            if !matches!(kind, BuildingKind::Palisade | BuildingKind::Field) {
                self.unrest(owner, 1);
            }
            self.events.push(Event::Fell { kind, owner, at: r.center() });
        }
    }

    fn recount(&mut self) {
        for p in &mut self.players {
            p.pop = 0;
            p.pop_cap = 0;
            p.tin = false;
        }
        for u in self.units.iter().chain(self.abroad.iter().map(|a| &a.1)).chain(self.within.iter().map(|w| &w.1)) {
            if let Some(p) = self.players.get_mut(u.owner as usize) {
                p.pop += u.kind.def().pop + u.aboard();
            }
        }
        for b in self.bldgs.iter().filter(|b| b.done) {
            let pl = &mut self.players[b.owner as usize];
            pl.pop_cap += b.kind.def().pop;
            pl.tin |= b.kind == BuildingKind::Exchange;
        }
        for p in &mut self.players {
            p.pop_cap = p.pop_cap.min(POP_LIMIT);
        }
    }

    /// Recompute what everyone can see. One task per player.
    fn look(&mut self) {
        if self.cfg.reveal {
            for b in self.bldgs.iter_mut() {
                b.seen = 0xff;
            }
            return;
        }
        let (units, bldgs, n, peoples, pacts) = (&self.units, &self.bldgs, self.map.n, self.peoples() as usize, self.pacts);
        self.players[..peoples].par_iter_mut().enumerate().for_each(|(p, pl)| {
            for s in &mut pl.sight {
                *s = (*s).min(1);
            }
            let mut disc = |c: V2, r: i32| {
                let (cx, cy) = (c.tx(), c.ty());
                for dy in -r..=r {
                    let y = cy + dy;
                    if y < 0 || y >= n {
                        continue;
                    }
                    let half = ((r * r + r - dy * dy).max(0) as u32).isqrt() as i32;
                    let (a, b) = ((cx - half).max(0), (cx + half).min(n - 1));
                    if a <= b {
                        pl.sight[(y * n + a) as usize..=(y * n + b) as usize].fill(2);
                    }
                }
            };
            for u in units.iter().filter(|u| allied(&pacts, p as u8, u.owner)) {
                disc(u.pos, u.kind.def().sight);
            }
            for b in bldgs.iter().filter(|b| allied(&pacts, p as u8, b.owner)) {
                disc(b.rect().center(), if b.done { b.kind.def().sight + b.kind.def().size / 2 } else { 2 });
            }
        });
        for i in 0..self.bldgs.cap() {
            let Some(b) = self.bldgs.at(i) else { continue };
            let mut seen = b.seen;
            for p in 0..self.players.len() as u8 {
                if seen & (1 << p) == 0 && self.building_visible(p, b) {
                    seen |= 1 << p;
                }
            }
            self.bldgs.at_mut(i).unwrap().seen = seen;
        }
        let (players, m) = (&self.players, &self.map);
        for g in &mut self.ghosts {
            for (p, pl) in players.iter().enumerate() {
                if Rect::sized(g.x, g.y, g.kind.def().size).tiles().any(|(x, y)| pl.sight[m.at(x, y)] == 2) {
                    g.who &= !(1 << p);
                }
            }
        }
        self.ghosts.retain(|g| g.who != 0);
    }

    pub fn score(&self, p: u8) -> u32 {
        let pl = &self.players[p as usize];
        let army: i32 = self.units.iter().chain(self.unseen()).filter(|u| u.owner == p).flat_map(|u| u.cargo.iter().chain([u])).map(|u| self.unit_cost(p, u.kind).iter().sum::<i32>()).sum();
        let town: i32 = self.bldgs.iter().filter(|b| b.owner == p && b.done).map(|b| b.kind.def().cost.iter().sum::<i32>()).sum();
        (army + town) as u32 / 5 + pl.stats.gathered.iter().sum::<u32>() / 20 + pl.stats.kills * 10 + pl.techs.count_ones() * 25
            + pl.era as u32 * 100
    }

    fn sample(&mut self) {
        for p in 0..self.peoples() as usize {
            let (mut s, mut m) = (0, 0);
            for u in self.units.iter().chain(self.unseen()).filter(|u| u.owner as usize == p).flat_map(|u| u.cargo.iter().chain([u])) {
                if u.kind.military() { m += 1 } else { s += 1 }
            }
            let row = (self.tick, s, m, self.score(p as u8));
            self.players[p].stats.history.push(row);
        }
    }

    fn judge(&mut self) {
        // A story says for itself how it ends.
        if self.winner.is_some() || self.story.is_some() {
            return;
        }
        if let Some((p, at)) = self.monument {
            let standing = self.bldgs.iter().any(|b| b.owner == p && b.kind == BuildingKind::Monument && b.done && b.hp > 0);
            if !standing {
                self.monument = self
                    .bldgs
                    .iter()
                    .find(|b| b.kind == BuildingKind::Monument && b.done && b.hp > 0)
                    .map(|b| (b.owner, self.tick + MONUMENT_TICKS));
            } else if self.tick >= at {
                self.win(p, Triumph::Temple);
                return;
            }
        }
        if self.tick % 20 != 0 || self.peoples() < 2 {
            return;
        }
        for p in 0..self.peoples() {
            if self.players[p as usize].defeated {
                continue;
            }
            // Out when nothing is left that could rebuild or fight. Ships alone cannot hold land.
            let lives = self.units.iter().any(|u| u.owner == p && (!u.kind.sea() || !u.cargo.is_empty()))
                || self.bldgs.iter().any(|b| b.owner == p && b.done && b.kind.trains().next().is_some());
            if !lives {
                self.defeat(p);
            }
        }
        let left: Vec<u8> = (0..self.peoples()).filter(|p| !self.players[*p as usize].defeated).collect();
        if let Some(p) = left.first()
            && left.iter().all(|o| self.friends(*p, *o))
        {
            self.win(*p, Triumph::Conquest);
        }
    }

    pub(crate) fn win(&mut self, p: u8, how: Triumph) {
        self.winner = Some(p);
        self.how = Some(how);
        self.sample();
        self.events.push(Event::Won { owner: p });
    }

    // ---- persistence ---------------------------------------------------------------

    pub fn save(&self) -> Vec<u8> {
        let mut v = SAVE_TAG.to_vec();
        v.extend(postcard::to_allocvec(self).expect("world serialises"));
        v
    }
    pub fn load(b: &[u8]) -> Result<World, String> {
        let body = b.strip_prefix(&SAVE_TAG[..]).ok_or("not a Clay & Crown save, or from another version")?;
        // Fields added since this save was made start out empty.
        let body = [body, &[0; 64]].concat();
        let mut w: World = postcard::from_bytes(&body).map_err(|e| format!("damaged save: {e}"))?;
        w.whole().map_err(|e| format!("damaged save: {e}"))?;
        w.map.pacts = w.pacts;
        w.map.refresh_comp();
        w.index_units();
        w.list_drops();
        Ok(w)
    }
    /// Do the parts fit together? What everything else takes for granted, whoever sent this world.
    fn whole(&self) -> Result<(), &'static str> {
        let (m, seats) = (&self.map, self.cfg.seats.len());
        if !(16..=512).contains(&m.n) {
            return Err("no such land");
        }
        let nn = (m.n * m.n) as usize;
        let layers = [m.terrain.len(), m.block.len(), m.gate.len(), m.node_at.len(), m.bld_at.len()];
        if layers.iter().any(|l| *l != nn) || m.height.len() != ((m.n + 1) * (m.n + 1)) as usize {
            return Err("a land with holes in it");
        }
        if m.node_at.iter().any(|k| *k != map::NONE && *k as usize >= m.nodes.len()) {
            return Err("something grows there that is not");
        }
        // The raiders come last, and nobody thinks for them.
        if !(1..=MAX_PLAYERS).contains(&seats) || self.ais.len() != seats || self.players.len() != seats + 1 || self.players.iter().any(|p| p.sight.len() != nn) {
            return Err("people are missing");
        }
        let known = |o: u8| (o as usize) <= seats || o == GAIA;
        let here = |p: V2| m.inside(p.tx(), p.ty());
        if self.embargo.iter().any(|e| e.from as usize >= seats || e.to as usize >= seats) {
            return Err("nobody closed those roads");
        }
        if !self.units.whole(|u| u.id) || !self.bldgs.whole(|b| b.id) {
            return Err("some are listed twice");
        }
        if self.units.iter().any(|u| !known(u.owner) || !here(u.pos)) {
            return Err("someone is nowhere");
        }
        if self.bldgs.iter().any(|b| !known(b.owner) || !m.inside(b.x, b.y) || !m.inside(b.rect().x1, b.rect().y1)) {
            return Err("a building stands nowhere");
        }
        Ok(())
    }
    /// Fingerprint of the full state, for desync checks.
    pub fn hash(&self) -> u64 {
        seal(&self.save())
    }
    pub fn terrain_at(&self, p: V2) -> Terrain {
        self.map.terrain[self.map.at(p.tx().clamp(0, self.map.n - 1), p.ty().clamp(0, self.map.n - 1))]
    }
}

/// Fingerprint of any bytes.
pub fn seal(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ *b as u64).wrapping_mul(0x0100_0000_01b3))
}

fn bonus(b: Bonus, c: Class) -> i32 {
    match b {
        Bonus::Of(k) => k.def().bonus.iter().filter(|x| x.0 == c).map(|x| x.1).sum(),
        Bonus::None => 0,
    }
}
