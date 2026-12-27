//! The breaking of the Bronze Age.
//!
//! Once any people reaches the last era, or the match grows old, troubles gather that strike everyone: drought,
//! famine, cut trade, earthquakes, revolt and raiders. None is deadly alone;
//! each feeds the next. How hard they strike follows `Civ::fragility`, which comes from the
//! table of resilience in Cline's "After 1177 B.C.". See docs/history.md.

use crate::TPS;
use crate::cmd::Cmd;
use crate::defs::*;
use crate::math::*;
use crate::pool::Id;
use crate::world::*;
use serde::{Deserialize, Serialize};

const fn s(sec: u32) -> u32 {
    sec * TPS
}
/// From the first Great King to the first trouble.
pub const OMENS: u32 = s(120);
pub const LENGTH: u32 = s(780);
/// The omens come by now, whether or not anyone is great.
pub const LATEST: u32 = s(45 * 60);
const FAMINE: u32 = s(60);
const WAVES: [u32; 2] = [s(120), s(480)];
const TIN: u32 = s(210);
const QUAKES: [u32; 3] = [s(260), s(400), s(590)];
const REVOLTS: [u32; 3] = [s(350), s(530), s(670)];
/// People eat this often while the famine lasts.
const MEAL: u32 = s(15);
/// In each stretch of this length there is a shower or none.
const SEASON: u32 = s(4 * 60);
/// Unrest cannot rise above this.
pub const UNREST_MAX: u8 = 10;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fall {
    /// Tick of the first trouble.
    pub at: u32,
    /// Who first became a Great King, if anyone had.
    pub first: Option<u8>,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Woe {
    Omens,
    Drought,
    Famine,
    /// First and second wave of raiders, now setting out.
    Raiders(u8),
    TinCut,
    Quake,
    Revolt,
    /// Not enough food for everyone just now.
    Hunger,
}

/// Troubles that hold everywhere at the moment.
#[derive(Copy, Clone, Default, PartialEq, Eq, Debug)]
pub struct Sky {
    pub drought: bool,
    pub famine: bool,
    pub tin_cut: bool,
}

/// How a match was won.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Triumph {
    /// Nobody else is left.
    Conquest,
    /// A Great Temple was held.
    Temple,
    /// The strongest people still standing when the collapse was over.
    Endured,
    /// A story reached its end.
    Told,
}

impl World {
    /// Seats at the table. The raiders come after them in `players`.
    pub fn peoples(&self) -> u8 {
        self.cfg.seats.len() as u8
    }
    pub fn raiders(&self) -> u8 {
        self.peoples()
    }
    /// Ticks since the first trouble, once it has come.
    fn since(&self) -> Option<u32> {
        self.fall.as_ref().filter(|f| self.tick >= f.at).map(|f| self.tick - f.at)
    }
    pub fn sky(&self) -> Sky {
        let Some(t) = self.since() else { return Sky::default() };
        Sky { drought: true, famine: t >= FAMINE, tin_cut: t >= TIN }
    }
    /// 0 to 1: how far the land has dried out.
    pub fn dryness(&self) -> f32 {
        self.since().map_or(0.0, |t| (t as f32 / s(150) as f32).min(1.0))
    }
    /// 0 to 1: how hard it rains. Nothing depends on it, and once the drought begins it stops.
    pub(crate) fn shower(&self) -> f32 {
        let (season, t) = (self.tick / SEASON, (self.tick % SEASON) as f32 / TPS as f32);
        let mut r = Rng(self.cfg.seed ^ ((season as u64 + 1) * 0x5AFE));
        if r.below(100) >= 45 {
            return 0.0;
        }
        let (hard, long) = (0.22 + 0.24 * r.unit(), 45.0 + 50.0 * r.unit());
        let from = 20.0 + r.unit() * (SEASON as f32 / TPS as f32 - long - 40.0);
        let wet = ((t - from) / 14.0).min((from + long - t) / 20.0).clamp(0.0, 1.0);
        hard * wet * (1.0 - 12.0 * self.dryness()).max(0.0)
    }
    /// 0 to 1: how far the age has run out. The light goes with it.
    pub fn dusk(&self) -> f32 {
        if self.story.is_some() {
            return self.evening();
        }
        self.since().map_or(0.0, |t| (t as f32 / LENGTH as f32).min(1.0))
    }
    /// Percent of a harvest left to a people in the drought.
    pub(crate) fn harvest(&self, p: u8) -> i32 {
        if self.since().is_none() { 100 } else { 81 - 5 * self.players[p as usize].civ.fragility() }
    }
    /// Percent of the usual copper that bronze costs a people now. Tin comes with the
    /// merchants, and everything is dearer once their roads are cut.
    pub fn bronze_price(&self, p: u8) -> i32 {
        let Some(pl) = self.players.get(p as usize) else { return 100 };
        if self.sky().tin_cut {
            110 + 5 * pl.civ.fragility()
        } else if pl.tin {
            85
        } else {
            100
        }
    }
    /// Food a people eats at each meal of the famine. Granaries stretch it.
    pub fn ration(&self, p: u8) -> i32 {
        let pl = &self.players[p as usize];
        let stores = self.bldgs.iter().filter(|b| b.owner == p && b.done && b.kind == BuildingKind::Granary).count().min(4) as i32;
        pl.pop * (5 + pl.civ.fragility()) * (10 - stores) / 140
    }

    pub(crate) fn step_fall(&mut self) {
        if !self.cfg.collapse || self.winner.is_some() {
            return;
        }
        let Some(at) = self.fall.as_ref().map(|f| f.at) else {
            let first = (0..self.peoples()).find(|p| self.players[*p as usize].era == Era::Great);
            if first.is_some() || self.tick >= LATEST {
                self.fall = Some(Fall { at: self.tick + OMENS, first });
                self.woe(Woe::Omens, 0);
            }
            return;
        };
        if self.tick.is_multiple_of(40) {
            self.drive_raiders();
        }
        if self.tick < at {
            return;
        }
        let t = self.tick - at;
        for (when, woe) in [(0, Woe::Drought), (FAMINE, Woe::Famine), (WAVES[0], Woe::Raiders(1)), (TIN, Woe::TinCut), (WAVES[1], Woe::Raiders(2))] {
            if t == when {
                self.woe(woe, 0);
            }
        }
        for p in 0..self.peoples() {
            if self.players[p as usize].defeated {
                continue;
            }
            // Misfortunes do not fall on everyone in the same hour.
            let late = s((p as u32 * 23 + self.cfg.seed as u32 % 7 * 5) % 60);
            if t >= FAMINE && t.is_multiple_of(MEAL) {
                self.eat(p);
            }
            if let Some(i) = WAVES.iter().position(|w| t == w + s(4) + late / 3) {
                self.send_raiders(p, i as i32 + 1);
            }
            if QUAKES.iter().any(|q| t == q + late) {
                self.quake(p);
            }
            if REVOLTS.iter().any(|r| t == r + late) {
                self.revolt(p);
            }
        }
        if t >= LENGTH {
            let best = (0..self.peoples()).filter(|p| !self.players[*p as usize].defeated).max_by_key(|p| (self.score(*p), std::cmp::Reverse(*p)));
            if let Some(p) = best {
                self.win(p, Triumph::Endured);
            }
        }
    }

    fn woe(&mut self, woe: Woe, owner: u8) {
        let at = self.players.get(owner as usize).map(|p| V2::tile(p.start.0, p.start.1)).unwrap_or_default();
        self.events.push(Event::Woe { woe, owner, at });
    }

    pub(crate) fn unrest(&mut self, p: u8, by: i32) {
        if self.since().is_some() && let Some(pl) = self.players.get_mut(p as usize) {
            pl.unrest = (pl.unrest as i32 + by).clamp(0, UNREST_MAX as i32) as u8;
        }
    }

    fn eat(&mut self, p: u8) {
        let need = self.ration(p);
        let have = self.players[p as usize].stock[0];
        if have >= need {
            self.players[p as usize].stock[0] -= need;
            // Full bellies calm a town, slowly.
            if self.rng.below(4) == 0 {
                self.unrest(p, -1);
            }
            return;
        }
        self.players[p as usize].stock[0] = 0;
        self.unrest(p, 1);
        let mut all: Vec<Id> = self.units.iter().filter(|u| u.owner == p && !u.kind.sea() && u.kind.def().class != Class::Siege && u.hp > 0).map(|u| u.id).collect();
        let weak = (all.len() as i32 * (need - have) / need.max(1) / 5).max(1);
        for _ in 0..weak.min(all.len() as i32) {
            let id = all.swap_remove(self.rng.below(all.len() as i32) as usize);
            let u = self.units.get_mut(id).unwrap();
            u.hp -= u.max_hp / 4 + 1;
        }
        self.woe(Woe::Hunger, p);
    }

    /// Shake a town. Stone footings halve the harm.
    pub fn quake(&mut self, p: u8) {
        let towns: Vec<V2> = self.bldgs.iter().filter(|b| b.owner == p && b.done).map(|b| b.rect().center()).collect();
        if towns.is_empty() {
            return;
        }
        let heart = towns[self.rng.below(towns.len() as i32) as usize];
        let frail = 5 * self.players[p as usize].civ.fragility();
        let firm = self.players[p as usize].has(Tech::StoneFootings);
        let reach = 11 * ONE;
        for i in 0..self.bldgs.cap() {
            let Some((at, field)) = self.bldgs.at(i).filter(|b| b.owner == p && b.done && b.hp > 0).map(|b| (b.rect().center(), b.kind == BuildingKind::Field)) else { continue };
            let d = at.dist(heart);
            if d > reach || field {
                continue;
            }
            let mut pct = (12 + self.rng.below(26) + frail) * (2 * reach - d) / (2 * reach);
            if firm {
                pct /= 2;
            }
            let tick = self.tick;
            let b = self.bldgs.at_mut(i).unwrap();
            b.hp -= (b.max_hp as i64 * pct as i64 / 100) as i32 + 1;
            b.hurt_at = tick;
        }
        self.unrest(p, 1);
        self.events.push(Event::Woe { woe: Woe::Quake, owner: p, at: heart });
    }

    /// The hungry and the frightened turn on their own palace.
    fn revolt(&mut self, p: u8) {
        let pl = &self.players[p as usize];
        let n = (pl.unrest as i32 * 2 + pl.civ.fragility() - 4).min(3 + pl.pop / 9);
        let homes: Vec<Rect> = self.bldgs.iter().filter(|b| b.owner == p && b.done && b.kind == BuildingKind::Dwelling).map(|b| b.rect()).collect();
        if n <= 0 || homes.is_empty() {
            return;
        }
        let from = homes[self.rng.below(homes.len() as i32) as usize];
        let c = from.center();
        for i in 0..n {
            if let Some((x, y)) = self.map.nearest_free(c.tx() + i % 3 - 1, c.ty() + i / 3 % 3 - 1, None, 6) {
                self.spawn(self.raiders(), if i % 3 == 2 { UnitKind::Slinger } else { UnitKind::Levy }, V2::tile(x, y));
            }
        }
        self.unrest(p, -3);
        self.events.push(Event::Woe { woe: Woe::Revolt, owner: p, at: c });
    }

    /// Assyria and Babylonia were never reached by the Sea Peoples. Their raiders walked in.
    /// On an island there is nowhere to walk from.
    pub fn overland(&self, p: u8) -> bool {
        self.players[p as usize].civ.inland() && self.cfg.map != crate::MapKind::BrokenIsles
    }

    /// A band makes for one people, by ship where there is sea, overland where there is
    /// not, and by both ways in the second wave, as Ramses III tells it.
    ///
    /// The reliefs at Medinet Habu show no bow among the Sea Peoples. In the battle on land all
    /// wear feathers; at sea three crews do and two wear horns, never mixed aboard one ship.
    /// The first wave, led by the Sherden, comes in horns.
    ///
    /// Tiglath-Pileser I took 120 chariots from the Kaska and others who had come down on Assyria.
    pub fn send_raiders(&mut self, p: u8, wave: i32) {
        let pl = &self.players[p as usize];
        let start = V2::tile(pl.start.0, pl.start.1);
        let n = ((5 + pl.pop / 11) * (6 + pl.civ.fragility()) * (1 + wave) / 16).clamp(4, 44);
        // Their homeland is the widest land they have built on, never a yard between houses.
        let mut size = std::collections::BTreeMap::new();
        for i in 0..self.map.n * self.map.n {
            *size.entry(self.map.comp_at(i % self.map.n, i / self.map.n)).or_insert(0) += 1;
        }
        let touched = self.bldgs.iter().filter(|b| b.owner == p).flat_map(|b| b.rect().grow(1).tiles()).map(|(x, y)| self.map.comp_at(x, y)).filter(|c| *c != 0);
        let Some(home) = touched.max_by_key(|c| (size[c], *c)) else { return };
        let town: Vec<V2> = self.bldgs.iter().filter(|b| b.owner == p && self.map.touches(b.rect(), home)).map(|b| b.rect().center()).collect();
        let start = town.iter().copied().min_by_key(|t| t.dist2(start)).unwrap();
        let all: Vec<V2> = self.bldgs.iter().map(|b| b.rect().center()).collect();
        let far = |t: V2| all.iter().map(|b| b.dist2(t)).min().unwrap_or(0);
        let m = &self.map;
        // By sea: from the emptiest water that leads to this shore.
        // A sea, or a river that comes in over the edge of the map like the mouths of the Nile.
        let rim = |i: usize| (0..m.n).any(|k| [(k, 0), (0, k), (k, m.n - 1), (m.n - 1, k)].iter().any(|(x, y)| m.region(true, *x, *y) as usize == i));
        let main = (1..m.sea_size.len())
            .max_by_key(|i| m.sea_size[*i])
            .filter(|i| {
                let share = m.sea_size[*i] as i32 * 100 / (m.n * m.n);
                share >= 10 || share >= 3 && rim(*i)
            })
            .unwrap_or(0) as u16;
        let shore = m.landing(main, home, start).filter(|(_, (x, y))| V2::tile(*x, *y).dist(start) < 45 * ONE);
        let port = shore.and_then(|_| {
            (0..m.n * m.n).step_by(3).map(|i| (i % m.n, i / m.n)).filter(|(x, y)| m.region(true, *x, *y) == main && m.free(true, *x, *y, 255)).max_by_key(|(x, y)| (far(V2::tile(*x, *y)), *x, *y))
        });
        let clear = |(x, y): &(i32, i32)| far(V2::tile(*x, *y)) > (14 * ONE as i64).pow(2);
        let port = port.filter(clear);
        // By land: over the edge of the map, or failing that from the far end of the island.
        let edge = |x: i32, y: i32| x.min(y).min(m.n - 1 - x).min(m.n - 1 - y) < 3;
        let gate = (0..m.n * m.n)
            .map(|i| (i % m.n, i / m.n))
            .filter(|(x, y)| m.comp_at(*x, *y) == home && m.free(false, *x, *y, 255))
            .max_by_key(|(x, y)| (edge(*x, *y), far(V2::tile(*x, *y)), *x, *y))
            .filter(clear);
        let tribes = self.overland(p) && gate.is_some();
        let (by_sea, by_land) = match (port, gate) {
            _ if tribes => (0, n),
            (Some(_), Some(_)) if wave > 1 => (n - n / 2, n / 2),
            (Some(_), _) => (n, 0),
            (None, Some(_)) => (0, n),
            _ => return,
        };
        let who = self.raiders();
        let hills = tribes && wave == 1 && pl.civ == Civ::Assyria;
        let kind = |i: i32| match tribes {
            true if hills && i % 6 == 5 => UnitKind::Chariot,
            true if i % 4 == 3 => UnitKind::Archer,
            true => UnitKind::LandRaider,
            false if wave == 1 => UnitKind::HornedRaider,
            false => UnitKind::SeaRaider,
        };
        let aim = |from: V2| town.iter().copied().min_by_key(|t| t.dist2(from)).unwrap();
        if by_land > 0 && let Some((x, y)) = gate {
            let mut band = Vec::new();
            for i in 0..by_land {
                if let Some((a, b)) = self.map.nearest_free(x + i % 5 - 2, y + i / 5 - 2, Some(home), 8) {
                    band.push(self.spawn(who, kind(i), V2::tile(a, b)));
                }
            }
            self.apply(who, Cmd::Move { units: band, to: aim(V2::tile(x, y)), attack: true, queue: false });
        }
        if by_sea > 0 && let (Some((x, y)), Some((_, (lx, ly)))) = (port, shore) {
            let hold = UnitKind::RaiderShip.def().hold;
            let mut ships = Vec::new();
            for k in 0..(by_sea + hold - 1) / hold {
                let Some((a, b)) = self.map.nearest(true, x + 2 * (k % 3) - 2, y + 2 * (k / 3), Some(main), 8) else { continue };
                let at = V2::tile(a, b);
                let (vessel, crew) = if wave == 1 || k % 2 == 1 { (UnitKind::HornedShip, UnitKind::HornedRaider) } else { (UnitKind::RaiderShip, UnitKind::SeaRaider) };
                let ship = self.spawn(who, vessel, at);
                for _ in k * hold..((k + 1) * hold).min(by_sea) {
                    let id = self.spawn(who, crew, at);
                    let u = self.units.take(id.idx()).unwrap();
                    self.units.get_mut(ship).unwrap().cargo.push(u);
                }
                ships.push(ship);
            }
            self.apply(who, Cmd::Land { units: ships, to: V2::tile(lx, ly), queue: false });
        }
    }

    /// Raiders go from one building to the next; emptied ships hunt along the coast.
    fn drive_raiders(&mut self) {
        let who = self.raiders();
        self.hunt(who, |_| true);
    }

    /// Send a seat's idle soldiers, those that `may` go, against whatever foe is nearest.
    pub(crate) fn hunt(&mut self, who: u8, may: impl Fn(&crate::units::Unit) -> bool) {
        let idle: Vec<(Id, V2, bool)> = self.units.iter().filter(|u| u.owner == who && u.kind.military() && u.idle() && u.hp > 0 && may(u)).map(|u| (u.id, u.pos, u.kind.sea())).collect();
        let mut out = Vec::new();
        // In a story every ship has come for someone, however far off.
        let reach = if self.story.is_some() { i32::MAX } else { 24 * ONE };
        for (id, at, sea) in idle {
            let c = self.region_of(self.units.get(id).unwrap());
            let prey = if sea {
                let ships = self.units.iter().filter(|u| self.foes(who, u.owner) && u.kind.sea() && u.hp > 0 && self.region_of(u) == c).map(|u| u.pos);
                let ports = self.bldgs.iter().filter(|b| self.foes(who, b.owner) && b.kind == BuildingKind::Harbour && self.map.borders(true, b.rect(), c)).map(|b| b.rect().center());
                ships.chain(ports).filter(|p| p.dist(at) < reach).min_by_key(|p| p.dist2(at))
            } else {
                let homes = self.bldgs.iter().filter(|b| self.foes(who, b.owner) && b.kind != BuildingKind::Palisade && self.map.touches(b.rect(), c)).map(|b| b.rect().center());
                homes.min_by_key(|p| p.dist2(at)).or_else(|| self.units.iter().filter(|u| self.foes(who, u.owner) && !u.kind.sea() && self.region_of(u) == c).map(|u| u.pos).min_by_key(|p| p.dist2(at)))
            };
            if let Some(to) = prey {
                out.push(Cmd::Move { units: vec![id], to, attack: true, queue: false });
            }
        }
        for c in out {
            self.apply(who, c);
        }
    }
}
