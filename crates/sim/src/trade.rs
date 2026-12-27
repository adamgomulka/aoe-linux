//! Trade with lands beyond the map.
//!
//! Caravans and merchant ships leave by the end of a road, stay abroad for a while, and come
//! back with what that road is known for. The further the market from the road's end, the more
//! it brings. Whoever cuts a merchant down on the way home takes the goods.

use crate::TPS;
use crate::defs::*;
use crate::map::NodeKind;
use crate::math::*;
use crate::path::Goal;
use crate::pool::Id;
use crate::units::*;
use crate::world::*;
use serde::{Deserialize, Serialize};

/// How long a merchant stays out of sight.
pub const ABROAD: u32 = 25 * TPS;
/// This near to the end of the road, a merchant is as good as gone.
const GATE: i32 = ONE * 5 / 2;
/// Smallest water that counts as a way abroad, in tiles.
const WAY_OUT: u32 = 120;

/// A way out of the land. It gives one kind of goods, by land, by sea or by both.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Road {
    pub gives: Res,
    pub land: Option<(i32, i32)>,
    pub sea: Option<(i32, i32)>,
}
impl Road {
    pub fn name(&self) -> &'static str {
        ["Grain Road", "Cedar Road", "Clay Road", "Tin Road"][self.gives as usize]
    }
    pub fn desc(&self) -> &'static str {
        match self.gives {
            Res::Food => "Leads to lands with grain to spare. Merchants bring home food.",
            Res::Timber => "Leads to forests on far mountains. Merchants bring home timber.",
            Res::Clay => "Leads to far potters.",
            Res::Metal => "Leads to far mines. Merchants bring home copper and tin.",
        }
    }
    pub fn end(&self, sea: bool) -> Option<V2> {
        if sea { self.sea } else { self.land }.map(|(x, y)| V2::tile(x, y))
    }
}

impl World {
    /// One road over each edge of the land that can be reached, three or four in all.
    pub(crate) fn lay_roads(&mut self) {
        let m = &self.map;
        let mut size = std::collections::BTreeMap::new();
        for i in 0..m.n * m.n {
            *size.entry(m.comp_at(i % m.n, i / m.n)).or_insert(0) += 1;
        }
        // The mainland is where everyone can walk to everyone else.
        let home = m.starts.first().and_then(|s| m.nearest_free(s.0, s.1, None, 8)).map_or(0, |(x, y)| m.comp_at(x, y));
        let main = m.starts.iter().all(|s| m.nearest_free(s.0, s.1, None, 8).is_some_and(|(x, y)| m.comp_at(x, y) == home));
        let far = |x: i32, y: i32| m.starts.iter().map(|s| (s.0 - x).pow(2) + (s.1 - y).pow(2)).min().unwrap_or(0);
        let mut sides: Vec<[Option<(i32, i32)>; 2]> = (0..4)
            .map(|side| {
                // A strait may lead out anywhere; roads keep clear of the corners.
                let rim = |sea: bool, deep: i32| {
                    let skip = if sea { 3 } else { m.n / 5 };
                    (skip..m.n - skip).map(move |k| match side {
                        0 => (k, deep),
                        1 => (m.n - 1 - deep, k),
                        2 => (k, m.n - 1 - deep),
                        _ => (deep, k),
                    })
                };
                let best = |sea: bool| {
                    (1..4).find_map(|deep| {
                        rim(sea, deep)
                            .filter(|(x, y)| m.free(sea, *x, *y, 255) && if sea { m.sea_size_at(*x, *y) >= WAY_OUT } else { main && m.comp_at(*x, *y) == home })
                            .max_by_key(|(x, y)| (far(*x, *y), *x, *y))
                    })
                };
                [best(false), best(true)]
            })
            .filter(|s| s[0].is_some() || s[1].is_some())
            .collect();
        // Which way leads where differs from match to match. Ships are sure of finding metal.
        let turn = (self.cfg.seed % 4) as usize;
        let len = sides.len();
        if len > 0 {
            sides.rotate_left(turn % len);
        }
        sides.sort_by_key(|s| s[1].is_none());
        self.roads = sides.into_iter().zip([Res::Metal, Res::Food, Res::Timber, Res::Metal]).map(|(s, gives)| Road { gives, land: s[0], sea: s[1] }).collect();
        // A clearing at the end of each, so that it can be seen and reached.
        for (x, y) in self.roads.iter().filter_map(|r| r.land).collect::<Vec<_>>() {
            for (tx, ty) in Rect::sized(x, y, 1).grow(2).tiles() {
                let id = if self.map.inside(tx, ty) { self.map.node_at[self.map.at(tx, ty)] } else { continue };
                if self.map.nodes.get(id as usize).is_some_and(|n| n.kind == NodeKind::Tree) {
                    self.map.drop_node(id);
                }
            }
        }
        self.map.refresh_comp();
    }

    /// Percent of a full load that merchants find once the roads are cut.
    pub fn road_yield(&self, p: u8) -> i32 {
        if self.sky().tin_cut { 92 - 8 * self.players[p as usize].civ.fragility() } else { 100 }
    }
    /// What a merchant of this kind brings back by a road to a market at `home`.
    pub fn fetch(&self, p: u8, k: UnitKind, road: &Road, home: V2) -> i32 {
        let Some(end) = road.end(k.sea()) else { return 0 };
        // Goods from further off are worth more for each step of the way.
        let d = (end.dist(home) / ONE) as i64;
        // A king answers for the merchants of his brother, unless the two spend their favour on
        // keeping somebody else's out.
        let safe = match self.shut_out(p) {
            Some(_) => crate::court::SHUT_OUT as i64,
            None => 100,
        } + if self.brother(p).is_some() && self.shutting(p).is_none() { 15 } else { 0 };
        let worth = if road.gives == Res::Metal { 90 } else { 105 } * safe;
        ((800 + d * (60 + d)) * k.haul() as i64 * worth * self.road_yield(p) as i64 / 10_000_000_000) as i32
    }
    /// Where a merchant sells: the closest Merchants' Quarter, or Harbour for a ship.
    pub fn market(&self, p: u8, sea: bool, near: V2, c: u16) -> Option<(Id, Rect)> {
        let kind = if sea { BuildingKind::Harbour } else { BuildingKind::Exchange };
        let fits = |b: &&Building| b.owner == p && b.done && b.hp > 0 && b.kind == kind && (c == 0 || self.map.borders(sea, b.rect(), c));
        self.bldgs.iter().filter(fits).map(|b| (b.id, b.rect())).min_by_key(|(id, r)| (r.dist(near), *id))
    }
    /// Is there any road this kind of merchant could take?
    pub fn road_for(&self, k: UnitKind) -> bool {
        self.roads.iter().any(|r| r.end(k.sea()).is_some())
    }
    /// The road that ends about here.
    pub fn road_at(&self, at: V2, sea: bool, r: i32) -> Option<u8> {
        self.roads.iter().position(|q| q.end(sea).is_some_and(|e| e.dist(at) < r)).map(|i| i as u8)
    }

    pub(crate) fn venture(&mut self, u: &mut Unit, road: u8) {
        let sea = u.kind.sea();
        let Some(end) = self.roads.get(road as usize).and_then(|r| r.end(sea)).filter(|_| u.cargo.is_empty()) else { return u.done() };
        if u.carry > 0 {
            let Some((_, r)) = self.market(u.owner, sea, u.pos, self.region_of(u)) else { return u.done() };
            if r.dist(u.pos) <= REACH {
                let p = &mut self.players[u.owner as usize];
                p.stock[u.carry_res as usize] += u.carry;
                p.stats.gathered[u.carry_res as usize] += u.carry as u32;
                self.events.push(Event::Sold { owner: u.owner, at: u.pos, res: u.carry_res, n: u.carry });
                u.carry = 0;
                u.halt();
                if !u.pending.is_empty() {
                    u.done();
                }
            } else {
                if u.nav == Nav::There {
                    u.nav = Nav::Rest;
                }
                u.head(Goal::Touch(r));
            }
            return;
        }
        if end.dist(u.pos) <= GATE {
            u.halt();
            u.acc = 0;
            self.leaving.push(u.id);
            return;
        }
        if u.nav == Nav::There {
            // The way is barred. Try again for a while, then wait for orders.
            u.nav = Nav::Rest;
            u.acc += 1;
            if u.acc > 12 {
                u.acc = 0;
                return u.done();
            }
        }
        u.head(Goal::Point(end));
    }

    /// Merchants pass out of the land, and others come back into it.
    pub(crate) fn step_trade(&mut self) {
        for id in std::mem::take(&mut self.leaving) {
            if self.units.get(id).is_some_and(|u| u.hp > 0) {
                let u = self.units.take(id.idx()).unwrap();
                self.abroad.push((self.tick + ABROAD, u));
            }
        }
        let mut i = 0;
        while i < self.abroad.len() {
            if self.abroad[i].0 > self.tick {
                i += 1;
                continue;
            }
            let (_, mut u) = self.abroad.remove(i);
            let sea = u.kind.sea();
            let road = if let Order::Venture { road } = u.order { self.roads.get(road as usize).cloned() } else { None };
            let back = road.as_ref().and_then(|r| r.end(sea)).unwrap_or(u.pos);
            if let Some((x, y)) = self.map.nearest(sea, back.tx(), back.ty(), None, 4) {
                u.pos = V2::tile(x, y);
            }
            u.was = u.pos;
            // Crafts learned at home meanwhile have reached them too.
            let hp = self.unit_hp(u.owner, u.kind);
            u.hp += hp - u.max_hp;
            u.max_hp = hp;
            if let Some(r) = road {
                let home = self.market(u.owner, sea, u.pos, self.map.region(sea, u.pos.tx(), u.pos.ty())).map_or(u.pos, |m| m.1.center());
                u.carry = self.fetch(u.owner, u.kind, &r, home).max(1);
                u.carry_res = r.gives;
            }
            u.halt();
            self.units.put(u.id.idx(), u);
        }
    }
}
