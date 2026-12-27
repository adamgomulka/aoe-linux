//! A small stretch of coast with one thing on it to look at, for the Archive.

use crate::defs::*;
use crate::fall::Fall;
use crate::map::{Map, MapKind, Plan, draw};
use crate::math::*;
use crate::units::Order;
use crate::world::*;
use crate::TPS;
use std::sync::OnceLock;

/// What stands on the stage.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Exhibit {
    /// One of a kind, or three if they are small.
    Unit(UnitKind),
    /// A building, with whoever comes out of it.
    Building(BuildingKind),
    /// The king of a people and some of his soldiers.
    People,
    /// Several of a kind, coming on together at the end of the age.
    Band(UnitKind),
    /// A building in the great drought.
    Dry(BuildingKind),
    /// Houses after an earthquake.
    Ruin,
}

const LAND: (i32, i32) = (54, 64);
const SEA: (i32, i32) = (82, 64);

/// The stage itself: a clearing between a wood and the sea, wide enough to hide where it ends.
fn ground() -> Map {
    static LAID: OnceLock<Map> = OnceLock::new();
    let lay = || {
        let wood = |x: f32, y: f32| {
            let d = ((x - 55.0).powi(2) + (y - 64.0).powi(2)).sqrt();
            if d < 11.0 || x > 66.0 { 0.0 } else { ((d - 11.0) / 12.0).min(0.7) }
        };
        let mut map = draw(MapKind::Riverlands, 128, 5, &Plan { wet: &|x, _| x - 71.0, fords: &[], hill: &|x, _| 3.0 * ((38.0 - x) / 38.0).max(0.0), wood: &wood, lush: &|x, _| 0.9 - x / 140.0 });
        map.starts = vec![LAND];
        map
    };
    LAID.get_or_init(lay).clone()
}

impl World {
    /// Set the stage for a people. Returns whose things are on it, and where to look.
    pub fn exhibit(what: Exhibit, civ: Civ) -> (World, u8, V2) {
        let map = ground();
        let seats = vec![Seat { civ, ai: None }];
        let mut w = World::bare(Config { seed: 5, map: map.kind, size: map.n, seats, reveal: true, collapse: false }, map);
        w.players[0].era = Era::Great;
        let mut whose = 0;
        let mut at = V2::tile(LAND.0, LAND.1);
        let front = |k: i32| V2::tile(LAND.0 + 2 + k, LAND.1 + 3 - k);
        match what {
            Exhibit::Unit(k) => {
                if !k.trained() && k != UnitKind::King {
                    whose = if k == UnitKind::Gazelle { GAIA } else { w.raiders() };
                }
                if k.sea() {
                    at = V2::tile(SEA.0, SEA.1);
                }
                w.rank(whose, k, at, if k.def().radius > 300 && k != UnitKind::Gazelle { 1 } else { 3 });
            }
            Exhibit::Band(k) => {
                if !k.trained() {
                    whose = w.raiders();
                }
                w.age(400);
                w.rank(whose, k, at, 6);
            }
            Exhibit::People => {
                w.rank(0, UnitKind::King, at, 1);
                let own = UnitKind::ALL.into_iter().find(|u| u.def().civ == Some(civ) && !u.sea());
                // One at either hand.
                for (k, side) in [(own.unwrap_or(UnitKind::Swordsman), ONE), (UnitKind::RoyalGuard, -ONE)] {
                    w.rank(0, k, V2::new(at.x + side * 6 / 5 + ONE / 2, at.y - side * 6 / 5 + ONE / 2), 1);
                }
            }
            Exhibit::Building(k @ (BuildingKind::Palisade | BuildingKind::Gate)) => {
                for i in -4..=4 {
                    let part = if i == 0 { k } else { BuildingKind::Palisade };
                    w.found(0, part, LAND.0 + i, LAND.1 - i.abs() / 4, true);
                }
                w.rank(0, UnitKind::Spearman, V2::tile(LAND.0 + 2, LAND.1 + 2), 1);
            }
            Exhibit::Building(BuildingKind::Harbour) => {
                w.map.refresh_comp();
                let spot = (0..26).flat_map(|r| crate::cmd::ring(70, 64, r)).find(|(x, y)| w.map.moorable(Rect::sized(*x, *y, 3)));
                if let Some((x, y)) = spot {
                    at = Rect::sized(x, y, 3).center();
                    w.found(0, BuildingKind::Harbour, x, y, true);
                }
                w.rank(0, UnitKind::FishingBoat, V2::new(at.x + 4 * ONE, at.y + 2 * ONE), 1);
            }
            Exhibit::Building(k) | Exhibit::Dry(k) => {
                let s = k.def().size;
                let b = w.found(0, k, LAND.0 - s / 2, LAND.1 - s / 2, true);
                at = Rect::sized(LAND.0 - s / 2, LAND.1 - s / 2, s).center();
                if matches!(what, Exhibit::Dry(_)) {
                    w.age(200);
                }
                if k == BuildingKind::Field {
                    let hand = w.rank(0, UnitKind::Settler, at, 1);
                    w.give(hand[0], Order::Farm { b }, false);
                } else {
                    let out: Vec<UnitKind> = k.trains().filter(|u| u.open_to(civ)).take(3).collect();
                    let out = if out.is_empty() { vec![UnitKind::Settler] } else { out };
                    for (i, u) in out.into_iter().enumerate() {
                        w.rank(0, u, front(2 * i as i32 - 1), 1);
                    }
                }
            }
            Exhibit::Ruin => {
                w.age(300);
                for (x, y, left) in [(-3, -3, 20), (1, -4, 45), (-4, 1, 60)] {
                    let b = w.found(0, BuildingKind::Dwelling, LAND.0 + x, LAND.1 + y, true);
                    let b = w.bldgs.get_mut(b).unwrap();
                    b.hp = b.max_hp * left / 100;
                }
                w.rank(0, UnitKind::Settler, V2::tile(LAND.0 + 1, LAND.1 + 1), 3);
            }
        }
        w.settle();
        (w, whose, at)
    }

    /// Let the last age of the world run for so many seconds.
    fn age(&mut self, sec: u32) {
        self.tick = sec * TPS;
        self.fall = Some(Fall { at: 1, first: None });
    }

    /// A wedge of soldiers, its point towards the south.
    fn rank(&mut self, owner: u8, kind: UnitKind, at: V2, n: usize) -> Vec<crate::pool::Id> {
        let gap = (kind.def().radius * 26 / 10).max(ONE);
        [(0, 0), (-1, 0), (0, -1), (-1, -1), (-2, 0), (0, -2)]
            .into_iter()
            .take(n)
            .map(|(x, y)| {
                let id = self.spawn(owner, kind, V2::new(at.x + x * gap, at.y + y * gap));
                self.units.get_mut(id).unwrap().face = V2::new(ONE, ONE);
                id
            })
            .collect()
    }
}
