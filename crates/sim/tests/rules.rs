use cc_sim::units::{Order, Target};
use cc_sim::*;

fn cfg(seed: u64, ai: [Option<Difficulty>; 2]) -> Config {
    Config {
        seed, map: MapKind::OpenSteppe, size: 96, reveal: false, collapse: false,
        seats: vec![Seat { civ: Civ::Egypt, ai: ai[0] }, Seat { civ: Civ::Assyria, ai: ai[1] }],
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
    w.bldgs.iter().find(|b| b.owner == p && b.kind == BuildingKind::Palace).unwrap().id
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
    let herd = w.units.iter().filter(|u| u.owner == GAIA).min_by_key(|u| u.pos.dist(s)).unwrap().id;
    let at = w.units.get(herd).unwrap().pos;
    let units = mine(&w, UnitKind::Settler);
    w.step(&[(0, Cmd::Move { units: units.clone(), to: at, attack: false, queue: false })]);
    run(&mut w, 300);
    w.step(&[(0, Cmd::Attack { units, target: Target::Unit(herd), queue: false })]);
    run(&mut w, 2200);
    assert!(w.units.get(herd).is_none(), "herd survived");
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
        (0, Cmd::Train { building: h0, kind: UnitKind::Chariot }),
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

#[test]
fn a_rally_point_can_be_cleared_by_its_owner() {
    let mut w = quiet(7);
    let (h, start) = (hall(&w, 0), w.players[0].start);
    let to = V2::tile(start.0 + 12, start.1);
    let mut old = mine(&w, UnitKind::Settler);
    w.players[0].stock = [900; 4];
    w.found(0, BuildingKind::Palace, start.0 - 6, start.1 - 6, true);
    let mut train = |w: &mut World, before: Cmd| {
        w.step(&[(0, before), (1, Cmd::Unrally { building: h }), (0, Cmd::Train { building: h, kind: UnitKind::Settler })]);
        let had = w.players[0].stats.trained;
        while w.players[0].stats.trained == had {
            w.step(&[]);
        }
        let new = mine(w, UnitKind::Settler).into_iter().find(|i| !old.contains(i)).unwrap();
        old.push(new);
        w.units.get(new).unwrap().order
    };
    // The rival's order to clear it is not heard.
    assert!(matches!(train(&mut w, Cmd::Rally { building: h, to }), Order::Move { .. }));
    assert_eq!(train(&mut w, Cmd::Unrally { building: h }), Order::Idle);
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
    for (win, lose) in [(Spearman, Chariot), (Swordsman, Spearman), (Slinger, Archer), (Chariot, Archer), (RoyalGuard, Swordsman), (Archer, Levy), (Spearman, Maryannu), (HeavyChariot, Archer), (HeavyChariot, Chariot),
        (Spearman, ChariotWarrior), (ChariotWarrior, Archer), (GreatShield, Archer), (GreatShield, Chariot), (Swordsman, GreatShield)] {
        let (a, b) = duel((win, 8), (lose, 8));
        assert!(a > 0 && b == 0, "8 {win:?} v 8 {lose:?}: {a} v {b}");
    }
    // Spears stop the dearest chariot too, coin for coin.
    let price = |k: UnitKind| k.def().cost.iter().sum::<i32>() as usize;
    let n = 8 * price(HeavyChariot) / price(Spearman);
    let (a, b) = duel((Spearman, n), (HeavyChariot, 8));
    assert!(a > 0 && b == 0, "{n} Spearman v 8 HeavyChariot: {a} v {b}");
}

#[test]
fn siege_breaks_what_blades_cannot() {
    // Ticks until the Palace falls or the limit, and what is left of it.
    let siege = |k: UnitKind, limit: u32| {
        let mut w = quiet(11);
        let h = hall(&w, 1);
        let r = w.bldgs.get(h).unwrap().rect();
        w.bldgs.get_mut(h).unwrap().seen = 0xff;
        let ids: Vec<Id> = (0..3).map(|i| {
            let (x, y) = w.map.nearest_free(r.x1 + 3, r.y0 + i, None, 8).unwrap();
            w.spawn(0, k, V2::tile(x, y))
        }).collect();
        w.step(&[(0, Cmd::Attack { units: ids, target: Target::Building(h), queue: false })]);
        for t in 0..limit {
            w.step(&[]);
            if w.bldgs.get(h).is_none() {
                return (t, 0);
            }
        }
        (limit, w.bldgs.get(h).unwrap().hp)
    };
    let (ram, club) = (siege(UnitKind::Ram, 12000).0, siege(UnitKind::Levy, 12000).0);
    assert!(ram < 1200 && ram * 3 < club, "ram {ram}, club {club}");
    let full = BuildingKind::Palace.def().hp;
    let (car, sword) = (full - siege(UnitKind::ChariotWarrior, 300).1, full - siege(UnitKind::Swordsman, 300).1);
    assert!(car * 4 < sword, "chariots are no use against walls: sword {sword}, chariot {car}");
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

#[test]
fn each_people_has_its_strengths() {
    use {BuildingKind::*, NodeKind::*, UnitKind::*};
    let seat = |civ| {
        let mut c = cfg(3, [None, None]);
        c.seats[0].civ = civ;
        World::new(c)
    };
    let w = Civ::ALL.map(seat);
    let at = |c: Civ| &w[c as usize];
    let plain = at(Civ::Assyria);
    assert_eq!(at(Civ::Hatti).unit_cost(0, Chariot), Chariot.def().cost.map(|v| v * 75 / 100));
    // Bowmen on wheels gain from bows. Warriors who step down to fight gain from bronze.
    let mut taught = seat(Civ::Mycenae);
    taught.players[0].techs = 1 << Tech::ReedArrows as u32;
    assert_eq!([Chariot, HeavyChariot, ChariotWarrior].map(|k| (taught.unit_attack(0, k) - k.def().atk, taught.unit_range(0, k) - k.def().range)), [(1, ONE / 2), (1, ONE / 2), (0, 0)]);
    taught.players[0].techs = 1 << Tech::ForgedBlades as u32;
    assert_eq!([Chariot, HeavyChariot, ChariotWarrior].map(|k| taught.unit_attack(0, k) - k.def().atk), [0, 0, 1]);
    assert!(at(Civ::Mycenae).unit_cost(0, Galley)[1] < plain.unit_cost(0, Galley)[1]);
    assert_eq!(at(Civ::Crete).building_cost(0, Harbour)[1] * 2, plain.building_cost(0, Harbour)[1]);
    assert!(at(Civ::Crete).unit_speed(0, Merchantman) > plain.unit_speed(0, Merchantman));
    assert!(at(Civ::Crete).gather_rate(0, Res::Food, Some(Fish)) > at(Civ::Egypt).gather_rate(0, Res::Food, Some(Fish)));
    assert!(at(Civ::Cyprus).gather_rate(0, Res::Metal, Some(Vein)) > plain.gather_rate(0, Res::Metal, Some(Vein)));
    assert!(at(Civ::Canaan).gather_rate(0, Res::Timber, Some(Tree)) > plain.gather_rate(0, Res::Timber, Some(Tree)));
    assert!(at(Civ::Cyprus).trade_rate(0, Res::Food, Res::Clay) > plain.trade_rate(0, Res::Food, Res::Clay));
    assert!(at(Civ::Cyprus).trade_rate(0, Res::Food, Res::Clay) < 100, "no profit from trading in circles");
    assert!(at(Civ::Babylon).tech_time(0, Tech::Irrigation) < plain.tech_time(0, Tech::Irrigation));
    assert!(at(Civ::Babylon).field_food(0) > plain.field_food(0));
    // Every own unit belongs to one people and no other can train it.
    for k in UnitKind::ALL.into_iter().filter(|k| k.def().civ.is_some()) {
        for c in Civ::ALL {
            assert_eq!(at(c).can_train(0, k) == Err(No::People), k.def().civ != Some(c), "{k:?} {c:?}");
        }
    }
    // Everyone has chariots, but around the Aegean they only carry warriors to the fight.
    for c in Civ::ALL {
        let has = |k: UnitKind| at(c).can_train(0, k) != Err(No::People);
        assert_eq!([Chariot, ChariotWarrior].map(has), if matches!(c, Civ::Mycenae | Civ::Crete) { [false, true] } else { [true, false] }, "{c:?}");
        assert!([Gazelle, SeaRaider, RaiderShip, HornedRaider, HornedShip, LandRaider].into_iter().all(|k| !has(k)), "{c:?}");
    }
    assert_eq!(GreatShield.def().cost[Res::Metal as usize], 0, "Crete has no copper of its own");
}

#[test]
fn physicians_mend_the_wounded_and_never_fight() {
    let mut c = cfg(3, [None, None]);
    c.map = MapKind::OpenSteppe;
    let mut w = World::new(c);
    let n = w.map.n / 2;
    let (x, y) = w.map.nearest_free(n, n, None, 20).unwrap();
    let put = |w: &mut World, p: u8, k: UnitKind, dx: i32| {
        let (x, y) = w.map.nearest_free(x + dx, y, None, 6).unwrap();
        w.spawn(p, k, V2::tile(x, y))
    };
    let hp = |w: &World, i: Id| w.units.get(i).map_or(0, |u| u.hp);
    let who = put(&mut w, 0, UnitKind::Physician, 0);
    let hurt: Vec<Id> = [3, 5].map(|d| put(&mut w, 0, UnitKind::Swordsman, d)).to_vec();
    let ram = put(&mut w, 0, UnitKind::Ram, -3);
    let full = hp(&w, hurt[0]);
    for i in hurt.iter().chain([&ram]) {
        w.units.get_mut(*i).unwrap().hp = 10;
    }
    let home = w.units.get(who).unwrap().pos;
    run(&mut w, 60 * TPS);
    assert_eq!([hp(&w, hurt[0]), hp(&w, hurt[1]), hp(&w, ram)], [full, full, 10], "he sees to people, one after the other, and leaves timber alone");
    let u = w.units.get(who).unwrap();
    assert!(u.idle() && u.pos.dist(home) < 3 * ONE, "and goes back to his place");
    // Sent along with an army he stops for whoever falls behind, then follows.
    let to = V2::tile(x + 14, y);
    w.units.get_mut(hurt[0]).unwrap().hp = 40;
    w.step(&[(0, Cmd::Move { units: vec![who], to, attack: true, queue: false })]);
    run(&mut w, 40 * TPS);
    assert_eq!(hp(&w, hurt[0]), full);
    assert!(w.units.get(who).unwrap().pos.dist(to) < 2 * ONE);
    // Told to attack, he only walks there; an enemy beside him comes to no harm.
    let foe = put(&mut w, 1, UnitKind::Settler, 16);
    run(&mut w, 1);
    w.step(&[(0, Cmd::Attack { units: vec![who], target: Target::Unit(foe), queue: false })]);
    run(&mut w, 10 * TPS);
    assert_eq!(hp(&w, foe), UnitKind::Settler.def().hp);
    // Asked for by name.
    w.units.get_mut(hurt[1]).unwrap().hp = 20;
    w.step(&[(0, Cmd::Tend { units: vec![who], who: hurt[1], queue: false })]);
    assert!(matches!(w.units.get(who).unwrap().order, units::Order::Tend { .. }));
    run(&mut w, 60 * TPS);
    assert_eq!(hp(&w, hurt[1]), full);
}

#[test]
fn assyrians_carry_off_plunder() {
    for (civ, gain) in [(Civ::Assyria, true), (Civ::Egypt, false)] {
        let mut c = cfg(3, [None, None]);
        c.seats[0].civ = civ;
        c.reveal = true;
        let mut w = World::new(c);
        let s = w.players[0].start;
        let (x, y) = (5..20).flat_map(|r| cmd::ring(s.0, s.1, r)).find(|(x, y)| w.map.fits(BuildingKind::Storehouse, math::Rect::sized(*x, *y, 2))).unwrap();
        let b = w.found(1, BuildingKind::Storehouse, x, y, true);
        w.bldgs.get_mut(b).unwrap().hp = 5;
        let ram = w.spawn(0, UnitKind::Ram, V2::tile(x - 2, y));
        run(&mut w, 6);
        let before = w.players[0].stock;
        w.step(&[(0, Cmd::Attack { units: vec![ram], target: units::Target::Building(b), queue: false })]);
        run(&mut w, 300);
        assert!(w.bldgs.get(b).is_none());
        assert_eq!(w.players[0].stock[1] > before[1], gain, "{civ:?}");
    }
}

/// Too many settlers at one tree: those pushed aside find another instead of giving up, and wait
/// their turn when there is none.
#[test]
fn a_crowd_at_one_tree_keeps_working() {
    for groves in [1, 6] {
        let mut w = World::new(Config { seed: 5, map: MapKind::OpenSteppe, size: 96, reveal: true, collapse: false, seats: vec![Seat { civ: Civ::Egypt, ai: None }; 2] });
        let s = w.players[0].start;
        for n in (0..w.map.nodes.len() as u32).filter(|n| w.map.nodes[*n as usize].amount > 0).collect::<Vec<_>>() {
            w.map.drop_node(n);
        }
        w.map.patch(NodeKind::Tree, s.0 + 8, s.1, groves);
        let node = w.map.nodes.iter().position(|n| n.amount > 0).unwrap() as u32;
        let mut folk: Vec<Id> = w.units.iter().filter(|u| u.owner == 0 && u.kind == UnitKind::Settler).map(|u| u.id).collect();
        while folk.len() < 14 {
            let k = folk.len() as i32;
            folk.push(w.spawn(0, UnitKind::Settler, V2::tile(s.0 + 4 + k % 3, s.1 - 3 + k / 3)));
        }
        w.step(&[(0, Cmd::Gather { units: folk.clone(), node, queue: false })]);
        for t in 0..60 * TPS {
            w.step(&[]);
            if w.map.nodes.iter().all(|n| n.amount <= 0) {
                break;
            }
            let idle = folk.iter().filter(|i| w.units.get(**i).is_some_and(|u| u.idle())).count();
            assert_eq!(idle, 0, "{idle} gave up after {t} steps at {groves} trees");
        }
    }
}

/// Soldiers told to advance leave a house alone when its defenders come. Those sent at that very
/// house keep to it.
#[test]
fn soldiers_face_soldiers_before_houses() {
    for sent in [false, true] {
        let mut w = quiet(4);
        let s = w.players[1].start;
        let (x, y) = (9..24).flat_map(|r| cmd::ring(s.0, s.1, r)).find(|(x, y)| w.can_place(0, BuildingKind::Dwelling, *x, *y) != Err(No::Blocked)).unwrap();
        w.map.clear(cc_sim::math::Rect::sized(x, y, 2).grow(8));
        let house = w.found(1, BuildingKind::Dwelling, x, y, true);
        let men: Vec<Id> = (0..6).map(|i| w.spawn(0, UnitKind::Swordsman, V2::tile(x - 3 + i, y + 5))).collect();
        run(&mut w, 10);
        w.step(&[(0, if sent { Cmd::Attack { units: men.clone(), target: Target::Building(house), queue: false } } else { Cmd::March { units: men.clone(), to: V2::tile(x, y), queue: false } })]);
        run(&mut w, 6 * TPS);
        assert!(w.bldgs.get(house).unwrap().hp < 450, "they reached the house");
        let foes: Vec<Id> = (0..3).map(|i| w.spawn(1, UnitKind::Levy, V2::tile(x - 1 + i, y - 4))).collect();
        for f in &foes {
            w.units.get_mut(*f).unwrap().order = Order::Hold;
        }
        run(&mut w, 2 * TPS);
        let turned = men.iter().filter(|m| matches!(w.units.get(**m).unwrap().order, Order::Attack { target: Target::Unit(_), .. })).count();
        assert_eq!(turned, if sent { 0 } else { men.len() }, "sent at the house: {sent}");
    }
}
