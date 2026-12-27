//! Stories and alliances.
mod general;

use cc_sim::story::Mark;
use cc_sim::*;
use rayon::prelude::*;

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
            // In the lesson the king is far away, and writes.
            let king = w.units.iter().find(|u| u.owner == 0 && u.kind == UnitKind::King).map(|k| k.id);
            assert_eq!(king.is_none(), tale == Tale::LESSON, "{tale:?} and its king");
            assert!(king.is_none_or(|k| w.named(k).is_some()));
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
    for tale in Tale::ALL.into_iter().filter(|t| *t != Tale::LESSON) {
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
    // The lesson waits for its pupil instead.
    for tale in Tale::ALL.into_iter().filter(|t| *t != Tale::LESSON) {
        let mut w = World::tell(tale, Difficulty::Steady);
        while w.winner.is_none() && w.tick < 45 * 60 * TPS {
            w.step(&[]);
        }
        assert_ne!(w.winner, Some(0), "{tale:?} at {}s", w.tick / TPS);
        assert!(w.winner.is_some(), "{tale:?} never ends");
    }
}

/// A clumsy general wins every story on the lowest level, whenever he wakes up. Rules that shift
/// the balance of the open game can make a story hopeless without anyone noticing.
#[test]
fn every_story_can_be_won() {
    let games: Vec<(Tale, u32)> = Tale::ALL.into_iter().filter(|t| *t != Tale::LESSON).flat_map(|t| (0..4).map(move |k| (t, k))).collect();
    let lost: Vec<_> = games
        .into_par_iter()
        .filter(|(tale, late)| {
            let mut w = World::tell(*tale, Difficulty::Gentle);
            let mut march = 0;
            while w.winner.is_none() && w.tick < 40 * 60 * TPS {
                let orders = if w.tick < late * 40 { vec![] } else { general::general(&w, *tale, &mut march) };
                w.step(&orders);
            }
            w.winner != Some(0)
        })
        .collect();
    assert!(lost.is_empty(), "lost: {lost:?}");
}

#[test]
fn the_king_of_ugarit_is_not_the_first_to_leave() {
    let mut w = World::tell(Tale::Ugarit, Difficulty::Steady);
    run(&mut w, 5 * TPS);
    let king = w.units.iter().find(|u| u.kind == UnitKind::King).unwrap().id;
    let ship = w.units.iter().find(|u| u.kind == UnitKind::Merchantman).unwrap().id;
    // He is told to go, and stays.
    w.step(&[(0, Cmd::Board { units: vec![king], ship, queue: false })]);
    run(&mut w, 60 * TPS);
    assert!(w.units.get(king).is_some_and(|k| k.idle()));
    assert_eq!(w.story.as_ref().unwrap().said.iter().filter(|s| s.1 == 8).count(), 1, "he says so once");
    // Even if he is aboard already, he does not get off on the far side.
    let k = w.units.take(king.idx()).unwrap();
    let away = w.story.as_ref().unwrap().places[0].at;
    let s = w.units.get_mut(ship).unwrap();
    s.cargo.push(k);
    s.pos = away;
    run(&mut w, TPS);
    assert_eq!(w.units.get(ship).unwrap().cargo.len(), 1);
    assert_eq!(w.winner, None);
}

/// Somebody who does what the letters say, one thing at a time, and nothing else.
struct Pupil {
    w: World,
    /// How long they take to read each letter.
    slow: u32,
}
impl Pupil {
    fn open(&self, goal: usize) -> bool {
        self.w.story.as_ref().unwrap().goals[goal].mark == Mark::Open
    }
    fn who(&self, kind: UnitKind) -> Vec<Id> {
        self.w.units.iter().filter(|u| u.owner == 0 && u.kind == kind).map(|u| u.id).collect()
    }
    fn army(&self) -> Vec<Id> {
        self.w.units.iter().filter(|u| u.owner == 0 && u.kind.military() && u.kind != UnitKind::Outrunner).map(|u| u.id).collect()
    }
    fn the(&self, kind: BuildingKind) -> Id {
        self.w.bldgs.iter().find(|b| b.owner == 0 && b.kind == kind).unwrap().id
    }
    fn node(&self, kind: NodeKind) -> u32 {
        let home = V2::tile(self.w.players[0].start.0, self.w.players[0].start.1);
        self.w.map.nodes.iter().enumerate().filter(|(_, n)| n.kind == kind && n.amount > 0).min_by_key(|(_, n)| n.pos().dist(home)).unwrap().0 as u32
    }
    fn site(&self, kind: BuildingKind) -> Cmd {
        let (x, y) = self.w.players[0].start;
        let (x, y) = (5..20).flat_map(|r| cmd::ring(x, y, r)).find(|(x, y)| self.w.can_place(0, kind, *x, *y).is_ok()).unwrap();
        Cmd::Place { kind, x, y, units: self.who(UnitKind::Settler).into_iter().take(2).collect(), queue: false }
    }
    fn until(&mut self, goal: usize, limit: u32) {
        for _ in 0..limit * TPS {
            if self.w.story.as_ref().unwrap().goals[goal].mark == Mark::Done {
                return;
            }
            self.w.step(&[]);
            assert!(self.w.winner != Some(1), "lost");
        }
        panic!("goal {goal} not met in {limit} s");
    }
    fn task(&mut self, goal: usize, limit: u32, cmds: Vec<Cmd>) {
        assert!(self.open(goal), "goal {goal} is not open");
        run(&mut self.w, self.slow * TPS);
        for c in cmds {
            self.w.step(&[(0, c)]);
        }
        self.until(goal, limit);
        run(&mut self.w, 3 * TPS);
    }
}

#[test]
fn the_lesson_can_be_learned_quickly_or_slowly() {
    use cc_sim::story::tapigga as t;
    for slow in [0, 6, 70] {
        let mut p = Pupil { w: World::tell(Tale::LESSON, Difficulty::Gentle), slow };
        run(&mut p.w, 5);
        let folk = p.who(UnitKind::Settler);
        p.task(t::BERRIES, 5, vec![Cmd::Gather { units: folk, node: p.node(NodeKind::Berry), queue: false }]);
        let hall = p.the(BuildingKind::Palace);
        let trees = V2::tile(p.w.map.nodes[p.node(NodeKind::Tree) as usize].x, p.w.map.nodes[p.node(NodeKind::Tree) as usize].y);
        p.task(t::SETTLERS, 70, vec![Cmd::Rally { building: hall, to: trees }, Cmd::Train { building: hall, kind: UnitKind::Settler }, Cmd::Train { building: hall, kind: UnitKind::Settler }, Cmd::Train { building: hall, kind: UnitKind::Settler }]);
        p.until(t::TREES, 30);
        run(&mut p.w, 3 * TPS);
        for (goal, kind) in [(t::HOUSE, BuildingKind::Dwelling), (t::GRANARY, BuildingKind::Granary), (t::FIELD, BuildingKind::Field)] {
            p.task(goal, 50, vec![p.site(kind)]);
        }
        p.task(t::SPY, 5, vec![Cmd::Explore { units: p.who(UnitKind::Outrunner) }]);
        p.task(t::YARD, 50, vec![p.site(BuildingKind::MusterYard)]);
        let yard = p.the(BuildingKind::MusterYard);
        let mut both = vec![Cmd::Train { building: yard, kind: UnitKind::Levy }; 5];
        both.push(Cmd::Advance { building: hall });
        p.task(t::LEVY, 130, both);
        p.until(t::ERA, 60);
        run(&mut p.w, 3 * TPS);
        p.task(t::TOWER, 60, vec![p.site(BuildingKind::Watchtower)]);
        // Some hear the alarm and some do not.
        if slow == 6 {
            p.task(t::ALARM, 30, vec![Cmd::Alarm]);
            assert!(p.w.inside(hall).count() > 0);
        }
        p.until(t::RAID, 150);
        run(&mut p.w, 3 * TPS);
        p.w.step(&[(0, Cmd::AllClear { building: None })]);
        let camp = p.w.story.as_ref().unwrap().places[0].at;
        let army = p.army();
        assert!(army.len() >= 6, "{} left", army.len());
        p.task(t::CAMPED, 240, vec![Cmd::March { units: army, to: camp, queue: false }]);
        run(&mut p.w, 10 * TPS);
        assert_eq!(p.w.winner, Some(0));
    }
}

#[test]
fn the_lesson_is_lost_with_the_palace() {
    let mut w = World::tell(Tale::LESSON, Difficulty::Gentle);
    run(&mut w, 5 * TPS);
    w.bldgs.iter_mut().find(|b| b.owner == 0 && b.kind == BuildingKind::Palace).unwrap().hp = 0;
    run(&mut w, TPS);
    assert_eq!(w.winner, Some(w.raiders()));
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
