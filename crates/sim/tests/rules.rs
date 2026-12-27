use cc_sim::units::{Order, Target};
use cc_sim::*;

fn cfg(seed: u64, ai: [Option<Difficulty>; 2]) -> Config {
    Config {
        seed, map: MapKind::OpenSteppe, size: 96, reveal: false,
        seats: vec![Seat { civ: Civ::Oshari, ai: ai[0] }, Seat { civ: Civ::Kethrun, ai: ai[1] }],
    }
}
fn quiet(seed: u64) -> World {
    World::new(cfg(seed, [None, None]))
}
fn run(w: &mut World, n: u32) {
    for _ in 0..n {
        w.step(&[]);
    }
}
fn mine(w: &World, k: UnitKind) -> Vec<Id> {
    w.units.iter().filter(|u| u.owner == 0 && u.kind == k).map(|u| u.id).collect()
}
fn hall(w: &World, p: u8) -> Id {
    w.bldgs.iter().find(|b| b.owner == p && b.kind == BuildingKind::Hearthhall).unwrap().id
}
fn near_node(w: &World, k: NodeKind) -> u32 {
    let s = w.players[0].start;
    let c = w.map.comp_at(s.0 + 3, s.1 + 3);
    w.nearest_node(k, V2::tile(s.0, s.1), c, 30, 0).unwrap()
}

#[test]
fn every_map_connects_and_supplies_every_start() {
    for kind in MapKind::ALL {
        for seed in 0..12 {
            for players in [2, 3, 6] {
                let m = map::generate(kind, 128, players, seed);
                let at = |i: usize| m.comp_at(m.starts[i].0, m.starts[i].1);
                for i in 0..players {
                    if kind == MapKind::BrokenIsles {
                        assert!(at(i) != 0 && (0..i).all(|j| at(j) != at(i)), "{kind:?} seed {seed}: start {i} shares an island");
                    } else {
                        assert!(at(i) != 0 && at(i) == at(0), "{kind:?} seed {seed}: start {i} cut off");
                    }
                    let (sx, sy) = m.starts[i];
                    for k in [NodeKind::Tree, NodeKind::Berry, NodeKind::ClayPit, NodeKind::Vein] {
                        let n = m.nodes.iter().filter(|n| n.kind == k && (n.x - sx).abs().max((n.y - sy).abs()) < 18).count();
                        assert!(n >= 3, "{kind:?} seed {seed}: start {i} has {n} {k:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn settlers_gather_and_deliver_each_resource() {
    for (k, r) in [(NodeKind::Berry, Res::Food), (NodeKind::Tree, Res::Timber), (NodeKind::ClayPit, Res::Clay), (NodeKind::Vein, Res::Metal)] {
        let mut w = quiet(3);
        let before = w.players[0].stock[r as usize];
        let node = near_node(&w, k);
        let units = mine(&w, UnitKind::Settler);
        w.step(&[(0, Cmd::Gather { units, node, queue: false })]);
        run(&mut w, 1600);
        let got = w.players[0].stock[r as usize] - before;
        assert!(got >= 50, "{k:?}: only {got}");
        assert_eq!(got as u32, w.players[0].stats.gathered[r as usize]);
    }
}

#[test]
fn hunting_turns_elk_into_food() {
    let mut w = quiet(3);
    let s = V2::tile(w.players[0].start.0, w.players[0].start.1);
    let elk = w.units.iter().filter(|u| u.owner == GAIA).min_by_key(|u| u.pos.dist(s)).unwrap().id;
    let at = w.units.get(elk).unwrap().pos;
    let units = mine(&w, UnitKind::Settler);
    w.step(&[(0, Cmd::Move { units: units.clone(), to: at, attack: false, queue: false })]);
    run(&mut w, 300);
    w.step(&[(0, Cmd::Attack { units, target: Target::Unit(elk), queue: false })]);
    run(&mut w, 2200);
    assert!(w.units.get(elk).is_none(), "elk survived");
    assert!(w.players[0].stats.gathered[0] > 60, "gathered {}", w.players[0].stats.gathered[0]);
}

#[test]
fn building_costs_takes_time_and_houses_people() {
    let mut w = quiet(5);
    let (sx, sy) = w.players[0].start;
    let spot = (0..400).map(|i| (sx - 10 + i % 20, sy - 10 + i / 20)).find(|(x, y)| w.can_place(0, BuildingKind::Dwelling, *x, *y).is_ok()).unwrap();
    let units = mine(&w, UnitKind::Settler);
    let (timber, cap) = (w.players[0].stock[1], w.players[0].pop_cap);
    w.step(&[(0, Cmd::Place { kind: BuildingKind::Dwelling, x: spot.0, y: spot.1, units, queue: false })]);
    assert_eq!(w.players[0].stock[1], timber - 35);
    assert_eq!(w.players[0].pop_cap, cap, "an unbuilt house shelters nobody");
    run(&mut w, 500);
    let b = w.bldgs.iter().find(|b| b.kind == BuildingKind::Dwelling).unwrap();
    assert!(b.done && b.hp == b.max_hp, "done {} hp {}/{}", b.done, b.hp, b.max_hp);
    assert_eq!(w.players[0].pop_cap, cap + 6);
}

#[test]
fn training_is_paid_refunded_and_capped_by_housing() {
    let mut w = quiet(5);
    let h = hall(&w, 0);
    let t = Cmd::Train { building: h, kind: UnitKind::Settler };
    w.step(&[(0, t.clone()), (0, t.clone())]);
    assert_eq!(w.players[0].stock[0], 120);
    w.step(&[(0, Cmd::Cancel { building: h, slot: 1 })]);
    assert_eq!(w.players[0].stock[0], 170);
    run(&mut w, 400);
    // The hall houses six and all six places are taken, so the settler waits.
    assert_eq!((w.players[0].pop, w.players[0].pop_cap), (6, 6));
    assert_eq!(mine(&w, UnitKind::Settler).len(), 5);
    let scout = mine(&w, UnitKind::Outrunner)[0];
    w.step(&[(0, Cmd::DeleteUnit { unit: scout })]);
    run(&mut w, 3);
    assert_eq!(mine(&w, UnitKind::Settler).len(), 6);
}

#[test]
fn illegal_commands_change_nothing() {
    let mut w = quiet(8);
    let foe = w.units.iter().find(|u| u.owner == 1).unwrap().id;
    let (h0, h1) = (hall(&w, 0), hall(&w, 1));
    let (stock, order) = (w.players[0].stock, w.units.get(foe).unwrap().order);
    let (sx, sy) = w.players[0].start;
    let far = w.players[1].start;
    w.step(&[
        (0, Cmd::Move { units: vec![foe], to: V2::tile(5, 5), attack: false, queue: false }),
        (0, Cmd::Train { building: h1, kind: UnitKind::Settler }),
        (0, Cmd::Train { building: h0, kind: UnitKind::Lancer }),
        (0, Cmd::Place { kind: BuildingKind::Dwelling, x: sx - 1, y: sy - 1, units: vec![], queue: false }),
        (0, Cmd::Place { kind: BuildingKind::Dwelling, x: far.0 + 6, y: far.1 + 6, units: vec![], queue: false }),
        (0, Cmd::Place { kind: BuildingKind::Dwelling, x: -4, y: 9999, units: vec![], queue: false }),
        (0, Cmd::Place { kind: BuildingKind::Smithy, x: sx + 5, y: sy, units: vec![], queue: false }),
        (0, Cmd::Advance { building: h0 }),
        (0, Cmd::Cancel { building: h0, slot: 7 }),
        (0, Cmd::Rally { building: h0, to: V2::new(-90000, 9_000_000) }),
        (0, Cmd::Gather { units: mine(&w, UnitKind::Settler), node: 999_999, queue: false }),
        (0, Cmd::Attack { units: mine(&w, UnitKind::Settler), target: Target::Unit(foe), queue: false }),
        (0, Cmd::Trade { sell: Res::Food, buy: Res::Metal }),
        (9, Cmd::Resign),
    ]);
    assert_eq!(w.players[0].stock, stock);
    assert_eq!(w.units.get(foe).unwrap().order, order);
    assert_eq!(w.bldgs.len(), 2);
    assert!(mine(&w, UnitKind::Settler).iter().all(|s| w.units.get(*s).unwrap().order == Order::Idle));
}

/// Pit two groups against each other in the open and report survivors.
fn duel(a: (UnitKind, usize), b: (UnitKind, usize)) -> (usize, usize) {
    let mut w = quiet(11);
    let keep: Vec<Id> = w.units.iter().map(|u| u.id).collect();
    for k in keep {
        w.units.get_mut(k).unwrap().hp = 0;
    }
    let c = w.map.n / 2;
    let (x, y) = w.map.nearest_free(c, c, None, 20).unwrap();
    for (p, (k, n), dx) in [(0u8, a, -4), (1u8, b, 4)] {
        for i in 0..n as i32 {
            let (tx, ty) = w.map.nearest_free(x + dx, y - n as i32 / 2 + i, None, 6).unwrap();
            w.spawn(p, k, V2::tile(tx, ty));
        }
    }
    w.step(&[]);
    for p in 0..2u8 {
        let units = w.units.iter().filter(|u| u.owner == p).map(|u| u.id).collect();
        w.step(&[(p, Cmd::Move { units, to: V2::tile(x, y), attack: true, queue: false })]);
    }
    for _ in 0..3000 {
        w.step(&[]);
        let n = |p| w.units.iter().filter(|u| u.owner == p).count();
        if n(0) == 0 || n(1) == 0 {
            break;
        }
    }
    (w.units.iter().filter(|u| u.owner == 0).count(), w.units.iter().filter(|u| u.owner == 1).count())
}

#[test]
fn counters_work() {
    use UnitKind::*;
    for (win, lose) in [(Spearman, Lancer), (Bladesman, Spearman), (Slinger, Archer), (Lancer, Archer), (CrownGuard, Bladesman), (Archer, Cudgeler)] {
        let (a, b) = duel((win, 8), (lose, 8));
        assert!(a > 0 && b == 0, "8 {win:?} v 8 {lose:?}: {a} v {b}");
    }
}

#[test]
fn siege_breaks_what_blades_cannot() {
    let ticks = |k: UnitKind| {
        let mut w = quiet(11);
        let h = hall(&w, 1);
        let r = w.bldgs.get(h).unwrap().rect();
        w.bldgs.get_mut(h).unwrap().seen = 0xff;
        let ids: Vec<Id> = (0..3).map(|i| {
            let (x, y) = w.map.nearest_free(r.x1 + 3, r.y0 + i, None, 8).unwrap();
            w.spawn(0, k, V2::tile(x, y))
        }).collect();
        w.step(&[(0, Cmd::Attack { units: ids, target: Target::Building(h), queue: false })]);
        for t in 0..12000 {
            w.step(&[]);
            if w.bldgs.get(h).is_none() {
                return t;
            }
        }
        12000
    };
    let (ram, club) = (ticks(UnitKind::Ram), ticks(UnitKind::Cudgeler));
    assert!(ram < 1200 && ram * 3 < club, "ram {ram}, club {club}");
}

#[test]
fn groups_arrive_without_getting_stuck_on_walls() {
    let mut w = quiet(21);
    let (sx, sy) = w.players[0].start;
    let ids: Vec<Id> = (0..40).map(|i| {
        let (x, y) = w.map.nearest_free(sx + 5 + i % 6, sy + 5 + i / 6, None, 10).unwrap();
        w.spawn(0, UnitKind::Spearman, V2::tile(x, y))
    }).collect();
    w.step(&[]);
    // A long wall with one gap between them and the goal.
    let c = w.map.n / 2;
    for y in 4..w.map.n - 4 {
        if (y - c).abs() > 1 && w.map.buildable(c, y) {
            w.found(1, BuildingKind::Palisade, c, y, true);
        }
    }
    let to = V2::tile(w.map.n - sx, w.map.n - sy);
    w.step(&[(0, Cmd::Move { units: ids.clone(), to, attack: false, queue: false })]);
    run(&mut w, 2200);
    let there = ids.iter().filter(|i| w.units.get(**i).is_some_and(|u| u.pos.dist(to) < 9 * ONE)).count();
    assert!(there >= 38, "{there}/40 arrived");
    assert!(w.units.iter().all(|u| w.map.passable(u.pos.tx(), u.pos.ty(), u.owner)), "someone is inside a wall");
}

#[test]
fn gates_open_only_for_their_owner() {
    let mut w = quiet(2);
    let (sx, sy) = w.players[0].start;
    let (x, y) = (sx + 6, sy + 6);
    let g = w.map.nearest_free(x, y, None, 5).unwrap();
    w.found(0, BuildingKind::Gate, g.0, g.1, true);
    assert!(w.map.passable(g.0, g.1, 0) && !w.map.passable(g.0, g.1, 1));
}

#[test]
fn enemies_stay_hidden_until_seen() {
    let w = quiet(4);
    let foe = w.bldgs.iter().find(|b| b.owner == 1).unwrap();
    assert!(!w.seen_building(0, foe) && !w.building_visible(0, foe));
    assert!(w.visible(0, V2::tile(w.players[0].start.0, w.players[0].start.1 + 4)));
}

#[test]
fn monument_wins_the_game() {
    let mut w = quiet(6);
    let (x, y) = (0..900).map(|i| (4 + i % 30, 4 + i / 30)).find(|(x, y)| {
        cc_sim::math::Rect::sized(*x, *y, 4).tiles().all(|(a, b)| w.map.buildable(a, b))
    }).unwrap();
    let m = w.found(0, BuildingKind::Monument, x, y, false);
    let b = w.bldgs.get_mut(m).unwrap();
    b.work = b.kind.def().build as i32 * 1000;
    let near = w.map.nearest_free(x - 1, y, None, 5).unwrap();
    let s = w.spawn(0, UnitKind::Settler, V2::tile(near.0, near.1));
    w.step(&[(0, Cmd::Work { units: vec![s], building: m, queue: false })]);
    run(&mut w, 200);
    assert_eq!(w.monument.map(|m| m.0), Some(0));
    run(&mut w, 8 * 60 * TPS);
    assert_eq!(w.winner, Some(0));
}

#[test]
fn same_seed_same_world_any_thread_count() {
    let play = |threads: usize| {
        rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap().install(|| {
            let mut w = World::new(cfg(77, [Some(Difficulty::Fierce), Some(Difficulty::Steady)]));
            let mut marks = vec![];
            for i in 0..9000 {
                w.step(&[]);
                if i % 1500 == 0 {
                    marks.push(w.hash());
                }
            }
            marks.push(w.hash());
            marks
        })
    };
    let (a, b) = std::thread::scope(|s| {
        let (a, b) = (s.spawn(|| play(1)), s.spawn(|| play(8)));
        (a.join().unwrap(), b.join().unwrap())
    });
    assert_eq!(a, b);
}

#[test]
fn a_loaded_save_continues_identically() {
    let mut a = World::new(cfg(31, [Some(Difficulty::Steady), Some(Difficulty::Fierce)]));
    run(&mut a, 4000);
    let mut b = World::load(&a.save()).unwrap();
    assert_eq!(a.hash(), b.hash());
    run(&mut a, 2500);
    run(&mut b, 2500);
    assert_eq!(a.hash(), b.hash());
    assert!(World::load(b"junk").is_err());
    let s = a.save();
    assert!(World::load(&s[..s.len() / 2]).is_err());
}
