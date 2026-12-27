//! The battle of Qadesh, as far as Egypt's account of it can be believed. The lie of the land,
//! the order of events and the doubts follow Santosuosso, "Kadesh Revisited".

use super::*;
use crate::map::{Plan, away, draw};

const RAMSES: u8 = 0;
const MUWATALLI: u8 = 1;
const HATTI: u8 = 1;
/// The division of Re, until its men reach the camp.
const RE: u8 = 2;

/// Seconds the camp must hold after Re is struck.
const HELP: u32 = 170;

const CAMP: (i32, i32) = (34, 38);
const CITY: (i32, i32) = (69, 60);
/// Where the chariots gather, and the fords they take.
const LAIR: (i32, i32) = (100, 62);

// Goals.
const KING: usize = 0;
const HOLD: usize = 1;
const DRIVE: usize = 2;
const SAVE: usize = 3;
// Notes.
const SAVED: usize = 0;
/// Chariots sent over the river so far.
const SENT: usize = 1;
const ALL_SENT: usize = 2;
const MEN: i32 = 22;

pub static TALE: TaleDef = TaleDef {
    name: "The Battle of Qadesh",
    year: "1274 BC",
    place: "On the Orontes, in Syria",
    civ: Civ::Egypt,
    lead: "the Egyptians",
    face: UnitKind::King,
    brief: "Ramses II has marched north to take back Qadesh from the Hittites. His army is strung out along the road. The division of Amun, with the king, has pitched camp north-west of the city. Re is still marching up behind it, and Ptah and Seth are far to the south. Two men of the Shosu have sworn that the Hittite king is a long way off, at Aleppo. Nobody has looked behind the city.",
    advice: "You have only the soldiers you see. Keep the king alive, rest the wounded beside his tent, and fight chariots with spears.",
    goals: &[
        GoalDef { text: "Ramses must live", must: true },
        GoalDef { text: "Hold the camp until the Ne'arin come", must: true },
        GoalDef { text: "Destroy the Hittite chariots", must: true },
        GoalDef { text: "Bring men of Re safely into the camp", must: false },
    ],
    lines: &[
        Line { who: "Captain of the guard", face: UnitKind::RoyalGuard, civ: Some(Civ::Egypt), text: "The camp stands, my lord, with a wall of shields around it. Re is on the road from the ford and will be here within the hour." },
        Line { who: "Scout", face: UnitKind::Outrunner, civ: Some(Civ::Egypt), text: "We caught two more spies and beat them until they talked. Muwatalli is not at Aleppo. He is behind Qadesh, with all his chariots." },
        Line { who: "Ramses", face: UnitKind::King, civ: Some(Civ::Egypt), text: "Send riders south. Tell the vizier to bring Ptah up at a run." },
        Line { who: "Soldier of Re", face: UnitKind::Spearman, civ: Some(Civ::Egypt), text: "Chariots, out of the water! They have cut straight through us. Run for the camp!" },
        Line { who: "Captain of the guard", face: UnitKind::RoyalGuard, civ: Some(Civ::Egypt), text: "They are making for the king. Stand by the shields!" },
        Line { who: "Captain of the Ne'arin", face: UnitKind::Chariot, civ: Some(Civ::Egypt), text: "The Ne'arin, my lord, up from Amurru and the sea. We are yours." },
        Line { who: "Scout", face: UnitKind::Outrunner, civ: Some(Civ::Egypt), text: "Muwatalli is sending a second force across the river. The lords of his allies ride in it." },
        Line { who: "Vizier", face: UnitKind::RoyalGuard, civ: Some(Civ::Egypt), text: "Ptah is here! Strike them from behind!" },
        Line { who: "Captain of the guard", face: UnitKind::RoyalGuard, civ: Some(Civ::Egypt), text: "Half of Amun is running, my lord. They have thrown down their shields and gone north." },
        Line { who: "Captain of the guard", face: UnitKind::RoyalGuard, civ: Some(Civ::Egypt), text: "Here are our runaways, come back now that help is in sight. They cannot look you in the face." },
        Line { who: "Ramses", face: UnitKind::King, civ: Some(Civ::Egypt), text: "They are swimming for the far bank. Let the scribes write down who stood by me today, and who ran." },
    ],
    clocks: &["The Ne'arin come in"],
    cast: &["Ramses II", "Muwatalli II"],
    places: &["The camp of Amun"],
    sides: &["Hatti and its allies", "The division of Re"],
    won: "The field is yours. The king of Hatti sits across the river with his foot soldiers, and does not come.",
    lost: "The king has fallen, and with him the army of Egypt.",
    after: "Ramses had the battle carved on temple walls all over Egypt as a victory he won almost alone. The Hittite records say otherwise. Egypt went home without Qadesh, and Amurru passed to Hatti. Fifteen years later the two kingdoms made peace, in a treaty that still survives. How many fought is not known: the figures are Egypt's own.",
    town: false,
    begin, turn, set,
};

fn set() -> Set {
    let orontes = [(44.0, 124.0), (54.0, 104.0), (71.0, 90.0), (82.0, 76.0), (84.0, 56.0), (80.0, 40.0), (73.0, 24.0), (74.0, -4.0)];
    let brook = [(55.0, 103.0), (57.0, 84.0), (56.0, 62.0), (63.0, 46.0), (79.0, 38.0)];
    let wet = |x: f32, y: f32| (3.0 - away(x, y, &orontes)).max(2.1 - away(x, y, &brook));
    let hill = |x: f32, y: f32| 1.5 * mound(x, y, (69.0, 60.0), 16.0) + 5.0 * ((13.0 - x) / 13.0).max(0.0) + 3.0 * mound(x, y, (110.0, 100.0), 26.0) + 2.5 * mound(x, y, (108.0, 16.0), 24.0);
    let wood = |x: f32, y: f32| {
        let labwi = mound(x, y, (24.0, 100.0), 26.0).max(mound(x, y, (84.0, 108.0), 26.0)) * 1.3;
        let west = ((15.0 - x) / 12.0).clamp(0.0, 1.0) * if (24.0..42.0).contains(&y) { 0.0 } else { 0.8 };
        let far = mound(x, y, (110.0, 20.0), 24.0).max(mound(x, y, (112.0, 98.0), 20.0));
        let road = away(x, y, &[(47.0, 120.0), (47.0, 100.0), (44.0, 60.0), (34.0, 44.0)]);
        if road < 6.0 { 0.0 } else { labwi.max(west).max(far).min(1.0) }
    };
    let fords = [(49.0, 113.0, 4.5), (79.5, 81.0, 4.5), (57.0, 82.0, 4.5), (57.0, 58.0, 3.5), (77.0, 32.0, 4.0)];
    let mut map = draw(LANDS[0], 120, 1274, &Plan { wet: &wet, fords: &fords, hill: &hill, wood: &wood, lush: &|_, y| 0.75 - y / 400.0 });
    map.starts = vec![CAMP, CITY, (47, 110)];
    Set { map, seats: vec![Civ::Egypt, Civ::Hatti, Civ::Egypt] }
}

fn begin(w: &mut World) {
    w.ally(0, RE);
    w.endow(0, Era::Great, [0; 4], &[Tech::ForgedBlades, Tech::HideArmour, Tech::ReedArrows]);
    w.endow(HATTI, Era::Great, [0; 4], &[Tech::ReedArrows]);
    w.endow(RE, Era::Great, [0; 4], &[]);

    // The camp, with its wall of shields and a way in on three sides.
    let (cx, cy) = CAMP;
    w.raise(0, BuildingKind::Tent, cx - 1, cy - 4);
    let yard = Rect { x0: cx - 11, y0: cy - 10, x1: cx + 11, y1: cy + 10 };
    w.ring_of(0, yard, |x, y| (x - cx).abs() < 3 && y == yard.y1 || (y - cy).abs() < 2, &[]);
    let south = (cx + 6, cy + 30);
    let king = w.enter(RAMSES, 0, UnitKind::King, (cx, cy + 2), south);
    w.muster(0, &[(UnitKind::RoyalGuard, 8)], (cx, cy + 5), south);
    w.muster(0, &[(UnitKind::Spearman, 14)], (cx + 7, cy + 5), south);
    w.muster(0, &[(UnitKind::NubianBowman, 10)], (cx - 6, cy + 4), south);
    w.muster(0, &[(UnitKind::Chariot, 5)], (cx + 6, cy - 5), south);
    let at = w.units.get(king).unwrap().pos;
    w.tale().places.push(Place { name: 0, at, r: 13 });

    // Qadesh on its mound between the waters, faithful to Hatti.
    let (qx, qy) = CITY;
    w.raise(HATTI, BuildingKind::Palace, qx - 2, qy - 2);
    for (dx, dy) in [(-6, -4), (4, -6), (5, 4), (-6, 4), (0, 6), (-1, -7)] {
        w.raise(HATTI, BuildingKind::Dwelling, qx + dx, qy + dy);
    }
    w.raise(HATTI, BuildingKind::Watchtower, qx + 5, qy - 1);
    w.raise(HATTI, BuildingKind::Watchtower, qx - 7, qy);
    w.ring_of(HATTI, Rect { x0: qx - 9, y0: qy - 9, x1: qx + 8, y1: qy + 9 }, |_, _| false, &[(qx - 9, qy - 2), (qx, qy + 9)]);
    w.muster(HATTI, &[(UnitKind::Archer, 6)], (qx, qy + 4), CAMP);

    // Muwatalli and the foot he never sent.
    w.enter(MUWATALLI, HATTI, UnitKind::King, LAIR, CITY);
    let foot = [(UnitKind::RoyalGuard, 6), (UnitKind::Spearman, w.grade(26)), (UnitKind::Swordsman, w.grade(14))];
    w.muster(HATTI, &foot, (LAIR.0 + 2, LAIR.1), CITY);
    let band = charge(w, 12, 7, 0);
    w.tale().band = band;

    let re = [(UnitKind::Spearman, 14), (UnitKind::Levy, 12), (UnitKind::Archer, 8)];
    let re = w.muster(RE, &re, (47, 108), CAMP);
    w.send(RE, re, V2::tile(45, 62), false);
    w.count(SAVE, 0, MEN);
    for g in [KING, HOLD] {
        w.mark(g, Mark::Open);
    }
}

/// Chariots by the ford, ready to cross.
fn charge(w: &mut World, heavy: i32, light: i32, allies: i32) -> Vec<Id> {
    let who = [(UnitKind::HeavyChariot, w.grade(heavy)), (UnitKind::Chariot, w.grade(light)), (UnitKind::Maryannu, w.grade(allies))];
    let band = w.muster(HATTI, &who, (LAIR.0 - 8, LAIR.1 + 12), (57, 82));
    w.tale().memo[SENT] += band.len() as i32;
    band
}

fn chariot(u: &Unit) -> bool {
    u.owner == HATTI && u.kind.def().class == Class::Rider && u.kind != UnitKind::King
}

fn turn(w: &mut World) {
    let t = w.tick;
    if !w.lives(RAMSES) {
        return w.lost(KING);
    }
    if t.is_multiple_of(10) {
        welcome(w);
    }
    if t.is_multiple_of(40) && w.stage() >= 2 {
        // Every chariot over the river hunts. The city's bowmen stay on their walls.
        w.hunt(HATTI, chariot);
    }
    if t == sec(2) {
        w.say(0);
    }
    if t == sec(20) {
        w.say(1);
    }
    if t == sec(30) {
        w.say(2);
    }
    let here = w.here();
    match w.stage() {
        0 if t >= sec(16) => {
            let band = std::mem::take(&mut w.tale().band);
            let re = w.units.iter().filter(|u| u.owner == RE).map(|u| u.pos).max_by_key(|p| -p.y).unwrap_or(V2::tile(46, 80));
            w.send(HATTI, band, V2::new(re.x, re.y.min(80 * ONE)), true);
            w.go(1);
        }
        1 => {
            let near = w.units.iter().filter(|u| u.owner == RE).any(|r| r.hp < r.max_hp) || here > sec(50);
            if near {
                w.say(3);
                w.mark(SAVE, Mark::Open);
                let all: Vec<Id> = w.units.iter().filter(|u| u.owner == RE).map(|u| u.id).collect();
                w.send(RE, all, V2::tile(CAMP.0, CAMP.1 + 6), false);
                w.go(2);
            }
        }
        2 => {
            if here == sec(12) {
                // Part of them swing round and come at the camp from the west.
                let all: Vec<Id> = w.units.iter().filter(|u| chariot(u)).map(|u| u.id).collect();
                let (round, on): (Vec<Id>, Vec<Id>) = all.iter().enumerate().fold((vec![], vec![]), |mut a, (i, id)| {
                    if i % 3 == 0 { a.0.push(*id) } else { a.1.push(*id) }
                    a
                });
                w.send(HATTI, round, V2::tile(CAMP.0 - 16, CAMP.1), true);
                w.send(HATTI, on, V2::tile(CAMP.0, CAMP.1), true);
                w.say(4);
                let end = w.tick + sec(HELP - 12);
                w.tale().clock = Some((0, end));
            }
            if here == sec(24) {
                // The men of Amun saw Re come in broken, and most of them ran as well.
                let run: Vec<Id> = w.units.iter().filter(|u| u.owner == 0 && u.kind == UnitKind::Spearman).map(|u| u.id).take(9).collect();
                for id in &run {
                    w.units.get_mut(*id).unwrap().owner = RE;
                }
                w.send(RE, run.clone(), V2::tile(CAMP.0 + 4, 4), false);
                w.tale().band = run;
                w.say(8);
            }
            if here == sec(70) || here == sec(120) {
                let band = charge(w, 7, 3, 2);
                w.send(HATTI, band, V2::tile(CAMP.0, CAMP.1), true);
            }
            if here == sec(HELP) {
                w.tale().clock = None;
                // Whoever they were, the reliefs draw them as Egyptians.
                let men = [(UnitKind::Chariot, 6), (UnitKind::Spearman, 10), (UnitKind::Archer, 8)];
                let band = w.muster(0, &men, (3, 33), CAMP);
                w.send(0, band, V2::tile(CAMP.0 - 14, CAMP.1), true);
                w.say(5);
                w.mark(HOLD, Mark::Done);
                w.mark(DRIVE, Mark::Open);
                w.go(3);
            }
        }
        3 => {
            if here == sec(14) {
                let back: Vec<Id> = std::mem::take(&mut w.tale().band).into_iter().filter(|i| w.units.get(*i).is_some()).collect();
                if !back.is_empty() {
                    for id in &back {
                        w.units.get_mut(*id).unwrap().owner = 0;
                    }
                    w.send(0, back, V2::tile(CAMP.0 + 4, CAMP.1 - 6), false);
                    w.say(9);
                }
            }
            if here == sec(35) {
                let band = charge(w, 16, 6, 6);
                w.send(HATTI, band, V2::tile(CAMP.0, CAMP.1 + 12), true);
                w.say(6);
            }
            if here == sec(100) {
                let band = charge(w, 9, 3, 0);
                w.send(HATTI, band, V2::tile(CAMP.0, CAMP.1 + 12), true);
                w.tale().memo[ALL_SENT] = 1;
            }
            if here == sec(115) {
                let men = [(UnitKind::Spearman, 12), (UnitKind::NubianBowman, 6), (UnitKind::Chariot, 4)];
                let band = w.muster(0, &men, (48, 114), CAMP);
                w.send(0, band, V2::tile(44, 66), true);
                w.say(7);
            }
        }
        4 if here == sec(5) => w.told(),
        _ => {}
    }
    if w.stage() == 3 && t.is_multiple_of(10) {
        let left = w.count_of(chariot);
        let memo = w.story.as_ref().unwrap().memo;
        w.count(DRIVE, memo[SENT] - left, memo[SENT]);
        if memo[ALL_SENT] == 1 && left == 0 && here > sec(118) {
            w.say(10);
            w.mark(DRIVE, Mark::Done);
            if w.is(SAVE, Mark::Open) {
                w.mark(SAVE, Mark::Failed);
            }
            w.go(4);
        }
    }
}

/// Men of Re who come in among the shields take their orders from the king again.
fn welcome(w: &mut World) {
    if w.stage() < 2 {
        return;
    }
    let c = V2::tile(CAMP.0, CAMP.1);
    let fled = w.story.as_ref().unwrap().band.clone();
    let inside: Vec<Id> = w.units.iter().filter(|u| u.owner == RE && u.pos.dist(c) < 11 * ONE && !fled.contains(&u.id)).map(|u| u.id).collect();
    for id in inside {
        let u = w.units.get_mut(id).unwrap();
        u.owner = 0;
        u.begin(crate::units::Order::Idle);
        w.tale().memo[SAVED] += 1;
        let n = w.story.as_ref().unwrap().memo[SAVED];
        w.count(SAVE, n.min(MEN), MEN);
        if n >= MEN && w.is(SAVE, Mark::Open) {
            w.mark(SAVE, Mark::Done);
        }
    }
}
