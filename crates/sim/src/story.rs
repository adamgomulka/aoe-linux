//! Stories: single matches that follow something that happened, with goals, people who speak,
//! and events that come when they came.
//!
//! What a story says, and where its script lives, is fixed in its `Tale`. What has happened so
//! far is in `Story`, which is part of the world and of every save.

mod eighth_year;
mod kashiari;
mod megiddo;
mod pylos;
mod qadesh;
mod sinaranu;
pub mod tapigga;
mod ugarit;

use crate::defs::*;
use crate::fall::Triumph;
use crate::map::{Map, MapKind, NodeKind};
use crate::math::*;
use crate::pool::Id;
use crate::units::{Order, Unit};
use crate::world::*;
use crate::{Cmd, TPS};
use serde::{Deserialize, Serialize};

/// New ones go at the end: saves count from the front.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Tale {
    Qadesh,
    Ugarit,
    EighthYear,
    Kashiari,
    Megiddo,
    Tapigga,
    Sinaranu,
    Pylos,
}
impl Tale {
    /// The one that teaches the game.
    pub const LESSON: Tale = Tale::Tapigga;
    /// The lesson, and then the others in the order they happened.
    pub const ALL: [Tale; 8] = [Tale::LESSON, Tale::Megiddo, Tale::Qadesh, Tale::Sinaranu, Tale::Ugarit, Tale::Pylos, Tale::EighthYear, Tale::Kashiari];
    pub fn def(self) -> &'static TaleDef {
        match self {
            Tale::Qadesh => &qadesh::TALE,
            Tale::Ugarit => &ugarit::TALE,
            Tale::EighthYear => &eighth_year::TALE,
            Tale::Kashiari => &kashiari::TALE,
            Tale::Megiddo => &megiddo::TALE,
            Tale::Tapigga => &tapigga::TALE,
            Tale::Sinaranu => &sinaranu::TALE,
            Tale::Pylos => &pylos::TALE,
        }
    }
}

pub struct GoalDef {
    pub text: &'static str,
    /// The story cannot be won without it.
    pub must: bool,
}
/// Something said aloud.
pub struct Line {
    pub who: &'static str,
    /// Whose picture goes with it.
    pub face: UnitKind,
    pub civ: Option<Civ>,
    pub text: &'static str,
}
pub struct TaleDef {
    pub name: &'static str,
    pub year: &'static str,
    pub place: &'static str,
    /// Whom the player leads.
    pub civ: Civ,
    /// The same in words, after "You lead".
    pub lead: &'static str,
    /// The picture that stands for the story.
    pub face: UnitKind,
    /// How the matter stands when it begins.
    pub brief: &'static str,
    /// What to look out for.
    pub advice: &'static str,
    pub goals: &'static [GoalDef],
    pub lines: &'static [Line],
    /// What a countdown leads to.
    pub clocks: &'static [&'static str],
    /// People with a name of their own.
    pub cast: &'static [&'static str],
    pub places: &'static [&'static str],
    /// Names for the seats after the player's.
    pub sides: &'static [&'static str],
    pub won: &'static str,
    pub lost: &'static str,
    /// What is known of how it really went.
    pub after: &'static str,
    /// The player has a town to run, not only an army.
    pub town: bool,
    begin: fn(&mut World),
    turn: fn(&mut World),
    set: fn() -> Set,
}
/// The land and the seats of a story.
struct Set {
    map: Map,
    seats: Vec<Civ>,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Mark {
    /// Not yet spoken of.
    Hidden,
    Open,
    Done,
    Failed,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Goal {
    pub mark: Mark,
    /// Progress, where there is something to count.
    pub have: i32,
    pub of: i32,
}
/// A stretch of ground that matters.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Place {
    /// Which of the story's places.
    pub name: u8,
    pub at: V2,
    /// Tiles.
    pub r: i32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Story {
    pub tale: Tale,
    pub level: Difficulty,
    pub goals: Vec<Goal>,
    /// Lines spoken so far, and when.
    pub said: Vec<(u32, u8)>,
    /// What is awaited, and the tick it comes.
    pub clock: Option<(u8, u32)>,
    pub cast: Vec<(Id, u8)>,
    pub places: Vec<Place>,
    /// Where the script stands, and since when.
    pub stage: u8,
    pub since: u32,
    /// Its own notes.
    pub memo: [i32; 8],
    pub band: Vec<Id>,
}

pub(crate) const fn sec(n: u32) -> u32 {
    n * TPS
}

impl World {
    /// Set a story up.
    pub fn tell(tale: Tale, level: Difficulty) -> World {
        let d = tale.def();
        let set = (d.set)();
        let seats: Vec<Seat> = set.seats.iter().map(|c| Seat { civ: *c, ai: None }).collect();
        let cfg = Config { seed: 0x57_0A1E ^ tale as u64, map: set.map.kind, size: set.map.n, seats, reveal: false, collapse: false };
        let mut w = World::bare(cfg, set.map);
        w.story = Some(Story {
            tale, level, goals: d.goals.iter().map(|_| Goal { mark: Mark::Hidden, have: 0, of: 0 }).collect(),
            said: Vec::new(), clock: None, cast: Vec::new(), places: Vec::new(), stage: 0, since: 0, memo: [0; 8], band: Vec::new(),
        });
        (d.begin)(&mut w);
        w.settle();
        w
    }

    pub(crate) fn step_story(&mut self) {
        if self.winner.is_none() && let Some(s) = &self.story {
            (s.tale.def().turn)(self);
        }
    }

    /// 0 to 1: how hard it blows. In an open match there is a shower now and then.
    pub fn storm(&self) -> f32 {
        match &self.story {
            Some(s) if s.tale == Tale::Sinaranu => sinaranu::gale(s, self.tick),
            Some(_) => 0.0,
            None => self.shower(),
        }
    }

    /// 0 to 1: how low the sun stands. Pylos is left at nightfall.
    pub(crate) fn evening(&self) -> f32 {
        let gone = |s: &Story| (self.tick - s.since) as f32 / sec(pylos::LOADING) as f32;
        self.story.as_ref().filter(|s| s.tale == Tale::Pylos && s.stage == 2).map_or(0.0, |s| gone(s).min(1.0))
    }

    /// The name of someone in the story, if this is them.
    pub fn named(&self, id: Id) -> Option<&'static str> {
        let s = self.story.as_ref()?;
        s.cast.iter().find(|c| c.0 == id).map(|c| s.tale.def().cast[c.1 as usize])
    }

    // ---- what scripts are written in --------------------------------------------------

    fn tale(&mut self) -> &mut Story {
        self.story.as_mut().expect("a story")
    }
    fn stage(&self) -> u8 {
        self.story.as_ref().map_or(0, |s| s.stage)
    }
    fn go(&mut self, stage: u8) {
        let t = self.tick;
        let s = self.tale();
        s.stage = stage;
        s.since = t;
    }
    /// Ticks since this stage began.
    fn here(&self) -> u32 {
        self.tick - self.story.as_ref().map_or(0, |s| s.since)
    }
    fn say(&mut self, line: u8) {
        let t = self.tick;
        self.tale().said.push((t, line));
        self.events.push(Event::Herald { line });
    }
    fn mark(&mut self, goal: usize, mark: Mark) {
        let g = &mut self.tale().goals[goal];
        if g.mark != mark {
            g.mark = mark;
            self.events.push(Event::Goal { goal: goal as u8, mark });
        }
    }
    fn count(&mut self, goal: usize, have: i32, of: i32) {
        let g = &mut self.tale().goals[goal];
        (g.have, g.of) = (have, of);
    }
    fn is(&self, goal: usize, mark: Mark) -> bool {
        self.story.as_ref().is_some_and(|s| s.goals[goal].mark == mark)
    }
    /// The player has done it. Goals still open are met by getting this far.
    fn told(&mut self) {
        for g in 0..self.tale().goals.len() {
            if self.is(g, Mark::Open) {
                self.mark(g, Mark::Done);
            }
        }
        self.tale().clock = None;
        self.win(0, Triumph::Told);
    }
    fn lost(&mut self, goal: usize) {
        self.mark(goal, Mark::Failed);
        self.tale().clock = None;
        let other = self.raiders();
        self.win(other, Triumph::Told);
    }
    /// A number made smaller or greater by the chosen difficulty.
    fn grade(&self, n: i32) -> i32 {
        let pct = match self.story.as_ref().map(|s| s.level) {
            Some(Difficulty::Gentle) => 65,
            Some(Difficulty::Fierce) => 140,
            _ => 100,
        };
        (n * pct + 50) / 100
    }

    /// Draw soldiers up in ranks around a place.
    fn muster(&mut self, owner: u8, who: &[(UnitKind, i32)], at: (i32, i32), face: (i32, i32)) -> Vec<Id> {
        self.map.refresh_comp();
        let comp = self.map.nearest_free(at.0, at.1, None, 6).map(|(x, y)| self.map.comp_at(x, y));
        let mut taken: Vec<V2> = Vec::new();
        self.units.iter().for_each(|u| taken.push(u.pos));
        let mut out = Vec::new();
        for (kind, n) in who {
            let gap = if kind.def().radius > 350 { ONE * 3 / 2 } else { ONE * 9 / 10 };
            for _ in 0..*n {
                let spot = (0..14)
                    .flat_map(|r| crate::cmd::ring(at.0, at.1, r))
                    .filter(|(x, y)| self.map.free(kind.sea(), *x, *y, owner) && (kind.sea() || comp == Some(self.map.comp_at(*x, *y))))
                    .map(|(x, y)| V2::tile(x, y))
                    .find(|p| taken.iter().all(|t| t.dist(*p) >= gap));
                let Some(p) = spot else { continue };
                taken.push(p);
                let id = self.spawn(owner, *kind, p);
                let u = self.units.get_mut(id).unwrap();
                u.face = V2::tile(face.0, face.1) - p;
                out.push(id);
            }
        }
        out
    }
    /// Set settlers to work: one to each field, the rest to whatever lies nearby.
    fn employ(&mut self, hands: Vec<Id>) {
        let mut fields: Vec<Id> = self.bldgs.iter().filter(|b| b.owner == 0 && b.kind == BuildingKind::Field).map(|b| b.id).collect();
        let kinds = [NodeKind::Tree, NodeKind::Berry, NodeKind::Vein, NodeKind::Tree, NodeKind::ClayPit];
        for (i, h) in hands.into_iter().enumerate() {
            if let Some(b) = fields.pop() {
                self.give(h, Order::Farm { b }, false);
                continue;
            }
            let at = self.units.get(h).map_or(V2::default(), |u| u.pos);
            let near = (0..kinds.len()).map(|k| kinds[(i + k) % kinds.len()]).find_map(|k| {
                let all = self.map.nodes.iter().enumerate().filter(|(_, n)| n.kind == k && n.amount > 0);
                all.map(|(j, n)| (n.pos().dist(at), j as u32)).filter(|n| n.0 < 26 * ONE).min()
            });
            if let Some((_, node)) = near {
                self.apply(0, Cmd::Gather { units: vec![h], node, queue: false });
            }
        }
    }
    /// Someone with a name.
    fn enter(&mut self, name: u8, owner: u8, kind: UnitKind, at: (i32, i32), face: (i32, i32)) -> Id {
        let id = self.muster(owner, &[(kind, 1)], at, face)[0];
        self.tale().cast.push((id, name));
        id
    }
    fn person(&self, name: u8) -> Option<Id> {
        self.story.as_ref()?.cast.iter().find(|c| c.1 == name).map(|c| c.0)
    }
    /// Alive, ashore or aboard.
    fn lives(&self, name: u8) -> bool {
        self.person(name).is_some_and(|i| self.units.get(i).is_some_and(|u| u.hp > 0) || self.units.held(i))
    }
    fn send(&mut self, owner: u8, units: Vec<Id>, to: V2, attack: bool) {
        self.apply(owner, Cmd::Move { units, to, attack, queue: false });
    }
    fn count_of(&self, f: impl Fn(&Unit) -> bool) -> i32 {
        self.units.iter().filter(|u| u.hp > 0 && f(u)).count() as i32
    }
    /// Put up a finished building, clearing the ground first: here, or on the nearest ground
    /// that will bear it and leaves a lane around it.
    fn raise(&mut self, owner: u8, kind: BuildingKind, x: i32, y: i32) -> Option<Id> {
        let at = |x: i32, y: i32| Rect::sized(x, y, kind.def().size);
        self.map.clear(at(x, y).grow(1));
        self.map.refresh_comp();
        let near = || (1..16).flat_map(|r| crate::cmd::ring(x, y, r)).find(|(x, y)| self.map.fits(kind, at(*x, *y).grow(1)));
        let spot = if self.map.fits(kind, at(x, y)) { Some((x, y)) } else { near() };
        // The same every time, so the tests would know.
        assert!(spot.is_some(), "no room for a {kind:?} at {x}, {y}");
        spot.map(|(x, y)| self.found(owner, kind, x, y, true))
    }
    /// A ring of stakes or shields along the edge of some ground, open where `gap` says.
    fn ring_of(&mut self, owner: u8, r: Rect, gap: impl Fn(i32, i32) -> bool, gates: &[(i32, i32)]) {
        self.map.clear(r.grow(1));
        for (x, y) in r.tiles().filter(|(x, y)| *x == r.x0 || *x == r.x1 || *y == r.y0 || *y == r.y1) {
            if self.map.buildable(x, y) && !gap(x, y) {
                self.found(owner, if gates.contains(&(x, y)) { BuildingKind::Gate } else { BuildingKind::Palisade }, x, y, true);
            }
        }
    }
    /// A harbour on the shore nearest to a place.
    fn haven(&mut self, owner: u8, near: (i32, i32)) -> Option<Id> {
        self.map.refresh_comp();
        let spot = (0..26).flat_map(|r| crate::cmd::ring(near.0, near.1, r)).find(|(x, y)| self.map.moorable(Rect::sized(*x, *y, 3)))?;
        Some(self.found(owner, BuildingKind::Harbour, spot.0, spot.1, true))
    }
    fn endow(&mut self, p: u8, era: Era, stock: Cost, techs: &[Tech]) {
        let pl = &mut self.players[p as usize];
        (pl.era, pl.stock) = (era, stock);
        pl.techs = techs.iter().fold(0, |a, t| a | 1 << *t as u32);
    }
    /// Ships full of raiders, `n` aboard each, from out at sea to the shore nearest `to`.
    fn fleet(&mut self, ships: i32, n: i32, from: (i32, i32), to: (i32, i32), horned: bool) -> Vec<Id> {
        self.map.refresh_comp();
        let who = self.raiders();
        let mut out = Vec::new();
        let start = V2::tile(from.0, from.1);
        for k in 0..ships {
            let (vessel, crew) = if horned { (UnitKind::HornedShip, UnitKind::HornedRaider) } else { (UnitKind::RaiderShip, UnitKind::SeaRaider) };
            let Some(ship) = self.muster(who, &[(vessel, 1)], (from.0 + k % 3 * 3, from.1 + k / 3 * 3), to).first().copied() else { continue };
            for _ in 0..n {
                let id = self.spawn(who, crew, start);
                let u = self.units.take(id.idx()).unwrap();
                self.units.get_mut(ship).unwrap().cargo.push(u);
            }
            out.push(ship);
        }
        self.apply(who, Cmd::Land { units: out.clone(), to: V2::tile(to.0, to.1), queue: false });
        out
    }
}

/// Smooth rise from 0 at `r` away from a place to 1 at its centre.
fn mound(x: f32, y: f32, c: (f32, f32), r: f32) -> f32 {
    let d = ((x - c.0).powi(2) + (y - c.1).powi(2)).sqrt() / r;
    if d >= 1.0 { 0.0 } else { (1.0 - d * d).powi(2) }
}
const LANDS: [MapKind; 2] = [MapKind::Riverlands, MapKind::MiddleSea];
