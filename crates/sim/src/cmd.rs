//! Player commands: the only way anything outside the simulation changes it.

use crate::defs::*;
use crate::map::NodeKind;
use crate::math::*;
use crate::path::Goal;
use crate::pool::Id;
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
    pub fn apply(&mut self, p: u8, cmd: Cmd) {
        if p as usize >= self.players.len() || self.players[p as usize].defeated || self.winner.is_some() {
            return;
        }
        match cmd {
            Cmd::Move { units, to, attack, queue } => {
                let ids = self.own_units(p, &units);
                let slots = self.formation(&ids, to);
                for (id, at) in slots {
                    self.give(id, if attack { Order::AttackMove { to: at } } else { Order::Move { to: at } }, queue);
                }
            }
            Cmd::Attack { units, target, queue } => {
                if self.target_owner(target).is_none_or(|o| o == p) || !self.target_seen(p, target) {
                    return;
                }
                for id in self.own_units(p, &units) {
                    self.give(id, Order::Attack { target, home: None }, queue);
                }
            }
            Cmd::Gather { units, node, queue } => {
                let Some(n) = self.map.nodes.get(node as usize) else { return };
                let (kind, at) = (n.kind, n.pos());
                for id in self.own_units(p, &units) {
                    let o = if self.units.get(id).is_some_and(|u| u.kind == UnitKind::Settler) {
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
                    let o = if u.kind != UnitKind::Settler {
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
            Cmd::Place { kind, x, y, units, queue } => {
                if self.can_place(p, kind, x, y).is_ok() && self.afford(p, kind.def().cost) {
                    self.pay(p, kind.def().cost);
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
                    self.bldgs.get_mut(building).unwrap().queue.push_back(Job { what: Work::Train(kind), left: time, total: time });
                }
            }
            Cmd::Research { building, tech } => {
                let d = tech.def();
                let ok = self.can_research(p, tech).is_ok()
                    && self.bldgs.get(building).is_some_and(|b| b.owner == p && b.done && b.kind == d.at && b.queue.len() < QUEUE_MAX);
                if ok && self.afford(p, d.cost) {
                    self.pay(p, d.cost);
                    self.bldgs.get_mut(building).unwrap().queue.push_back(Job { what: Work::Tech(tech), left: d.time, total: d.time });
                }
            }
            Cmd::Advance { building } => {
                if let Ok(era) = self.can_advance(p) {
                    let (cost, time) = era.advance();
                    let ok = self.bldgs.get(building).is_some_and(|b| b.owner == p && b.done && b.kind == BuildingKind::Hearthhall && b.queue.len() < QUEUE_MAX);
                    if ok && self.afford(p, cost) {
                        self.pay(p, cost);
                        self.bldgs.get_mut(building).unwrap().queue.push_back(Job { what: Work::Era(era), left: time, total: time });
                    }
                }
            }
            Cmd::Cancel { building, slot } => {
                let Some(b) = self.bldgs.get_mut(building).filter(|b| b.owner == p && slot < b.queue.len()) else { return };
                let job = b.queue.remove(slot).unwrap();
                let cost = self.job_cost(p, job.what);
                self.refund(p, cost, 100);
            }
            Cmd::Rally { building, to } => {
                let node = if self.map.inside(to.tx(), to.ty()) { self.map.node_at[self.map.at(to.tx(), to.ty())] } else { return };
                if let Some(b) = self.bldgs.get_mut(building).filter(|b| b.owner == p) {
                    b.rally = Some((to, node));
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
                if self.units.get(unit).is_some_and(|u| u.owner == p) {
                    self.units.get_mut(unit).unwrap().hp = 0;
                }
            }
            Cmd::DeleteBuilding { building } => {
                if let Some(b) = self.bldgs.get_mut(building).filter(|b| b.owner == p) {
                    let (done, kind) = (b.done, b.kind);
                    b.hp = 0;
                    if !done {
                        self.refund(p, kind.def().cost, 75);
                    }
                }
            }
            Cmd::Resign => self.defeat(p),
        }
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
            Class::Rider if k.def().shot.is_none() => 0,
            Class::Infantry | Class::Spear => 1,
            Class::Archer | Class::Rider => 2,
            _ => 3,
        };
        let mut order: Vec<usize> = (0..us.len()).collect();
        order.sort_by_key(|i| (rank(us[*i].kind), -proj(us[*i].pos - mid, fwd), us[*i].id));
        let cols = ((n as u64 * 2).isqrt() as usize).max(2);
        let gap = us.iter().map(|u| u.kind.def().radius).max().unwrap() * 2 + 220;
        let rows = us.len().div_ceil(cols);
        let comp = self.map.comp_at(us[0].pos.tx(), us[0].pos.ty());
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
                let ok = self.map.passable(at.tx(), at.ty(), us[*i].owner) && self.map.comp_at(at.tx(), at.ty()) == comp;
                out.push((us[*i].id, if ok { at } else { to }));
            }
        }
        out
    }

    /// First order for a freshly trained unit.
    pub fn rally(&mut self, id: Id, rally: Option<(V2, u32)>) {
        let Some((to, node)) = rally else { return };
        let settler = self.units.get(id).is_some_and(|u| u.kind == UnitKind::Settler);
        let o = match self.map.nodes.get(node as usize) {
            Some(n) if settler && n.amount > 0 => Order::Gather { node, kind: n.kind, near: n.pos() },
            Some(n) if settler => Order::Gather { node, kind: n.kind, near: to },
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
                if same && n.amount > 0 && self.map.touches(n.rect(), comp) {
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
    let side = (2 * r).max(1);
    (0..if r == 0 { 1 } else { 8 * r }).map(move |i| {
        if r == 0 {
            return (cx, cy);
        }
        let (e, k) = (i / side, i % side);
        match e {
            0 => (cx - r + k, cy - r),
            1 => (cx + r, cy - r + k),
            2 => (cx + r - k, cy + r),
            _ => (cx - r, cy + r - k),
        }
    })
}

pub(crate) fn goal_of(o: &Order) -> Option<Goal> {
    match o {
        Order::Move { to } | Order::AttackMove { to } => Some(Goal::Point(*to)),
        _ => None,
    }
}
