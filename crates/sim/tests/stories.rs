//! Stories and alliances.
use cc_sim::story::Mark;
use cc_sim::*;

fn run(w: &mut World, n: u32) {
    for _ in 0..n {
        w.step(&[]);
    }
}
fn duel(seats: usize) -> World {
    let mut w = World::new(Config { seed: 7, map: MapKind::OpenSteppe, size: 96, reveal: false, collapse: false, seats: vec![Seat { civ: Civ::Egypt, ai: None }; seats] });
    run(&mut w, 1);
    w
}

#[test]
fn every_story_begins_with_its_people_goals_and_words() {
    for tale in Tale::ALL {
        for level in Difficulty::ALL {
            let d = tale.def();
            let mut w = World::tell(tale, level);
            assert_eq!(w.players[0].civ, d.civ);
            assert!(d.sides.len() >= w.raiders() as usize - 1, "{tale:?}: a seat without a name");
            let king = w.units.iter().find(|u| u.owner == 0 && u.kind == UnitKind::King).unwrap_or_else(|| panic!("{tale:?} has no king")).id;
            assert!(w.named(king).is_some());
            let mut said = 0;
            for _ in 0..20 * TPS {
                w.step(&[]);
                for e in &w.events {
                    if let Event::Herald { line } = e {
                        assert!((*line as usize) < d.lines.len());
                        said += 1;
                    }
                }
            }
            let s = w.story.as_ref().unwrap();
            assert!(said > 0, "{tale:?}: silence");
            assert_eq!(s.said.len(), said);
            assert_eq!(s.goals.len(), d.goals.len());
            assert!(s.goals.iter().zip(d.goals).any(|(g, d)| d.must && g.mark == Mark::Open), "{tale:?}: nothing to do");
            assert!(s.places.iter().all(|p| (p.name as usize) < d.places.len()));
            assert!(s.clock.is_none_or(|c| (c.0 as usize) < d.clocks.len() && c.1 > w.tick));
            assert!(w.winner.is_none());
        }
    }
}

#[test]
fn a_story_saved_half_way_goes_on_the_same() {
    for tale in Tale::ALL {
        let mut a = World::tell(tale, Difficulty::Steady);
        run(&mut a, 100 * TPS);
        let mut b = World::load(&a.save()).unwrap();
        assert_eq!(b.save(), a.save());
        run(&mut a, 90 * TPS);
        run(&mut b, 90 * TPS);
        assert_eq!(a.save(), b.save(), "{tale:?} forked");
    }
}

#[test]
fn a_story_is_lost_with_its_king() {
    for tale in Tale::ALL {
        let mut w = World::tell(tale, Difficulty::Gentle);
        run(&mut w, 5 * TPS);
        let king = w.units.iter().find(|u| u.owner == 0 && u.kind == UnitKind::King).unwrap().id;
        w.units.get_mut(king).unwrap().hp = 0;
        run(&mut w, TPS);
        assert_eq!((w.winner, w.how), (Some(w.raiders()), Some(Triumph::Told)), "{tale:?}");
        assert!(w.story.unwrap().goals.iter().any(|g| g.mark == Mark::Failed));
    }
}

#[test]
fn nobody_wins_a_story_by_waiting() {
    for tale in Tale::ALL {
        let mut w = World::tell(tale, Difficulty::Steady);
        while w.winner.is_none() && w.tick < 45 * 60 * TPS {
            w.step(&[]);
        }
        assert_ne!(w.winner, Some(0), "{tale:?} at {}s", w.tick / TPS);
        assert!(w.winner.is_some(), "{tale:?} never ends");
    }
}

#[test]
fn saves_from_before_alliances_still_open() {
    let mut w = duel(2);
    w.roads.clear();
    let now = w.save();
    // Eight empty pacts, no story, no roads and nobody on them, at the very end.
    let old = &now[..now.len() - 11];
    assert!(now[old.len()..].iter().all(|b| *b == 0));
    assert_eq!(World::load(old).unwrap().save(), now);
}

#[test]
fn allies_share_sight_and_leave_each_other_alone() {
    let mut w = duel(3);
    let home = |w: &World, p: usize| V2::tile(w.players[p].start.0, w.players[p].start.1);
    assert!(!w.visible(0, home(&w, 1)));
    w.ally(0, 1);
    run(&mut w, 10);
    assert!(w.visible(0, home(&w, 1)) && w.visible(1, home(&w, 0)));
    assert!(!w.visible(0, home(&w, 2)) && !w.visible(2, home(&w, 0)));
    let near = home(&w, 1) + V2::tile(5, 5) - V2::tile(0, 0);
    let friend = w.spawn(0, UnitKind::Swordsman, near);
    let foe = w.spawn(2, UnitKind::Swordsman, near + V2::tile(3, 0) - V2::tile(0, 0));
    let native = w.spawn(1, UnitKind::Swordsman, near + V2::tile(0, 2) - V2::tile(0, 0));
    let hp = |w: &World, i| w.units.get(i).map_or(0, |u| u.hp);
    let full = hp(&w, native);
    run(&mut w, 40 * TPS);
    assert_eq!(hp(&w, foe), 0, "two allies did not see off one enemy");
    assert!(hp(&w, friend) > 0 && hp(&w, native) > 0 && full > 0);
}

#[test]
fn allies_walk_through_each_others_gates() {
    let mut w = duel(2);
    let (x, y) = (48, 48);
    w.found(1, BuildingKind::Gate, x, y, true);
    assert!(!w.map.free(false, x, y, 0) && w.map.free(false, x, y, 1));
    w.ally(0, 1);
    assert!(w.map.free(false, x, y, 0));
    let back = World::load(&w.save()).unwrap();
    assert!(back.map.free(false, x, y, 0) && back.friends(0, 1));
}

#[test]
fn allies_win_together() {
    let mut w = duel(3);
    w.ally(0, 1);
    run(&mut w, 5);
    assert!(w.winner.is_none());
    w.step(&[(2, Cmd::Resign)]);
    run(&mut w, 2 * TPS);
    let won = w.winner.expect("the last alliance standing wins");
    assert!(w.friends(won, 0) && w.friends(won, 1));
    assert_eq!(w.how, Some(Triumph::Conquest));
}
