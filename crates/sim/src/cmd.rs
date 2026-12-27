//! Player commands: the only way anything outside the simulation changes it.

use crate::defs::*;
use crate::map::NodeKind;
use crate::math::*;
use crate::path::Goal;
use crate::pool::Id;
use crate::trade::Road;
use crate::units::*;
use crate::world::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Cmd {
    Move { units: Vec<Id>, to: V2, attack: bool, queue: bool },
    Attack { units: Vec<Id>, target: Target, queue: bool },
    Gather { units: Vec<Id>, node: u32, queue: bool },
    /// Build, repair, farm or drop off, whichever the building calls for.
    Work { units: Vec<Id>, building: Id, queue: bool },
    Stop { units: Vec<Id> },
    /// Uncover the map without further orders.
    Explore { units: Vec<Id> },
    /// Climb aboard a ship, spilling over into other ships close by.
    Board { units: Vec<Id>, ship: Id, queue: bool },
    /// Set everyone aboard down on the shore nearest to a place.
    Land { units: Vec<Id>, to: V2, queue: bool },
    Place { kind: BuildingKind, x: i32, y: i32, units: Vec<Id>, queue: bool },
    Wall { from: (i32, i32), to: (i32, i32), units: Vec<Id> },
    Train { building: Id, kind: UnitKind },
    Research { building: Id, tech: Tech },
    Advance { building: Id },
    Cancel { building: Id, slot: usize },
    Rally { building: Id, to: V2 },
    Trade { sell: Res, buy: Res },
    DeleteUnit { unit: Id },
    DeleteBuilding { building: Id },
    Resign,
    /// Physicians see to someone; the rest walk there.
    Tend { units: Vec<Id>, who: Id, queue: bool },
    /// Merchants trade abroad by a road until told otherwise.
    Venture { units: Vec<Id>, road: u8, queue: bool },
    /// Send goods to another king.
    Gift { to: u8, res: Res, n: i32 },
    /// Offer a treaty, or accept the one on offer.
    Treaty { with: u8 },
    Decline { from: u8 },
    /// Call a treaty off, with notice.
    Renounce { with: u8 },
    /// Advance as one body, fighting whatever is met.
    March { units: Vec<Id>, to: V2, queue: bool },
    /// Guard the way between here and there.
    Patrol { units: Vec<Id>, to: V2 },
    Hold { units: Vec<Id> },
    /// Take cover inside.
    Shelter { units: Vec<Id>, building: Id, queue: bool },
    /// Every settler close by runs for the nearest door.
    Alarm,
    /// Everyone out of a building, or of all of them.
    AllClear { building: Option<Id> },
    /// A computer king takes over from a player who left.
    Regent,
    /// Close the roads to a rival's merchants, together with one's brother.
    Embargo { on: u8 },
    /// New units stay by the building again.
    Unrally { building: Id },
}

/// Tiles of a straight wall between two points, connected orthogonally.
pub fn wall_tiles(a: (i32, i32), b: (i32, i32)) -> Vec<(i32, i32)> {
    let mut out = vec![a];
    let (mut x, mut y) = a;
    let (dx, dy) = ((b.0 - a.0).abs(), (b.1 - a.1).abs());
    let (sx, sy) = ((b.0 - a.0).signum(), (b.1 - a.1).signum());
    let (mut ix, mut iy) = (0, 0);
    while (ix < dx || iy < dy) && out.len() < 200 {
        if (1 + 2 * ix) * dy < (1 + 2 * iy) * dx {
            x += sx;
            ix += 1;
        } else {
            y += sy;
            iy += 1;
        }
        out.push((x, y));
    }
    out
}

impl World {
    /// No order reaches beyond the edge of the land, whoever sent it.
    fn within_bounds(&self, mut cmd: Cmd) -> Option<Cmd> {
        let n = self.map.n;
        match &mut cmd {
            Cmd::Move { to, .. } | Cmd::Land { to, .. } | Cmd::Rally { to, .. } | Cmd::March { to, .. } | Cmd::Patrol { to, .. } => {
                *to = V2 { x: to.x.clamp(0, n * ONE - 1), y: to.y.clamp(0, n * ONE - 1) };
            }
            Cmd::Place { x, y, .. } if !self.map.inside(*x, *y) => return None,
            Cmd::Wall { from, to, .. } if !self.map.inside(from.0, from.1) || !self.map.inside(to.0, to.1) => return None,
            _ => {}
        }
        Some(cmd)
    }

    pub fn apply(&mut self, p: u8, cmd: Cmd) {
        if p as usize >= self.players.len() || self.players[p as usize].defeated || self.winner.is_some() {
            return;
        }
        let Some(cmd) = self.within_bounds(cmd) else { return };
        match cmd {
            Cmd::Move { units, to, attack, queue } => {
                let ids = self.own_units(p, &units);
                let slots = self.formation(&ids, to);
                for (id, at) in slots {
                    self.give(id, if attack { Order::AttackMove { to: at } } else { Order::Move { to: at } }, queue);
                }
            }
            Cmd::Attack { units, target, queue } => {
                if self.target_owner(target).is_none_or(|o| self.friends(o, p)) || !self.target_seen(p, target) {
                    return;
                }
                let at = match target {
                    Target::Unit(t) => self.units.get(t).map(|t| t.pos),
                    Target::Building(b) => self.bldgs.get(b).map(|b| b.rect().center()),
                };
                for id in self.own_units(p, &units) {
                    // Those who cannot fight come along.
                    let armed = self.units.get(id).is_some_and(|u| u.kind.def().atk > 0);
                    self.give(id, match at { Some(to) if !armed => Order::AttackMove { to }, _ => Order::Attack { target, home: None } }, queue);
                }
            }
            Cmd::Tend { units, who, queue } => {
                let Some(t) = self.units.get(who).filter(|t| self.friends(t.owner, p)) else { return };
                let to = t.pos;
                for id in self.own_units(p, &units) {
                    let heals = id != who && self.units.get(id).is_some_and(|u| u.kind.heals());
                    self.give(id, if heals { Order::Tend { who, home: None } } else { Order::Move { to } }, queue);
                }
            }
            Cmd::Venture { units, road, queue } => {
                let Some(r) = self.roads.get(road as usize).cloned() else { return };
                for id in self.own_units(p, &units) {
                    if self.units.get(id).is_some_and(|u| u.kind.trades() && r.end(u.kind.sea()).is_some()) {
                        self.give(id, Order::Venture { road }, queue);
                    }
                }
            }
            Cmd::Gather { units, node, queue } => {
                let Some(n) = self.map.nodes.get(node as usize) else { return };
                let (kind, at) = (n.kind, n.pos());
                for id in self.own_units(p, &units) {
                    let o = if self.units.get(id).is_some_and(|u| u.kind.gathers(kind)) {
                        Order::Gather { node, kind, near: at }
                    } else {
                        Order::Move { to: at }
                    };
                    self.give(id, o, queue);
                }
            }
            Cmd::Work { units, building, queue } => {
                let Some(b) = self.bldgs.get(building).filter(|b| b.owner == p) else { return };
                let (done, hurt, kind, at) = (b.done, b.hp < b.max_hp, b.kind, b.rect().center());
                let accepts = kind.def().drop;
                for id in self.own_units(p, &units) {
                    let Some(u) = self.units.get(id) else { continue };
                    let o = if u.kind == UnitKind::FishingBoat && done && u.carry > 0 && accepts & 1 != 0 {
                        Order::DropOff { b: building }
                    } else if u.kind != UnitKind::Settler {
                        Order::Move { to: at }
                    } else if !done || (hurt && kind != BuildingKind::Field) {
                        Order::Build { b: building }
                    } else if kind == BuildingKind::Field {
                        Order::Farm { b: building }
                    } else if u.carry > 0 && accepts & (1 << u.carry_res as u8) != 0 {
                        Order::DropOff { b: building }
                    } else {
                        Order::Move { to: at }
                    };
                    self.give(id, o, queue);
                }
            }
            Cmd::Stop { units } => {
                for id in self.own_units(p, &units) {
                    self.give(id, Order::Idle, false);
                }
            }
            Cmd::Explore { units } => {
                for id in self.own_units(p, &units) {
                    if self.units.get(id).is_some_and(|u| u.kind.explores()) {
                        self.give(id, Order::Explore, false);
                    }
                }
            }
            Cmd::Board { units, ship, queue } => self.fill(p, &units, ship, queue),
            Cmd::Land { units, to, queue } => {
                for (id, at, to) in self.berths(p, &units, to) {
                    self.give(id, Order::Land { at, to }, queue);
                }
            }
            Cmd::Place { kind, x, y, units, queue } => {
                if self.can_place(p, kind, x, y).is_ok() && self.afford(p, self.building_cost(p, kind)) {
                    self.pay(p, self.building_cost(p, kind));
                    let b = self.found(p, kind, x, y, false);
                    for id in self.own_units(p, &units) {
                        if self.units.get(id).is_some_and(|u| u.kind == UnitKind::Settler) {
                            self.give(id, Order::Build { b }, queue);
                        }
                    }
                }
            }
            Cmd::Wall { from, to, units } => {
                let mut first = true;
                for (x, y) in wall_tiles(from, to) {
                    let cost = BuildingKind::Palisade.def().cost;
                    if self.can_place(p, BuildingKind::Palisade, x, y).is_ok() && self.afford(p, cost) {
                        self.pay(p, cost);
                        let b = self.found(p, BuildingKind::Palisade, x, y, false);
                        for id in self.own_units(p, &units) {
                            if self.units.get(id).is_some_and(|u| u.kind == UnitKind::Settler) {
                                self.give(id, Order::Build { b }, !first);
                            }
                        }
                        first = false;
                    }
                }
            }
            Cmd::Train { building, kind } => {
                let cost = self.unit_cost(p, kind);
                let ok = self.can_train(p, kind).is_ok()
                    && self.bldgs.get(building).is_some_and(|b| b.owner == p && b.done && b.kind == kind.def().from && b.queue.len() < QUEUE_MAX);
                if ok && self.afford(p, cost) {
                    self.pay(p, cost);
                    let time = self.train_time(p, kind);
                    self.bldgs.get_mut(building).unwrap().queue.push_back(Job { what: Work::Train(kind), left: time, total: time, cost });
                }
            }
            Cmd::Research { building, tech } => {
                let d = tech.def();
                let ok = self.can_research(p, tech).is_ok()
                    && self.bldgs.get(building).is_some_and(|b| b.owner == p && b.done && b.kind == d.at && b.queue.len() < QUEUE_MAX);
                let cost = self.tech_cost(p, tech);
                if ok && self.afford(p, cost) {
                    self.pay(p, cost);
                    let time = self.tech_time(p, tech);
                    self.bldgs.get_mut(building).unwrap().queue.push_back(Job { what: Work::Tech(tech), left: time, total: time, cost });
                }
            }
            Cmd::Advance { building } => {
                if let Ok(era) = self.can_advance(p) {
                    let (cost, time) = era.advance();
                    let ok = self.bldgs.get(building).is_some_and(|b| b.owner == p && b.done && b.kind == BuildingKind::Palace && b.queue.len() < QUEUE_MAX);
                    if ok && self.afford(p, cost) {
                        self.pay(p, cost);
                        self.bldgs.get_mut(building).unwrap().queue.push_back(Job { what: Work::Era(era), left: time, total: time, cost });
                    }
                }
            }
            Cmd::Cancel { building, slot } => {
                let Some(b) = self.bldgs.get_mut(building).filter(|b| b.owner == p && slot < b.queue.len()) else { return };
                let job = b.queue.remove(slot).unwrap();
                self.refund(p, job.cost, 100);
            }
            Cmd::Rally { building, to } => {
                let node = if self.map.inside(to.tx(), to.ty()) { self.map.node_at[self.map.at(to.tx(), to.ty())] } else { return };
                if let Some(b) = self.bldgs.get_mut(building).filter(|b| b.owner == p) {
                    b.rally = Some((to, node));
                }
            }
            Cmd::Unrally { building } => {
                if let Some(b) = self.bldgs.get_mut(building).filter(|b| b.owner == p) {
                    b.rally = None;
                }
            }
            Cmd::Trade { sell, buy } => {
                let has = self.bldgs.iter().any(|b| b.owner == p && b.done && b.kind == BuildingKind::Exchange);
                if has && sell != buy && self.players[p as usize].stock[sell as usize] >= 100 {
                    let got = self.trade_rate(p, sell, buy);
                    let pl = &mut self.players[p as usize];
                    pl.stock[sell as usize] -= 100;
                    pl.stock[buy as usize] += got;
                    pl.glut[sell as usize] = (pl.glut[sell as usize] + 6).min(60);
                    pl.glut[buy as usize] = (pl.glut[buy as usize] - 6).max(-30);
                }
            }
            Cmd::DeleteUnit { unit } => {
                if self.units.get(unit).is_some_and(|u| u.owner == p && u.kind != UnitKind::King) {
                    self.units.get_mut(unit).unwrap().hp = 0;
                }
            }
            Cmd::DeleteBuilding { building } => {
                if let Some(b) = self.bldgs.get_mut(building).filter(|b| b.owner == p && b.kind != BuildingKind::Tent) {
                    let (done, kind) = (b.done, b.kind);
                    b.hp = 0;
                    if !done {
                        self.refund(p, self.building_cost(p, kind), 75);
                    }
                }
            }
            Cmd::Resign => self.defeat(p),
            Cmd::March { units, to, queue } => {
                let ids = self.own_units(p, &units);
                for (id, to, pace) in self.pace(self.formation(&ids, to)) {
                    self.give(id, Order::March { to, pace }, queue);
                }
            }
            Cmd::Patrol { units, to } => {
                let ids: Vec<Id> = self.own_units(p, &units).into_iter().filter(|i| self.soldier(*i)).collect();
                for (id, to) in self.formation(&ids, to) {
                    let from = self.units.get(id).unwrap().pos;
                    self.give(id, Order::Patrol { to, from }, false);
                }
            }
            Cmd::Hold { units } => {
                for id in self.own_units(p, &units).into_iter().filter(|i| self.soldier(*i)).collect::<Vec<_>>() {
                    self.give(id, Order::Hold, false);
                }
            }
            Cmd::Shelter { units, building, queue } => self.take_cover(p, &units, building, queue),
            Cmd::Alarm => self.sound_alarm(p),
            Cmd::AllClear { building } => self.come_out(p, building),
            Cmd::Regent => {
                let (i, level) = (p as usize, Difficulty::Steady);
                if i < self.cfg.seats.len() && self.ais[i].is_none() && self.story.is_none() {
                    self.cfg.seats[i].ai = Some(level);
                    self.ais[i] = Some(crate::ai::Ai::new(p, level));
                    self.events.push(Event::Regent { owner: p });
                }
            }
            Cmd::Gift { to, res, n } => self.send_gift(p, to, res, n),
            Cmd::Treaty { with } => self.swear(p, with),
            Cmd::Decline { from } => self.decline(p, from),
            Cmd::Renounce { with } => self.renounce(p, with),
            Cmd::Embargo { on } => self.shut(p, on),
        }
    }

    /// Share people out among ships with room, and bring each ship to the shore to meet them.
    fn fill(&mut self, p: u8, units: &[Id], ship: Id, queue: bool) {
        let Some(first) = self.units.get(ship).filter(|s| s.owner == p && s.kind.def().hold > 0) else { return };
        let spot = first.pos;
        let mut ships: Vec<(i32, Id, i32)> = self
            .units
            .iter()
            .filter(|s| s.owner == p && s.kind.def().hold > 0 && s.hp > 0)
            .filter(|s| s.id == ship || s.pos.dist(spot) < 10 * ONE && !matches!(s.order, Order::Land { .. }))
            .map(|s| (if s.id == ship { -1 } else { s.pos.dist(spot) }, s.id, s.room()))
            .collect();
        ships.sort();
        let mut who: Vec<(i32, Id, i32)> = self
            .own_units(p, units)
            .into_iter()
            .filter_map(|i| self.units.get(i))
            .filter(|u| !u.kind.sea())
            .map(|u| (u.pos.dist(spot), u.id, u.kind.def().pop))
            .collect();
        who.sort();
        for (_, s, room) in ships {
            let mut left = room;
            let mut group = Vec::new();
            who.retain(|(_, id, pop)| {
                let fits = *pop <= left;
                if fits {
                    left -= pop;
                    group.push(*id);
                }
                !fits
            });
            if group.is_empty() {
                continue;
            }
            for id in &group {
                self.give(*id, Order::Board { ship: s }, queue);
            }
            if let Some(at) = self.meeting(s, &group) {
                self.give(s, Order::Move { to: at }, false);
            }
        }
    }

    /// Where a ship should go to pick a group up; None when it is already well placed.
    fn meeting(&self, ship: Id, group: &[Id]) -> Option<V2> {
        let s = self.units.get(ship)?;
        let us: Vec<&Unit> = group.iter().filter_map(|i| self.units.get(*i)).collect();
        let c = self.region_of(us.first()?);
        let n = us.len() as i64;
        let mid = V2::new((us.iter().map(|u| u.pos.x as i64).sum::<i64>() / n) as i32, (us.iter().map(|u| u.pos.y as i64).sum::<i64>() / n) as i32);
        let by = Rect::sized(s.pos.tx(), s.pos.ty(), 1).grow(2).tiles().any(|(x, y)| self.map.comp_at(x, y) == c);
        if by {
            return None;
        }
        self.map.landing(self.region_of(s), c, mid).map(|((x, y), _)| V2::tile(x, y))
    }

    /// Where a loaded ship would anchor, and where its people would head, for a chosen place.
    pub fn landing_for(&self, ship: Id, to: V2) -> Option<(V2, V2)> {
        let s = self.units.get(ship).filter(|s| s.kind.def().hold > 0)?;
        let (x, y) = self.map.nearest_free(to.tx(), to.ty(), None, 12)?;
        let to = if (x, y) == (to.tx(), to.ty()) { to } else { V2::tile(x, y) };
        let ((ax, ay), _) = self.map.landing(self.region_of(s), self.map.comp_at(x, y), to)?;
        Some((V2::tile(ax, ay), to))
    }

    /// A stretch of shore for each of several ships, so that they lie side by side.
    fn berths(&self, p: u8, ids: &[Id], to: V2) -> Vec<(Id, V2, V2)> {
        let mut fleet: Vec<(i64, Id)> = self.own_units(p, ids).into_iter().map(|i| (self.units.get(i).unwrap().pos.dist2(to), i)).collect();
        fleet.sort();
        let mut taken: Vec<V2> = self
            .units
            .iter()
            .filter(|u| u.owner == p && u.kind.sea() && !ids.contains(&u.id))
            .filter_map(|u| match u.order {
                Order::Land { at, .. } => Some(at),
                Order::Idle => Some(u.pos),
                _ => None,
            })
            .collect();
        let mut out = Vec::new();
        for (_, id) in fleet {
            let Some((first, to)) = self.landing_for(id, to) else { continue };
            let (s, c) = (self.region_of(self.units.get(id).unwrap()), self.map.comp_at(to.tx(), to.ty()));
            // On a crowded shore they lie as they can.
            let far = (first.dist(to) / ONE + 16).min(self.map.n);
            let at = self.map.berth(s, c, to, &taken, far).map_or(first, |((x, y), _)| V2::tile(x, y));
            taken.push(at);
            out.push((id, at, to));
        }
        out
    }

    fn own_units(&self, p: u8, ids: &[Id]) -> Vec<Id> {
        ids.iter().copied().filter(|i| self.units.get(*i).is_some_and(|u| u.owner == p)).collect()
    }

    /// Replace or append to a unit's orders.
    pub fn give(&mut self, id: Id, o: Order, queue: bool) {
        let Some(u) = self.units.get_mut(id) else { return };
        if queue && u.order != Order::Idle {
            if u.pending.len() < 64 {
                u.pending.push_back(o);
            }
        } else {
            u.pending.clear();
            u.begin(o);
        }
    }

    /// Spread a group over a block of slots facing its direction of travel.
    fn formation(&self, ids: &[Id], to: V2) -> Vec<(Id, V2)> {
        let (sea, land): (Vec<Id>, Vec<Id>) = ids.iter().partition(|i| self.units.get(**i).is_some_and(|u| u.kind.sea()));
        if !sea.is_empty() && !land.is_empty() {
            let mut out = self.formation(&land, to);
            out.extend(self.formation(&sea, to));
            return out;
        }
        let sea = !sea.is_empty();
        let mut to = to;
        if sea && let Some(u) = self.units.get(ids[0]) {
            // Ships told to go ashore stop at the nearest water.
            if self.map.region(true, to.tx(), to.ty()) != self.region_of(u)
                && let Some((x, y)) = self.map.nearest(true, to.tx(), to.ty(), Some(self.region_of(u)), self.map.n)
            {
                to = V2::tile(x, y);
            }
        }
        if ids.len() <= 1 {
            return ids.iter().map(|i| (*i, to)).collect();
        }
        let us: Vec<&Unit> = ids.iter().filter_map(|i| self.units.get(*i)).collect();
        let n = us.len() as i64;
        let mid = V2::new(
            (us.iter().map(|u| u.pos.x as i64).sum::<i64>() / n) as i32,
            (us.iter().map(|u| u.pos.y as i64).sum::<i64>() / n) as i32,
        );
        let mut fwd = (to - mid).with_len(ONE);
        if fwd == V2::default() {
            fwd = V2::new(0, ONE);
        }
        let side = V2::new(-fwd.y, fwd.x);
        let proj = |v: V2, a: V2| (v.x as i64 * a.x as i64 + v.y as i64 * a.y as i64) / ONE as i64;
        // Melee in front, then ranged, then siege and settlers.
        let rank = |k: UnitKind| match k.def().class {
            Class::Rider if k.def().range < 4 * ONE => 0,
            Class::Infantry | Class::Spear => 1,
            Class::Archer | Class::Rider => 2,
            Class::Ship if k == UnitKind::BoardingShip => 0,
            Class::Ship if k == UnitKind::Galley => 1,
            _ => 3,
        };
        let mut order: Vec<usize> = (0..us.len()).collect();
        order.sort_by_key(|i| (rank(us[*i].kind), -proj(us[*i].pos - mid, fwd), us[*i].id));
        let cols = ((n as u64 * 2).isqrt() as usize).max(2);
        let gap = us.iter().map(|u| u.kind.def().radius).max().unwrap() * 2 + 220;
        let rows = us.len().div_ceil(cols);
        let comp = self.region_of(us[0]);
        let mut out = Vec::with_capacity(us.len());
        for (r, row) in order.chunks(cols).enumerate() {
            let mut row = row.to_vec();
            row.sort_by_key(|i| (proj(us[*i].pos - mid, side), us[*i].id));
            for (c, i) in row.iter().enumerate() {
                let sx = (c as i64 * 2 - (row.len() as i64 - 1)) * gap as i64 / 2;
                let sy = ((rows as i64 - 1) - r as i64 * 2) * gap as i64 / 2;
                let at = V2::new(
                    to.x + ((side.x as i64 * sx + fwd.x as i64 * sy) / ONE as i64) as i32,
                    to.y + ((side.y as i64 * sx + fwd.y as i64 * sy) / ONE as i64) as i32,
                );
                let ok = self.map.free(sea, at.tx(), at.ty(), us[*i].owner) && self.map.region(sea, at.tx(), at.ty()) == comp;
                out.push((us[*i].id, if ok { at } else { to }));
            }
        }
        out
    }

    fn soldier(&self, id: Id) -> bool {
        self.units.get(id).is_some_and(|u| u.kind.military() || u.kind.heals())
    }
    /// How fast each may go for all to get there together: the slowest at his best, those with
    /// further to walk as much quicker as they can.
    fn pace(&self, slots: Vec<(Id, V2)>) -> Vec<(Id, V2, u16)> {
        let of = |id: Id, to: V2| self.units.get(id).map(|u| (u.pos.dist(to) as i64, self.unit_speed(u.owner, u.kind).max(1) as i64)).unwrap_or((0, 1));
        let slow = slots.iter().map(|(i, t)| of(*i, *t).1).min().unwrap_or(1);
        let time = slots.iter().map(|(i, t)| of(*i, *t)).map(|(d, v)| d * 64 / v).max().unwrap_or(0).max(1);
        slots.into_iter().map(|(i, t)| {
            let (d, v) = of(i, t);
            (i, t, (d * 64 / time).clamp(slow, v) as u16)
        }).collect()
    }

    /// First order for a freshly trained unit.
    pub fn rally(&mut self, id: Id, rally: Option<(V2, u32)>) {
        let Some(kind) = self.units.get(id).map(|u| u.kind) else { return };
        let Some((to, node)) = rally else {
            // A caravan needs no telling where the metal is.
            if kind == UnitKind::Caravan && let Some(at) = self.units.get(id).map(|u| u.pos) {
                let far = |r: &Road| r.end(false).filter(|_| r.gives == Res::Metal).map(|e| e.dist(at));
                let road = (0..self.roads.len()).filter_map(|i| Some((far(&self.roads[i])?, i))).min();
                if let Some((_, i)) = road {
                    self.give(id, Order::Venture { road: i as u8 }, false);
                }
            }
            return;
        };
        let o = match self.map.nodes.get(node as usize) {
            Some(n) if kind.gathers(n.kind) && n.amount > 0 => Order::Gather { node, kind: n.kind, near: n.pos() },
            Some(n) if kind.gathers(n.kind) => Order::Gather { node, kind: n.kind, near: to },
            _ if kind.trades() && let Some(road) = self.road_at(to, kind.sea(), 4 * ONE) => Order::Venture { road },
            _ => Order::Move { to },
        };
        self.give(id, o, false);
    }

    pub fn nearest_node(&self, kind: NodeKind, near: V2, comp: u16, max_tiles: i32, skip: i32) -> Option<u32> {
        let (cx, cy) = (near.tx(), near.ty());
        let mut found: Vec<(i64, u32)> = Vec::new();
        for r in 0..=max_tiles {
            for (x, y) in ring(cx, cy, r) {
                if !self.map.inside(x, y) {
                    continue;
                }
                let i = self.map.node_at[self.map.at(x, y)];
                if i == crate::map::NONE {
                    continue;
                }
                let n = &self.map.nodes[i as usize];
                let same = n.kind == kind || (kind == NodeKind::Carcass && n.kind == NodeKind::Berry);
                if same && n.amount > 0 && self.map.borders(kind.sea(), n.rect(), comp) {
                    found.push((n.pos().dist2(near), i));
                }
            }
            if found.len() > skip as usize && r > 0 {
                break;
            }
        }
        found.sort();
        found.get((skip as usize).min(found.len().saturating_sub(1))).map(|f| f.1)
    }
}

/// Tiles at Chebyshev distance r.
pub fn ring(cx: i32, cy: i32, r: i32) -> impl Iterator<Item = (i32, i32)> {
    (0..if r == 0 { 1 } else { 4 }).flat_map(move |side| {
        let (x, y, dx, dy) = [(cx - r, cy - r, 1, 0), (cx + r, cy - r, 0, 1), (cx + r, cy + r, -1, 0), (cx - r, cy + r, 0, -1)][side];
        (0..(2 * r).max(1)).map(move |k| (x + k * dx, y + k * dy))
    })
}

pub(crate) fn goal_of(o: &Order) -> Option<Goal> {
    match o {
        Order::Move { to } | Order::AttackMove { to } | Order::March { to, .. } | Order::Patrol { to, .. } => Some(Goal::Point(*to)),
        Order::Land { at, .. } => Some(Goal::Point(*at)),
        _ => None,
    }
}
