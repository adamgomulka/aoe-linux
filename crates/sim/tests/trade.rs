//! Roads out of the land, the merchants on them, and those who lie in wait.
use cc_sim::units::Order;
use cc_sim::*;

fn cfg(map: MapKind, seed: u64, civs: &[Civ]) -> Config {
    Config { seed, map, size: 112, reveal: false, collapse: false, seats: civs.iter().map(|c| Seat { civ: *c, ai: None }).collect() }
}
fn run(w: &mut World, n: u32) {
    for _ in 0..n {
        w.step(&[]);
    }
}
/// A Merchants' Quarter by the palace of a people in the Middle Bronze Age.
fn quarter(w: &mut World, p: u8) -> Id {
    w.players[p as usize].era = Era::Middle;
    let s = w.players[p as usize].start;
    let (x, y) = (4..20).flat_map(|r| cmd::ring(s.0, s.1, r)).find(|(x, y)| w.map.fits(BuildingKind::Exchange, math::Rect::sized(*x, *y, 3))).unwrap();
    let id = w.found(p, BuildingKind::Exchange, x, y, true);
    let (x, y) = (4..20).flat_map(|r| cmd::ring(s.0, s.1, r)).find(|(x, y)| w.map.fits(BuildingKind::Dwelling, math::Rect::sized(*x, *y, 2))).unwrap();
    w.found(p, BuildingKind::Dwelling, x, y, true);
    run(w, 1);
    id
}
fn caravans(w: &World, p: u8) -> Vec<Id> {
    w.units.iter().filter(|u| u.owner == p && u.kind == UnitKind::Caravan).map(|u| u.id).collect()
}
/// Run until something happens, and say what.
fn until<T>(w: &mut World, sec: u32, f: impl Fn(&Event) -> Option<T>) -> T {
    for _ in 0..sec * TPS {
        w.step(&[]);
        if let Some(t) = w.events.iter().find_map(&f) {
            return t;
        }
    }
    panic!("nothing of the kind within {sec} s");
}

#[test]
fn every_land_has_roads_that_everyone_can_take() {
    for kind in MapKind::ALL {
        for seed in 0..10 {
            for players in [2, 3, 6] {
                let w = World::new(cfg(kind, seed, &Civ::ALL[..players]));
                let name = format!("{kind:?} seed {seed} for {players}");
                assert!(w.roads.len() >= 3, "{name}: {:?}", w.roads);
                for res in [Res::Metal, Res::Food, Res::Timber] {
                    assert!(w.roads.iter().any(|r| r.gives == res), "{name}: no {res:?}");
                }
                let isles = kind == MapKind::BrokenIsles;
                assert_eq!(w.road_for(UnitKind::Caravan), !isles, "{name}");
                if isles || kind == MapKind::MiddleSea {
                    assert!(w.roads.iter().any(|r| r.gives == Res::Metal && r.sea.is_some()), "{name}: no way out for ships");
                }
                for (x, y) in w.roads.iter().filter_map(|r| r.land) {
                    for s in &w.map.starts {
                        assert_eq!(w.map.comp_at(x, y), w.map.comp_at(s.0 + 3, s.1 + 3), "{name}: the road at {x},{y} is out of reach");
                    }
                }
            }
        }
    }
}

#[test]
fn a_caravan_trades_until_told_otherwise() {
    let mut w = World::new(cfg(MapKind::OpenSteppe, 3, &[Civ::Hatti, Civ::Egypt]));
    let market = quarter(&mut w, 0);
    w.players[0].stock = [500; 4];
    w.step(&[(0, Cmd::Train { building: market, kind: UnitKind::Caravan })]);
    until(&mut w, 30, |e| matches!(e, Event::Trained { kind: UnitKind::Caravan, .. }).then_some(()));
    let who = caravans(&w, 0)[0];
    let Order::Venture { road } = w.units.get(who).unwrap().order else { panic!("a new caravan looks for metal by itself") };
    let road = w.roads[road as usize].clone();
    assert_eq!(road.gives, Res::Metal);
    let pop = w.players[0].pop;
    // Out of the land, and of everybody's sight, but still one of us.
    while w.units.get(who).is_some() {
        w.step(&[]);
        assert!(w.tick < 300 * TPS, "never got there");
    }
    run(&mut w, 1);
    assert_eq!((w.abroad.len(), w.players[0].pop), (1, pop));
    let mut twin = World::load(&w.save()).unwrap();
    let before = w.players[0].stock[3];
    let (n, res) = until(&mut w, 200, |e| if let Event::Sold { owner: 0, res, n, .. } = e { Some((*n, *res)) } else { None });
    assert_eq!((res, w.players[0].stock[3]), (Res::Metal, before + n));
    let c = w.bldgs.get(market).unwrap().rect().center();
    assert_eq!(n, w.fetch(0, UnitKind::Caravan, &road, c));
    until(&mut twin, 200, |e| matches!(e, Event::Sold { .. }).then_some(()));
    assert_eq!(twin.hash(), w.hash(), "a journey survives saving");
    // Off it goes again, until it is stopped.
    run(&mut w, 40);
    assert!(matches!(w.units.get(who).unwrap().order, Order::Venture { .. }));
    w.step(&[(0, Cmd::Stop { units: vec![who] })]);
    run(&mut w, 40);
    assert!(w.units.get(who).unwrap().idle());
    // A merchant does not set out twice, nor does a soldier trade.
    let guard = w.spawn(0, UnitKind::Spearman, c + V2::new(3 * ONE, 3 * ONE));
    w.step(&[(0, Cmd::Venture { units: vec![guard, who], road: 1, queue: false })]);
    assert!(w.units.get(guard).unwrap().idle());
    assert_eq!(w.units.get(who).unwrap().order, Order::Venture { road: 1 });
}

#[test]
fn far_markets_pay_and_cut_roads_do_not() {
    let civs = [Civ::Cyprus, Civ::Hatti];
    let mut w = World::new(cfg(MapKind::OpenSteppe, 3, &civs));
    let road = w.roads.iter().find(|r| r.gives == Res::Metal).unwrap().clone();
    let end = road.end(false).unwrap();
    let at = |d: i32| end + (V2::tile(56, 56) - end).with_len(d * ONE);
    let [near, far] = [20, 40].map(|d| w.fetch(1, UnitKind::Caravan, &road, at(d)));
    assert!(near > 10 && far > 2 * near - 5, "{near} then {far}");
    w.fall = Some(fall::Fall { at: 0, first: None });
    w.tick = 240 * TPS;
    assert!(w.sky().tin_cut);
    let [cyprus, hatti] = [0, 1].map(|p| w.fetch(p, UnitKind::Caravan, &road, at(40)));
    assert!(hatti < far * 6 / 10 && cyprus > far * 8 / 10, "{hatti} and {cyprus} of {far}");
}

#[test]
fn robbers_keep_what_they_take() {
    let mut w = World::new(cfg(MapKind::OpenSteppe, 3, &[Civ::Hatti, Civ::Egypt]));
    let market = quarter(&mut w, 0);
    let c = w.bldgs.get(market).unwrap().rect().center();
    let (x, y) = w.map.nearest_free(c.tx() + 3, c.ty() + 3, None, 6).unwrap();
    let who = w.spawn(0, UnitKind::Caravan, V2::tile(x, y));
    w.step(&[(0, Cmd::Venture { units: vec![who], road: 0, queue: false })]);
    while w.units.get(who).is_none_or(|u| u.carry == 0) {
        w.step(&[]);
        assert!(w.tick < 400 * TPS);
    }
    let (at, load) = w.units.get(who).map(|u| (u.pos, u.carry)).unwrap();
    let band = [-1, 1].map(|d| {
        let (x, y) = w.map.nearest_free(at.tx() + 2 * d, at.ty() + 2, None, 6).unwrap();
        w.spawn(1, UnitKind::Swordsman, V2::tile(x, y))
    });
    run(&mut w, 5);
    w.step(&[(1, Cmd::Attack { units: band.to_vec(), target: units::Target::Unit(who), queue: false })]);
    let before = w.players[1].stock[3];
    let n = until(&mut w, 60, |e| if let Event::Robbed { owner: 0, by: 1, n, .. } = e { Some(*n) } else { None });
    assert_eq!((n, w.players[1].stock[3]), (load, before + load));
}

#[test]
fn roads_stay_open_and_the_beaten_do_not_come_home() {
    let mut w = World::new(cfg(MapKind::OpenSteppe, 3, &[Civ::Hatti, Civ::Egypt, Civ::Crete]));
    let (x, y) = w.roads.iter().find_map(|r| r.land).unwrap();
    w.players[0].sight.fill(2);
    for (dx, dy) in [(0, 0), (1, 0), (-1, 1), (0, -1)] {
        assert!(w.can_place(0, BuildingKind::Palisade, x + dx, y + dy).is_err());
    }
    // A caravan told where to go at the market sets out by itself.
    let market = quarter(&mut w, 0);
    let food = w.roads.iter().position(|r| r.gives == Res::Food).unwrap() as u8;
    let to = w.roads[food as usize].end(false).unwrap();
    w.players[0].stock = [500; 4];
    w.step(&[(0, Cmd::Rally { building: market, to: to + V2::new(ONE, 0) }), (0, Cmd::Train { building: market, kind: UnitKind::Caravan })]);
    until(&mut w, 30, |e| matches!(e, Event::Trained { .. }).then_some(()));
    assert_eq!(w.units.get(caravans(&w, 0)[0]).unwrap().order, Order::Venture { road: food });
    while w.abroad.is_empty() {
        w.step(&[]);
        assert!(w.tick < 400 * TPS);
    }
    w.step(&[(0, Cmd::Resign)]);
    run(&mut w, 40 * TPS);
    assert!(w.abroad.is_empty() && caravans(&w, 0).is_empty());
}

#[test]
fn ships_trade_across_the_sea_when_nobody_is_aboard() {
    let mut w = World::new(cfg(MapKind::MiddleSea, 5, &[Civ::Cyprus, Civ::Canaan]));
    let mut haul = [0; 2];
    for p in 0..2u8 {
        w.players[p as usize].era = Era::Middle;
        let s = w.players[p as usize].start;
        let (x, y) = (3..40).flat_map(|r| cmd::ring(s.0, s.1, r)).find(|(x, y)| w.map.fits(BuildingKind::Harbour, math::Rect::sized(*x, *y, 3))).unwrap();
        let port = w.found(p, BuildingKind::Harbour, x, y, true);
        run(&mut w, 1);
        let kind = if p == 0 { UnitKind::IngotShip } else { UnitKind::Merchantman };
        assert!(w.can_train(p, kind).is_ok() && w.can_train(1 - p, kind).is_err());
        let (a, b) = w.map.nearest(true, x + 1, y + 1, None, 9).unwrap();
        let ship = w.spawn(p, kind, V2::tile(a, b));
        let road = w.roads.iter().position(|r| r.sea.is_some()).unwrap() as u8;
        // With people aboard she stays where she is.
        let (a, b) = w.map.nearest_free(x + 1, y + 1, None, 9).unwrap();
        let crew = w.spawn(p, UnitKind::Settler, V2::tile(a, b));
        let u = w.units.take(crew.idx()).unwrap();
        w.units.get_mut(ship).unwrap().cargo.push(u);
        w.step(&[(p, Cmd::Venture { units: vec![ship], road, queue: false })]);
        run(&mut w, 1);
        assert!(w.units.get(ship).unwrap().idle());
        w.units.get_mut(ship).unwrap().cargo.clear();
        w.step(&[(p, Cmd::Venture { units: vec![ship], road, queue: false })]);
        haul[p as usize] = until(&mut w, 300, |e| if let Event::Sold { owner, n, .. } = e { (*owner == p).then_some(*n) } else { None });
        let c = w.bldgs.get(port).unwrap().rect().center();
        assert_eq!(haul[p as usize], w.fetch(p, kind, &w.roads[road as usize], c));
        w.step(&[(p, Cmd::Stop { units: vec![ship] })]);
    }
}
