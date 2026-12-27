//! Unit behaviour: orders, movement, gathering, building, fighting.

use crate::cmd::goal_of;
use crate::defs::*;
use crate::map::{NONE, NodeKind};
use crate::math::*;
use crate::path::{self, Goal, Request};
use crate::pool::Id;
use crate::world::*;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Copy, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Target {
    Unit(Id),
    Building(Id),
}

#[derive(Copy, Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Order {
    Idle,
    Move { to: V2 },
    AttackMove { to: V2 },
    /// `home` is where a self-chosen fight started; the unit goes back if drawn too far.
    Attack { target: Target, home: Option<V2> },
    Gather { node: u32, kind: NodeKind, near: V2 },
    Farm { b: Id },
    Build { b: Id },
    DropOff { b: Id },
    /// Uncover the map until nothing more can be safely reached.
    Explore,
    Board { ship: Id },
    /// Sail to `at`, then set everyone down and send them to `to`.
    Land { at: V2, to: V2 },
    /// Mend someone. `home` as for `Attack`.
    Tend { who: Id, home: Option<V2> },
    /// Trade abroad by a road, back and forth.
    Venture { road: u8 },
    /// Like `AttackMove`, no faster than `pace`, so that an army arrives together.
    March { to: V2, pace: u16 },
    /// Walk to and fro between two places and fight whoever turns up.
    Patrol { to: V2, from: V2 },
    /// Stand still, striking only what comes within reach.
    Hold,
    /// Take cover in a building.
    Shelter { b: Id },
}

/// What a unit is visibly doing, for the renderer.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Pose {
    Stand,
    Walk,
    Fight,
    Chop,
    Dig,
    Pick,
    Hammer,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Nav {
    Rest,
    Need,
    Go,
    /// Finished, or as close as walking allows.
    There,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Unit {
    pub id: Id,
    pub kind: UnitKind,
    pub owner: u8,
    pub pos: V2,
    /// Position a tick ago, for interpolation.
    pub was: V2,
    pub face: V2,
    pub hp: i32,
    pub max_hp: i32,
    pub order: Order,
    pub pending: VecDeque<Order>,
    pub pose: Pose,
    pub cooldown: u16,
    /// Ticks since the last blow, for animation.
    pub swing: u16,
    pub carry: i32,
    pub carry_res: Res,
    /// Partial work, in thousandths.
    pub acc: i32,
    pub returning: bool,
    pub nav: Nav,
    pub goal: Goal,
    pub path: Vec<V2>,
    pub step: u16,
    pub stuck: u16,
    pub repath: u16,
    /// Interrupted attack-move destination.
    pub resume: Option<V2>,
    /// Passengers. They keep their handles, and nothing else can find them meanwhile.
    pub cargo: Vec<Unit>,
}

pub const REACH: i32 = ONE * 95 / 100;
/// Health a physician gives back each time his hands are free.
pub const MEND: i32 = 5;
/// How far people can be from a ship to climb aboard or jump ashore.
pub const BOARD: i32 = ONE * 32 / 10;

impl Unit {
    pub fn new(id: Id, kind: UnitKind, owner: u8, pos: V2, hp: i32) -> Unit {
        Unit {
            id, kind, owner, pos, was: pos, face: V2::new(0, ONE), hp, max_hp: hp, order: Order::Idle,
            pending: VecDeque::new(), pose: Pose::Stand, cooldown: 0, swing: 999, carry: 0, carry_res: Res::Food,
            acc: 0, returning: false, nav: Nav::Rest, goal: Goal::Point(pos), path: Vec::new(), step: 0, stuck: 0,
            repath: 0, resume: None, cargo: Vec::new(),
        }
    }
    pub fn begin(&mut self, o: Order) {
        self.order = o;
        self.resume = None;
        self.returning = matches!(o, Order::DropOff { .. });
        self.halt();
        if let Some(g) = goal_of(&o) {
            self.head(g);
        }
    }
    pub fn halt(&mut self) {
        self.nav = Nav::Rest;
        self.path.clear();
        self.step = 0;
        self.stuck = 0;
    }
    /// Walk to a goal; keeps the current path if already going there.
    pub fn head(&mut self, g: Goal) {
        if self.goal != g || self.nav == Nav::Rest {
            self.goal = g;
            self.nav = Nav::Need;
            self.stuck = 0;
        }
    }
    pub(crate) fn done(&mut self) {
        let next = self.pending.pop_front().unwrap_or(Order::Idle);
        self.begin(next);
    }
    /// On the march nobody runs ahead.
    fn no_faster(&self, speed: i32) -> i32 {
        if let Order::March { pace, .. } = self.order { speed.min(pace as i32) } else { speed }
    }
    pub fn idle(&self) -> bool {
        self.order == Order::Idle
    }
    pub fn aboard(&self) -> i32 {
        self.cargo.iter().map(|u| u.kind.def().pop).sum()
    }
    pub fn room(&self) -> i32 {
        self.kind.def().hold - self.aboard()
    }
}

impl World {
    /// Decide what every unit does this tick, then path and move.
    pub(crate) fn step_units(&mut self) {
        for i in 0..self.units.cap() {
            let Some(mut u) = self.units.take(i) else { continue };
            u.was = u.pos;
            u.pose = Pose::Stand;
            u.cooldown = u.cooldown.saturating_sub(1);
            u.swing = u.swing.saturating_add(1);
            if u.hp > 0 {
                self.think(&mut u, i);
            }
            self.units.put(i, u);
        }
        self.embark();
        self.step_shelter();
        self.step_trade();
        self.solve_paths();
        self.move_all();
    }

    fn think(&mut self, u: &mut Unit, i: usize) {
        match u.order {
            Order::Idle => {
                if u.owner == GAIA {
                    self.graze(u);
                } else if u.kind.heals() {
                    if (self.tick as usize + i).is_multiple_of(10) && let Some(who) = self.patient(u, u.kind.def().sight * ONE) {
                        u.order = Order::Tend { who, home: Some(u.pos) };
                        u.halt();
                    }
                } else if u.kind.military()
                    && (self.tick as usize + i).is_multiple_of(10)
                    && let Some(t) = self.acquire(u, u.kind.def().sight * ONE)
                {
                    u.order = Order::Attack { target: t, home: Some(u.pos) };
                    u.halt();
                }
            }
            Order::Move { .. } => {
                if u.nav == Nav::There {
                    u.done();
                }
            }
            Order::AttackMove { to } if u.kind.heals() => {
                if (self.tick as usize + i).is_multiple_of(8) && let Some(who) = self.patient(u, 5 * ONE) {
                    u.order = Order::Tend { who, home: None };
                    u.halt();
                    u.resume = Some(to);
                } else if u.nav == Nav::There {
                    u.done();
                }
            }
            Order::AttackMove { to } => {
                if (self.tick as usize + i) % 8 == 0 && let Some(t) = self.acquire(u, u.kind.def().sight * ONE) {
                    u.order = Order::Attack { target: t, home: None };
                    u.halt();
                    u.resume = Some(to);
                } else if u.nav == Nav::There {
                    u.done();
                }
            }
            // Broken off for a fight, these wait at the head of the queue.
            Order::March { .. } | Order::Patrol { .. } => {
                // Guards go back to their round, however tempting the chase.
                let home = matches!(u.order, Order::Patrol { .. }).then_some(u.pos);
                let met = if !(self.tick as usize + i).is_multiple_of(8) {
                    None
                } else if u.kind.heals() {
                    self.patient(u, 5 * ONE).map(|who| Order::Tend { who, home })
                } else {
                    self.acquire(u, u.kind.def().sight * ONE).map(|target| Order::Attack { target, home })
                };
                if let Some(o) = met {
                    u.pending.push_front(u.order);
                    u.order = o;
                    u.halt();
                } else if u.nav == Nav::There {
                    match u.order {
                        Order::Patrol { to, from } => u.begin(Order::Patrol { to: from, from: to }),
                        _ => u.done(),
                    }
                }
            }
            Order::Hold => self.hold(u, i),
            Order::Shelter { b } => self.shelter(u, b),
            Order::Attack { target, home } => self.fight(u, i, target, home),
            Order::Gather { node, kind, near } => self.gather(u, i, node, kind, near),
            Order::Farm { b } => self.farm(u, b),
            Order::Build { b } => self.build(u, b),
            Order::Explore => self.explore(u),
            Order::Board { ship } => self.board(u, i, ship),
            Order::Land { to, .. } => self.land(u, to),
            Order::Tend { who, home } => self.tend(u, i, who, home),
            Order::Venture { road } => self.venture(u, road),
            Order::DropOff { .. } => {
                if u.carry == 0 || !self.haul(u) {
                    u.done();
                }
            }
        }
    }

    fn graze(&mut self, u: &mut Unit) {
        if u.nav == Nav::There {
            u.halt();
        }
        if u.nav == Nav::Rest && self.rng.below(260) == 0 {
            let to = u.pos + V2::new(self.rng.range(-2 * ONE, 2 * ONE), self.rng.range(-2 * ONE, 2 * ONE));
            if self.map.passable(to.tx(), to.ty(), GAIA) {
                u.head(Goal::Point(to));
            }
        }
    }

    /// Region of land or sea a unit stands in.
    pub fn region_of(&self, u: &Unit) -> u16 {
        self.map.region(u.kind.sea(), u.pos.tx(), u.pos.ty())
    }

    /// Could this unit ever get close enough to strike something there?
    pub(crate) fn engages(&self, u: &Unit, r: Rect) -> bool {
        let (sea, c, body) = (u.kind.sea(), self.region_of(u), u.kind.def().radius);
        let reach = self.unit_range(u.owner, u.kind) + body;
        c == 0
            || self.map.borders(sea, r, c)
            || r.dist(u.pos) <= reach
            || reach > ONE && r.grow(reach / ONE).tiles().any(|(x, y)| self.map.region(sea, x, y) == c && r.dist(V2::tile(x, y)) <= reach)
    }

    /// Best enemy to attack within `r`, preferring soldiers over buildings.
    pub(crate) fn acquire(&self, u: &Unit, r: i32) -> Option<Target> {
        if u.kind.def().atk == 0 {
            return None;
        }
        let mut best: Option<(i64, Target)> = None;
        let siege = u.kind == UnitKind::Ram;
        let (sea, c) = (u.kind.sea(), self.region_of(u));
        if !siege {
            self.near(u.pos, r, |o| {
                if self.foes(u.owner, o.owner) && o.hp > 0 && o.kind != UnitKind::OxCart && self.visible(u.owner, o.pos) {
                    let (x, y) = (o.pos.tx(), o.pos.ty());
                    if self.map.region(sea, x, y) != c && !self.engages(u, Rect::sized(x, y, 1)) {
                        return;
                    }
                    let bias = if o.kind.military() { 4 } else { 9 };
                    let score = o.pos.dist2(u.pos) / 1024 * bias;
                    if best.is_none_or(|(s, _)| score < s) {
                        best = Some((score, Target::Unit(o.id)));
                    }
                }
            });
        }
        if best.is_none() {
            for b in self.bldgs.iter() {
                if self.foes(u.owner, b.owner) && b.hp > 0 && b.kind != BuildingKind::Palisade {
                    let d = b.rect().dist(u.pos) as i64;
                    if d <= r as i64 && self.seen_building(u.owner, b) && self.engages(u, b.rect()) {
                        let armed = if b.kind.def().atk > 0 { 2 } else { 3 };
                        let score = d * d / 1024 * armed;
                        if best.is_none_or(|(s, _)| score < s) {
                            best = Some((score, Target::Building(b.id)));
                        }
                    }
                }
            }
        }
        best.map(|b| b.1)
    }

    /// The nearest enemy soldier within `r` this one could fight.
    fn threat(&self, u: &Unit, r: i32) -> Option<Target> {
        if u.kind.def().atk == 0 || u.kind == UnitKind::Ram {
            return None;
        }
        let (sea, c) = (u.kind.sea(), self.region_of(u));
        let mut best: Option<(i64, Id)> = None;
        self.near(u.pos, r, |o| {
            if o.kind.military() && o.hp > 0 && self.foes(u.owner, o.owner) && self.visible(u.owner, o.pos) {
                let (x, y) = (o.pos.tx(), o.pos.ty());
                let d = (o.pos.dist2(u.pos), o.id);
                if best.is_none_or(|b| d < b) && (self.map.region(sea, x, y) == c || self.engages(u, Rect::sized(x, y, 1))) {
                    best = Some(d);
                }
            }
        });
        best.map(|b| Target::Unit(b.1))
    }

    fn fight(&mut self, u: &mut Unit, i: usize, target: Target, home: Option<V2>) {
        let d = u.kind.def();
        let (range, goal, at) = match target {
            Target::Unit(id) => match self.units.get(id) {
                Some(t) if t.hp > 0 && !self.friends(t.owner, u.owner) && (t.owner == GAIA || self.visible(u.owner, t.pos)) => {
                    (t.pos.dist(u.pos) - t.kind.def().radius - d.radius, Goal::Point(t.pos), t.pos)
                }
                _ => return self.fight_over(u, home, Some(target)),
            },
            Target::Building(id) => match self.bldgs.get(id) {
                Some(b) if b.hp > 0 && !self.friends(b.owner, u.owner) => {
                    let r = b.rect();
                    (r.dist(u.pos) - d.radius, Goal::Touch(r), r.center())
                }
                _ => return self.fight_over(u, home, None),
            },
        };
        if let Some(h) = home
            && u.pos.dist(h) > (d.sight + 5) * ONE
        {
            u.begin(Order::Move { to: h });
            return;
        }
        // Whoever came to a target by himself leaves it when soldiers turn up.
        let chosen = home.is_some() || u.resume.is_some() || matches!(u.pending.front(), Some(Order::March { .. } | Order::Patrol { .. }));
        let harmless = match target {
            Target::Unit(t) => self.units.get(t).is_some_and(|t| !t.kind.military()),
            Target::Building(_) => true,
        };
        if chosen && harmless && u.kind.military() && (self.tick as usize + i).is_multiple_of(12) && let Some(t) = self.threat(u, d.sight * ONE) {
            u.order = Order::Attack { target: t, home };
            u.halt();
            return;
        }
        let mut reach = self.unit_range(u.owner, u.kind);
        let game = matches!(target, Target::Unit(t) if self.units.get(t).is_some_and(|t| t.owner == GAIA));
        if u.kind == UnitKind::Settler && game {
            reach = ONE * 3;
        }
        if matches!(target, Target::Building(_)) && d.shot.is_none() {
            reach = reach.max(REACH - d.radius);
        }
        if range <= reach {
            u.halt();
            self.blow(u, target, at, if game && u.kind == UnitKind::Settler { Some(ShotKind::Javelin) } else { d.shot });
            return;
        }
        // Chase, re-aiming now and then as the target moves.
        let moved = match (u.goal, goal) {
            (Goal::Point(a), Goal::Point(b)) => a.dist(b) > (range / 4).max(ONE / 2),
            (a, b) => a != b,
        };
        if u.nav == Nav::There && range > reach {
            let lost = matches!(goal, Goal::Touch(_)) || u.stuck > 60 || !self.engages(u, Rect::sized(at.tx(), at.ty(), 1));
            if lost {
                return self.fight_over(u, home, Some(target));
            }
            u.nav = Nav::Rest;
        }
        if u.nav == Nav::Rest || (moved && (self.tick as usize + i) % 6 == 0) {
            u.nav = Nav::Rest;
            u.head(goal);
        }
        // A better target may have come closer while chasing.
        if home.is_some() && (self.tick as usize + i) % 24 == 0 && let Some(t) = self.acquire(u, range.max(ONE)) && t != target {
            u.order = Order::Attack { target: t, home };
            u.halt();
        }
    }

    /// Strike or shoot at something within reach, once the last blow is over.
    fn blow(&mut self, u: &mut Unit, target: Target, at: V2, shot: Option<ShotKind>) {
        let d = u.kind.def();
        u.face = at - u.pos;
        u.pose = Pose::Fight;
        if u.cooldown > 0 {
            return;
        }
        u.cooldown = d.reload;
        u.swing = 0;
        let blow = Blow { atk: self.unit_attack(u.owner, u.kind), dmg: d.dmg, bonus: Bonus::Of(u.kind), owner: u.owner, from: Some(u.id) };
        match shot {
            Some(k) => self.shoot(k, u.pos, target, at, blow),
            None => {
                self.events.push(Event::Hit { at, blade: d.dmg == Dmg::Blade });
                self.strike(target, blow);
            }
        }
    }

    /// Stand fast. Physicians mend whoever lies next to them.
    fn hold(&mut self, u: &mut Unit, i: usize) {
        if u.nav != Nav::Rest {
            u.halt();
        }
        let d = u.kind.def();
        if u.cooldown > 0 {
            if u.swing < d.reload && d.atk > 0 {
                u.pose = Pose::Fight;
            }
            return;
        }
        if !(self.tick as usize + i).is_multiple_of(3) {
            return;
        }
        if u.kind.heals() {
            let near = d.radius + RADIUS_MAX + ONE * 6 / 10;
            if let Some(who) = self.patient(u, near) {
                self.tend(u, i, who, None);
                u.order = Order::Hold;
                u.halt();
            }
            return;
        }
        let mut reach = self.unit_range(u.owner, u.kind) + d.radius;
        if d.shot.is_none() {
            reach = reach.max(REACH);
        }
        let Some(t) = self.acquire(u, reach + RADIUS_MAX) else { return };
        let (gap, at) = match t {
            Target::Unit(id) => self.units.get(id).map(|t| (t.pos.dist(u.pos) - t.kind.def().radius, t.pos)).unwrap(),
            Target::Building(id) => self.bldgs.get(id).map(|b| (b.rect().dist(u.pos), b.rect().center())).unwrap(),
        };
        if gap <= reach {
            self.blow(u, t, at, d.shot);
        }
    }

    fn fight_over(&mut self, u: &mut Unit, home: Option<V2>, last: Option<Target>) {
        // Settlers turn to the carcass they just brought down.
        if u.kind == UnitKind::Settler {
            let c = self.region_of(u);
            if let Some(n) = self.nearest_node(NodeKind::Carcass, u.pos, c, 6, 0) {
                let nd = &self.map.nodes[n as usize];
                u.begin(Order::Gather { node: n, kind: nd.kind, near: nd.pos() });
                return;
            }
        }
        if u.kind.military()
            && let Some(t) = self.acquire(u, u.kind.def().sight * ONE)
            && Some(t) != last
        {
            u.order = Order::Attack { target: t, home };
            u.halt();
            return;
        }
        if let Some(to) = u.resume {
            u.begin(Order::AttackMove { to });
        } else if let Some(h) = home {
            u.begin(Order::Move { to: h });
        } else {
            u.done();
        }
    }

    /// The nearest friend within `r` who needs a physician and can be walked to.
    fn patient(&self, u: &Unit, r: i32) -> Option<Id> {
        let c = self.region_of(u);
        let mut best: Option<(i32, Id)> = None;
        self.near(u.pos, r, |o| {
            if self.can_tend(u.owner, o) && self.region_of(o) == c {
                let d = o.pos.dist(u.pos);
                if best.is_none_or(|b| (d, o.id) < b) {
                    best = Some((d, o.id));
                }
            }
        });
        best.map(|b| b.1)
    }
    /// Wounded, of flesh and blood, and on the same side.
    pub fn can_tend(&self, p: u8, o: &Unit) -> bool {
        self.friends(p, o.owner) && o.hp > 0 && o.hp < o.max_hp && !o.kind.sea() && o.kind.def().class != Class::Siege
    }

    fn tend(&mut self, u: &mut Unit, i: usize, who: Id, home: Option<V2>) {
        let far = home.is_some_and(|h| u.pos.dist(h) > (u.kind.def().sight + 5) * ONE);
        let Some((at, body)) = self.units.get(who).filter(|t| !far && self.can_tend(u.owner, t)).map(|t| (t.pos, t.kind.def().radius)) else {
            // On to the next, or back to where he was.
            if !far && let Some(who) = self.patient(u, 5 * ONE) {
                u.order = Order::Tend { who, home };
                u.halt();
            } else if let Some(to) = u.resume {
                u.begin(Order::AttackMove { to });
            } else if let Some(h) = home.filter(|h| u.pos.dist(*h) > 2 * ONE) {
                u.begin(Order::Move { to: h });
            } else {
                u.done();
            }
            return;
        };
        let gap = at.dist(u.pos) - body - u.kind.def().radius;
        if gap <= ONE * 6 / 10 {
            u.halt();
            u.face = at - u.pos;
            u.pose = Pose::Pick;
            if u.cooldown == 0 {
                u.cooldown = u.kind.def().reload;
                u.swing = 0;
                let t = self.units.get_mut(who).unwrap();
                t.hp = (t.hp + MEND).min(t.max_hp);
            }
            return;
        }
        // He may have moved on, or be hemmed in for the moment.
        if u.nav == Nav::Rest || (self.tick as usize + i).is_multiple_of(if u.nav == Nav::There { 20 } else { 6 }) && (u.nav == Nav::There || u.goal != Goal::Point(at)) {
            u.nav = Nav::Rest;
            u.head(Goal::Point(at));
        }
    }

    fn gather(&mut self, u: &mut Unit, i: usize, node: u32, kind: NodeKind, near: V2) {
        let res = kind.res();
        if u.carry > 0 && u.carry_res != res {
            u.carry = 0;
        }
        u.carry_res = res;
        let cap = self.carry_cap(u.owner, u.kind);
        if u.returning {
            if u.carry > 0 && self.haul(u) {
                return;
            }
            if u.carry > 0 {
                // Nowhere to deliver: wait for a drop-off to exist.
                u.halt();
                return;
            }
            u.returning = false;
            u.halt();
        }
        let live = self.map.nodes.get(node as usize).is_some_and(|n| n.amount > 0);
        if !live || (u.nav == Nav::There && u.pos.dist(self.map.nodes[node as usize].pos()) > REACH + ONE / 2) {
            let c = self.region_of(u);
            let pick = i as i32 % 3;
            // Shouldered away from a live one by a crowd: the next one will do.
            let other = std::iter::once(pick).chain(0..3).filter_map(|k| self.nearest_node(kind, near, c, 14, k)).find(|n| *n != node);
            match other {
                Some(n) => {
                    let nd = &self.map.nodes[n as usize];
                    u.order = Order::Gather { node: n, kind: nd.kind, near: nd.pos() };
                    u.halt();
                }
                _ if u.carry > 0 => u.returning = true,
                // There is no other. Wait for a place at this one.
                _ if live => {
                    if (self.tick as usize + i).is_multiple_of(20) {
                        u.halt();
                    }
                }
                _ => u.done(),
            }
            return;
        }
        let r = self.map.nodes[node as usize].rect();
        if r.dist(u.pos) > REACH {
            u.head(Goal::Touch(r));
            return;
        }
        u.halt();
        u.face = r.center() - u.pos;
        u.pose = match kind {
            NodeKind::Tree => Pose::Chop,
            NodeKind::ClayPit | NodeKind::Vein => Pose::Dig,
            _ => Pose::Pick,
        };
        u.acc += self.gather_rate(u.owner, res, Some(kind));
        if u.pose != Pose::Pick && (self.tick + i as u32) % 28 == 0 {
            self.events.push(Event::Work { at: u.pos, pose: u.pose });
        }
        while u.acc >= 1000 {
            u.acc -= 1000;
            u.carry += 1;
            let n = &mut self.map.nodes[node as usize];
            n.amount -= 1;
            if n.amount <= 0 {
                self.events.push(Event::NodeGone { node });
                self.map.drop_node(node);
                break;
            }
            if u.carry >= cap {
                break;
            }
        }
        if u.carry >= cap {
            u.returning = true;
            u.halt();
        }
    }

    /// Carry the load to the nearest drop-off. False when none exists.
    fn haul(&mut self, u: &mut Unit) -> bool {
        let forced = if let Order::DropOff { b } = u.order { Some(b) } else { None };
        let bit = 1u8 << u.carry_res as u8;
        let (sea, c) = (u.kind.sea(), self.region_of(u));
        let best = self
            .drops
            .iter()
            .filter(|d| d.owner == u.owner && d.mask & bit != 0 && forced.is_none_or(|f| f == d.id))
            .filter(|d| c == 0 || if sea { d.sea.contains(&c) } else { d.land.contains(&c) })
            .min_by_key(|d| (d.rect.dist(u.pos), d.id));
        let Some(d) = best else { return false };
        let r = d.rect;
        if r.dist(u.pos) <= REACH {
            let p = &mut self.players[u.owner as usize];
            p.stock[u.carry_res as usize] += u.carry;
            p.stats.gathered[u.carry_res as usize] += u.carry as u32;
            u.carry = 0;
            u.halt();
        } else {
            if u.nav == Nav::There {
                u.nav = Nav::Rest;
            }
            u.head(Goal::Touch(r));
        }
        true
    }

    fn farm(&mut self, u: &mut Unit, b: Id) {
        if u.carry > 0 && u.carry_res != Res::Food {
            u.carry = 0;
        }
        u.carry_res = Res::Food;
        if u.returning {
            if u.carry > 0 && self.haul(u) {
                return;
            }
            if u.carry > 0 {
                u.halt();
                return;
            }
            u.returning = false;
            u.halt();
        }
        let Some(f) = self.bldgs.get(b).filter(|f| f.done && f.kind == BuildingKind::Field && f.owner == u.owner) else {
            return u.done();
        };
        // One farmer per field; a spare hand looks for another.
        if f.worker != u.id && self.units.get(f.worker).is_some_and(|w| w.order == Order::Farm { b }) {
            let free = self.free_field(u.owner, u.pos, u.id);
            match free {
                Some(nf) => u.begin(Order::Farm { b: nf }),
                None => u.done(),
            }
            return;
        }
        let r = f.rect();
        // Work along the rows.
        let k = (self.tick / 160 + u.id.0) % 4;
        let spot = r.center() + V2::new([-ONE, ONE, ONE, -ONE][k as usize] * 7 / 10, [-ONE, -ONE, ONE, ONE][k as usize] * 7 / 10);
        self.bldgs.get_mut(b).unwrap().worker = u.id;
        if u.pos.dist(spot) > ONE / 3 {
            if u.nav == Nav::There {
                u.nav = Nav::Rest;
            }
            u.head(Goal::Point(spot));
            if r.dist(u.pos) > 0 {
                return;
            }
        } else {
            u.halt();
        }
        u.pose = Pose::Pick;
        u.acc += self.gather_rate(u.owner, Res::Food, None) * 92 / 100;
        while u.acc >= 1000 {
            u.acc -= 1000;
            let f = self.bldgs.get_mut(b).unwrap();
            if f.food > 0 {
                f.food -= 1;
                u.carry += 1;
            }
            if f.food == 0 {
                let cost = BuildingKind::Field.def().cost;
                if self.afford(u.owner, cost) {
                    self.pay(u.owner, cost);
                    let full = self.field_food(u.owner);
                    self.bldgs.get_mut(b).unwrap().food = full;
                }
                u.acc = 0;
            }
        }
        if u.carry >= self.carry_cap(u.owner, u.kind) {
            u.returning = true;
            u.halt();
        }
    }

    /// Pick the next stretch of unknown ground, and keep out of trouble on the way.
    fn explore(&mut self, u: &mut Unit) {
        // Sight is renewed every fifth tick; decide right after.
        if self.tick % 5 != 1 || !self.visible(u.owner, u.pos) {
            return;
        }
        let d = u.kind.def();
        let mut danger: Vec<(V2, i32)> = self
            .bldgs
            .iter()
            .filter(|b| self.foes(u.owner, b.owner) && b.done && b.kind.def().atk > 0 && self.seen_building(u.owner, b))
            .map(|b| (b.rect().center(), b.kind.def().range + (b.kind.def().size + 5) * ONE / 2))
            .collect();
        let fixed = danger.len();
        self.near(u.pos, (d.sight + 4) * ONE, |o| {
            if self.foes(u.owner, o.owner) && o.kind.military() && o.hp > 0 && self.visible(u.owner, o.pos) {
                let fast = o.kind.def().speed * 10 > d.speed * 8 && o.kind.sea() == u.kind.sea();
                danger.push((o.pos, o.kind.def().range + if fast { 6 } else { 3 } * ONE));
            }
        });
        let sight = &self.players[u.owner as usize].sight;
        let feared = |p: V2| danger.iter().any(|(c, r)| p.dist2(*c) < *r as i64 * *r as i64);
        if u.nav == Nav::Go && !feared(u.pos) {
            let mut at = u.pos;
            let safe = u.path[(u.step as usize).min(u.path.len())..].iter().all(|p| {
                let (a, n) = (at, at.dist(*p) / ONE + 1);
                at = *p;
                (1..=n).all(|k| !feared(V2::new(a.x + (p.x - a.x) / n * k, a.y + (p.y - a.y) / n * k)))
            });
            let new = matches!(u.goal, Goal::Point(p) if path::unseen(&self.map, sight, d.sight, p.tx(), p.ty()) > 0);
            if safe && new {
                return;
            }
            // `acc` runs down while keeping away from a danger that may pass.
            if safe && u.acc > 0 {
                u.acc -= 1;
                return;
            }
        } else if u.acc > 0 && !feared(u.pos) {
            u.acc -= 1;
            return;
        }
        let mut taken = Vec::new();
        for o in self.units.iter().filter(|o| o.owner == u.owner && o.order == Order::Explore && o.kind.sea() == u.kind.sea()) {
            if let Goal::Point(p) = o.goal {
                taken.push(p);
            }
        }
        let start = self.players[u.owner as usize].start;
        let home = V2::tile(start.0, start.1);
        let survey = path::Survey { sight, who: u.owner, sea: u.kind.sea(), from: u.pos, home, eye: d.sight, danger: &danger, taken: &taken };
        match path::explore(&self.map, &survey) {
            Ok(p) => {
                u.goal = Goal::Point(*p.last().unwrap());
                u.path = p;
                u.step = 0;
                u.stuck = 0;
                u.acc = 0;
                u.nav = Nav::Go;
            }
            Err(barred) if barred && danger.len() > fixed => {
                u.nav = Nav::Rest;
                u.head(Goal::Point(home));
                u.acc = 20;
                if u.pos.dist(home) < 6 * ONE {
                    u.halt();
                }
            }
            Err(_) => {
                u.acc = 0;
                self.events.push(Event::Explored { owner: u.owner, at: u.pos });
                if u.pending.is_empty() && u.pos.dist(home) > 8 * ONE {
                    u.begin(Order::Move { to: home });
                } else {
                    u.done();
                }
            }
        }
    }

    /// Walk down to the water and climb aboard once the ship is close.
    fn board(&mut self, u: &mut Unit, i: usize, ship: Id) {
        let fit = |s: &&Unit| s.owner == u.owner && s.hp > 0 && s.room() >= u.kind.def().pop;
        let Some(at) = self.units.get(ship).filter(fit).map(|s| s.pos) else { return u.done() };
        if at.dist(u.pos) <= BOARD {
            u.halt();
            self.boarding.push((u.id, ship));
            return;
        }
        let moved = !matches!(u.goal, Goal::Point(p) if p.dist(at) < ONE);
        if u.nav == Nav::Rest || moved && (self.tick as usize + i).is_multiple_of(12) {
            u.nav = Nav::Rest;
            u.head(Goal::Point(at));
            u.acc = 0;
        } else if u.nav == Nav::There {
            // As near as walking allows. Give the ship a while to come in.
            u.face = at - u.pos;
            u.acc += 1;
            if u.acc > 45 * crate::TPS as i32 {
                u.acc = 0;
                u.done();
            }
        }
    }

    /// Take everyone who reached their ship this tick aboard.
    fn embark(&mut self) {
        for (id, ship) in std::mem::take(&mut self.boarding) {
            let Some(pop) = self.units.get(id).filter(|u| u.hp > 0).map(|u| u.kind.def().pop) else { continue };
            if !self.units.get(ship).is_some_and(|s| s.hp > 0 && s.room() >= pop) {
                continue;
            }
            let mut u = self.units.take(id.idx()).unwrap();
            u.pending.clear();
            u.begin(Order::Idle);
            u.pose = Pose::Stand;
            self.events.push(Event::Boarded { owner: u.owner, at: u.pos });
            self.units.get_mut(ship).unwrap().cargo.push(u);
        }
    }

    /// Set passengers down one after another once the shore is close.
    fn land(&mut self, u: &mut Unit, to: V2) {
        if u.cargo.is_empty() {
            return u.done();
        }
        let close = matches!(u.goal, Goal::Point(p) if p.dist(u.pos) < ONE / 2);
        if u.nav != Nav::There && !close {
            return;
        }
        if self.tick % 4 != 0 {
            return;
        }
        let c = self.map.comp_at(to.tx(), to.ty());
        let spot = Rect::sized(u.pos.tx(), u.pos.ty(), 1)
            .grow(3)
            .tiles()
            .filter(|(x, y)| self.map.passable(*x, *y, u.owner) && V2::tile(*x, *y).dist(u.pos) <= BOARD && (c == 0 || self.map.comp_at(*x, *y) == c))
            .min_by_key(|(x, y)| {
                let at = V2::tile(*x, *y);
                let mut crowd = 0;
                self.near(at, ONE / 2, |o| crowd += !o.kind.sea() as i32);
                (at.dist(to) + (crowd * 2 + self.map.wet(*x, *y) as i32) * ONE, *x, *y)
            });
        let Some((x, y)) = spot else {
            // Jostled out of place: try once more to come alongside.
            u.acc += 1;
            if u.acc > 40 {
                u.acc = 0;
                u.done();
            } else {
                u.nav = Nav::Rest;
                if let Some(g) = goal_of(&u.order) {
                    u.head(g);
                }
            }
            return;
        };
        u.acc = 0;
        u.halt();
        u.nav = Nav::There;
        let mut p = u.cargo.remove(0);
        p.pos = V2::tile(x, y);
        p.was = p.pos;
        p.face = to - p.pos;
        let k = u.cargo.len() as i32;
        let spread = to + V2::new((k % 4 * 2 - 3) * 420, (k / 4 * 2 - 2) * 420);
        let to = if self.map.passable(spread.tx(), spread.ty(), u.owner) { spread } else { to };
        p.begin(if p.kind.military() { Order::AttackMove { to } } else { Order::Move { to } });
        self.events.push(Event::Landed { owner: u.owner, at: p.pos });
        self.units.put(p.id.idx(), p);
        if u.cargo.is_empty() {
            u.done();
        }
    }

    pub(crate) fn free_field(&self, owner: u8, near: V2, me: Id) -> Option<Id> {
        self.bldgs
            .iter()
            .filter(|f| f.owner == owner && f.done && f.kind == BuildingKind::Field)
            .filter(|f| f.worker == me || !self.units.get(f.worker).is_some_and(|w| w.order == Order::Farm { b: f.id }))
            .map(|f| (f.rect().center().dist(near), f.id))
            .filter(|f| f.0 < 18 * ONE)
            .min()
            .map(|f| f.1)
    }

    fn build(&mut self, u: &mut Unit, b: Id) {
        let Some(t) = self.bldgs.get(b).filter(|t| t.owner == u.owner && t.hp > 0) else { return u.done() };
        let (r, done, kind) = (t.rect(), t.done, t.kind);
        if done && t.hp >= t.max_hp {
            return self.after_build(u, b, kind);
        }
        let inside = r.has(u.pos.tx(), u.pos.ty()) && !kind.walkable();
        if r.dist(u.pos) > REACH || inside {
            if u.nav == Nav::There {
                return u.done();
            }
            u.head(Goal::Touch(r));
            return;
        }
        u.halt();
        u.face = r.center() - u.pos;
        u.pose = Pose::Hammer;
        if (self.tick + u.id.0) % 24 == 0 {
            self.events.push(Event::Work { at: u.pos, pose: Pose::Hammer });
        }
        let quick = if self.players[u.owner as usize].civ == Civ::Mycenae { 125 } else { 100 };
        let t = self.bldgs.get_mut(b).unwrap();
        // Extra hands help less than the first.
        let effort = if t.crew == 0 { 1000 } else { 550 } * quick / 100;
        t.crew += 1;
        if !done {
            t.work += effort;
        } else {
            // Repairs cost a little timber, taken in small sips.
            t.mend += effort;
            if t.mend >= 1000 {
                t.mend -= 1000;
                t.hp = (t.hp + (t.max_hp / 900).max(1)).min(t.max_hp);
                if self.tick % 40 == 0 {
                    let s = &mut self.players[u.owner as usize].stock[Res::Timber as usize];
                    *s = (*s - 1).max(0);
                }
            }
        }
    }

    fn after_build(&mut self, u: &mut Unit, b: Id, kind: BuildingKind) {
        if !u.pending.is_empty() {
            return u.done();
        }
        let c = self.map.comp_at(u.pos.tx(), u.pos.ty());
        let here = self.bldgs.get(b).map(|t| t.rect().center()).unwrap_or(u.pos);
        if kind == BuildingKind::Field && let Some(f) = self.free_field(u.owner, here, u.id) {
            return u.begin(Order::Farm { b: f });
        }
        let more = self
            .bldgs
            .iter()
            .filter(|o| o.owner == u.owner && !o.done && o.rect().dist(u.pos) < 12 * ONE)
            .map(|o| (o.rect().dist(u.pos), o.id))
            .min();
        if let Some((_, id)) = more {
            return u.begin(Order::Build { b: id });
        }
        let kinds: &[NodeKind] = match kind {
            BuildingKind::Granary => &[NodeKind::Berry],
            BuildingKind::Storehouse => &[NodeKind::Vein, NodeKind::ClayPit, NodeKind::Tree],
            _ => &[],
        };
        let near = kinds
            .iter()
            .filter_map(|k| self.nearest_node(*k, here, c, 8, 0))
            .min_by_key(|n| self.map.nodes[*n as usize].pos().dist2(here));
        match near {
            Some(n) => {
                let nd = &self.map.nodes[n as usize];
                u.begin(Order::Gather { node: n, kind: nd.kind, near: nd.pos() });
            }
            None => u.done(),
        }
    }

    fn solve_paths(&mut self) {
        let mut rq: Vec<Request> = Vec::new();
        for i in 0..self.units.cap() {
            // Start at a different unit each tick so a burst is shared fairly.
            let i = (i + self.tick as usize * 61) % self.units.cap();
            let Some(u) = self.units.at_mut(i) else { continue };
            u.repath = u.repath.saturating_sub(1);
            if u.nav == Nav::Need && u.repath == 0 {
                rq.push(Request { unit: i, from: u.pos, goal: u.goal, who: u.owner, sea: u.kind.sea() });
                if rq.len() >= PATHS_PER_TICK {
                    break;
                }
            }
        }
        if rq.is_empty() {
            return;
        }
        self.map.refresh_comp();
        let map = &self.map;
        let paths: Vec<Vec<V2>> = if rq.len() < 4 {
            rq.iter().map(|r| path::solve(map, r)).collect()
        } else {
            rq.par_iter().map(|r| path::solve(map, r)).collect()
        };
        for (r, p) in rq.iter().zip(paths) {
            let u = self.units.at_mut(r.unit).unwrap();
            u.nav = if p.is_empty() { Nav::There } else { Nav::Go };
            u.path = p;
            u.step = 0;
            u.repath = 4;
        }
    }

    fn move_all(&mut self) {
        self.index_units();
        let cap = self.units.cap();
        let this: &World = self;
        let step = |i: usize| -> Option<(V2, bool, u16)> { this.units.at(i).map(|u| this.advance(u)) };
        // Positions are read from the last tick and written after, so order is irrelevant.
        let moves: Vec<Option<(V2, bool, u16)>> = if cap < 160 {
            (0..cap).map(step).collect()
        } else {
            (0..cap).into_par_iter().with_min_len(32).map(step).collect()
        };
        for (i, m) in moves.into_iter().enumerate() {
            let Some((to, blocked, at)) = m else { continue };
            let u = self.units.at_mut(i).unwrap();
            let went = to - u.pos;
            if u.nav == Nav::Go {
                u.step = at;
                if went.len2() > 64 {
                    u.face = if u.path.get(at as usize).is_some() { u.path[at as usize] - u.pos } else { went };
                }
                u.pose = Pose::Walk;
                let speed = u.kind.def().speed;
                let last = u.path.last().copied().unwrap_or(to);
                if to.dist(last) < ONE / 8 || at as usize >= u.path.len() {
                    u.nav = Nav::There;
                } else if went.len() < u.no_faster(speed) / 3 || blocked {
                    u.stuck += 1;
                    let near = to.dist(last) < ONE * 2;
                    if near && u.stuck > 14 && matches!(u.goal, Goal::Point(_)) {
                        u.nav = Nav::There;
                    } else if u.stuck % 24 == 23 {
                        u.nav = Nav::Need;
                    }
                    if u.stuck > 220 {
                        u.nav = Nav::There;
                    }
                } else {
                    u.stuck = u.stuck.saturating_sub(1);
                }
            } else if went.len2() > 200 && u.pose == Pose::Stand {
                u.pose = Pose::Walk;
            }
            u.pos = to;
        }
    }

    /// Next position for one unit: along its path, nudged off its neighbours.
    fn advance(&self, u: &Unit) -> (V2, bool, u16) {
        if u.hp <= 0 {
            return (u.pos, false, u.step);
        }
        let mut speed = u.no_faster(self.unit_speed(u.owner, u.kind));
        let sea = u.kind.sea();
        if !sea && self.map.inside(u.pos.tx(), u.pos.ty()) && self.map.terrain[self.map.at(u.pos.tx(), u.pos.ty())] == crate::Terrain::Shallow {
            speed = speed * 7 / 10;
        }
        let mut at = u.step as usize;
        let mut p = u.pos;
        let walking = u.nav == Nav::Go;
        if walking {
            let mut left = speed;
            while left > 0 && at < u.path.len() {
                let d = p.dist(u.path[at]);
                if d <= left {
                    p = u.path[at];
                    left -= d.max(1);
                    at += 1;
                } else {
                    p = p.toward(u.path[at], left);
                    left = 0;
                }
            }
        }
        let busy = !walking && matches!(u.pose, Pose::Fight | Pose::Chop | Pose::Dig | Pose::Hammer);
        let me = u.kind.def();
        let mut push = V2::default();
        let settler = u.kind == UnitKind::Settler;
        self.near(p, me.radius + RADIUS_MAX, |o| {
            if o.id == u.id || o.hp <= 0 {
                return;
            }
            // Settlers slip past each other so work sites do not jam.
            let soft = settler && o.kind == UnitKind::Settler && o.owner == u.owner;
            if soft && walking {
                return;
            }
            let want = (me.radius + o.kind.def().radius) * if soft { 7 } else { 10 } / 10;
            let mut d = p - o.pos;
            let mut l = d.len();
            if l >= want {
                return;
            }
            if l < 8 {
                let k = (u.id.0.wrapping_mul(2654435761) >> 28) as i32;
                d = V2::new([ONE, 0, -ONE, 0, 700, 700, -700, -700][(k & 7) as usize], [0, ONE, 0, -ONE, 700, -700, 700, -700][(k & 7) as usize]);
                l = 8;
            }
            let mut f = (want - l) / 2;
            // Walkers sidestep rather than bounce straight back.
            if walking && at < u.path.len() {
                let fwd = u.path[at] - u.pos;
                let cross = d.x as i64 * fwd.y as i64 - d.y as i64 * fwd.x as i64;
                let side = if cross >= 0 { V2::new(fwd.y, -fwd.x) } else { V2::new(-fwd.y, fwd.x) };
                push += side.with_len(f * 2 / 3);
            }
            if busy {
                f /= 4;
            }
            push += d.with_len(f);
        });
        let lim = if walking { speed } else { ONE / 24 };
        if push.len2() > lim as i64 * lim as i64 {
            push = push.with_len(lim);
        }
        let want = p + push;
        let free = |q: V2| self.map.free(sea, q.tx(), q.ty(), u.owner);
        let caught = !free(u.pos);
        if caught || free(want) {
            return (want, false, at as u16);
        }
        if free(p) {
            return (p, true, at as u16);
        }
        for q in [V2::new(want.x, u.pos.y), V2::new(u.pos.x, want.y)] {
            if free(q) {
                return (q, true, u.step);
            }
        }
        (u.pos, true, u.step)
    }

    /// Visit every unit within `r` of a point.
    pub fn near(&self, p: V2, r: i32, mut f: impl FnMut(&Unit)) {
        let g = &self.grid;
        if g.head.is_empty() {
            return;
        }
        let c = |v: i32| (v / GRID).clamp(0, g.w - 1);
        let r2 = r as i64 * r as i64;
        for cy in c(p.y - r)..=c(p.y + r) {
            for cx in c(p.x - r)..=c(p.x + r) {
                let mut i = g.head[(cy * g.w + cx) as usize];
                while i != NONE {
                    if let Some(u) = self.units.at(i as usize)
                        && u.pos.dist2(p) <= r2
                    {
                        f(u);
                    }
                    i = g.next[i as usize];
                }
            }
        }
    }

    pub(crate) fn index_units(&mut self) {
        let w = self.map.n * ONE / GRID + 1;
        let g = &mut self.grid;
        g.w = w;
        g.head.clear();
        g.head.resize((w * w) as usize, NONE);
        g.next.clear();
        g.next.resize(self.units.cap(), NONE);
        for i in (0..self.units.cap()).rev() {
            if let Some(u) = self.units.at(i) {
                let c = ((u.pos.y / GRID).clamp(0, w - 1) * w + (u.pos.x / GRID).clamp(0, w - 1)) as usize;
                g.next[i] = g.head[c];
                g.head[c] = i as u32;
            }
        }
    }
}
