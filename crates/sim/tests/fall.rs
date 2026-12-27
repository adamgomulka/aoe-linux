//! The collapse: when it comes, what it does, and how it ends.
use cc_sim::fall::{LENGTH, OMENS};
use cc_sim::units::Unit;
use cc_sim::*;

fn world(map: MapKind, civs: [Civ; 2], collapse: bool) -> World {
    World::new(Config { seed: 8, map, size: 96, reveal: false, collapse, seats: civs.map(|civ| Seat { civ, ai: None }).to_vec() })
}
/// Step until `sec` seconds after the first Great King.
fn until(w: &mut World, sec: u32) -> Vec<Event> {
    let mut seen = Vec::new();
    while w.tick < sec * TPS && w.winner.is_none() {
        w.step(&[]);
        seen.append(&mut w.events);
    }
    seen
}
fn woes(e: &[Event], owner: u8) -> Vec<Woe> {
    e.iter().filter_map(|e| match e { Event::Woe { woe, owner: o, .. } if *o == owner => Some(*woe), _ => None }).collect()
}
fn rich(w: &mut World) {
    for p in &mut w.players {
        p.era = Era::Great;
        p.stock = [50_000; 4];
    }
}
/// Household troops round the palace.
fn guard(w: &mut World, p: u8, n: i32) {
    let s = w.players[p as usize].start;
    for i in 0..n {
        let (x, y) = w.map.nearest_free(s.0 + i % 6 - 3, s.1 + 4 + i / 6, None, 20).unwrap();
        w.spawn(p, UnitKind::RoyalGuard, V2::tile(x, y));
    }
}
fn omens() -> u32 {
    OMENS / TPS
}
/// Raise houses near the start so that there is a town to lose.
fn town(w: &mut World, p: u8, k: BuildingKind, n: usize) {
    let s = w.players[p as usize].start;
    for _ in 0..n {
        let (x, y) = (3..30).flat_map(|r| cmd::ring(s.0, s.1, r)).find(|(x, y)| math::Rect::sized(*x, *y, k.def().size).grow(1).tiles().all(|(a, b)| w.map.inside(a, b) && w.map.buildable(a, b))).unwrap();
        w.found(p, k, x, y, true);
    }
}

#[test]
fn it_waits_for_a_great_king_and_can_be_left_out() {
    let mut w = world(MapKind::OpenSteppe, [Civ::Egypt, Civ::Hatti], true);
    until(&mut w, 60);
    assert!(w.fall.is_none(), "nothing stirs before the last era");
    w.tick = fall::LATEST - 5;
    let e = until(&mut w, fall::LATEST / TPS + 1);
    assert_eq!(woes(&e, 0), [Woe::Omens], "but it does not wait for ever");
    let mut w = world(MapKind::OpenSteppe, [Civ::Egypt, Civ::Hatti], false);
    rich(&mut w);
    until(&mut w, omens() + 200);
    assert!(w.fall.is_none() && w.sky() == Sky::default() && w.winner.is_none());
    assert!(w.units.iter().all(|u| u.owner != w.raiders()));
}

#[test]
fn troubles_come_in_turn_and_the_strongest_outlast_them() {
    let mut w = world(MapKind::OpenSteppe, [Civ::Canaan, Civ::Hatti], true);
    rich(&mut w);
    for p in 0..2 {
        town(&mut w, p, BuildingKind::Watchtower, 6);
        guard(&mut w, p, 24);
    }
    let e = until(&mut w, omens() - 5);
    assert_eq!(woes(&e, 0), [Woe::Omens]);
    assert_eq!((w.sky(), w.gather_rate(0, Res::Food, None)), (Sky::default(), 21), "a time of grace");
    until(&mut w, omens() + 5);
    assert!(w.sky().drought && !w.sky().famine);
    let (firm, frail) = (w.gather_rate(0, Res::Food, None), w.gather_rate(1, Res::Food, None));
    assert!(frail < firm && firm < 21, "fields fail, and worse in Hatti: {firm}, {frail}");
    assert_eq!(w.gather_rate(0, Res::Food, Some(NodeKind::Fish)), 26, "the sea still feeds people");
    let e = until(&mut w, omens() + 700);
    let all = [woes(&e, 0), woes(&e, 1)].concat();
    for k in [Woe::Famine, Woe::Raiders(1), Woe::TinCut, Woe::Raiders(2), Woe::Quake] {
        assert!(all.contains(&k), "{k:?} never came");
    }
    assert!(!all.contains(&Woe::Hunger), "nobody starves with full stores");
    assert!(w.winner.is_none());
    until(&mut w, omens() + LENGTH / TPS + 1);
    let best = (0..2).max_by_key(|p| (w.score(*p), std::cmp::Reverse(*p))).unwrap();
    assert_eq!((w.winner, w.how), (Some(best), Some(Triumph::Endured)));
}

#[test]
fn hunger_kills_and_breeds_revolt() {
    let mut w = world(MapKind::OpenSteppe, [Civ::Mycenae, Civ::Mycenae], true);
    rich(&mut w);
    w.players[0].stock[0] = 0;
    for p in 0..2 {
        town(&mut w, p, BuildingKind::Dwelling, 6);
        let s = w.players[p as usize].start;
        for i in 0..20 {
            let (x, y) = w.map.nearest_free(s.0 + i % 5 - 2, s.1 + 5 + i / 5, None, 12).unwrap();
            w.spawn(p, UnitKind::Levy, V2::tile(x, y));
        }
    }
    // Before the raiders land, only hunger can hurt anyone.
    let e = until(&mut w, omens() + 118);
    let count = |w: &World, p: u8| w.units.iter().filter(|u| u.owner == p).map(|u| u.hp).sum::<i32>();
    assert!(woes(&e, 0).contains(&Woe::Hunger) && !woes(&e, 1).contains(&Woe::Hunger));
    assert!(count(&w, 0) < count(&w, 1) * 95 / 100, "the hungry weaken: {} against {}", count(&w, 0), count(&w, 1));
    assert!(w.players[0].unrest >= 3 && w.players[1].unrest == 0, "and grow angry: {} and {}", w.players[0].unrest, w.players[1].unrest);
    // Fed again, one stays angry and the other calm.
    for p in 0..2 {
        guard(&mut w, p, 20);
        w.players[p as usize].stock[0] = 50_000;
    }
    until(&mut w, omens() + 345);
    (w.players[0].unrest, w.players[1].unrest) = (8, 0);
    let e = until(&mut w, omens() + 415);
    assert!(woes(&e, 0).contains(&Woe::Revolt), "the angry rise against their palace");
    assert!(!woes(&e, 1).contains(&Woe::Revolt), "the fed do not");
}

#[test]
fn granaries_stretch_the_food() {
    let mut w = world(MapKind::OpenSteppe, [Civ::Egypt, Civ::Egypt], true);
    for i in 0..60 {
        let s = w.players[0].start;
        let (x, y) = w.map.nearest_free(s.0 + i % 9, s.1 + 6 + i / 9, None, 20).unwrap();
        w.spawn(0, UnitKind::Levy, V2::tile(x, y));
    }
    w.step(&[]);
    let bare = w.ration(0);
    town(&mut w, 0, BuildingKind::Granary, 3);
    w.step(&[]);
    assert!(bare > 0 && w.ration(0) <= bare * 72 / 100, "{bare} then {}", w.ration(0));
}

#[test]
fn tin_comes_with_merchants_until_the_roads_are_cut() {
    let mut w = world(MapKind::OpenSteppe, [Civ::Assyria, Civ::Assyria], true);
    w.step(&[]);
    assert_eq!(w.unit_cost(0, UnitKind::Swordsman), [55, 0, 0, 30]);
    town(&mut w, 0, BuildingKind::Exchange, 1);
    w.step(&[]);
    assert_eq!(w.unit_cost(0, UnitKind::Swordsman), [55, 0, 0, 25], "merchants bring tin");
    assert_eq!(w.unit_cost(1, UnitKind::Swordsman), [55, 0, 0, 30]);
    let par = w.trade_rate(0, Res::Timber, Res::Food);
    rich(&mut w);
    // What was paid comes back, whatever has happened to the price since.
    let yard = {
        town(&mut w, 0, BuildingKind::MusterYard, 1);
        w.bldgs.iter().find(|b| b.kind == BuildingKind::MusterYard).unwrap().id
    };
    w.step(&[]);
    w.players[0].pop_cap = 0;
    let had = w.players[0].stock;
    w.step(&[(0, Cmd::Train { building: yard, kind: UnitKind::Swordsman })]);
    assert_eq!(w.players[0].stock[3], had[3] - 25);
    let now = w.tick;
    w.fall = Some(fall::Fall { at: now.saturating_sub(300 * TPS), first: None });
    if w.bldgs.get(yard).is_some_and(|b| !b.queue.is_empty()) {
        w.step(&[(0, Cmd::Cancel { building: yard, slot: 0 })]);
        assert_eq!(w.players[0].stock[3], had[3]);
    }
    w.fall = Some(fall::Fall { at: 0, first: None });
    w.tick = 300 * TPS;
    assert!(w.sky().tin_cut);
    assert_eq!(w.unit_cost(0, UnitKind::Swordsman), [55, 0, 0, 36], "then bronze is dear for all");
    assert!(w.trade_rate(0, Res::Timber, Res::Food) < par);
}

#[test]
fn earthquakes_crack_walls_and_footings_help() {
    let run = |tech: bool| {
        let mut w = world(MapKind::OpenSteppe, [Civ::Crete, Civ::Crete], true);
        town(&mut w, 0, BuildingKind::MusterYard, 4);
        if tech {
            w.players[0].techs |= 1 << Tech::StoneFootings as u32;
        }
        let full: i32 = w.bldgs.iter().filter(|b| b.owner == 0).map(|b| b.hp).sum();
        let other: i32 = w.bldgs.iter().filter(|b| b.owner == 1).map(|b| b.hp).sum();
        w.quake(0);
        assert_eq!(other, w.bldgs.iter().filter(|b| b.owner == 1).map(|b| b.hp).sum::<i32>(), "each town has its own earthquakes");
        full - w.bldgs.iter().filter(|b| b.owner == 0).map(|b| b.hp).sum::<i32>()
    };
    let (bare, firm) = (run(false), run(true));
    assert!(bare > 500 && firm * 2 < bare * 6 / 5 && firm > 0, "{bare} and {firm}");
}

#[test]
fn raiders_come_by_sea_or_overland_and_do_harm() {
    for (map, wave, ships, walkers) in [(MapKind::MiddleSea, 1, true, false), (MapKind::BrokenIsles, 1, true, false), (MapKind::OpenSteppe, 1, false, true), (MapKind::MiddleSea, 2, true, true)] {
        let mut w = world(map, [Civ::Egypt, Civ::Hatti], true);
        for i in 0..60 {
            let s = w.players[1].start;
            let (x, y) = w.map.nearest_free(s.0 + i % 9, s.1 + i / 9, None, 20).unwrap();
            w.spawn(1, UnitKind::Settler, V2::tile(x, y));
        }
        town(&mut w, 1, BuildingKind::Dwelling, 5);
        w.step(&[]);
        w.send_raiders(1, wave);
        let who = w.raiders();
        let near = |w: &World| w.units.iter().filter(|u| u.owner == who).map(|u| u.pos.dist(V2::tile(w.players[1].start.0, w.players[1].start.1)) / ONE).min();
        assert_eq!((w.units.iter().any(|u| u.owner == who && u.kind.sea()), w.units.iter().any(|u| u.owner == who && !u.kind.sea())), (ships, walkers), "{map:?} wave {wave}");
        assert!(near(&w).unwrap() > 14, "{map:?}: they appear {} tiles away", near(&w).unwrap());
        w.fall = Some(fall::Fall { at: u32::MAX, first: None });
        let whole: i32 = w.bldgs.iter().filter(|b| b.owner == 1).map(|b| b.hp).sum();
        for _ in 0..150 * TPS {
            w.step(&[]);
        }
        let left: i32 = w.bldgs.iter().filter(|b| b.owner == 1).map(|b| b.hp).sum();
        assert!(left < whole, "{map:?} wave {wave}: the town is unharmed");
        assert!(w.units.iter().filter(|u| u.owner == who).all(|u| u.cargo.is_empty()), "{map:?} wave {wave}: everyone got ashore");
        // The other people were not the target.
        assert!(!w.players[0].defeated);
    }
}

#[test]
fn assyria_and_babylonia_are_raided_overland() {
    for map in MapKind::ALL {
        for civ in Civ::ALL {
            let mut w = world(map, [civ, Civ::Egypt], true);
            w.step(&[]);
            for wave in 1..3 {
                w.send_raiders(0, wave);
            }
            let archers = w.units.iter().filter(|u| u.owner == w.raiders()).flat_map(|u| u.cargo.iter().chain([u])).any(|u| u.kind == UnitKind::Archer);
            let has = |k: UnitKind| w.units.iter().any(|u| u.owner == w.raiders() && (u.kind == k || u.cargo.iter().any(|c| c.kind == k)));
            let tribes = matches!(civ, Civ::Assyria | Civ::Babylon) && map != MapKind::BrokenIsles;
            assert_eq!(w.overland(0), tribes, "{map:?} {civ:?}");
            assert_eq!([UnitKind::LandRaider, UnitKind::SeaRaider, UnitKind::HornedRaider].map(has), [tribes, !tribes, !tribes], "{map:?} {civ:?}");
            assert_eq!(archers, tribes, "{map:?} {civ:?}: the Sea Peoples bring no bows");
            if tribes {
                assert!(!w.units.iter().any(|u| u.kind.sea()), "{map:?} {civ:?}: they came by ship");
                let n = w.map.n;
                let edge = |u: &Unit| [u.pos.tx(), u.pos.ty()].iter().map(|v| (*v).min(n - 1 - v)).min().unwrap();
                assert!(w.units.iter().filter(|u| u.kind == UnitKind::LandRaider).all(|u| edge(u) < 12), "{map:?} {civ:?}: they come in over the edge of the map");
            }
        }
    }
}

/// The hill peoples who came down on Assyria had chariots. The herders of the steppe did not.
#[test]
fn chariots_come_down_on_assyria_from_the_hills() {
    for (civ, wave, some) in [(Civ::Assyria, 1, true), (Civ::Assyria, 2, false), (Civ::Babylon, 1, false), (Civ::Egypt, 1, false)] {
        let mut w = world(MapKind::OpenSteppe, [civ, Civ::Hatti], true);
        for i in 0..60 {
            let s = w.players[0].start;
            let (x, y) = w.map.nearest_free(s.0 + i % 9, s.1 + i / 9, None, 30).unwrap();
            w.spawn(0, UnitKind::Settler, V2::tile(x, y));
        }
        w.step(&[]);
        w.send_raiders(0, wave);
        let n = |k: UnitKind| w.units.iter().filter(|u| u.owner == w.raiders() && u.kind == k).count();
        assert_eq!(n(UnitKind::Chariot) > 0, some, "{civ:?} wave {wave}");
        assert!(n(UnitKind::Chariot) * 3 < n(UnitKind::LandRaider) + n(UnitKind::HornedRaider), "most come on foot");
    }
}

/// Every ship at Medinet Habu carries one people: three crews in feathers, two in horns. On land all wear feathers.
#[test]
fn each_ship_of_raiders_has_a_crew_of_one_dress() {
    use UnitKind::{HornedRaider, HornedShip, RaiderShip, SeaRaider};
    let mut w = world(MapKind::MiddleSea, [Civ::Mycenae, Civ::Hatti], true);
    for i in 0..150 {
        let s = w.players[0].start;
        if let Some((x, y)) = w.map.nearest_free(s.0 + i % 9, s.1 + i / 9, None, 30) {
            w.spawn(0, UnitKind::Settler, V2::tile(x, y));
        }
    }
    w.step(&[]);
    for wave in 1..3 {
        let old: Vec<_> = w.units.iter().map(|u| u.id).collect();
        w.send_raiders(0, wave);
        let new: Vec<&Unit> = w.units.iter().filter(|u| !old.contains(&u.id)).collect();
        let (ships, walkers): (Vec<&Unit>, Vec<&Unit>) = new.into_iter().partition(|u| u.kind.sea());
        assert!(ships.len() > 1, "wave {wave}: {} ships", ships.len());
        for s in &ships {
            let crew = if s.kind == HornedShip { HornedRaider } else { SeaRaider };
            assert!(!s.cargo.is_empty() && s.cargo.iter().all(|u| u.kind == crew), "wave {wave}: a mixed crew");
        }
        let n = |k: UnitKind| ships.iter().filter(|s| s.kind == k).count();
        if wave == 1 {
            assert_eq!(n(RaiderShip), 0, "the Sherden lead the first wave");
        } else {
            assert!(n(HornedShip) > 0 && n(RaiderShip) >= n(HornedShip));
        }
        assert!(walkers.iter().all(|u| u.kind == SeaRaider) && walkers.is_empty() == (wave == 1));
    }
}

#[test]
fn a_crowded_town_is_still_found() {
    let mut w = world(MapKind::OpenSteppe, [Civ::Egypt, Civ::Hatti], true);
    // Houses wall to wall, so that the centre is cut off from the open land.
    let s = w.players[0].start;
    for r in 3..14 {
        for (x, y) in cmd::ring(s.0, s.1, r) {
            if math::Rect::sized(x, y, 2).tiles().all(|(a, b)| w.map.inside(a, b) && w.map.buildable(a, b)) {
                w.found(0, BuildingKind::Dwelling, x, y, true);
            }
        }
    }
    w.step(&[]);
    w.send_raiders(0, 1);
    assert!(w.units.iter().any(|u| u.owner == w.raiders()));
}

#[test]
fn a_match_in_the_middle_of_it_can_be_saved() {
    let mut w = World::new(Config {
        seed: 12, map: MapKind::MiddleSea, size: 96, reveal: false, collapse: true,
        seats: [Civ::Cyprus, Civ::Hatti].map(|civ| Seat { civ, ai: Some(Difficulty::Steady) }).to_vec(),
    });
    rich(&mut w);
    until(&mut w, omens() + 150);
    let mut b = World::load(&w.save()).unwrap();
    for _ in 0..60 * TPS {
        w.step(&[]);
        b.step(&[]);
    }
    assert_eq!(w.hash(), b.hash());
}

/// It rains now and then until the troubles begin, and never after.
#[test]
fn the_rains_fail_with_the_drought() {
    let mut w = world(MapKind::Riverlands, [Civ::Egypt, Civ::Hatti], true);
    let wet = |w: &mut World, from: u32, to: u32| {
        (from..to).filter(|t| {
            w.tick = t * TPS;
            let s = w.storm();
            assert!((0.0..0.5).contains(&s), "{s} is no shower");
            s > 0.0
        }).count() as u32
    };
    let some = wet(&mut w, 0, 6 * 3600);
    assert!((6 * 180..6 * 1100).contains(&some), "{some} seconds of rain in six hours");
    rich(&mut w);
    w.tick = 0;
    until(&mut w, 1);
    let at = w.fall.as_ref().expect("omens").at / TPS;
    assert_eq!(wet(&mut w, at + 15, at + 1200), 0);
}
