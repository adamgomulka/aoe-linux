//! The first campaign of Tiglath-Pileser I, from his own annals as Olmstead reads them: over
//! Mount Kashiari against the Mushki and their five kings, and on across the Tigris.

use super::*;
use crate::map::{NodeKind, Plan, away, draw};

const TIGLATH: u8 = 0;
/// The five kings follow him in the cast.
const FIRST: u8 = 1;
const LORD: u8 = 6;
const MUSHKI: u8 = 1;

const CAMP: (i32, i32) = (64, 112);
/// Where each of the five has his town, nearest first.
const TOWNS: [(i32, i32); 5] = [(30, 66), (96, 68), (62, 54), (22, 38), (104, 40)];
const FORT: (i32, i32) = (66, 12);

const KING: usize = 0;
const FIVE: usize = 1;
const SHERESHE: usize = 2;
const SPOIL: usize = 3;

const RAID: usize = 0;
const TOLD: usize = 1;

pub static TALE: TaleDef = TaleDef {
    name: "Over Mount Kashiari",
    year: "About 1114 BC",
    place: "The upper Tigris",
    civ: Civ::Assyria,
    lead: "the Assyrians",
    face: UnitKind::King,
    brief: "The great kingdoms are gone, and new peoples are moving into their lands. For a generation or two the Mushki have held the country beyond the mountains, copper mines and all. Now they have come down into Qummuh with five kings and, by Assyria's count, twenty thousand men. Tiglath-Pileser has sat on the throne of Ashur for a few weeks. He is crossing Mount Kashiari to meet them.",
    advice: "Your camp can train soldiers, but it digs and grows nothing. Pay for the war with plunder: every building you pull down gives up part of its worth. The five kings will not wait for you forever.",
    goals: &[
        GoalDef { text: "Tiglath-Pileser must live", must: true },
        GoalDef { text: "Defeat the five kings of the Mushki", must: true },
        GoalDef { text: "Cross the Tigris and take Shereshe", must: true },
        GoalDef { text: "Bring home the spoil of every town", must: false },
    ],
    lines: &[
        Line { who: "Tiglath-Pileser", face: UnitKind::King, civ: Some(Civ::Assyria), text: "There are two ways through the mountain, one to the west and one to the east. They will not be looking for us so early in the year." },
        Line { who: "Captain", face: UnitKind::Sapper, civ: Some(Civ::Assyria), text: "One of the five is down. His men are running for the next town." },
        Line { who: "Captain", face: UnitKind::Sapper, civ: Some(Civ::Assyria), text: "Raiders, coming over the pass for our camp!" },
        Line { who: "Captain", face: UnitKind::Sapper, civ: Some(Civ::Assyria), text: "All five are beaten. The people of Qummuh are fleeing over the Tigris to the fortress of Shereshe, and the Qurhi are coming down out of the hills to help them." },
        Line { who: "Tiglath-Pileser", face: UnitKind::King, civ: Some(Civ::Assyria), text: "Then we cross too. Cut a road with axes if there is none." },
        Line { who: "Captain", face: UnitKind::Sapper, civ: Some(Civ::Assyria), text: "Shereshe has fallen, and Kili-Teshub, chief of the Qurhi, is taken, with his gods of gold and silver and a hundred and eighty bronze vessels." },
        Line { who: "Captain", face: UnitKind::Sapper, civ: Some(Civ::Assyria), text: "Fresh troops from Ashur, my lord." },
    ],
    clocks: &["They strike back in"],
    cast: &["Tiglath-Pileser I", "King of the Mushki", "King of the Mushki", "King of the Mushki", "King of the Mushki", "King of the Mushki", "Kili-Teshub"],
    places: &["Shereshe"],
    sides: &["The Mushki"],
    won: "Qummuh belongs to Ashur again, and its people pay tribute. This is the first year of the reign.",
    lost: "The king of Assyria lies on the mountain, and the Mushki come down into the plain.",
    after: "Tiglath-Pileser fought on nearly every border he had. He took a hundred and twenty chariots from the Kaska, marched against the Aramaeans again and again, and reached the Mediterranean. The numbers in his annals are his own. Assyria came through the collapse better than most, but after him it too shrank back for more than a century.",
    town: true,
    begin, turn, set,
};

fn set() -> Set {
    let tigris = [(-4.0, 20.0), (24.0, 24.0), (50.0, 27.0), (78.0, 25.0), (104.0, 22.0), (132.0, 28.0)];
    let ridge = [(-6.0, 88.0), (30.0, 85.0), (64.0, 90.0), (98.0, 86.0), (134.0, 84.0)];
    let pass = |x: f32| ((x - 26.0).abs().min((x - 100.0).abs()) / 5.0).min(1.0);
    let wet = |x: f32, y: f32| 3.2 - away(x, y, &tigris);
    let hill = |x: f32, y: f32| {
        let k = (1.0 - away(x, y, &ridge) / 13.0).max(0.0);
        7.0 * k * k * (3.0 - 2.0 * k) * (0.25 + 0.75 * pass(x)) + 6.0 * ((14.0 - y) / 14.0).max(0.0) * (1.0 - 0.8 * mound(x, y, (66.0, 12.0), 16.0))
    };
    let wood = |x: f32, y: f32| {
        let k = 1.0 - away(x, y, &ridge) / 9.0;
        let clear = TOWNS.iter().chain([&FORT, &CAMP]).map(|t| mound(x, y, (t.0 as f32, t.1 as f32), 15.0)).fold(0.0, f32::max);
        let north = ((18.0 - y) / 10.0).clamp(0.0, 0.8);
        if clear > 0.15 || k > 0.0 && pass(x) < 0.9 { 0.0 } else if k > 0.0 { 1.0 } else { north.max(0.2) }
    };
    let fords = [(34.0, 25.0, 4.2), (66.0, 26.5, 4.6), (100.0, 22.5, 4.2)];
    let mut map = draw(LANDS[0], 128, 1114, &Plan { wet: &wet, fords: &fords, hill: &hill, wood: &wood, lush: &|_, y| if y > 92.0 { 0.35 } else { 0.6 } });
    map.starts = vec![CAMP, TOWNS[2]];
    for (x, y) in [(46, 42), (84, 50), (44, 78), (114, 58)] {
        map.patch(NodeKind::Vein, x, y, 5);
    }
    Set { map, seats: vec![Civ::Assyria, Civ::Hatti] }
}

fn begin(w: &mut World) {
    w.endow(0, Era::Great, [700, 400, 200, 500], &[Tech::ForgedBlades, Tech::TinBronze, Tech::HideArmour, Tech::ReedArrows, Tech::HorseBreeding]);
    w.endow(MUSHKI, Era::Great, [0; 4], &[Tech::ForgedBlades]);
    let (cx, cy) = CAMP;
    w.raise(0, BuildingKind::Tent, cx - 1, cy - 2);
    w.raise(0, BuildingKind::MusterYard, cx - 9, cy + 2);
    w.raise(0, BuildingKind::BowLodge, cx + 7, cy + 2);
    w.raise(0, BuildingKind::Stables, cx - 1, cy + 7);
    for i in 0..9 {
        w.raise(0, BuildingKind::Dwelling, cx - 13 + i * 3, cy + 12);
    }
    w.raise(0, BuildingKind::Watchtower, cx - 8, cy - 6);
    w.raise(0, BuildingKind::Watchtower, cx + 8, cy - 6);
    let north = (cx, cy - 40);
    w.enter(TIGLATH, 0, UnitKind::King, (cx, cy - 6), north);
    w.muster(0, &[(UnitKind::Swordsman, 12), (UnitKind::Spearman, 8), (UnitKind::Sapper, 6)], (cx, cy - 10), north);
    w.muster(0, &[(UnitKind::Archer, 10)], (cx + 8, cy - 11), north);
    w.muster(0, &[(UnitKind::Chariot, 6), (UnitKind::Outrunner, 2)], (cx - 10, cy - 11), north);

    for (i, (x, y)) in TOWNS.into_iter().enumerate() {
        town(w, i as i32, (x, y));
        w.enter(FIRST + i as u8, MUSHKI, UnitKind::King, (x, y + 4), CAMP);
        let men = [(UnitKind::Swordsman, w.grade(4 + i as i32)), (UnitKind::LandRaider, w.grade(6 + 2 * i as i32)), (UnitKind::Archer, w.grade(4 + i as i32))];
        w.muster(MUSHKI, &men, (x, y + 6), CAMP);
        // Their own king is no Ramses.
        let id = w.person(FIRST + i as u8).unwrap();
        let u = w.units.get_mut(id).unwrap();
        (u.hp, u.max_hp) = (260, 260);
    }
    // Shereshe, behind stakes on its hill.
    let (fx, fy) = FORT;
    w.raise(MUSHKI, BuildingKind::Palace, fx - 2, fy - 4);
    for (dx, dy) in [(-7, -3), (4, -4), (-7, 1), (5, 0)] {
        w.raise(MUSHKI, BuildingKind::Dwelling, fx + dx, fy + dy);
    }
    w.raise(MUSHKI, BuildingKind::Watchtower, fx - 5, fy + 4);
    w.raise(MUSHKI, BuildingKind::Watchtower, fx + 3, fy + 4);
    w.ring_of(MUSHKI, Rect { x0: fx - 9, y0: fy - 7, x1: fx + 9, y1: fy + 7 }, |_, _| false, &[(fx, fy + 7), (fx - 1, fy + 7)]);
    let of = w.bldgs.iter().filter(|b| b.owner == MUSHKI && b.kind != BuildingKind::Palisade && b.kind != BuildingKind::Gate).count() as i32;
    w.count(SPOIL, 0, of);
    w.count(FIVE, 0, 5);
    w.tale().memo[RAID] = 300;
    for g in [KING, FIVE, SPOIL] {
        w.mark(g, Mark::Open);
    }
}

fn town(w: &mut World, i: i32, (x, y): (i32, i32)) {
    w.raise(MUSHKI, BuildingKind::Tent, x - 1, y - 2);
    let homes = [(-6, -3), (4, -4), (-6, 2), (5, 1), (-2, -7), (2, 4)];
    for (dx, dy) in homes.into_iter().take(3 + i as usize / 2) {
        w.raise(MUSHKI, BuildingKind::Dwelling, x + dx, y + dy);
    }
    w.raise(MUSHKI, BuildingKind::Storehouse, x + 7, y - 2);
    w.raise(MUSHKI, if i % 2 == 0 { BuildingKind::MusterYard } else { BuildingKind::Smithy }, x - 10, y - 1);
}

fn turn(w: &mut World) {
    let t = w.tick;
    if t == sec(3) {
        w.say(0);
    }
    if !t.is_multiple_of(10) {
        return;
    }
    if !w.lives(TIGLATH) {
        return w.lost(KING);
    }
    let down = (0..5).filter(|k| !w.lives(FIRST + k)).count() as i32;
    let told = w.story.as_ref().unwrap().memo[TOLD];
    if down > told {
        w.tale().memo[TOLD] = down;
        w.count(FIVE, down, 5);
        if told == 0 && down < 5 {
            w.say(1);
        }
        if down == 4 {
            w.muster(0, &[(UnitKind::Ram, 2)], (CAMP.0, CAMP.1 + 10), CAMP);
        }
    }
    if t.is_multiple_of(sec(210)) && w.count_of(|u| u.owner == 0) < 60 {
        // Ashur makes good what the king has lost.
        w.muster(0, &[(UnitKind::Swordsman, 5), (UnitKind::Archer, 3), (UnitKind::Chariot, 1)], (CAMP.0, CAMP.1 + 10), CAMP);
        w.say(6);
    }
    let of = w.story.as_ref().unwrap().goals[SPOIL].of;
    let left = w.bldgs.iter().filter(|b| b.owner == MUSHKI && b.kind != BuildingKind::Palisade && b.kind != BuildingKind::Gate).count() as i32;
    w.count(SPOIL, of - left, of);
    if left == 0 {
        w.mark(SPOIL, Mark::Done);
    }
    match w.stage() {
        0 => {
            let next = sec(w.story.as_ref().unwrap().memo[RAID] as u32);
            w.tale().clock = Some((0, next));
            if t >= next {
                w.tale().memo[RAID] += 170;
                raid(w);
            }
            if down == 5 {
                w.mark(FIVE, Mark::Done);
                w.mark(SHERESHE, Mark::Open);
                w.say(3);
                w.tale().clock = None;
                w.tale().places.push(Place { name: 0, at: V2::tile(FORT.0, FORT.1), r: 10 });
                let (fx, fy) = FORT;
                w.enter(LORD, MUSHKI, UnitKind::King, (fx, fy + 3), CAMP);
                let men = [(UnitKind::Spearman, w.grade(10)), (UnitKind::Archer, w.grade(10)), (UnitKind::Swordsman, w.grade(8))];
                w.muster(MUSHKI, &men, (fx, fy + 4), CAMP);
                // The Qurhi, down from the hills on the far bank.
                let hill = [(UnitKind::LandRaider, w.grade(18)), (UnitKind::Slinger, w.grade(8))];
                let band = w.muster(MUSHKI, &hill, (110, 8), FORT);
                w.send(MUSHKI, band, V2::tile(FORT.0 + 6, FORT.1 + 12), true);
                w.go(1);
            }
        }
        1 => {
            if w.here() == sec(6) {
                w.say(4);
            }
            if w.here().is_multiple_of(sec(150)) && w.lives(LORD) {
                let band = w.muster(MUSHKI, &[(UnitKind::LandRaider, w.grade(10)), (UnitKind::Slinger, w.grade(4))], (110, 8), FORT);
                w.send(MUSHKI, band, V2::tile(CAMP.0, CAMP.1), true);
            }
            let hall = w.bldgs.iter().any(|b| b.owner == MUSHKI && b.kind == BuildingKind::Palace);
            if !hall && let Some(lord) = w.person(LORD).filter(|_| w.lives(LORD) && w.here().is_multiple_of(200)) {
                // Nowhere left to go but at the enemy.
                let king = w.person(TIGLATH).and_then(|k| w.units.get(k)).map_or(V2::tile(CAMP.0, CAMP.1), |k| k.pos);
                w.send(MUSHKI, vec![lord], king, true);
            }
            if !w.lives(LORD) && !hall {
                w.say(5);
                w.mark(SHERESHE, Mark::Done);
                if w.is(SPOIL, Mark::Open) {
                    w.mark(SPOIL, Mark::Failed);
                }
                w.go(2);
            }
        }
        _ if w.here() >= sec(5) => w.told(),
        _ => {}
    }
}

/// The furthest king still alive sends men over the pass, more of them every time.
fn raid(w: &mut World) {
    let n = (w.story.as_ref().unwrap().memo[RAID] - 470) / 170;
    let Some(k) = (0..5u8).rev().find(|k| w.lives(FIRST + k)) else { return };
    let (x, y) = TOWNS[k as usize];
    let men = [(UnitKind::LandRaider, w.grade(7 + 2 * n)), (UnitKind::Archer, w.grade(2 + n)), (UnitKind::Chariot, w.grade(1 + n / 2))];
    let band = w.muster(MUSHKI, &men, (x, y + 7), CAMP);
    w.send(MUSHKI, band, V2::tile(CAMP.0, CAMP.1), true);
    if w.story.as_ref().unwrap().memo[RAID] < 600 {
        w.say(2);
    }
}
