//! Standing orders: hold ground, patrol, march as one, and take cover.
use cc_sim::units::Order;
use cc_sim::*;

fn cfg(seed: u64) -> Config {
    Config { seed, map: MapKind::OpenSteppe, size: 112, reveal: false, collapse: false, seats: [Civ::Egypt, Civ::Hatti].map(|civ| Seat { civ, ai: None }).to_vec() }
}
fn run(w: &mut World, n: u32) {
    for _ in 0..n {
        w.step(&[]);
    }
}
fn all(w: &World, p: u8, kind: UnitKind) -> Vec<Id> {
    w.units.iter().filter(|u| u.owner == p && u.kind == kind).map(|u| u.id).collect()
}
fn palace(w: &World, p: u8) -> Id {
    w.bldgs.iter().find(|b| b.owner == p && b.kind == BuildingKind::Palace).unwrap().id
}
/// Open ground with nothing on it, a good way from everyone.
fn field(w: &World, r: i32) -> V2 {
    let homes: Vec<V2> = w.players[..2].iter().map(|p| V2::tile(p.start.0, p.start.1)).collect();
    let (x, y) = (0..40).flat_map(|r| cmd::ring(56, 56, r)).find(|(x, y)| {
        homes.iter().all(|h| h.dist(V2::tile(*x, *y)) > 26 * ONE) && (-r..=r).all(|i| (-3..=3).all(|j| w.map.inside(x + i, y + j) && w.map.passable(x + i, y + j, 0)))
    }).expect("no open ground");
    V2::tile(x, y)
}

#[test]
fn those_who_hold_ground_do_not_chase() {
    let mut w = World::new(cfg(4));
    let at = field(&w, 10);
    let spear = w.spawn(0, UnitKind::Spearman, at);
    let bow = w.spawn(0, UnitKind::Archer, at + V2::new(0, ONE));
    w.step(&[(0, Cmd::Hold { units: vec![spear, bow] })]);
    // A foe within sight, but not within reach of the spear.
    let foe = w.spawn(1, UnitKind::Levy, at + V2::new(6 * ONE, 0));
    w.step(&[(1, Cmd::Hold { units: vec![foe] })]);
    let hp = |w: &World, i: Id| w.units.get(i).map_or(0, |u| u.hp);
    let (full, start) = (hp(&w, foe), w.units.get(spear).unwrap().pos);
    run(&mut w, 6 * TPS);
    assert_eq!(w.units.get(spear).unwrap().pos, start, "the spearman left his place");
    assert_eq!(w.units.get(spear).unwrap().order, Order::Hold);
    assert!(hp(&w, foe) < full, "the archer held his ground and his arrows too");
    // Bring him within reach, and the spear strikes as well.
    let foe = w.spawn(1, UnitKind::Levy, start + V2::new(ONE, 0));
    w.step(&[(1, Cmd::Hold { units: vec![foe] }), (0, Cmd::DeleteUnit { unit: bow })]);
    run(&mut w, 8 * TPS);
    assert!(hp(&w, foe) < 20 || hp(&w, spear) == 0, "nobody struck");
    // Settlers have work to do.
    let s = all(&w, 0, UnitKind::Settler);
    w.step(&[(0, Cmd::Hold { units: s.clone() })]);
    assert!(s.iter().all(|i| w.units.get(*i).unwrap().order != Order::Hold));
}

#[test]
fn a_patrol_walks_to_and_fro_and_returns_after_a_fight() {
    let mut w = World::new(cfg(4));
    let at = field(&w, 10);
    let a = at - V2::new(8 * ONE, 0);
    let b = at + V2::new(8 * ONE, 0);
    let men: Vec<Id> = (0..4).map(|i| w.spawn(0, UnitKind::Spearman, a + V2::new(0, (i - 2) * 700))).collect();
    w.step(&[(0, Cmd::Patrol { units: men.clone(), to: b })]);
    let mut turns = 0;
    let mut out = true;
    for _ in 0..90 * TPS {
        w.step(&[]);
        let x = w.units.get(men[0]).unwrap().pos.x;
        if out && x > b.x - 2 * ONE || !out && x < a.x + 2 * ONE {
            out = !out;
            turns += 1;
        }
    }
    assert!(turns >= 3, "turned {turns} times");
    let foe = w.spawn(1, UnitKind::Slinger, at + V2::new(0, 2 * ONE));
    for _ in 0..60 * TPS {
        w.step(&[]);
        if w.units.get(foe).is_none() {
            break;
        }
    }
    assert!(w.units.get(foe).is_none(), "they walked past a foe");
    run(&mut w, 15 * TPS);
    let u = w.units.get(men[1]).unwrap();
    assert!(matches!(u.order, Order::Patrol { .. }) && u.pending.is_empty(), "{:?}, then {:?}", u.order, u.pending);
}

#[test]
fn an_army_on_the_march_arrives_together() {
    let time = |together: bool| {
        let mut w = World::new(cfg(4));
        let at = field(&w, 12);
        let kinds = [UnitKind::Outrunner, UnitKind::Outrunner, UnitKind::Levy, UnitKind::Levy, UnitKind::Archer, UnitKind::Ram];
        let men: Vec<Id> = kinds.iter().enumerate().map(|(i, k)| w.spawn(0, *k, at + V2::new(-11 * ONE, (i as i32 - 3) * 900))).collect();
        let to = at + V2::new(11 * ONE, 0);
        w.step(&[(0, if together { Cmd::March { units: men.clone(), to, queue: false } } else { Cmd::Move { units: men.clone(), to, attack: true, queue: false } })]);
        let mut there = vec![0; men.len()];
        for t in 0..200 * TPS {
            w.step(&[]);
            for (k, i) in men.iter().enumerate() {
                if there[k] == 0 && w.units.get(*i).unwrap().idle() {
                    there[k] = t;
                }
            }
        }
        assert!(there.iter().all(|t| *t > 0), "{there:?}");
        (*there.iter().min().unwrap(), *there.iter().max().unwrap())
    };
    let (first, last) = time(true);
    let (early, late) = time(false);
    assert!(last - first < last / 5, "first after {first}, last after {last}");
    assert!(last <= late + 3 * TPS, "keeping together cost too long: {last} against {late}");
    assert!(late - early > late / 3, "the test shows nothing: {early} {late}");
}

#[test]
fn an_alarm_sends_settlers_indoors_and_back_to_work() {
    let mut w = World::new(cfg(4));
    let hall = palace(&w, 0);
    let s = all(&w, 0, UnitKind::Settler);
    let (node, near) = {
        let u = w.units.get(s[0]).unwrap();
        let n = (0..w.map.nodes.len()).filter(|n| w.map.nodes[*n].kind == NodeKind::Tree && w.map.nodes[*n].amount > 0).min_by_key(|n| w.map.nodes[*n].pos().dist2(u.pos)).unwrap();
        (n as u32, w.map.nodes[n].pos())
    };
    w.step(&[(0, Cmd::Gather { units: s.clone(), node, queue: false })]);
    run(&mut w, 10 * TPS);
    let pop = w.players[0].pop;
    w.units.get_mut(s[0]).unwrap().hp -= 10;
    let hurt = w.units.get(s[0]).unwrap().hp;
    w.step(&[(0, Cmd::Alarm)]);
    run(&mut w, 25 * TPS);
    assert_eq!(w.inside(hall).count(), s.len(), "not everyone got in");
    assert_eq!(w.players[0].pop, pop, "those inside still eat");
    assert!(s.iter().all(|i| w.units.get(*i).is_none()));
    // Saved and loaded while they sit there.
    let mut w = World::load(&w.save()).unwrap();
    run(&mut w, 5 * TPS);
    w.step(&[(0, Cmd::AllClear { building: None })]);
    assert_eq!(w.inside(hall).count(), 0);
    for i in &s {
        let u = w.units.get(*i).expect("the same people come out");
        assert!(matches!(u.order, Order::Gather { .. } | Order::DropOff { .. }), "{:?}", u.order);
    }
    assert!(w.units.get(s[0]).unwrap().hp > hurt, "rest did them no good");
    run(&mut w, 40 * TPS);
    assert!(s.iter().any(|i| w.units.get(*i).unwrap().pos.dist(near) < 4 * ONE), "nobody went back");
}

#[test]
fn walls_shoot_better_with_people_behind_them() {
    let mut w = World::new(cfg(4));
    let hall = palace(&w, 0);
    let at = w.bldgs.get(hall).unwrap().rect().center();
    let mut men: Vec<Id> = (0..24).map(|i| w.spawn(0, UnitKind::Archer, at + V2::new((i % 6 - 3) * ONE, 4 * ONE + i / 6 * 600))).collect();
    let rider = w.spawn(0, UnitKind::Outrunner, at + V2::new(4 * ONE, 0));
    men.push(rider);
    assert_eq!(w.volley(w.bldgs.get(hall).unwrap()), 1);
    w.step(&[(0, Cmd::Shelter { units: men.clone(), building: hall, queue: false })]);
    run(&mut w, 15 * TPS);
    assert_eq!(w.inside(hall).count(), 20, "a palace holds twenty");
    assert!(w.units.get(rider).is_some(), "horses stay outside");
    assert_eq!(w.volley(w.bldgs.get(hall).unwrap()), 8);
    // Not through another king's door.
    let other = palace(&w, 1);
    let left = men.iter().copied().find(|i| w.units.get(*i).is_some_and(|u| u.kind == UnitKind::Archer)).unwrap();
    w.step(&[(0, Cmd::Shelter { units: vec![left], building: other, queue: false })]);
    assert!(!matches!(w.units.get(left).unwrap().order, Order::Shelter { .. }));
    // When the house comes down they climb out of the ruins.
    w.bldgs.get_mut(hall).unwrap().hp = 0;
    run(&mut w, 2);
    assert!(w.bldgs.get(hall).is_none());
    let alive: Vec<&units::Unit> = men.iter().filter_map(|i| w.units.get(*i)).filter(|u| u.kind == UnitKind::Archer).collect();
    assert_eq!(alive.len(), 24);
    assert!(alive.iter().filter(|u| u.hp < u.max_hp).count() >= 20);
}

/// Orders come from other machines as well, so no order may break the game, however absurd.
#[test]
fn nonsense_does_no_harm() {
    let play = |seed: u64| {
        let mut w = World::new(Config { seed, map: MapKind::MiddleSea, size: 96, reveal: false, collapse: false, seats: [Civ::Crete, Civ::Egypt, Civ::Assyria].map(|civ| Seat { civ, ai: None }).to_vec() });
        for p in 0..3 {
            let s = w.players[p].start;
            w.players[p].era = Era::Great;
            w.players[p].stock = [9000; 4];
            for (i, k) in UnitKind::ALL.into_iter().filter(|k| !k.sea() && *k != UnitKind::Gazelle).enumerate() {
                w.spawn(p as u8, k, V2::tile(s.0 + 4 + i as i32 % 6, s.1 + i as i32 / 6));
            }
        }
        for m in 0..w.map.n * w.map.n / 7 {
            let (x, y) = (m * 7 % w.map.n, m * 7 / w.map.n);
            if w.map.wet(x, y) && m % 40 == 0 {
                w.spawn(m as u8 % 3, [UnitKind::Merchantman, UnitKind::Galley, UnitKind::BoardingShip, UnitKind::FishingBoat][m as usize / 40 % 4], V2::tile(x, y));
            }
        }
        let mut rng = Rng(seed);
        for _ in 0..2500 {
            let odd = [i32::MIN, i32::MAX, -1, 0, 1, 95, 96, 1 << 20];
            let mut num = |sane: i32| if rng.below(4) == 0 { odd[rng.below(8) as usize] } else { rng.below(sane) };
            let p = num(3) as u8;
            let units: Vec<Id> = {
                let have: Vec<Id> = w.units.iter().map(|u| u.id).collect();
                (0..num(12).clamp(0, 30)).map(|_| if num(5) == 1 { Id(num(1 << 20) as u32) } else { have[(num(have.len() as i32) as usize) % have.len()] }).collect()
            };
            let blds: Vec<Id> = w.bldgs.iter().map(|b| b.id).collect();
            let b = if blds.is_empty() || num(6) == 1 { Id(num(1 << 24) as u32) } else { blds[num(blds.len() as i32) as usize % blds.len()] };
            let one = units.first().copied().unwrap_or(Id(u32::MAX));
            let to = V2 { x: num(96 * ONE), y: num(96 * ONE) };
            let (x, y) = (num(96), num(96));
            let kind = BuildingKind::ALL[num(15) as usize % BuildingKind::ALL.len()];
            let unit = UnitKind::ALL[num(30) as usize % UnitKind::ALL.len()];
            let res = |n: i32| Res::ALL[n as usize % 4];
            let queue = num(2) == 1;
            let c = match num(31).rem_euclid(31) {
                0 => Cmd::Move { units, to, attack: queue, queue },
                1 => Cmd::Attack { units, target: units::Target::Unit(one), queue },
                2 => Cmd::Attack { units, target: units::Target::Building(b), queue },
                3 => Cmd::Gather { units, node: num(3000) as u32, queue },
                4 => Cmd::Work { units, building: b, queue },
                5 => Cmd::Stop { units },
                6 => Cmd::Explore { units },
                7 => Cmd::Board { units, ship: one, queue },
                8 => Cmd::Land { units, to, queue },
                9 => Cmd::Place { kind, x, y, units, queue },
                10 => Cmd::Wall { from: (x, y), to: (num(96), num(96)), units },
                11 => Cmd::Train { building: b, kind: unit },
                12 => Cmd::Research { building: b, tech: Tech::ALL[num(12) as usize % Tech::ALL.len()] },
                13 => Cmd::Advance { building: b },
                14 => Cmd::Cancel { building: b, slot: num(5) as usize },
                15 => Cmd::Rally { building: b, to },
                16 => Cmd::Trade { sell: res(num(4)), buy: res(num(4)) },
                17 if num(9) == 1 => Cmd::DeleteUnit { unit: one },
                18 if num(9) == 1 => Cmd::DeleteBuilding { building: b },
                19 => Cmd::Tend { units, who: one, queue },
                20 => Cmd::Venture { units, road: num(5) as u8, queue },
                21 => Cmd::Gift { to: num(3) as u8, res: res(num(4)), n: num(300) },
                22 => Cmd::Treaty { with: num(3) as u8 },
                23 => Cmd::Decline { from: num(3) as u8 },
                24 => Cmd::Renounce { with: num(3) as u8 },
                25 => Cmd::March { units, to, queue },
                26 => Cmd::Patrol { units, to },
                27 => Cmd::Hold { units },
                28 => Cmd::Shelter { units, building: b, queue },
                29 => Cmd::Alarm,
                _ => Cmd::AllClear { building: queue.then_some(b) },
            };
            w.step(&[(p, c)]);
        }
        assert!(w.players.iter().all(|p| p.stock.iter().all(|s| (0..1_000_000).contains(s))), "{:?}", w.players.iter().map(|p| p.stock).collect::<Vec<_>>());
    };
    std::thread::scope(|s| (0..12).for_each(|seed| { s.spawn(move || play(seed)); }));
}
