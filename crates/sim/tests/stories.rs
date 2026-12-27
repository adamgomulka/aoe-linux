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
/// The one on whom the story hangs.
fn lead(w: &World) -> Option<Id> {
    let who = w.story.as_ref().unwrap().cast.first()?.0;
    w.units.get(who).filter(|u| u.owner == 0).map(|u| u.id)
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
            // In the lesson the king is far away, and writes. The merchant answers to no king.
            let king = w.units.iter().find(|u| u.owner == 0 && u.kind == UnitKind::King).map(|k| k.id);
            assert_eq!(king.is_none(), matches!(tale, Tale::LESSON | Tale::Sinaranu), "{tale:?} and its king");
            assert!(king.is_none_or(|k| w.named(k).is_some()));
            assert!(lead(&w).is_some(), "{tale:?} is about nobody");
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
fn a_story_is_lost_with_its_hero() {
    for tale in Tale::ALL.into_iter().filter(|t| *t != Tale::LESSON) {
        let mut w = World::tell(tale, Difficulty::Gentle);
        run(&mut w, 5 * TPS);
        let hero = lead(&w).unwrap();
        w.units.get_mut(hero).unwrap().hp = 0;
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

/// A clumsy general wins every story on the lowest level, most of the time. Rules that shift
/// the balance of the open game can make a story hopeless without anyone noticing.
#[test]
fn every_story_can_be_won() {
    let games: Vec<(Tale, u32)> = Tale::ALL.into_iter().filter(|t| *t != Tale::LESSON).flat_map(|t| (0..12).map(move |k| (t, k))).collect();
    let lost: Vec<_> = games
        .into_par_iter()
        .filter(|(tale, late)| {
            let mut w = general::luck(World::tell(*tale, Difficulty::Gentle), *late);
            let mut march = 0;
            while w.winner.is_none() && w.tick < 40 * 60 * TPS {
                let orders = if w.tick < late * 40 { vec![] } else { general::general(&w, *tale, &mut march) };
                w.step(&orders);
                if w.tick % (15 * TPS) == 3 {
                    assert_eq!(World::load(&w.save()).map(|w| w.hash()), Ok(w.hash()), "{tale:?}: a good save is refused");
                }
            }
            w.winner != Some(0)
        })
        .collect();
    // He may be unlucky now and then.
    for tale in Tale::ALL {
        let n = lost.iter().filter(|l| l.0 == tale).count();
        assert!(n <= 4, "{tale:?}: lost {n} of 12");
    }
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

/// Sinaranu's ships, taken past Enkomi and set down wherever they are wanted.
fn at_sea(at: (i32, i32), peace: bool) -> World {
    let mut w = World::tell(Tale::Sinaranu, Difficulty::Steady);
    run(&mut w, 5);
    let hers = |w: &World| w.units.iter().filter(|u| u.owner == 0 && u.kind.sea()).map(|u| u.id).collect::<Vec<_>>();
    let copper = w.story.as_ref().unwrap().places[0].at;
    for to in [copper, V2::tile(at.0, at.1)] {
        for (i, id) in hers(&w).into_iter().enumerate() {
            let u = w.units.get_mut(id).unwrap();
            u.pos = to + V2 { x: i as i32 % 4 * ONE, y: i as i32 / 4 * ONE };
        }
        for _ in 0..16 * TPS {
            w.step(&[]);
            if peace {
                pacify(&mut w);
            }
        }
    }
    w
}
/// No enemy ship stays afloat.
fn pacify(w: &mut World) {
    let foes: Vec<Id> = w.units.iter().filter(|u| w.foes(0, u.owner) && u.kind.sea()).map(|u| u.id).collect();
    foes.into_iter().for_each(|i| w.units.get_mut(i).unwrap().hp = 0);
}
fn hulls(w: &World) -> Vec<i32> {
    w.units.iter().filter(|u| u.owner == 0 && u.kind.sea()).map(|u| u.hp * 100 / u.max_hp).collect()
}

#[test]
fn a_storm_spares_the_ships_that_found_a_cove() {
    let cove = (97, 34);
    for (at, safe) in [(cove, true), ((84, 100), false)] {
        let mut w = at_sea(at, true);
        w.story.as_mut().unwrap().stage = 3;
        w.story.as_mut().unwrap().since = w.tick;
        assert_eq!(w.storm(), 0.0);
        let mut worst = 0.0f32;
        for _ in 0..94 * TPS {
            // Nobody but the sea does them harm.
            pacify(&mut w);
            w.step(&[]);
            worst = worst.max(w.storm());
        }
        assert_eq!(worst, 1.0);
        let left = hulls(&w);
        assert_eq!(left.len(), 10, "a sound ship lives through it");
        assert!(left.iter().all(|h| if safe { *h == 100 } else { *h < 35 }), "{at:?}: {left:?}");
        run(&mut w, 25 * TPS);
        assert_eq!(w.storm(), 0.0, "it blows over");
        // Those in the cove would be patched up meanwhile, and nobody is at sea.
        assert!(safe || hulls(&w).iter().all(|h| *h < 35));
    }
}

#[test]
fn pirates_without_a_nest_stay_away() {
    for burned in [false, true] {
        let mut w = at_sea((74, 84), false);
        let nest = |w: &World| w.bldgs.iter().filter(|b| b.owner == 3).map(|b| b.id).collect::<Vec<_>>();
        if burned {
            for id in nest(&w) {
                w.bldgs.get_mut(id).unwrap().hp = 0;
            }
            run(&mut w, TPS);
            assert!(nest(&w).is_empty());
        }
        assert!(w.units.iter().any(|u| u.owner == 3 && u.kind.sea()), "the first of them wait beyond Alashiya");
        pacify(&mut w);
        run(&mut w, 2);
        w.story.as_mut().unwrap().stage = 5;
        w.story.as_mut().unwrap().since = w.tick;
        run(&mut w, 10 * TPS);
        assert_eq!(w.units.iter().any(|u| u.owner == 3 && u.kind.sea()), !burned);
    }
}

#[test]
fn families_in_ox_carts_are_taken_in_or_get_away() {
    for chased in [true, false] {
        let mut w = World::tell(Tale::EighthYear, Difficulty::Steady);
        run(&mut w, 240 * TPS + 40);
        let who = w.raiders();
        let carts = |w: &World| w.units.iter().filter(|u| u.owner == who && u.kind == UnitKind::OxCart).map(|u| (u.id, u.pos, u.hp)).collect::<Vec<_>>();
        assert_eq!(carts(&w).len(), 3);
        run(&mut w, 26 * TPS);
        let there = carts(&w)[0].1;
        assert!(there.tx() < 114, "they follow the host");
        let settlers = |w: &World| w.units.iter().filter(|u| u.owner == 0 && u.kind == UnitKind::Settler).count();
        // The host is struck down, and either nobody goes after them or two chariots do.
        let host: Vec<Id> = w.units.iter().filter(|u| u.owner == who && u.kind == UnitKind::SeaRaider).map(|u| u.id).collect();
        host.into_iter().for_each(|i| w.units.get_mut(i).unwrap().hp = 0);
        if chased {
            for k in 0..2 {
                w.spawn(0, UnitKind::Chariot, there - V2::tile(9, k * 2) + V2::tile(0, 0));
            }
        } else {
            let mine: Vec<Id> = w.units.iter().filter(|u| u.owner == 0 && u.kind.military()).map(|u| u.id).collect();
            w.step(&[(0, Cmd::Hold { units: mine })]);
        }
        run(&mut w, 20);
        let before = settlers(&w);
        for _ in 0..55 {
            if chased && let Some((_, at, hp)) = carts(&w).first().copied() {
                assert_eq!(hp, UnitKind::OxCart.def().hp, "nobody strikes at them");
                let riders: Vec<Id> = w.units.iter().filter(|u| u.owner == 0 && u.kind == UnitKind::Chariot).map(|u| u.id).collect();
                w.step(&[(0, Cmd::Move { units: riders, to: at, attack: true, queue: false })]);
            }
            run(&mut w, TPS);
        }
        assert!(carts(&w).is_empty(), "nobody stays on the road");
        let memo = w.story.as_ref().unwrap().memo;
        assert_eq!((memo[6], memo[7]), if chased { (3, 0) } else { (0, 3) });
        assert_eq!(said(&w, 8), chased as usize);
        assert!(settlers(&w) >= before + if chased { 9 } else { 0 });
    }
}

/// Pylos with nobody of the player's near anything, five seconds in.
fn empty_coast() -> World {
    let mut w = World::tell(Tale::Pylos, Difficulty::Steady);
    run(&mut w, 5 * TPS);
    w
}
fn said(w: &World, line: u8) -> usize {
    w.story.as_ref().unwrap().said.iter().filter(|s| s.1 == line).count()
}

#[test]
fn raiders_come_where_nobody_stands() {
    // Everyone goes to one end of the coast or the other, and the raiders land far from there.
    for north in [true, false] {
        let mut w = empty_coast();
        let to = w.map.nearest_free(50, if north { 16 } else { 128 }, None, 9).unwrap();
        let men: Vec<Id> = w.units.iter().filter(|u| u.owner == 0 && u.kind != UnitKind::King).map(|u| u.id).collect();
        men.iter().for_each(|i| w.units.get_mut(*i).unwrap().pos = V2::tile(to.0, to.1));
        run(&mut w, 40 * TPS);
        let ships: Vec<i32> = w.units.iter().filter(|u| u.owner == w.raiders() && u.kind.sea()).map(|u| u.pos.ty()).collect();
        assert!(!ships.is_empty() && ships.iter().all(|y| (*y > 40) == north), "north held: {north}, ships at {ships:?}");
        assert_eq!((said(&w, 3), w.story.as_ref().unwrap().places.iter().filter(|p| p.name == 10).count()), (1, 0), "nobody was looking");
    }
    let mut w = empty_coast();
    run(&mut w, 40 * TPS);
    assert_eq!((said(&w, 3), w.story.as_ref().unwrap().places.iter().filter(|p| p.name == 10).count()), (0, 1), "every beach has its watch");
}

#[test]
fn a_town_answers_only_to_a_follower() {
    let mut w = empty_coast();
    let town = w.story.as_ref().unwrap().places[2].at;
    let folk = |w: &World| w.units.iter().filter(|u| u.owner == 1 && u.kind == UnitKind::Settler && u.pos.dist(town) < 8 * ONE && !matches!(u.order, units::Order::Move { .. })).count();
    let put = |w: &mut World, id: Id, at: V2| {
        let u = w.units.get_mut(id).unwrap();
        (u.pos, u.order) = (at, units::Order::Idle);
    };
    let follower = w.units.iter().find(|u| u.kind == UnitKind::Chariot).unwrap().id;
    let spear = w.units.iter().find(|u| u.owner == 0 && u.kind == UnitKind::Spearman).unwrap().id;
    let home = w.units.get(follower).unwrap().pos;
    let all = folk(&w);
    assert_eq!(all, 8, "as many as on the tablet");
    // Not before the king has said so, and not for a spearman.
    put(&mut w, follower, town);
    run(&mut w, 12 * TPS);
    assert_eq!(folk(&w), all);
    put(&mut w, follower, home);
    w.story.as_mut().unwrap().stage = 1;
    w.story.as_mut().unwrap().memo[3] = i32::MAX;
    put(&mut w, spear, town);
    run(&mut w, 12 * TPS);
    assert_eq!(folk(&w), all);
    // They set out one after another, and stop when he drives on.
    put(&mut w, follower, town);
    run(&mut w, 16 * TPS);
    let left = folk(&w);
    assert!((4..=6).contains(&left), "{left} are still there");
    put(&mut w, follower, home);
    run(&mut w, 40 * TPS);
    assert!(folk(&w) + 1 >= left);
    let there = w.story.as_ref().unwrap().memo[1];
    assert!(there >= 2, "{there} rowers at the ships");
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

/// Nobody's field lies across the river, and whoever has a town to run has beds for everyone in it.
#[test]
fn towns_hang_together() {
    for t in Tale::ALL {
        let w = World::tell(t, Difficulty::Steady);
        for p in 0..w.peoples() {
            let regions = |b: &Building| b.rect().grow(1).tiles().map(|(x, y)| w.map.region(false, x, y)).filter(|c| *c != 0).collect::<Vec<_>>();
            let town: Vec<&Building> = w.bldgs.iter().filter(|b| b.owner == p && !matches!(b.kind, BuildingKind::Palisade | BuildingKind::Gate)).collect();
            for b in &town {
                assert!(regions(b).iter().any(|c| regions(town[0]).contains(c)), "{t:?}: {:?} of {p} at {}, {} is cut off", b.kind, b.x, b.y);
            }
        }
        let p = &w.players[0];
        assert!(!t.def().town || p.pop < p.pop_cap, "{t:?} begins with {} people and room for {}", p.pop, p.pop_cap);
    }
}
