//! The end of Ugarit. Seven ships, an army and a fleet both far away, and a city that burned and
//! was left: all this is in the letters and the ruins. That its people went to Cyprus, and that
//! the king went with them, is this story's guess. They fled somewhere, and few came back.

use super::*;
use crate::map::{NodeKind, Plan, draw};
use crate::math::sin;

const AMMURAPI: u8 = 0;

const CITY: (i32, i32) = (66, 64);
const PORT: (i32, i32) = (40, 68);
const AWAY: (i32, i32) = (5, 66);

const FOLK: usize = 0;
const KING: usize = 1;
const SHIPS: usize = 2;

const SAFE: usize = 0;
const WAVE: usize = 1;
const SUNK: usize = 2;

pub static TALE: TaleDef = TaleDef {
    name: "The Last Days of Ugarit",
    year: "About 1190 BC",
    place: "On the coast of Syria",
    civ: Civ::Canaan,
    lead: "Ugarit",
    face: UnitKind::King,
    brief: "Enemy ships are burning the towns along the coast. King Ammurapi of Ugarit is young, and he has almost nothing to stop them with: his troops are away in Hatti and his ships in Lukka, both at the Hittite king's bidding. The great king promises help. It will not come in time. The city cannot be saved, but its people can.",
    advice: "Build Merchantmen, fill them, and sail them to the western edge of the sea. Every settler you train is one more to bring away. Each raid is stronger than the last, and raiders hunt for ships near the shore.",
    goals: &[
        GoalDef { text: "Bring people away over the western sea", must: true },
        GoalDef { text: "Bring King Ammurapi away, once half of them are safe", must: true },
        GoalDef { text: "Sink seven of the enemy's ships", must: false },
    ],
    lines: &[
        Line { who: "Ammurapi", face: UnitKind::King, civ: Some(Civ::Canaan), text: "Write to the king of Alashiya. The enemy's ships have come and burned my towns. My soldiers are all in Hatti, and my ships are all in Lukka." },
        Line { who: "Harbour master", face: UnitKind::Settler, civ: Some(Civ::Canaan), text: "Sails to the north, my lord. I count seven, if there are not more behind them." },
        Line { who: "Messenger", face: UnitKind::Outrunner, civ: Some(Civ::Canaan), text: "From Carchemish: hold firm. Ring your towns with walls, bring your troops and chariots inside, and wait for the enemy." },
        Line { who: "Harbour master", face: UnitKind::Settler, civ: Some(Civ::Canaan), text: "The first of them are safe on the open water. Send the ship back for more!" },
        Line { who: "Messenger", face: UnitKind::Outrunner, civ: Some(Civ::Canaan), text: "They have landed south of us as well, and they are coming up the shore on foot." },
        Line { who: "Ammurapi", face: UnitKind::King, civ: Some(Civ::Canaan), text: "The grain is burning on the threshing floors. No help is coming. Get everyone down to the ships." },
        Line { who: "Harbour master", face: UnitKind::Settler, civ: Some(Civ::Canaan), text: "The sea is black with them. If anyone is still to leave, it must be now." },
        Line { who: "Ammurapi", face: UnitKind::King, civ: Some(Civ::Canaan), text: "Do not look back at it. Look west." },
        Line { who: "Ammurapi", face: UnitKind::King, civ: Some(Civ::Canaan), text: "I will not be the first to leave. When half of the people are away, I will come." },
        Line { who: "Harbour master", face: UnitKind::Settler, civ: Some(Civ::Canaan), text: "Half of them are over the horizon, my lord. Now you must come too." },
    ],
    clocks: &["More ships in"],
    cast: &["King Ammurapi"],
    places: &["The way to Alashiya"],
    sides: &[],
    won: "Behind you the smoke stands over the city for days. In front of you is the sea, and everyone you could save.",
    lost: "The city has fallen, with too many still inside it.",
    after: "Ugarit burned so fiercely that the ash lay two metres deep in places. Arrowheads were found all through the ruins, and valuables that nobody came back to dig up. Hardly anyone lived there again for some 650 years. Who destroyed it is not proven, and nobody knows what became of Ammurapi or his people.",
    town: true,
    begin, turn, set,
};

fn set() -> Set {
    let coast = |y: f32| 42.0 + 5.0 * sin((y - 40.0) / 17.0) - 9.0 * mound(0.0, y, (0.0, 14.0), 24.0) + 4.0 * mound(0.0, y, (0.0, 112.0), 20.0);
    // The white harbour below the city, and an island a little way out.
    let wet = |x: f32, y: f32| (coast(y) - x).max(4.0 - ((x - 45.0).powi(2) + (y - 70.0).powi(2)).sqrt()).min(((x - 20.0).powi(2) + (y - 102.0).powi(2)).sqrt() - 6.0);
    let hill = |x: f32, y: f32| 7.0 * mound(x, y, (60.0, 8.0), 24.0) + 0.8 * mound(x, y, (66.0, 64.0), 14.0) + 4.0 * ((x - 104.0) / 24.0).max(0.0);
    let wood = |x: f32, y: f32| {
        let town = mound(x, y, (66.0, 64.0), 32.0);
        let shore = x - coast(y);
        let hills = mound(x, y, (62.0, 10.0), 26.0).max(((x - 92.0) / 26.0).clamp(0.0, 1.0));
        if town > 0.35 || shore < 5.0 { 0.0 } else { hills.max(0.28) }
    };
    let mut map = draw(LANDS[1], 128, 1190, &Plan { wet: &wet, fords: &[], hill: &hill, wood: &wood, lush: &|x, _| if x < 90.0 { 0.62 } else { 0.35 } });
    map.starts = vec![CITY];
    for (k, x, y, n) in [
        (NodeKind::Berry, 76, 78, 8), (NodeKind::ClayPit, 80, 60, 7), (NodeKind::Vein, 82, 48, 7), (NodeKind::Tree, 60, 82, 26), (NodeKind::Tree, 78, 72, 26),
        (NodeKind::Tree, 56, 46, 26), (NodeKind::Tree, 84, 66, 20), (NodeKind::Fish, 32, 60, 5), (NodeKind::Fish, 30, 78, 5), (NodeKind::Vein, 20, 102, 6), (NodeKind::Berry, 92, 84, 7),
    ] {
        map.patch(k, x, y, n);
    }
    Set { map, seats: vec![Civ::Canaan] }
}

fn begin(w: &mut World) {
    w.endow(0, Era::Late, [500, 450, 200, 150], &[Tech::Irrigation, Tech::SharpAxes, Tech::OxCarts, Tech::ReedArrows]);
    let (cx, cy) = CITY;
    w.raise(0, BuildingKind::Palace, cx - 2, cy - 3);
    for (dx, dy) in [(-7, -5), (-7, -1), (-7, 3), (4, -6), (7, -2), (7, 2), (3, 6), (-2, 7), (-1, -8)] {
        w.raise(0, BuildingKind::Dwelling, cx + dx, cy + dy);
    }
    w.raise(0, BuildingKind::Granary, cx + 4, cy - 1);
    w.raise(0, BuildingKind::Exchange, cx - 5, cy + 7);
    w.raise(0, BuildingKind::BowLodge, cx + 7, cy + 6);
    w.raise(0, BuildingKind::MusterYard, cx + 2, cy + 10);
    w.raise(0, BuildingKind::Storehouse, cx - 6, cy + 14);
    // Villages along the shore, outside the walls.
    for (x, y) in [(54, 36), (57, 39), (53, 41), (54, 98), (58, 101), (55, 104)] {
        w.raise(0, BuildingKind::Dwelling, x, y);
    }
    for (dx, dy) in [(12, -8), (12, -4), (12, 0), (12, 4)] {
        w.raise(0, BuildingKind::Field, cx + dx, cy + dy);
    }
    w.haven(0, PORT);
    for (x, y) in [(52, 66), (56, 54), (57, 78)] {
        w.raise(0, BuildingKind::Watchtower, x, y);
    }
    let king = w.enter(AMMURAPI, 0, UnitKind::King, (cx, cy + 4), PORT);
    // A boy, and no warrior yet.
    let u = w.units.get_mut(king).unwrap();
    (u.hp, u.max_hp) = (200, 200);
    let hands = w.muster(0, &[(UnitKind::Settler, 18)], (cx + 4, cy + 4), CITY);
    w.muster(0, &[(UnitKind::Spearman, 6), (UnitKind::Archer, 8)], (cx - 8, cy + 6), PORT);
    w.muster(0, &[(UnitKind::Outrunner, 1)], (cx + 1, cy + 6), PORT);
    w.muster(0, &[(UnitKind::Merchantman, 1), (UnitKind::Galley, 1)], (36, 66), AWAY);
    w.employ(hands);
    let at = V2::tile(AWAY.0, AWAY.1);
    w.tale().places.push(Place { name: 0, at, r: 6 });
    let need = w.grade(PEOPLE);
    w.count(FOLK, 0, need);
    w.count(SHIPS, 0, 7);
    w.mark(FOLK, Mark::Open);
    w.mark(KING, Mark::Open);
}

/// How many must get away.
const PEOPLE: i32 = 32;

/// When each raid sails, in seconds.
const RAIDS: [u32; 7] = [150, 330, 510, 660, 800, 920, 1020];

fn turn(w: &mut World) {
    let t = w.tick;
    if t == sec(3) {
        w.say(0);
    }
    if t == sec(75) {
        w.say(2);
    }
    if t == RAIDS[4] * TPS {
        w.say(5);
    }
    if t == RAIDS[6] * TPS {
        w.say(6);
    }
    let wave = w.story.as_ref().unwrap().memo[WAVE] as usize;
    let next = sec(RAIDS.get(wave).copied().unwrap_or_else(|| 1020 + 75 * (wave as u32 - 6)));
    w.tale().clock = Some((0, next));
    if t >= next {
        raid(w, wave as i32);
        w.tale().memo[WAVE] += 1;
    }
    if t.is_multiple_of(40) {
        let who = w.raiders();
        w.hunt(who, |_| true);
    }
    // The king does not go before his people.
    let half = w.story.as_ref().unwrap().memo[SAFE] * 2 >= w.grade(PEOPLE);
    if !half && let Some(id) = w.person(AMMURAPI) && w.units.get(id).is_some_and(|k| matches!(k.order, Order::Board { .. })) {
        w.give(id, Order::Idle, false);
        if w.stage() == 0 {
            w.say(8);
            w.go(1);
        }
    }
    if half && w.stage() < 2 {
        w.say(9);
        w.go(2);
    }
    if t.is_multiple_of(10) {
        depart(w);
        let sunk = w.story.as_ref().unwrap().memo[SUNK];
        w.count(SHIPS, sunk.min(7), 7);
        if sunk >= 7 && w.is(SHIPS, Mark::Open) {
            w.mark(SHIPS, Mark::Done);
        }
        let king = w.lives(AMMURAPI) || w.is(KING, Mark::Done);
        if !king {
            return w.lost(KING);
        }
        let (safe, need) = (w.story.as_ref().unwrap().memo[SAFE], w.grade(PEOPLE));
        if safe >= need && w.is(KING, Mark::Done) {
            w.say(7);
            return w.told();
        }
        // Too few left, and no hall to raise more in.
        let left = w.units.iter().filter(|u| u.owner == 0).map(|u| u.aboard() + (!u.kind.sea()) as i32).sum::<i32>();
        let hall = w.bldgs.iter().any(|b| b.owner == 0 && b.kind == BuildingKind::Palace);
        if safe + left < need && !hall {
            w.lost(FOLK);
        }
    }
    let gone: i32 = w.events.iter().filter(|e| matches!(e, Event::Died { kind: UnitKind::RaiderShip | UnitKind::HornedShip, .. })).count() as i32;
    w.tale().memo[SUNK] += gone;
}

fn raid(w: &mut World, k: i32) {
    if k == 0 {
        w.say(1);
        w.mark(SHIPS, Mark::Open);
    }
    if k == 2 {
        w.say(4);
    }
    let ships = w.grade([2, 2, 3, 4, 5, 6][k.min(5) as usize] + (k - 5).max(0)).max(1);
    let crew = (4 + k).min(9);
    let north = ships - ships / 2;
    w.fleet(north, crew, (12, 6), (54, 34 + 4 * (k % 3)), k % 2 == 0);
    w.fleet(ships - north, crew, (12, 122), (54, 96 - 4 * (k % 3)), k % 2 == 1);
    if k >= 2 {
        let foot = w.grade(4 + 4 * (k - 2));
        let who = w.raiders();
        let band = w.muster(who, &[(UnitKind::SeaRaider, foot)], (62, 124), CITY);
        w.send(who, band, V2::tile(CITY.0, CITY.1), true);
    }
}

/// Whoever is aboard a ship that has reached the open sea is safe.
fn depart(w: &mut World) {
    let at = V2::tile(AWAY.0, AWAY.1);
    let king = w.person(AMMURAPI);
    let ships: Vec<Id> = w.units.iter().filter(|u| u.owner == 0 && u.kind.sea() && !u.cargo.is_empty() && u.pos.dist(at) < 6 * ONE).map(|u| u.id).collect();
    for s in ships {
        let mut gone = std::mem::take(&mut w.units.get_mut(s).unwrap().cargo);
        // He may have slipped aboard all the same, but he will not get off out there.
        let after = w.story.as_ref().unwrap().memo[SAFE] + gone.len() as i32 - 1;
        if after * 2 < w.grade(PEOPLE) && let Some(k) = gone.iter().position(|p| Some(p.id) == king) {
            let k = gone.remove(k);
            w.units.get_mut(s).unwrap().cargo.push(k);
        }
        if gone.is_empty() {
            continue;
        }
        for p in &gone {
            w.units.forget(p.id);
            if Some(p.id) == king {
                w.mark(KING, Mark::Done);
            }
        }
        let first = w.story.as_ref().unwrap().memo[SAFE] == 0;
        w.tale().memo[SAFE] += gone.len() as i32;
        let (safe, need) = (w.story.as_ref().unwrap().memo[SAFE], w.grade(PEOPLE));
        w.count(FOLK, safe.min(need), need);
        if safe >= need {
            w.mark(FOLK, Mark::Done);
        }
        if first {
            w.say(3);
        }
    }
}
