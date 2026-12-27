//! Thutmose III at Megiddo, from the annals he had carved at Karnak, in Breasted's translation:
//! the council at Yehem, the narrow road through Aruna, the battle before the city, the siege.

use super::*;
use crate::map::{Plan, away, draw};
use crate::units::Order;

const THUTMOSE: u8 = 0;
const QADESH: u8 = 1;
const PRINCE: u8 = 2;
const CANAAN: u8 = 1;

const YEHEM: (i32, i32) = (30, 100);
const ARUNA: (i32, i32) = (48, 75);
const QINA: (i32, i32) = (74, 51);
const CITY: (i32, i32) = (89, 30);
/// Where their two wings wait: at the end of the wide road north, and at Taanach.
const NORTH: (i32, i32) = (34, 19);
const SOUTH: (i32, i32) = (107, 74);
/// A hollow in the hills beside the road.
const HOLLOW: (i32, i32) = (37, 64);

const ROADS: [&[(f32, f32)]; 3] = [
    &[(30.0, 100.0), (12.0, 76.0), (8.0, 48.0), (16.0, 30.0), (34.0, 18.0), (60.0, 20.0), (76.0, 28.0)],
    &[(30.0, 100.0), (40.0, 85.0), (48.0, 75.0), (55.0, 65.0), (62.0, 58.0), (72.0, 49.0)],
    &[(30.0, 100.0), (56.0, 109.0), (82.0, 107.0), (98.0, 95.0), (108.0, 79.0), (103.0, 64.0), (92.0, 52.0)],
];

const KING: usize = 0;
const BROOK: usize = 1;
const FIELD: usize = 2;
const GATE: usize = 3;
const TOWN: usize = 4;

const HOST: usize = 0;
const GUESSED: usize = 1;
const STRUCK: usize = 2;
const COME: usize = 3;

/// Seconds until they guess which road the king has taken.
const GUESS: u32 = 240;
/// Men who must be through before the king is.
const THROUGH: i32 = 35;
/// Seconds the walls stay empty after the battle, and the men it takes to use them.
const OPEN: u32 = 80;
const MEN: i32 = 10;
/// Seconds the city can go hungry.
const HUNGER: u32 = 240;

pub static TALE: TaleDef = TaleDef {
    name: "The Road through Aruna",
    year: "1479 BC",
    place: "Megiddo, in Canaan",
    civ: Civ::Egypt,
    lead: "the Egyptians",
    face: UnitKind::King,
    brief: "Hatshepsut is dead, and Thutmose III rules alone at last. The king of Qadesh has gathered the princes of Canaan and Syria at Megiddo, on the far side of the hills. Three roads lead there. Two are wide, and come out north of the city and south of it at Taanach. The third goes straight through Aruna, so narrow that an army must walk it horse behind horse.",
    advice: "Their two wings are guarding the wide roads. Take the narrow one and you come out between them, but do not linger. A wing beaten before the other arrives is a battle half won.",
    goals: &[
        GoalDef { text: "Thutmose must live", must: true },
        GoalDef { text: "Bring the king and his men through to the brook of Qina", must: true },
        GoalDef { text: "Break the princes' army before the city", must: true },
        GoalDef { text: "Get ten men inside while the walls are empty", must: false },
        GoalDef { text: "Take Megiddo", must: true },
    ],
    lines: &[
        Line { who: "Officer", face: UnitKind::Spearman, civ: Some(Civ::Egypt), text: "They say the enemy is waiting at the end of it, my lord. It will be horse behind horse and man behind man. Will our front be fighting while our rear still stands here?" },
        Line { who: "Officer", face: UnitKind::Spearman, civ: Some(Civ::Egypt), text: "There are two other roads, one by Taanach and one to the north. Go by whichever you like, but do not make us take the hard one." },
        Line { who: "Thutmose", face: UnitKind::King, civ: Some(Civ::Egypt), text: "I am going through Aruna. If I take another road, they will say I am afraid of them. Follow me, or go your own way." },
        Line { who: "Officer", face: UnitKind::Spearman, civ: Some(Civ::Egypt), text: "Men in the trees behind us! Protect the rear, my lord, until everyone is through." },
        Line { who: "Officer", face: UnitKind::Spearman, civ: Some(Civ::Egypt), text: "There is nobody here! One wing is at Taanach and the other in the north, and the city lies open between them." },
        Line { who: "Watchman", face: UnitKind::NubianBowman, civ: Some(Civ::Egypt), text: "The tent is up by the brook. Be steady, be watchful. Both wings have turned round and are coming back." },
        Line { who: "Scout", face: UnitKind::Outrunner, civ: Some(Civ::Egypt), text: "They have guessed our road. They are leaving their posts to meet us where it ends." },
        Line { who: "Officer", face: UnitKind::Spearman, civ: Some(Civ::Egypt), text: "They are running! They have left their horses and their chariots of gold and silver, and the people on the walls are hauling them up by their clothes. At the gate, now!" },
        Line { who: "Officer", face: UnitKind::Spearman, civ: Some(Civ::Egypt), text: "Our men have stopped to strip the dead, my lord, and the walls are full again." },
        Line { who: "Thutmose", face: UnitKind::King, civ: Some(Civ::Egypt), text: "Every chief of the north is shut up in there. Taking Megiddo is taking a thousand cities. Cut down their trees and build a wall around it." },
        Line { who: "Officer", face: UnitKind::Spearman, civ: Some(Civ::Egypt), text: "The wall is closed. Nobody goes out now, except to give himself up. They will try to break it." },
        Line { who: "Officer", face: UnitKind::Spearman, civ: Some(Civ::Egypt), text: "They have had enough. The chiefs are coming out on their bellies, to smell the ground before you and ask for the breath of their nostrils." },
        Line { who: "Officer", face: UnitKind::Spearman, civ: Some(Civ::Egypt), text: "We are in, before they could shut the gates! Find the princes. The rest will not fight without them." },
        Line { who: "Officer", face: UnitKind::Spearman, civ: Some(Civ::Egypt), text: "The last of the column is through from Aruna, my lord. They ask where to dig." },
    ],
    clocks: &["They guess your road in", "The walls are manned again in", "Hunger opens the gates in"],
    cast: &["Thutmose III", "King of Qadesh", "King of Megiddo"],
    places: &["Aruna", "The brook of Qina", "The road to Taanach", "The northern road"],
    sides: &["The princes of Canaan"],
    won: "Megiddo is yours, and with it every chief of the northern lands. The scribes are already counting the horses.",
    lost: "The king has fallen among the hills, and Canaan belongs to Qadesh.",
    after: "The real army did stop to plunder, and paid for it with a siege of seven months. The scribes counted 924 chariots and 2,041 mares among the spoil, but only 340 prisoners. Thutmose marched north again almost every year for two decades. In 1918 General Allenby sent his cavalry through the same pass, having read about it.",
    town: false,
    begin, turn, set,
};

fn set() -> Set {
    let ridge = [(-8.0, 19.0), (64.0, 64.0), (136.0, 109.0)];
    let brook = [(77.0, 62.0), (86.0, 57.0), (102.0, 52.0), (119.0, 36.0)];
    let kishon = [(134.0, 52.0), (119.0, 34.0), (109.0, 12.0), (100.0, -6.0)];
    let wet = move |x: f32, y: f32| (2.6 - away(x, y, &kishon)).max((1.3 - away(x, y, &brook)).min(0.3));
    // How far off the roads a place is, less the width of each.
    let off = |x: f32, y: f32| (away(x, y, ROADS[0]) - 4.2).min(away(x, y, ROADS[1]) - 1.9).min(away(x, y, ROADS[2]) - 4.2);
    let round = |x: f32, y: f32, c: (f32, f32), r: f32| ((x - c.0).powi(2) + (y - c.1).powi(2)).sqrt() - r;
    let hollow = move |x: f32, y: f32| (away(x, y, &[(37.0, 64.0), (47.0, 74.0)]) - 1.6).min(round(x, y, (37.0, 64.0), 3.6));
    let glade = move |x: f32, y: f32| round(x, y, (48.0, 75.0), 4.6).min(round(x, y, (76.0, 50.0), 9.5));
    let hill = move |x: f32, y: f32| {
        let k = (1.0 - away(x, y, &ridge) / 21.0).max(0.0);
        6.5 * k * k * (3.0 - 2.0 * k) * (0.35 + 0.65 * (off(x, y).max(0.0) / 6.0).min(1.0)) + 1.2 * mound(x, y, (89.0, 30.0), 15.0)
    };
    let wood = move |x: f32, y: f32| {
        let k = away(x, y, &ridge);
        if off(x, y).min(hollow(x, y)).min(glade(x, y)) < 0.0 {
            0.0
        } else if k < 17.0 {
            1.0
        } else if mound(x, y, (86.0, 36.0), 34.0) > 0.05 || mound(x, y, (30.0, 100.0), 18.0) > 0.0 {
            0.0
        } else {
            0.16
        }
    };
    let lush = |x: f32, y: f32| if y < 20.0 + 0.62 * x { 0.78 } else { 0.42 };
    let mut map = draw(LANDS[0], 128, 1479, &Plan { wet: &wet, fords: &[(115.0, 25.0, 4.0)], hill: &hill, wood: &wood, lush: &lush });
    map.starts = vec![YEHEM, CITY];
    Set { map, seats: vec![Civ::Egypt, Civ::Canaan] }
}

fn walls() -> Rect {
    Rect { x0: CITY.0 - 8, y0: CITY.1 - 8, x1: CITY.0 + 8, y1: CITY.1 + 8 }
}
/// The city's own gates, towards the brook and towards the northern road.
const GATES: [(i32, i32); 2] = [(CITY.0 - 1, CITY.1 + 8), (CITY.0 - 8, CITY.1 + 1)];

fn begin(w: &mut World) {
    w.endow(0, Era::Great, [0; 4], &[Tech::ForgedBlades, Tech::HideArmour, Tech::ReedArrows]);
    w.endow(CANAAN, Era::Great, [0; 4], &[Tech::ReedArrows]);
    let (x, y) = YEHEM;
    w.raise(0, BuildingKind::Tent, x - 5, y - 1);
    w.enter(THUTMOSE, 0, UnitKind::King, (x + 1, y - 1), ARUNA);
    w.muster(0, &[(UnitKind::Swordsman, 12)], (x + 4, y - 4), ARUNA);
    w.muster(0, &[(UnitKind::Spearman, 16)], (x + 1, y + 3), ARUNA);
    w.muster(0, &[(UnitKind::NubianBowman, 12), (UnitKind::Archer, 8)], (x - 6, y + 5), ARUNA);
    w.muster(0, &[(UnitKind::Chariot, 10), (UnitKind::Outrunner, 1)], (x + 9, y + 3), ARUNA);

    let (cx, cy) = CITY;
    w.raise(CANAAN, BuildingKind::Palace, cx - 2, cy - 3);
    for (dx, dy) in [(-6, -6), (-2, -7), (3, -6), (5, -2), (5, 2), (2, 4), (-6, -2), (-6, 4)] {
        w.raise(CANAAN, BuildingKind::Dwelling, cx + dx, cy + dy);
    }
    w.raise(CANAAN, BuildingKind::Watchtower, cx - 5, cy + 5);
    w.raise(CANAAN, BuildingKind::Watchtower, cx + 5, cy + 5);
    w.ring_of(CANAAN, walls(), |_, _| false, &GATES);
    w.muster(CANAAN, &[(UnitKind::Archer, w.grade(8)), (UnitKind::Spearman, w.grade(8))], (cx, cy + 3), QINA);
    w.enter(PRINCE, CANAAN, UnitKind::King, (cx - 3, cy + 3), QINA);
    // The king of Qadesh keeps his tent outside, on the plain.
    w.raise(CANAAN, BuildingKind::Tent, cx + 14, cy + 14);

    let wing = |w: &mut World, at: (i32, i32), face: (i32, i32)| {
        let men = [(UnitKind::Maryannu, w.grade(8)), (UnitKind::Chariot, w.grade(3)), (UnitKind::Spearman, w.grade(9)), (UnitKind::Archer, w.grade(6))];
        w.muster(CANAAN, &men, at, face)
    };
    let mut band = wing(w, NORTH, (12, 40));
    band.extend(wing(w, SOUTH, (98, 95)));
    band.push(w.enter(QADESH, CANAAN, UnitKind::King, (SOUTH.0, SOUTH.1 - 4), (98, 95)));
    w.tale().memo[HOST] = band.len() as i32;
    w.tale().band = band;
    w.muster(CANAAN, &[(UnitKind::Levy, w.grade(8)), (UnitKind::Slinger, w.grade(5))], HOLLOW, ARUNA);

    for (name, (x, y), r) in [(0, ARUNA, 4), (1, QINA, 5), (2, (98, 95), 4), (3, (12, 40), 4)] {
        w.tale().places.push(Place { name, at: V2::tile(x, y), r });
    }
    w.tale().clock = Some((0, sec(GUESS)));
    w.mark(KING, Mark::Open);
    w.mark(BROOK, Mark::Open);
}

fn memo(w: &World, k: usize) -> i32 {
    w.story.as_ref().unwrap().memo[k]
}
/// Their field army, as far as it still stands.
fn host(w: &World) -> Vec<Id> {
    w.story.as_ref().unwrap().band.iter().copied().filter(|i| w.units.get(*i).is_some_and(|u| u.hp > 0)).collect()
}

fn turn(w: &mut World) {
    let t = w.tick;
    if !w.lives(THUTMOSE) {
        return w.lost(KING);
    }
    for (at, line) in [(2, 0), (12, 1), (22, 2)] {
        if t == sec(at) {
            w.say(line);
        }
    }
    if !t.is_multiple_of(10) {
        return;
    }
    if w.stage() != 6 && !w.bldgs.iter().any(|b| b.owner == CANAAN && b.kind == BuildingKind::Palace) {
        taken(w);
    }
    let here = w.here();
    let king = w.person(THUTMOSE).and_then(|k| w.units.get(k)).map_or(V2::default(), |k| k.pos);
    match w.stage() {
        0 => {
            hollow(w);
            let band = host(w);
            let found = band.iter().any(|i| w.units.get(*i).is_some_and(|u| u.hp < u.max_hp));
            if memo(w, GUESSED) == 0 && (t >= sec(GUESS) || found) {
                w.tale().memo[GUESSED] = 1;
                w.tale().clock = None;
                w.say(6);
                // Found out at one end of the hills, or betrayed at the other.
                w.send(CANAAN, band, if found { king } else { V2::tile(QINA.0 + 4, QINA.1 - 4) }, true);
                w.mark(FIELD, Mark::Open);
            }
            if memo(w, GUESSED) == 1 && t >= sec(GUESS + 210) {
                // The king has not come to them, so they go to the king, with more men each time.
                let n = memo(w, COME);
                if t.is_multiple_of(sec(150)) {
                    w.tale().memo[COME] += 1;
                    let men = [(UnitKind::Maryannu, w.grade(3 + 2 * n)), (UnitKind::Spearman, w.grade(4 + 3 * n)), (UnitKind::Archer, w.grade(2 + 2 * n))];
                    w.muster(CANAAN, &men, (QINA.0 + 6, QINA.1 - 2), QINA);
                }
                if t.is_multiple_of(40) {
                    w.hunt(CANAAN, |u| !walls().has(u.pos.tx(), u.pos.ty()));
                }
            }
            let exit = V2::tile(QINA.0, QINA.1);
            let mine = w.count_of(|u| u.owner == 0);
            let (through, need) = (w.count_of(|u| u.owner == 0 && u.pos.dist(exit) < 12 * ONE), THROUGH.min(mine));
            w.count(BROOK, through.min(need), need);
            if through >= need && king.dist(exit) < 7 * ONE {
                w.mark(BROOK, Mark::Done);
                w.mark(FIELD, Mark::Open);
                w.tale().clock = None;
                if memo(w, GUESSED) == 0 {
                    w.say(4);
                }
                w.go(1);
            }
        }
        1 => {
            hollow(w);
            if here == sec(8) {
                let (x, y) = QINA;
                let spot = [(1, 1), (3, 0), (2, -4), (5, -2), (-2, 1)].into_iter().map(|(a, b)| (x + a, y + b)).find(|(x, y)| w.map.fits(BuildingKind::Tent, Rect::sized(*x, *y, BuildingKind::Tent.def().size)));
                if let Some((x, y)) = spot {
                    w.found(0, BuildingKind::Tent, x, y, true);
                }
            }
            if here >= sec(35) || memo(w, GUESSED) == 1 {
                w.say(5);
                let band = host(w);
                w.send(CANAAN, band, V2::tile(QINA.0 + 2, QINA.1 - 2), true);
                w.go(2);
            }
        }
        2 => {
            hollow(w);
            let all = memo(w, HOST);
            let left = host(w).len() as i32;
            let need = all * 7 / 10;
            w.count(FIELD, (all - left).min(need), need);
            if t.is_multiple_of(40) {
                w.hunt(CANAAN, |u| !walls().has(u.pos.tx(), u.pos.ty()));
            }
            if all - left >= need {
                w.mark(FIELD, Mark::Done);
                w.mark(GATE, Mark::Open);
                w.mark(TOWN, Mark::Open);
                w.count(GATE, 0, MEN);
                w.say(7);
                let end = t + sec(OPEN);
                w.tale().clock = Some((1, end));
                // Nobody has barred the gates properly.
                for b in w.bldgs.iter_mut().filter(|b| b.owner == CANAAN && b.kind == BuildingKind::Gate) {
                    b.hp = b.max_hp / 2;
                }
                w.go(3);
            }
        }
        3 => {
            haul(w);
            for b in w.bldgs.iter_mut().filter(|b| b.owner == CANAAN && b.kind == BuildingKind::Watchtower) {
                b.cooldown = 30;
            }
            let inside = w.count_of(|u| u.owner == 0 && walls().grow(-1).has(u.pos.tx(), u.pos.ty()));
            w.count(GATE, inside.min(MEN), MEN);
            if inside >= MEN {
                w.say(12);
                w.mark(GATE, Mark::Done);
                w.tale().clock = None;
                w.go(7);
            } else if here >= sec(OPEN) {
                w.mark(GATE, Mark::Failed);
                w.tale().clock = None;
                w.say(8);
                for b in w.bldgs.iter_mut().filter(|b| b.owner == CANAAN && b.kind == BuildingKind::Gate) {
                    b.hp = b.max_hp;
                }
                w.go(4);
            }
        }
        4 => {
            haul(w);
            if here == sec(8) {
                w.say(9);
                w.map.clear(walls().grow(6));
            }
            if here == sec(14) {
                let men = [(UnitKind::Spearman, 10), (UnitKind::NubianBowman, 6), (UnitKind::Chariot, 2)];
                let last = w.muster(0, &men, (62, 58), QINA);
                w.send(0, last, V2::tile(QINA.0, QINA.1), false);
                w.say(13);
            }
            if here > sec(10) && besiege(w, 2) {
                w.say(10);
                let end = t + sec(HUNGER);
                w.tale().clock = Some((2, end));
                w.go(5);
            }
        }
        5 => {
            if t.is_multiple_of(100) {
                besiege(w, 1);
            }
            if let Some(n) = [35, 95, 150, 200].iter().position(|s| here == sec(*s)) {
                // Everyone who can still stand goes for the wall.
                let n = n as i32;
                let men = [(UnitKind::Spearman, w.grade(5 + n)), (UnitKind::Archer, w.grade(4 + n)), (UnitKind::Maryannu, w.grade(n))];
                w.muster(CANAAN, &men, (CITY.0 - 3, CITY.1 + 4), QINA);
                w.hunt(CANAAN, |u| u.kind != UnitKind::King);
            } else if t.is_multiple_of(40) {
                w.hunt(CANAAN, |u| !walls().has(u.pos.tx(), u.pos.ty()));
            }
            if here >= sec(HUNGER) {
                w.say(11);
                taken(w);
            }
        }
        6 if here >= sec(6) => w.told(),
        7 => {
            // House to house. The rest give up once their princes are taken.
            haul(w);
            let left = w.count_of(|u| u.owner == CANAAN && walls().has(u.pos.tx(), u.pos.ty()));
            if t.is_multiple_of(40) {
                w.hunt(CANAAN, |_| true);
            }
            if left == 0 || !w.lives(QADESH) && !w.lives(PRINCE) {
                taken(w);
                w.say(11);
            }
        }
        _ => {}
    }
}

/// The city is the king's, and nobody lifts a hand against him any more.
fn taken(w: &mut World) {
    w.mark(TOWN, Mark::Done);
    w.tale().clock = None;
    w.ally(0, CANAAN);
    w.go(6);
}

/// The men in the hollow fall on whoever comes last through Aruna.
fn hollow(w: &mut World) {
    if memo(w, STRUCK) == 1 {
        return;
    }
    let mine = w.count_of(|u| u.owner == 0);
    let past = w.count_of(|u| u.owner == 0 && u.pos.ty() < ARUNA.1 - 6 && u.pos.tx() > ARUNA.0);
    if past * 2 > mine {
        w.tale().memo[STRUCK] = 1;
        let at = V2::tile(HOLLOW.0, HOLLOW.1);
        let men: Vec<Id> = w.units.iter().filter(|u| u.owner == CANAAN && u.pos.dist(at) < 7 * ONE).map(|u| u.id).collect();
        if !men.is_empty() {
            w.send(CANAAN, men, V2::tile(ARUNA.0, ARUNA.1), true);
            w.say(3);
        }
    }
}

/// Beaten men run for the walls and are pulled up. Their chariots stay where they are.
fn haul(w: &mut World) {
    let band = host(w);
    let foot = V2::tile(GATES[0].0, GATES[0].1 + 2);
    for id in band {
        let u = w.units.get(id).unwrap();
        let (at, kind) = (u.pos, u.kind);
        if walls().has(at.tx(), at.ty()) {
            continue;
        }
        if !walls().grow(3).has(at.tx(), at.ty()) {
            if w.tick.is_multiple_of(100) || w.here() < 10 {
                w.send(CANAAN, vec![id], foot, false);
            }
            continue;
        }
        if kind == UnitKind::King {
            if let Some((x, y)) = w.map.nearest_free(CITY.0 + 3, CITY.1 + 2, None, 6) {
                let u = w.units.get_mut(id).unwrap();
                u.pos = V2::tile(x, y);
                u.begin(Order::Idle);
            }
            continue;
        }
        w.units.get_mut(id).unwrap().hp = 0;
        // Not everyone finds a hand to pull him up.
        if id.idx() % 2 == 0 {
            w.muster(CANAAN, &[(if kind == UnitKind::Archer { kind } else { UnitKind::Spearman }, 1)], (CITY.0, CITY.1 + 4), QINA);
        }
    }
}

/// Put up the next stretch of the king's wall. True when no more can be done.
fn besiege(w: &mut World, most: i32) -> bool {
    let r = walls().grow(5);
    let (mx, my) = ((r.x0 + r.x1) / 2, (r.y0 + r.y1) / 2);
    let mut line: Vec<(i32, i32)> = r.tiles().filter(|(x, y)| *x == r.x0 || *x == r.x1 || *y == r.y0 || *y == r.y1).collect();
    // Two gangs start at the brook and meet on the far side.
    line.sort_by_key(|(x, y)| ((y - r.y1).abs() + if *y == r.y0 { r.x1 - r.x0 - (x - mx).abs() } else { (x - mx).abs().min(r.x1 - mx) }, *x));
    let mut put = 0;
    for (x, y) in line {
        let here = V2::tile(x, y);
        if !w.map.buildable(x, y) || w.units.iter().any(|u| u.pos.dist(here) < ONE) {
            continue;
        }
        let gate = (x, y) == (mx, r.y1) || (x, y) == (r.x0, my);
        w.found(0, if gate { BuildingKind::Gate } else { BuildingKind::Palisade }, x, y, true);
        put += 1;
        if put == most {
            return false;
        }
    }
    true
}
