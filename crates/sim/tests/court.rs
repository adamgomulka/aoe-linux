//! Envoys: gifts, treaties sworn and broken, and what kings make of each other.
use cc_sim::court::{NOTICE, OFFER};
use cc_sim::*;

fn table(ais: &[Option<Difficulty>], seed: u64) -> World {
    let seats = ais.iter().enumerate().map(|(i, a)| Seat { civ: Civ::ALL[i], ai: *a }).collect();
    let mut w = World::new(Config { seed, map: MapKind::OpenSteppe, size: 128, reveal: false, collapse: false, seats });
    for p in 0..ais.len() as u8 {
        let s = w.players[p as usize].start;
        let (x, y) = (5..24).flat_map(|r| cmd::ring(s.0, s.1, r)).find(|(x, y)| w.map.fits(BuildingKind::Exchange, math::Rect::sized(*x, *y, 3))).unwrap();
        w.found(p, BuildingKind::Exchange, x, y, true);
        w.players[p as usize].stock = [2000; 4];
    }
    run(&mut w, 1);
    w
}
fn run(w: &mut World, n: u32) {
    for _ in 0..n {
        w.step(&[]);
    }
}
fn letters(w: &World) -> Vec<(u8, u8, Letter)> {
    w.events.iter().filter_map(|e| if let Event::Letter { from, to, what } = e { Some((*from, *to, *what)) } else { None }).collect()
}

#[test]
fn a_treaty_is_offered_sworn_and_called_off() {
    let mut w = table(&[None, None, None], 5);
    assert!(w.foes(0, 1));
    w.step(&[(0, Cmd::Treaty { with: 1 })]);
    assert_eq!(letters(&w), [(0, 1, Letter::Offer)]);
    assert!(w.foes(0, 1) && w.offered(0, 1), "an offer alone binds nobody");
    // The third may offer too, but only one can be brother.
    w.step(&[(2, Cmd::Treaty { with: 1 }), (1, Cmd::Treaty { with: 0 })]);
    assert!(letters(&w).contains(&(1, 0, Letter::Sworn)));
    assert!(w.friends(0, 1) && w.friends(1, 0) && w.foes(0, 2) && w.foes(1, 2));
    assert!(w.court.offers.is_empty(), "every offer to either lapses");
    assert_eq!(w.can_swear(1, 2), Err(No::Sworn));
    assert_eq!(w.can_swear(2, 1), Err(No::Taken));
    // What one sees the other sees.
    run(&mut w, 6);
    let s = w.players[1].start;
    assert!(w.visible(0, V2::tile(s.0, s.1)));
    // Merchants of brothers come home with more.
    let (road, home) = (w.roads[0].clone(), V2::tile(s.0, s.1));
    let more = w.fetch(1, UnitKind::Caravan, &road, home);
    // Called off, the peace still holds for a while, and everyone thinks the less of it.
    w.step(&[(0, Cmd::Renounce { with: 1 })]);
    assert_eq!(letters(&w), [(0, 1, Letter::Renounce)]);
    assert!(w.regard(1, 0) < 0 && w.regard(2, 0) < 0 && w.regard(0, 1) > 0);
    run(&mut w, NOTICE - 1);
    assert!(w.friends(0, 1));
    run(&mut w, 1);
    assert_eq!(letters(&w), [(0, 1, Letter::Parted)]);
    assert!(w.foes(0, 1) && w.foes(1, 0));
    assert!(w.fetch(1, UnitKind::Caravan, &road, home) < more);
}

#[test]
fn envoys_need_merchants_and_somebody_left_to_fear() {
    let mut w = table(&[None, None], 5);
    assert_eq!(w.can_swear(0, 1), Err(No::Alone));
    w.step(&[(0, Cmd::Treaty { with: 1 }), (1, Cmd::Treaty { with: 0 })]);
    assert!(w.foes(0, 1), "two alone in the world cannot both win");

    let mut w = table(&[None, None, None], 5);
    let shop = w.bldgs.iter().find(|b| b.owner == 0 && b.kind == BuildingKind::Exchange).unwrap().id;
    w.step(&[(0, Cmd::DeleteBuilding { building: shop })]);
    run(&mut w, 1);
    assert_eq!(w.can_write(0, 1), Err(No::Quarter));
    let had = w.players[1].stock;
    w.step(&[(0, Cmd::Gift { to: 1, res: Res::Food, n: 100 }), (0, Cmd::Treaty { with: 1 })]);
    assert!(letters(&w).is_empty() && w.players[1].stock == had && w.court.offers.is_empty());
    // Whoever is asked can answer by the same envoy.
    w.step(&[(1, Cmd::Treaty { with: 0 })]);
    w.step(&[(0, Cmd::Treaty { with: 1 })]);
    assert!(w.friends(0, 1));
    // The dead bind nobody.
    w.step(&[(1, Cmd::Resign)]);
    assert_eq!(w.brother(0), None);
    assert!(w.winner.is_none());
}

#[test]
fn a_pair_of_brothers_wins_together() {
    let mut w = table(&[None, None, None], 5);
    w.step(&[(0, Cmd::Treaty { with: 1 }), (1, Cmd::Treaty { with: 0 })]);
    w.step(&[(2, Cmd::Resign)]);
    run(&mut w, 25);
    let won = w.winner.expect("nobody is left to fight");
    assert!(w.friends(won, 0) && w.friends(won, 1));
}

#[test]
fn gifts_win_a_king_over_and_blood_does_not() {
    for level in Difficulty::ALL {
        let mut w = table(&[None, Some(level), Some(level)], 5);
        // No king swears to a stranger for nothing.
        w.step(&[(0, Cmd::Treaty { with: 1 })]);
        let ask = |w: &mut World| {
            for _ in 0..OFFER {
                w.step(&[]);
                if let Some((_, _, l)) = letters(w).into_iter().find(|l| l.0 == 1 && l.1 == 0 && !matches!(l.2, Letter::Gift(..))) {
                    return l;
                }
            }
            panic!("no answer from the {level:?} king");
        };
        assert_eq!(ask(&mut w), Letter::Decline, "{level:?}");
        let had = w.players[0].stock;
        for _ in 0..7 {
            w.step(&[(0, Cmd::Gift { to: 1, res: Res::Timber, n: 100 })]);
        }
        assert_eq!(w.players[0].stock[1], had[1] - 700, "a gift is paid for");
        assert!(w.regard(1, 0) >= 55, "{}", w.regard(1, 0));
        w.step(&[(0, Cmd::Treaty { with: 1 })]);
        assert_eq!(ask(&mut w), Letter::Sworn, "{level:?}");
        assert!(w.friends(0, 1));
    }
    // Nobody gives what he does not have.
    let mut w = table(&[None, None, None], 5);
    w.players[0].stock = [30, 0, 0, 0];
    w.step(&[(0, Cmd::Gift { to: 1, res: Res::Food, n: 100 }), (0, Cmd::Gift { to: 1, res: Res::Clay, n: 100 }), (0, Cmd::Gift { to: 1, res: Res::Food, n: -50 })]);
    assert_eq!((w.players[0].stock, w.players[1].stock), ([0; 4], [2030, 2000, 2000, 2000]));
    // A settler cut down is remembered.
    let victim = w.units.iter().find(|u| u.owner == 1 && u.kind == UnitKind::Settler).unwrap();
    let (id, at) = (victim.id, victim.pos);
    let before = w.regard(1, 0);
    let who = w.spawn(0, UnitKind::Swordsman, at);
    // He looks about him before he can be sent at anyone.
    run(&mut w, 5);
    w.step(&[(0, Cmd::Attack { units: vec![who], target: units::Target::Unit(id), queue: false })]);
    run(&mut w, 200);
    assert!(w.units.get(id).is_none() && w.regard(1, 0) < before);
}

#[test]
fn computer_kings_court_each_other() {
    // Six at one table: over a long match somebody finds a brother, and nobody has two.
    let mut sworn = 0;
    let all: Vec<(u32, u32)> = std::thread::scope(|s| {
        (0..4u64).map(|seed| s.spawn(move || {
            let mut w = World::new(Config { seed, map: MapKind::Riverlands, size: 144, reveal: false, collapse: false, seats: (0..6).map(|i| Seat { civ: Civ::ALL[(i + seed as usize) % 8], ai: Some(Difficulty::Fierce) }).collect() });
            let (mut n, mut gifts) = (0, 0);
            for _ in 0..22 * 60 * TPS {
                w.step(&[]);
                for l in letters(&w) {
                    n += (l.2 == Letter::Sworn) as u32;
                    gifts += matches!(l.2, Letter::Gift(..)) as u32;
                }
                assert!(w.pacts.iter().all(|p| p.count_ones() <= 1));
                if w.winner.is_some() {
                    break;
                }
            }
            (n, gifts)
        })).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap()).collect()
    });
    for (n, _) in &all {
        sworn += n;
    }
    println!("{all:?}");
    assert!(sworn > 0, "{all:?}");
}
