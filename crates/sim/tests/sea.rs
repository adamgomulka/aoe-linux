//! Ships, harbours, ferrying and exploring.
use cc_sim::map::SEA_MIN;
use cc_sim::math::Rect;
use cc_sim::units::{Order, Target};
use cc_sim::*;

fn cfg(map: MapKind, seed: u64, reveal: bool, ai: Option<Difficulty>) -> Config {
    Config { seed, map, size: 96, reveal, collapse: false, seats: vec![Seat { civ: Civ::Mycenae, ai }, Seat { civ: Civ::Assyria, ai }] }
}
fn quiet(map: MapKind, seed: u64) -> World {
    World::new(cfg(map, seed, true, None))
}
fn run(w: &mut World, n: u32) {
    for _ in 0..n {
        w.step(&[]);
    }
}
fn haven(w: &World, p: u8) -> (i32, i32) {
    let s = w.players[p as usize].start;
    let home = w.map.nearest_free(s.0, s.1, None, 8).map(|(x, y)| w.map.comp_at(x, y)).unwrap();
    (4..40)
        .flat_map(|r| cmd::ring(s.0, s.1, r))
        .find(|(x, y)| w.can_place(p, BuildingKind::Harbour, *x, *y).is_ok() && w.map.touches(Rect::sized(*x, *y, 3), home))
        .expect("a shore to build on")
}
/// A finished harbour and one ship just outside it.
fn port(w: &mut World, p: u8, k: UnitKind) -> (Id, Id) {
    let (x, y) = haven(w, p);
    let h = w.found(p, BuildingKind::Harbour, x, y, true);
    w.step(&[]);
    (h, launch(w, p, k, V2::tile(x + 1, y + 1)))
}
fn launch(w: &mut World, p: u8, k: UnitKind, near: V2) -> Id {
    let (x, y) = (0..60).flat_map(|r| cmd::ring(near.tx(), near.ty(), r)).find(|(x, y)| w.map.free(true, *x, *y, p) && w.map.sea_size_at(*x, *y) >= SEA_MIN).unwrap();
    w.spawn(p, k, V2::tile(x, y))
}
fn mine(w: &World, k: UnitKind) -> Vec<Id> {
    w.units.iter().filter(|u| u.owner == 0 && u.kind == k).map(|u| u.id).collect()
}

#[test]
fn sea_lands_give_every_start_a_harbour_on_shared_water() {
    for kind in [MapKind::MiddleSea, MapKind::BrokenIsles] {
        for seed in 0..60 {
            for (players, size) in [(2, 96), (3, 128), (6, 128), (6, 176)] {
                let m = map::generate(kind, size, players, seed);
                // The widest water touches every start's own land.
                let main = (1..m.sea_size.len()).max_by_key(|i| m.sea_size[*i]).unwrap() as u16;
                for (i, s) in m.starts.iter().enumerate() {
                    let spot = (4..36).flat_map(|r| cmd::ring(s.0, s.1, r)).map(|(x, y)| Rect::sized(x, y, 3)).find(|r| {
                        m.moorable(*r) && m.touches(*r, m.comp_at(s.0, s.1)) && r.grow(1).tiles().any(|(x, y)| m.region(true, x, y) == main)
                    });
                    spot.unwrap_or_else(|| panic!("{kind:?} seed {seed} size {size}: start {i} of {players} has no shore"));
                    let fish = m.nodes.iter().filter(|n| n.kind == NodeKind::Fish && n.pos().dist(V2::tile(s.0, s.1)) < 36 * ONE).count();
                    assert!(fish >= 3, "{kind:?} seed {seed} size {size}: start {i} of {players} has {fish} fish");
                }
                let ponds = m.sea_size.iter().filter(|s| **s >= SEA_MIN).count();
                assert_eq!(ponds, 1, "{kind:?} seed {seed} size {size}: one water worth a harbour, sizes {:?}", m.sea_size);
            }
        }
    }
}

#[test]
fn harbours_need_a_shore() {
    let mut w = quiet(MapKind::MiddleSea, 4);
    let s = w.players[0].start;
    assert_eq!(w.can_place(0, BuildingKind::Harbour, s.0 + 3, s.1 + 3), Err(No::Inland));
    // Open water is no better.
    let open = (0..w.map.n * w.map.n).map(|i| (i % w.map.n, i / w.map.n)).find(|(x, y)| {
        Rect::sized(*x, *y, 3).grow(3).tiles().all(|(a, b)| w.map.inside(a, b) && w.map.free(true, a, b, 0) && w.map.node_at[w.map.at(a, b)] == map::NONE)
    }).unwrap();
    assert_eq!(w.can_place(0, BuildingKind::Harbour, open.0, open.1), Err(No::Inland));
    let (x, y) = haven(&w, 0);
    let units = mine(&w, UnitKind::Settler);
    w.step(&[(0, Cmd::Place { kind: BuildingKind::Harbour, x, y, units, queue: false })]);
    run(&mut w, 900);
    let h = w.bldgs.iter().find(|b| b.kind == BuildingKind::Harbour).expect("placed");
    assert!(h.done, "settlers on foot can finish it, progress {}", h.progress());
    let id = h.id;
    w.step(&[(0, Cmd::Train { building: id, kind: UnitKind::FishingBoat }), (0, Cmd::Train { building: id, kind: UnitKind::Galley })]);
    assert_eq!(w.bldgs.get(id).unwrap().queue.len(), 1, "warships wait for the Clay Era");
}

#[test]
fn netters_fish_and_land_their_catch() {
    let mut w = quiet(MapKind::MiddleSea, 4);
    let (h, boat) = port(&mut w, 0, UnitKind::FishingBoat);
    let u = w.units.get(boat).unwrap();
    let node = w.nearest_node(NodeKind::Fish, u.pos, w.region_of(u), 60, 0).expect("fish");
    let settler = mine(&w, UnitKind::Settler)[0];
    let food = w.players[0].stats.gathered[0];
    w.step(&[(0, Cmd::Gather { units: vec![boat, settler], node, queue: false })]);
    assert!(matches!(w.units.get(settler).unwrap().order, Order::Move { .. }), "settlers cannot fish");
    run(&mut w, 3000);
    let got = w.players[0].stats.gathered[0] - food;
    assert!(got >= 40 && got.is_multiple_of(20), "landed {got}");
    // Drag Nets fill a bigger boat faster.
    w.players[0].techs |= 1 << Tech::DragNets as u32;
    assert_eq!(w.carry_cap(0, UnitKind::FishingBoat), 30);
    // The trees are none of its business, and a rally on fish puts new boats to work.
    let tree = w.map.nodes.iter().position(|n| n.kind == NodeKind::Tree && n.amount > 0).unwrap() as u32;
    w.step(&[(0, Cmd::Gather { units: vec![boat], node: tree, queue: false })]);
    assert!(matches!(w.units.get(boat).unwrap().order, Order::Move { .. }));
    let at = w.map.nodes[node as usize].pos();
    w.players[0].stock = [900; 4];
    w.found(0, BuildingKind::Palace, w.players[0].start.0 + 4, w.players[0].start.1 + 4, true);
    w.step(&[(0, Cmd::Rally { building: h, to: at }), (0, Cmd::Train { building: h, kind: UnitKind::FishingBoat })]);
    run(&mut w, 450);
    assert!(mine(&w, UnitKind::FishingBoat).iter().any(|i| *i != boat && matches!(w.units.get(*i).unwrap().order, Order::Gather { kind: NodeKind::Fish, .. })));
}

#[test]
fn hulls_keep_to_water_and_feet_to_ground() {
    let mut w = quiet(MapKind::MiddleSea, 9);
    let (_, lead) = port(&mut w, 0, UnitKind::Galley);
    let at = w.units.get(lead).unwrap().pos;
    let mut all = vec![lead];
    for k in [UnitKind::FishingBoat, UnitKind::Merchantman, UnitKind::BoardingShip, UnitKind::Galley, UnitKind::BoardingShip] {
        all.push(launch(&mut w, 0, k, at));
    }
    all.extend(mine(&w, UnitKind::Settler));
    let mut dice = Rng(5);
    for _ in 0..25 {
        let to = V2::new(dice.range(0, w.map.n * ONE - 1), dice.range(0, w.map.n * ONE - 1));
        w.step(&[(0, Cmd::Move { units: all.clone(), to, attack: false, queue: false })]);
        for _ in 0..120 {
            w.step(&[]);
            for u in w.units.iter().filter(|u| u.owner == 0) {
                assert!(w.map.free(u.kind.sea(), u.pos.tx(), u.pos.ty(), 0), "{:?} strayed to {:?}", u.kind, u.pos);
            }
        }
    }
    // Ordered inland, ships gather at the nearest water instead of giving up.
    let s = w.players[0].start;
    let ships: Vec<Id> = all.iter().copied().filter(|i| w.units.get(*i).unwrap().kind.sea()).collect();
    w.step(&[(0, Cmd::Move { units: ships.clone(), to: V2::tile(s.0, s.1), attack: false, queue: false })]);
    run(&mut w, 1600);
    for i in ships {
        let u = w.units.get(i).unwrap();
        assert!(u.idle() && u.pos.dist(V2::tile(s.0, s.1)) < 34 * ONE, "{:?} {:?} {} tiles off", u.kind, u.order, u.pos.dist(V2::tile(s.0, s.1)) / ONE);
    }
}

#[test]
fn ferries_carry_an_army_to_another_island() {
    let mut w = quiet(MapKind::BrokenIsles, 3);
    w.players[1].era = Era::Late;
    let (_, ferry) = port(&mut w, 0, UnitKind::Merchantman);
    let at = w.units.get(ferry).unwrap().pos;
    let second = launch(&mut w, 0, UnitKind::Merchantman, at);
    let s = w.players[0].start;
    let mut troops: Vec<Id> = (0..14).map(|i| {
        let (x, y) = w.map.nearest_free(s.0 + 4 + i % 4, s.1 + 4 + i / 4, None, 8).unwrap();
        w.spawn(0, UnitKind::Spearman, V2::tile(x, y))
    }).collect();
    let (x, y) = w.map.nearest_free(s.0 - 4, s.1, None, 8).unwrap();
    troops.push(w.spawn(0, UnitKind::Ram, V2::tile(x, y)));
    run(&mut w, 1);
    let pop = w.players[0].pop;
    w.step(&[(0, Cmd::Board { units: troops.clone(), ship: ferry, queue: false })]);
    run(&mut w, 1900);
    let load = |w: &World| (w.units.get(ferry).unwrap().aboard(), w.units.get(second).unwrap().aboard());
    let (a, b) = load(&w);
    assert_eq!(a + b, 17, "a ram takes three places: {a} and {b}");
    assert!(a <= 10 && b <= 10);
    assert!(troops.iter().all(|t| w.units.get(*t).is_none() && w.units.held(*t)), "aboard, out of reach, but not forgotten");
    assert_eq!(w.players[0].pop, pop, "passengers still eat");

    // A save made at sea keeps them.
    let mut twin = World::load(&w.save()).unwrap();
    assert_eq!(twin.hash(), w.hash());

    let there = V2::tile(w.players[1].start.0, w.players[1].start.1 + 5);
    let go = [(0, Cmd::Land { units: vec![ferry, second], to: there, queue: false })];
    w.step(&go);
    twin.step(&go);
    run(&mut w, 1500);
    run(&mut twin, 1500);
    assert_eq!(twin.hash(), w.hash(), "the voyage goes the same way after loading");
    assert_eq!(load(&w), (0, 0));
    let isle = w.map.nearest_free(there.tx(), there.ty(), None, 6).map(|(x, y)| w.map.comp_at(x, y)).unwrap();
    let ashore = troops.iter().filter(|t| w.units.get(**t).is_some_and(|u| w.region_of(u) == isle)).count();
    let lost = w.players[0].stats.losses as usize;
    assert_eq!(ashore + lost, troops.len(), "everyone went ashore under the same names");
    assert!(ashore > 8, "{ashore} ashore");
}

#[test]
fn ships_of_one_fleet_lie_side_by_side() {
    let mut w = quiet(MapKind::MiddleSea, 4);
    let (_, first) = port(&mut w, 0, UnitKind::Merchantman);
    let at = w.units.get(first).unwrap().pos;
    let mut fleet = vec![first];
    fleet.extend((0..5).map(|_| launch(&mut w, 0, UnitKind::Merchantman, at)));
    for s in &fleet {
        let man = w.spawn(0, UnitKind::Levy, at);
        let man = w.units.take(man.idx()).unwrap();
        w.units.get_mut(*s).unwrap().cargo.push(man);
    }
    let there = V2::tile(w.players[1].start.0, w.players[1].start.1 + 5);
    w.step(&[(0, Cmd::Land { units: fleet.clone(), to: there, queue: false })]);
    let berths: Vec<V2> = fleet.iter().map(|s| match w.units.get(*s).unwrap().order {
        Order::Land { at, .. } => at,
        ref o => panic!("{o:?}"),
    }).collect();
    for (i, a) in berths.iter().enumerate() {
        assert!(berths[..i].iter().all(|b| a.dist(*b) >= 2 * ONE), "two ships in one berth: {berths:?}");
    }
    run(&mut w, 1500);
    assert!(fleet.iter().filter_map(|s| w.units.get(*s)).all(|s| s.cargo.is_empty()), "everyone is ashore");
}

#[test]
fn a_sunk_ferry_takes_everyone_down() {
    let mut w = quiet(MapKind::MiddleSea, 4);
    let (_, ferry) = port(&mut w, 0, UnitKind::Merchantman);
    let crew = mine(&w, UnitKind::Settler);
    w.step(&[(0, Cmd::Board { units: crew.clone(), ship: ferry, queue: false })]);
    run(&mut w, 1400);
    assert_eq!(w.units.get(ferry).unwrap().cargo.len(), crew.len());
    w.step(&[(0, Cmd::DeleteUnit { unit: ferry })]);
    run(&mut w, 2);
    assert!(crew.iter().all(|c| !w.units.held(*c) && w.units.get(*c).is_none()));
    assert_eq!(w.players[0].stats.losses as usize, crew.len() + 1);
    assert_eq!(w.players[0].pop, 1, "only the Outrunner is left");
    // Freed places are reused safely.
    let s = w.players[0].start;
    let fresh: Vec<Id> = (0..6).map(|i| w.spawn(0, UnitKind::Settler, V2::tile(s.0 + 4 + i % 3, s.1 + 4 + i / 3))).collect();
    assert!(fresh.iter().all(|f| !crew.contains(f)));
}

/// Pit ships against each other in open water and report survivors.
fn clash(a: (UnitKind, usize), b: (UnitKind, usize)) -> (usize, usize) {
    let mut w = quiet(MapKind::BrokenIsles, 3);
    let c = w.map.n / 2;
    let mid = (0..40).flat_map(|r| cmd::ring(c, c, r)).find(|(x, y)| Rect::sized(*x, *y, 1).grow(6).tiles().all(|(a, b)| w.map.free(true, a, b, 0))).unwrap();
    for (p, (k, n), dx) in [(0u8, a, -5), (1u8, b, 5)] {
        for i in 0..n as i32 {
            w.spawn(p, k, V2::tile(mid.0 + dx + i / 4 * dx.signum(), mid.1 + (i % 4 - 2) * 2));
        }
    }
    w.step(&[]);
    let ships = |w: &World, p: u8| w.units.iter().filter(|u| u.owner == p && u.kind.sea()).map(|u| u.id).collect::<Vec<_>>();
    for p in 0..2u8 {
        let units = ships(&w, p);
        w.step(&[(p, Cmd::Move { units, to: V2::tile(mid.0, mid.1), attack: true, queue: false })]);
    }
    for _ in 0..4000 {
        w.step(&[]);
        if ships(&w, 0).is_empty() || ships(&w, 1).is_empty() {
            break;
        }
    }
    (ships(&w, 0).len(), ships(&w, 1).len())
}

#[test]
fn ship_counters_work() {
    use UnitKind::*;
    for (win, lose) in [((BoardingShip, 4), (Galley, 5)), ((BoardingShip, 3), (Merchantman, 5)), ((Galley, 1), (FishingBoat, 4))] {
        let (a, b) = clash(win, lose);
        assert!(a > 0 && b == 0, "{win:?} v {lose:?}: {a} v {b}");
    }
}

#[test]
fn arrows_reach_inland_but_boarders_do_not() {
    let siege = |k: UnitKind| {
        let mut w = quiet(MapKind::MiddleSea, 4);
        let (_, ship) = port(&mut w, 0, k);
        // A lone house a few tiles back from the enemy's shore.
        let s = w.players[1].start;
        let c = w.map.nearest_free(s.0, s.1, None, 8).map(|(x, y)| w.map.comp_at(x, y)).unwrap();
        let (_, land) = w.map.landing(w.region_of(w.units.get(ship).unwrap()), c, V2::tile(s.0, s.1)).unwrap();
        let (x, y) = (3..12).flat_map(|r| cmd::ring(land.0, land.1, r)).find(|(x, y)| {
            let r = Rect::sized(*x, *y, 2);
            w.map.fits(BuildingKind::Dwelling, r) && !r.grow(3).tiles().any(|(a, b)| w.map.inside(a, b) && w.map.wet(a, b)) && r.grow(7).tiles().any(|(a, b)| w.map.free(true, a, b, 0))
        }).unwrap();
        let house = w.found(1, BuildingKind::Dwelling, x, y, true);
        run(&mut w, 6);
        w.step(&[(0, Cmd::Attack { units: vec![ship], target: Target::Building(house), queue: false })]);
        run(&mut w, 3600);
        let whole = BuildingKind::Dwelling.def().hp;
        (w.bldgs.get(house).map_or(whole, |b| whole - b.hp), w.units.get(ship).map(|u| u.order))
    };
    let (hurt, _) = siege(UnitKind::Galley);
    assert!(hurt > 0 && hurt < 300, "arrows reach over the beach but level nothing: {hurt}");
    let (hurt, order) = siege(UnitKind::BoardingShip);
    assert_eq!(hurt, 0);
    assert_eq!(order, Some(Order::Idle), "gives up on what it cannot touch");
}

#[test]
fn a_harbour_mends_ships_beside_it() {
    let mut w = quiet(MapKind::MiddleSea, 4);
    let (_, ship) = port(&mut w, 0, UnitKind::Galley);
    w.units.get_mut(ship).unwrap().hp = 40;
    run(&mut w, 600);
    let u = w.units.get(ship).unwrap();
    assert_eq!(u.hp, u.max_hp);
}

#[test]
fn an_outrunner_explores_everything_it_can_reach_and_stops() {
    for (map, seed) in [(MapKind::OpenSteppe, 5), (MapKind::Riverlands, 6), (MapKind::DeepWood, 7), (MapKind::MiddleSea, 8)] {
        let mut w = World::new(cfg(map, seed, false, None));
        let scout = mine(&w, UnitKind::Outrunner);
        w.step(&[(0, Cmd::Explore { units: scout.clone() })]);
        let mut ended = None;
        for t in 0..20 * 60 * TPS {
            w.step(&[]);
            if w.events.iter().any(|e| matches!(e, Event::Explored { owner: 0, .. })) {
                ended = Some(t);
                break;
            }
        }
        let u = w.units.get(scout[0]).unwrap_or_else(|| panic!("{map:?}: the scout died"));
        let n = w.map.n;
        let (mut seen, mut all) = (0, 0);
        let c = w.region_of(u);
        // Ground close to the rival's hall stays unseen: its arrows bite.
        let foe = V2::tile(w.players[1].start.0, w.players[1].start.1);
        for (x, y) in Rect::sized(0, 0, n).tiles().filter(|(x, y)| w.map.comp_at(*x, *y) == c && V2::tile(*x, *y).dist(foe) > 12 * ONE) {
            all += 1;
            seen += w.explored(0, x, y) as i32;
        }
        assert!(ended.is_some(), "{map:?}: still exploring, {seen}/{all}");
        assert!(seen * 100 >= all * 98, "{map:?}: saw {seen} of {all}");
        assert_eq!(u.hp, u.max_hp, "{map:?}: kept out of arrow range");
        println!("{map:?}: done in {} min", ended.unwrap() / 60 / TPS);
    }
}

#[test]
fn exploring_yields_to_other_orders_and_only_scouts_do_it() {
    let mut w = World::new(cfg(MapKind::OpenSteppe, 5, false, None));
    let (scout, settlers) = (mine(&w, UnitKind::Outrunner), mine(&w, UnitKind::Settler));
    let mut units = scout.clone();
    units.extend(&settlers);
    w.step(&[(0, Cmd::Explore { units })]);
    assert!(settlers.iter().all(|s| w.units.get(*s).unwrap().idle()));
    run(&mut w, 100);
    assert_eq!(w.units.get(scout[0]).unwrap().order, Order::Explore);
    assert!(w.units.get(scout[0]).unwrap().pos.dist(V2::tile(w.players[0].start.0, w.players[0].start.1)) > 5 * ONE, "it sets off by itself");
    w.step(&[(0, Cmd::Stop { units: scout.clone() })]);
    run(&mut w, 20);
    let at = w.units.get(scout[0]).unwrap().pos;
    run(&mut w, 60);
    assert_eq!((w.units.get(scout[0]).unwrap().pos, w.units.get(scout[0]).unwrap().order), (at, Order::Idle));
}

#[test]
fn an_explorer_runs_from_soldiers() {
    let mut w = World::new(cfg(MapKind::OpenSteppe, 5, false, None));
    let scout = mine(&w, UnitKind::Outrunner)[0];
    w.step(&[(0, Cmd::Explore { units: vec![scout] })]);
    // Archers turn up in its way again and again.
    for i in 0..14 {
        run(&mut w, 260);
        let Some(u) = w.units.get(scout) else { panic!("killed in ambush {i}") };
        let ahead = u.pos + u.face.with_len(9 * ONE);
        if let Some((x, y)) = w.map.nearest_free(ahead.tx().clamp(2, w.map.n - 3), ahead.ty().clamp(2, w.map.n - 3), None, 6) {
            let id = w.spawn(1, UnitKind::Archer, V2::tile(x, y));
            run(&mut w, 200);
            if let Some(a) = w.units.get_mut(id) {
                a.hp = 0;
            }
        }
    }
    assert!(w.units.get(scout).is_some());
}

#[test]
fn a_longoar_explores_the_sea() {
    let mut w = World::new(cfg(MapKind::BrokenIsles, 3, false, None));
    let s = w.players[0].start;
    let ship = launch(&mut w, 0, UnitKind::Galley, V2::tile(s.0, s.1));
    w.step(&[(0, Cmd::Explore { units: vec![ship] })]);
    run(&mut w, 8 * 60 * TPS);
    let (seen, all) = (w.players[0].sight.iter().filter(|s| **s > 0).count(), w.players[0].sight.len());
    assert!(seen * 100 > all * 75, "saw {seen} of {all}");
}

#[test]
fn a_builder_standing_on_the_site_steps_off_and_builds() {
    let w = quiet(MapKind::OpenSteppe, 5);
    let s = mine(&w, UnitKind::Settler)[0];
    let home = w.players[0].start;
    let (x, y) = (4..14).flat_map(|r| cmd::ring(home.0, home.1, r)).find(|(x, y)| Rect::sized(*x, *y, 2).grow(1).tiles().all(|(a, b)| w.map.buildable(a, b))).unwrap();
    for (tx, ty) in Rect::sized(x, y, 2).tiles() {
        let mut t = w.clone();
        t.units.get_mut(s).unwrap().pos = V2::tile(tx, ty);
        t.step(&[(0, Cmd::Place { kind: BuildingKind::Dwelling, x, y, units: vec![s], queue: false })]);
        run(&mut t, 700);
        assert!(t.bldgs.iter().any(|b| b.kind == BuildingKind::Dwelling && b.done), "stuck on {tx},{ty}");
    }
}

#[test]
fn naval_orders_cannot_be_abused() {
    let mut w = quiet(MapKind::MiddleSea, 4);
    let (_, foe) = port(&mut w, 1, UnitKind::Merchantman);
    let (h, own) = port(&mut w, 0, UnitKind::Galley);
    let crew = mine(&w, UnitKind::Settler);
    let before = w.hash();
    let mut twin = w.clone();
    w.step(&[
        (0, Cmd::Board { units: crew.clone(), ship: foe, queue: false }),
        (0, Cmd::Board { units: crew.clone(), ship: own, queue: false }),
        (0, Cmd::Board { units: vec![own], ship: own, queue: false }),
        (0, Cmd::Land { units: vec![foe, own, crew[0]], to: V2::new(-5, 1 << 30), queue: false }),
        (0, Cmd::Explore { units: vec![foe, crew[0]] }),
        (0, Cmd::Train { building: h, kind: UnitKind::Settler }),
        (0, Cmd::Place { kind: BuildingKind::Harbour, x: -3, y: 1 << 20, units: vec![], queue: false }),
    ]);
    twin.step(&[]);
    assert_ne!(before, w.hash());
    assert_eq!(twin.hash(), w.hash(), "nothing but time passed");
}

#[test]
fn computer_players_fight_overseas_the_same_on_any_thread_count() {
    let play = |threads: usize| {
        rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap().install(|| {
            let mut w = World::new(cfg(MapKind::BrokenIsles, 1, false, Some(Difficulty::Fierce)));
            let (mut marks, mut landed) = (vec![], 0);
            for i in 0..26_000 {
                w.step(&[]);
                landed += w.events.iter().filter(|e| matches!(e, Event::Landed { .. })).count();
                if i % 2000 == 0 {
                    marks.push(w.hash());
                }
            }
            (marks, landed)
        })
    };
    let (a, b) = std::thread::scope(|s| {
        let (a, b) = (s.spawn(|| play(1)), s.spawn(|| play(8)));
        (a.join().unwrap(), b.join().unwrap())
    });
    assert_eq!(a, b);
    assert!(a.1 > 20, "{} people were landed", a.1);
}
