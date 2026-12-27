//! The last season at Pylos. The clay tablets that its fire baked list ten commands of watchers
//! on the coast, bronze from the shrines for points, and about six hundred rowers called up from
//! the towns. What for, they do not say. This story follows Wachsmann, who thinks that the rowers
//! took the people away. That raiders came at all is a guess, and every fight here is invented.

use super::*;
use crate::map::{NodeKind, Plan, draw};
use crate::math::sin;

const KING: u8 = 0;
const FOLLOWER: u8 = 1;

const PALACE: (i32, i32) = (66, 78);
const PORT: (i32, i32) = (48, 87);
const SHRINE: (i32, i32) = (83, 92);

/// The seat of the towns, which look after themselves until somebody calls on them.
const TOWNS: u8 = 1;
/// Name, middle, and how many rowers live there. The first five numbers are those of the tablet.
const TOWN: [(u8, (i32, i32), i32); 8] = [
    (2, (56, 103), 8), // Roowa
    (3, (92, 124), 5), // Rhion
    (4, (60, 119), 4), // Porapi
    (5, (72, 47), 6),  // Tetarane
    (6, (46, 54), 7),  // Aponewe
    (7, (45, 22), 5),  // Metapa
    (8, (50, 133), 5), // Karadoro
    (9, (92, 103), 5), // Akerewa
];
/// Where ships can run up on the sand, from where they come, and who would shout.
type Beach = ((i32, i32), (i32, i32), u8);
const COAST: [Beach; 10] = [
    ((38, 12), (5, 8), 5), ((36, 28), (5, 24), 5), ((37, 45), (5, 42), 5), ((37, 62), (5, 60), 5), ((38, 77), (5, 74), 6),
    ((44, 108), (5, 110), 6), ((43, 122), (5, 124), 7), ((62, 139), (62, 156), 7), ((92, 132), (110, 154), 8), ((95, 112), (118, 150), 8),
];

const DRIVE: usize = 0;
const BRONZE: usize = 1;
const ROWERS: usize = 2;
const LEAVE: usize = 3;
const WATCH: usize = 4;
const STAND: usize = 5;

/// Notes: raids so far, rowers at the ships, bronze brought in, when the great fleet comes, the
/// stretch raided last, raiders beaten, towns lost, and how much of the great fleet has landed.
const RAID: usize = 0;
const HOME: usize = 1;
const METAL: usize = 2;
const FLEET: usize = 3;
const LAST: usize = 4;
const BEATEN: usize = 5;
const BURNED: usize = 6;
const SWARM: usize = 7;

pub static TALE: TaleDef = TaleDef {
    name: "Watchers on the Coast",
    year: "About 1180 BC",
    place: "At Pylos, in the west of Greece",
    civ: Civ::Mycenae,
    lead: "the watch of Pylos",
    face: UnitKind::PanoplyBearer,
    brief: "The palace of Pylos has no walls to speak of. It never needed them. This year King Enkhelyawon has set ten small watches along his coast, from the northern bays round the cape to the eastern gulf, because someone has begun to land on it by night. The scribes write down every man. A watch can see ships far out. It cannot stop them alone.",
    advice: "Raiders land where the fewest soldiers stand. Keep eyes on every beach, and a strong band in the middle that can march either way. Only the king and his Followers, in their chariots, can call on a shrine or a town. They must stay there while people set out one by one.",
    goals: &[
        GoalDef { text: "Beat the raiders who come ashore", must: true },
        GoalDef { text: "Send a Follower to the shrine at Pakijane for bronze", must: false },
        GoalDef { text: "Send Followers to the towns to call up rowers", must: true },
        GoalDef { text: "Bring King Enkhelyawon down to the ships", must: true },
        GoalDef { text: "Bring soldiers of the watch down to the ships", must: true },
        GoalDef { text: "Lose no more than two towns to fire", must: false },
    ],
    lines: &[
        Line { who: "Scribe", face: UnitKind::Settler, civ: Some(Civ::Mycenae), text: "I have written it so, my lord: thus the watchers are guarding the coast. Ten commands, and a name to answer for each." },
        Line { who: "King Enkhelyawon", face: UnitKind::King, civ: Some(Civ::Mycenae), text: "The smiths have no bronze for points. The shrines have more of it than the gods need. A Follower is to go to Pakijane and ask politely, once." },
        Line { who: "Scribe", face: UnitKind::Settler, civ: Some(Civ::Mycenae), text: "Bronze from the shrine, by weight. The smiths say that every spear and every arrow shall have its point." },
        Line { who: "Runner", face: UnitKind::Outrunner, civ: Some(Civ::Mycenae), text: "Nobody saw them land! They are among the houses already." },
        Line { who: "King Enkhelyawon", face: UnitKind::King, civ: Some(Civ::Mycenae), text: "In the north they are leaving their halls and walking into the hills. We have something better than hills. Call up the rowers, from every town, and do not tell them why." },
        Line { who: "Watcher", face: UnitKind::Spearman, civ: Some(Civ::Mycenae), text: "Sails to the north-west! They are steering for the beaches below the northern towns." },
        Line { who: "Watcher", face: UnitKind::Spearman, civ: Some(Civ::Mycenae), text: "Sails off the bay! They are coming in close to the harbour." },
        Line { who: "Watcher", face: UnitKind::Spearman, civ: Some(Civ::Mycenae), text: "Sails to the south! They are coming round the cape." },
        Line { who: "Watcher", face: UnitKind::Spearman, civ: Some(Civ::Mycenae), text: "Sails in the eastern gulf! They have gone right round us." },
        Line { who: "Scribe", face: UnitKind::Settler, civ: Some(Civ::Mycenae), text: "The first rowers are at the benches. I have written down who is missing, and why." },
        Line { who: "King Enkhelyawon", face: UnitKind::King, civ: Some(Civ::Mycenae), text: "There are enough. Bring down the cups, the tables and the children. Leave the jars. Then put a torch to the oil store, so that nobody else shall sit in my hall." },
        Line { who: "Runner", face: UnitKind::Outrunner, civ: Some(Civ::Mycenae), text: "The horizon is black with ships. That is no raid. Everyone to the harbour!" },
        Line { who: "Scribe", face: UnitKind::Settler, civ: Some(Civ::Mycenae), text: "My lord, the tablets are still in the archive. No matter. They are only clay, and they will not last the winter." },
        Line { who: "Runner", face: UnitKind::Outrunner, civ: Some(Civ::Mycenae), text: "Smoke over the houses. That town is gone." },
    ],
    clocks: &["The great fleet is looked for in", "The ships are loaded in"],
    cast: &["King Enkhelyawon", "Follower"],
    places: &["The harbour", "The shrine at Pakijane", "Roowa", "Rhion", "Porapi", "Tetarane", "Aponewe", "Metapa", "Karadoro", "Akerewa", "Sails"],
    sides: &["The towns of Pylos"],
    won: "The oars find their beat outside the bay. Behind the hills there is a red light, brighter than it should be at this hour. Nobody aboard asks what it is.",
    lost: "Raiders sit in the hall of Pylos, by the great round hearth. The scribes' last entries are unfinished.",
    after: "The palace burned about 1180 BC, so fiercely that jars melted and the clay tablets of its last months were baked hard. They tell of ten commands of watchers, of temple bronze for points, and of some six hundred rowers, but never of an enemy. It may all have been routine. No human remains were found in the ruins, and hardly any metal. One scholar takes that as a sign that the people left by ship, in good order. Others think that the palace was stormed. Afterwards perhaps a tenth as many people lived in the country round it.",
    town: false,
    begin, turn, set,
};

/// The west coast, which turns inland towards the cape.
fn west(y: f32) -> f32 {
    let bay = 15.0 * mound(0.0, y, (0.0, 91.0), 16.0);
    34.0 + 2.5 * sin(y / 9.0) + bay + 0.012 * (y - 112.0).max(0.0).powi(2)
}

fn set() -> Set {
    let wet = |x: f32, y: f32| {
        let sea = west(y) - x;
        // The long island that shuts off the bay.
        let sea = sea.min((((x - 33.0) / 2.4).powi(2) + ((y - 87.0) / 7.0).powi(2)).sqrt() * 2.4 - 2.4);
        let gulf = 1.0 - (((x - 116.0) / 20.0).powi(2) + ((y - 156.0) / 58.0).powi(2)).sqrt();
        sea.max(gulf * 20.0).max(y - 142.0 - 2.0 * sin(x / 7.0))
    };
    let hill = |x: f32, y: f32| {
        let ridge = 8.0 * mound(x, 0.0, (91.0 - (y - 60.0) * 0.12, 0.0), 15.0) * (1.0 - mound(0.0, y, (0.0, 101.0), 17.0)) * ((112.0 - y) / 14.0).clamp(0.0, 1.0);
        let cape = 4.0 * mound(x, y, (74.0, 126.0), 11.0);
        ridge.max(cape) + 5.0 * ((x - 140.0) / 14.0).max(0.0) + 1.6 * mound(x, y, (66.0, 78.0), 10.0)
    };
    let wood = |x: f32, y: f32| {
        let town = TOWN.iter().map(|t| t.1).chain([PALACE, PORT, SHRINE]).map(|c| mound(x, y, (c.0 as f32, c.1 as f32), 13.0)).fold(0.0, f32::max);
        if town > 0.2 || x - west(y) < 5.0 { 0.0 } else if x > 80.0 { 0.62 } else { 0.4 }
    };
    let mut map = draw(LANDS[1], 160, 1180, &Plan { wet: &wet, fords: &[], hill: &hill, wood: &wood, lush: &|x, _| if x < 80.0 { 0.62 } else { 0.45 } });
    map.starts = vec![PALACE, TOWN[0].1];
    for (k, x, y, n) in [(NodeKind::Fish, 22, 52, 5), (NodeKind::Fish, 24, 112, 5), (NodeKind::Fish, 114, 134, 6), (NodeKind::Berry, 75, 66, 7), (NodeKind::ClayPit, 58, 88, 5), (NodeKind::Vein, 100, 70, 6)] {
        map.patch(k, x, y, n);
    }
    Set { map, seats: vec![Civ::Mycenae, Civ::Mycenae] }
}

fn begin(w: &mut World) {
    use BuildingKind::*;
    w.endow(0, Era::Late, [0; 4], &[]);
    w.endow(TOWNS, Era::Late, [0; 4], &[]);
    w.ally(0, TOWNS);
    let (x, y) = PALACE;
    w.raise(0, Palace, x - 2, y - 3);
    for (k, dx, dy) in [(Storehouse, 4, -4), (Storehouse, 4, 0), (Smithy, -7, -3), (Dwelling, -6, 2), (Dwelling, -2, 5), (Dwelling, 2, 6), (Dwelling, 7, 3)] {
        w.raise(0, k, x + dx, y + dy);
    }
    let port = w.haven(TOWNS, PORT).and_then(|b| w.bldgs.get(b)).map_or(V2::tile(PORT.0, PORT.1), |b| b.rect().center());
    for (k, dx, dy) in [(Exchange, -2, -4), (Storehouse, 3, -3), (Dwelling, -6, 0)] {
        w.raise(TOWNS, k, SHRINE.0 + dx, SHRINE.1 + dy);
    }
    let mut places = vec![Place { name: 0, at: port, r: 8 }, Place { name: 1, at: V2::tile(SHRINE.0, SHRINE.1), r: 6 }];
    for (name, (x, y), men) in TOWN {
        for (k, dx, dy) in [(Dwelling, -4, -3), (Dwelling, 0, -5), (Dwelling, 3, -2), (Dwelling, -4, 2), (Field, 2, 2)] {
            w.raise(TOWNS, k, x + dx, y + dy);
        }
        places.push(Place { name, at: V2::tile(x, y), r: 6 });
        let hands = w.muster(TOWNS, &[(UnitKind::Settler, men)], (x, y), PALACE);
        // One of them is always in the field.
        let field = w.bldgs.iter().filter(|b| b.kind == Field).min_by_key(|b| b.rect().dist(V2::tile(x, y))).map(|b| b.id);
        if let (Some(h), Some(b)) = (hands.first(), field) {
            w.give(*h, Order::Farm { b }, false);
        }
    }
    w.tale().places = places;
    let bearers = w.muster(TOWNS, &[(UnitKind::Settler, 5)], (SHRINE.0, SHRINE.1 + 2), PALACE);
    w.tale().band = bearers;
    w.enter(KING, 0, UnitKind::King, (x, y + 4), PORT);
    for i in 0..3 {
        w.enter(FOLLOWER, 0, UnitKind::Chariot, (x - 5 + i * 5, y + 9), PORT);
    }
    w.muster(0, &[(UnitKind::PanoplyBearer, 8), (UnitKind::Archer, 6)], (x - 7, y + 7), PORT);
    for (to, from, _) in COAST {
        let at = w.map.nearest_free(to.0 + (to.0 - from.0).signum() * 3, to.1, None, 6).unwrap_or(to);
        w.muster(0, &[(UnitKind::Spearman, 4), (UnitKind::Archer, 3)], at, from);
    }
    // They know their own country.
    w.players[0].sight.fill(1);
    w.tale().memo[LAST] = -1;
    let first = w.grade(FIRST);
    w.count(DRIVE, 0, first);
    w.mark(DRIVE, Mark::Open);
    w.mark(STAND, Mark::Open);
}

/// Raiders to beat before the king makes up his mind.
const FIRST: i32 = 12;
/// Rowers and soldiers wanted at the ships, by difficulty.
const BENCHES: [i32; 3] = [24, 31, 36];
const GUARD: [i32; 3] = [20, 30, 36];
/// Seconds it takes to load the ships.
pub(super) const LOADING: u32 = 80;

fn turn(w: &mut World) {
    let t = w.tick;
    let level = w.story.as_ref().unwrap().level as usize;
    if t == sec(3) {
        w.say(0);
    }
    if t == sec(16) {
        w.say(1);
        w.mark(BRONZE, Mark::Open);
    }
    if !w.lives(KING) {
        if w.is(LEAVE, Mark::Hidden) {
            w.mark(LEAVE, Mark::Open);
        }
        return w.lost(LEAVE);
    }
    let gone = w.events.iter().filter(|e| matches!(e, Event::Died { kind: UnitKind::SeaRaider | UnitKind::HornedRaider, .. })).count() as i32;
    w.tale().memo[BEATEN] += gone;
    let memo = w.story.as_ref().unwrap().memo;
    let first = w.grade(FIRST);

    // ---- how it goes on
    if w.is(DRIVE, Mark::Open) {
        w.count(DRIVE, memo[BEATEN].min(first), first);
        if memo[BEATEN] >= first {
            w.mark(DRIVE, Mark::Done);
        }
    }
    match w.stage() {
        0 => {
            // The north falls whether the watch does well or not.
            if memo[BEATEN] >= first || t >= sec(300) {
                w.say(4);
                w.mark(ROWERS, Mark::Open);
                w.tale().memo[FLEET] = (t + sec(420)) as i32;
                w.go(1);
            }
        }
        1 => {
            w.count(ROWERS, memo[HOME].min(BENCHES[level]), BENCHES[level]);
            if memo[HOME] >= BENCHES[level] {
                w.mark(ROWERS, Mark::Done);
                w.say(10);
                w.mark(LEAVE, Mark::Open);
                w.mark(WATCH, Mark::Open);
                w.tale().memo[FLEET] = memo[FLEET].min((t + sec(20)) as i32);
                w.go(2);
            }
        }
        _ => {
            if w.here() == sec(12) {
                w.say(12);
            }
            if t.is_multiple_of(5) {
                torch(w);
            }
            let port = w.story.as_ref().unwrap().places[0].at;
            let near = |u: &Unit| u.pos.dist(port) < 9 * ONE;
            let men = w.count_of(|u| u.owner == 0 && u.kind.military() && u.kind != UnitKind::King && near(u));
            // Nobody waits for the dead.
            let left = w.count_of(|u| u.owner == 0 && u.kind.military() && u.kind != UnitKind::King);
            let want = GUARD[level].min(left * 3 / 4);
            w.count(WATCH, men.min(want), want);
            let king = w.person(KING).and_then(|k| w.units.get(k)).is_some_and(near);
            if king && men >= want && w.here() >= sec(LOADING) {
                if w.is(BRONZE, Mark::Open) {
                    w.mark(BRONZE, Mark::Failed);
                }
                return w.told();
            }
        }
    }
    let fleet = w.story.as_ref().unwrap().memo[FLEET] as u32;
    let ready = w.story.as_ref().unwrap().since + sec(LOADING);
    w.tale().clock = if w.stage() == 2 && ready > t { Some((1, ready)) } else if w.stage() == 1 && fleet > t { Some((0, fleet)) } else { None };

    // ---- people on the roads
    if t.is_multiple_of(sec(5)) {
        call(w);
    }
    if t.is_multiple_of(10) {
        arrive(w);
        let hope = w.count_of(|u| u.owner == TOWNS && u.kind == UnitKind::Settler) - w.story.as_ref().unwrap().band.len() as i32;
        if w.stage() < 2 && w.story.as_ref().unwrap().memo[HOME] + hope < BENCHES[level] {
            w.mark(ROWERS, Mark::Open);
            return w.lost(ROWERS);
        }
        embers(w);
    }

    // ---- those who come by sea
    if w.stage() < 2 && t >= sec(40) && (t - sec(40)).is_multiple_of(sec(44)) {
        raid(w);
    }
    let swarm = w.story.as_ref().unwrap().memo[SWARM] as u32;
    if w.stage() > 0 && t >= fleet + swarm * sec(30) {
        if swarm == 0 {
            w.say(11);
        }
        w.tale().memo[SWARM] += 1;
        let n = w.grade(2 + swarm as i32 / 2);
        for (from, to) in [((5, 66), (38, 66)), ((5, 80), (39, 79)), ((5, 118), (44, 112))] {
            w.fleet(n.max(1), 7, from, to, swarm % 2 == 1);
        }
    }
    if t.is_multiple_of(40) {
        let who = w.raiders();
        w.hunt(who, |u| !u.kind.sea());
        put_out(w);
    }
}

/// One raid, on the stretch with the fewest soldiers.
fn raid(w: &mut World) {
    let k = w.story.as_ref().unwrap().memo[RAID];
    let last = w.story.as_ref().unwrap().memo[LAST];
    let mut best = (i32::MAX, 0);
    for (i, (to, _, _)) in COAST.iter().enumerate() {
        let to = V2::tile(to.0, to.1);
        let guard = w.count_of(|u| u.owner == 0 && u.kind.military() && u.pos.dist(to) < 13 * ONE);
        // Never twice running on the same beach or the next one.
        let again = if last >= 0 && (last - i as i32).abs() < 2 { 100 } else { 0 };
        best = best.min((guard * 4 + again + w.rng.below(14), i));
    }
    let (to, from, line) = COAST[best.1];
    let crew = w.grade(5 + k / 3).clamp(3, 10);
    let ships = if k < 6 { 1 } else { 2 };
    w.fleet(ships, crew, from, to, k % 2 == 1);
    let s = w.tale();
    s.memo[RAID] += 1;
    s.memo[LAST] = best.1 as i32;
    // Somebody has to be looking.
    let at = V2::tile(to.0, to.1);
    let seen = w.count_of(|u| u.owner == 0 && u.kind.military() && u.pos.dist(at) < 12 * ONE) > 0;
    if seen {
        w.say(line);
        w.tale().places.retain(|p| p.name != 10);
        w.tale().places.push(Place { name: 10, at, r: 4 });
    } else {
        w.say(3);
    }
}

/// While a Follower or the king himself stands among them, people set out one after another.
fn call(w: &mut World) {
    let voice: Vec<V2> = w.story.as_ref().unwrap().cast.iter().filter_map(|c| w.units.get(c.0)).filter(|u| u.hp > 0).map(|u| u.pos).collect();
    let (port, shrine) = (w.story.as_ref().unwrap().places[0].at, V2::tile(SHRINE.0, SHRINE.1));
    let heard = |at: V2| voice.iter().any(|v| v.dist(at) < 7 * ONE);
    let there = |w: &World, u: &Unit, at: V2| u.owner == TOWNS && u.kind == UnitKind::Settler && u.pos.dist(at) < 8 * ONE && !matches!(u.order, Order::Move { .. }) && w.story.as_ref().unwrap().band.contains(&u.id) == (at == shrine);
    let mut out = Vec::new();
    if w.stage() == 1 {
        for (_, c, _) in TOWN {
            let at = V2::tile(c.0, c.1);
            if heard(at) && let Some(u) = w.units.iter().find(|u| there(w, u, at)) {
                out.push((u.id, port));
            }
        }
    }
    if w.is(BRONZE, Mark::Open) && heard(shrine) && let Some(u) = w.units.iter().find(|u| there(w, u, shrine)) {
        out.push((u.id, V2::tile(PALACE.0, PALACE.1 + 4)));
    }
    // Whoever was driven off the road goes on.
    let astray = |u: &Unit| u.idle() && !TOWN.iter().any(|t| u.pos.dist(V2::tile(t.1.0, t.1.1)) < 9 * ONE) && u.pos.dist(shrine) >= 8 * ONE;
    for u in w.units.iter().filter(|u| u.owner == TOWNS && u.kind == UnitKind::Settler && astray(u)) {
        let bearer = w.story.as_ref().unwrap().band.contains(&u.id);
        out.push((u.id, if bearer { V2::tile(PALACE.0, PALACE.1 + 4) } else { port }));
    }
    for (id, to) in out {
        w.send(TOWNS, vec![id], to, false);
    }
}

/// How many loads of bronze the smiths need.
const LOADS: i32 = 3;

fn arrive(w: &mut World) {
    let s = w.story.as_ref().unwrap();
    let (port, hall, band) = (s.places[0].at, V2::tile(PALACE.0, PALACE.1 + 1), s.band.clone());
    let walks = |u: &&Unit| u.owner == TOWNS && u.kind == UnitKind::Settler && u.hp > 0;
    let rowers: Vec<Id> = w.units.iter().filter(walks).filter(|u| !band.contains(&u.id) && u.pos.dist(port) < 5 * ONE && matches!(u.order, Order::Move { .. } | Order::Idle)).map(|u| u.id).collect();
    let bearers: Vec<Id> = w.units.iter().filter(walks).filter(|u| band.contains(&u.id) && u.pos.dist(hall) < 7 * ONE).map(|u| u.id).collect();
    for id in rowers {
        aboard(w, id);
        let n = &mut w.tale().memo[HOME];
        *n += 1;
        let n = *n;
        if n == 1 {
            w.say(9);
        }
        // Enough for another ship.
        if n % 5 == 0 {
            let at = w.map.nearest(true, port.tx() - 5, port.ty(), None, 9).unwrap_or(PORT);
            w.muster(TOWNS, &[(UnitKind::Merchantman, 1)], at, (0, 90));
        }
    }
    for id in bearers {
        aboard(w, id);
        w.tale().band.retain(|b| *b != id);
        w.tale().memo[METAL] += 1;
    }
    if w.is(BRONZE, Mark::Open) {
        let metal = w.story.as_ref().unwrap().memo[METAL];
        w.count(BRONZE, metal, LOADS);
        if metal >= LOADS {
            w.mark(BRONZE, Mark::Done);
            w.say(2);
            for t in [Tech::ForgedBlades, Tech::ReedArrows, Tech::HideArmour] {
                w.players[0].techs |= 1 << t as u32;
            }
        } else if metal + w.count_of(|u| band.contains(&u.id)) < LOADS {
            w.mark(BRONZE, Mark::Failed);
        }
    }
}
/// Someone who has arrived, and has no more part in this.
fn aboard(w: &mut World, id: Id) {
    w.units.take(id.idx());
    w.units.forget(id);
}

/// Towns that have burned down.
fn embers(w: &mut World) {
    let stands = |w: &World, c: (i32, i32)| w.bldgs.iter().any(|b| b.owner == TOWNS && b.kind == BuildingKind::Dwelling && b.hp > 0 && b.rect().dist(V2::tile(c.0, c.1)) < 8 * ONE);
    for (i, (name, c, _)) in TOWN.into_iter().enumerate() {
        if w.story.as_ref().unwrap().memo[BURNED] >> i & 1 == 0 && !stands(w, c) {
            w.tale().memo[BURNED] |= 1 << i;
            w.tale().places.retain(|p| p.name != name);
            w.say(13);
        }
    }
    let lost = w.story.as_ref().unwrap().memo[BURNED].count_ones() as i32;
    if lost > 2 && w.is(STAND, Mark::Open) {
        w.mark(STAND, Mark::Failed);
    }
}

/// The king's own people set fire to the palace, and it catches slowly.
fn torch(w: &mut World) {
    let at = V2::tile(PALACE.0, PALACE.1);
    for b in w.bldgs.iter_mut().filter(|b| b.owner == 0 && b.rect().dist(at) < 12 * ONE) {
        b.hp = (b.hp - b.max_hp / 200).max(b.max_hp / 6);
    }
}

/// Ships that have set their men down stand out to sea again and are gone.
fn put_out(w: &mut World) {
    let who = w.raiders();
    let n = w.map.n;
    let empty: Vec<(Id, V2, bool)> = w.units.iter().filter(|u| u.owner == who && u.kind.sea() && u.cargo.is_empty() && u.hp > 0).map(|u| (u.id, u.pos, u.idle())).collect();
    if !w.units.iter().any(|u| u.owner == who && !u.cargo.is_empty()) {
        w.tale().places.retain(|p| p.name != 10);
    }
    for (id, at, idle) in empty {
        if at.tx() < 8 || at.ty() > n - 8 {
            aboard(w, id);
        } else if idle {
            let to = if at.tx() > 60 { V2::tile(at.tx().clamp(100, 116), n - 4) } else { V2::tile(4, at.ty()) };
            w.send(who, vec![id], to, false);
        }
    }
}
