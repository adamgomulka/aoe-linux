//! The eighth year of Ramses III, as his temple at Medinet Habu tells it: a host by land with
//! its families in ox-carts, a fleet, a river mouth made ready like a wall. Whether the two
//! battles were one, and where the land battle was, nobody agrees.

use super::*;
use crate::map::{NodeKind, Plan, away, draw};
use crate::math::sin;

const RAMSES: u8 = 0;

const CITY: (i32, i32) = (66, 86);

const PALACE: usize = 0;
const HOST: usize = 1;
const FLEET: usize = 2;
const HOMES: usize = 3;
const FOLK: usize = 4;
const SPARE: i32 = 5;

const LANDED: usize = 0;
const SAILED: usize = 1;
const SUNK: usize = 2;
const LOST: usize = 3;
const FELLED: usize = 4;
const CARTS: usize = 5;
const TAKEN: usize = 6;
const GONE: usize = 7;
/// Carts to bring in before their people are settled in any number.
const FAMILIES: i32 = 4;

pub static TALE: TaleDef = TaleDef {
    name: "The Eighth Year",
    year: "1177 BC",
    place: "The mouths of the Nile",
    civ: Civ::Egypt,
    lead: "the Egyptians",
    face: UnitKind::King,
    brief: "No land has stood before them: Hatti, Qode, Carchemish, Arzawa and Alashiya are all cut down, so the scribes of Ramses III will write. The Peleset, the Tjekker, the Shekelesh, the Danuna and the Weshesh have made their camp in Amurru, and now they are coming on toward Egypt. Some walk, with their families behind them in ox-carts. The rest come by sea. The king has a few minutes to turn the river mouths into a wall.",
    advice: "Watchtowers and archers on the banks reach ships in the river. Galleys keep their distance; Boarding Ships do not. The host on land comes first, from the east. Its ox-carts turn back once the warriors in front of them are beaten. Send someone quick after them.",
    goals: &[
        GoalDef { text: "The Palace must stand, and Ramses must live", must: true },
        GoalDef { text: "Break the host that comes by land", must: true },
        GoalDef { text: "Destroy the ships of the raiders", must: true },
        GoalDef { text: "Lose no more than five buildings", must: false },
        GoalDef { text: "Catch up with their ox-carts and settle the families", must: false },
    ],
    lines: &[
        Line { who: "Vizier", face: UnitKind::RoyalGuard, civ: Some(Civ::Egypt), text: "They have left their camp in Amurru, my lord. We have a little time. Let us fill the river mouths with warships, and line the banks with bowmen." },
        Line { who: "Scout", face: UnitKind::Outrunner, civ: Some(Civ::Egypt), text: "The host is in sight to the east, with feathers on their heads and their women and children in carts behind them." },
        Line { who: "Ramses", face: UnitKind::King, civ: Some(Civ::Egypt), text: "To the chariots. They shall not see the river." },
        Line { who: "Watchman", face: UnitKind::Archer, civ: Some(Civ::Egypt), text: "Ships! Birds' heads at stem and stern, and no oars out. They are coming in with the wind." },
        Line { who: "Vizier", face: UnitKind::RoyalGuard, civ: Some(Civ::Egypt), text: "A second fleet, and men in horned helmets aboard. Drag them to the bank and finish them there." },
        Line { who: "Watchman", face: UnitKind::Archer, civ: Some(Civ::Egypt), text: "This is the last of them. The whole sea is behind it, and it is empty." },
        Line { who: "Ramses", face: UnitKind::King, civ: Some(Civ::Egypt), text: "Those who came by land, their seed is no more. Those who came by sea lie on the shore in heaps. Let it be carved." },
        Line { who: "Watchman", face: UnitKind::Settler, civ: Some(Civ::Egypt), text: "The last of their ships are turning about and running for the open sea." },
        Line { who: "Vizier", face: UnitKind::RoyalGuard, civ: Some(Civ::Egypt), text: "They have let go of the oxen, my lord. Women, children, bedding and pots. What is to be done with them?" },
        Line { who: "Ramses", face: UnitKind::King, civ: Some(Civ::Egypt), text: "Settle them, where I can see them. They will pay me cloth and grain every year like everyone else." },
    ],
    clocks: &["The host arrives in", "The ships arrive in", "More ships in"],
    cast: &["Ramses III"],
    places: &["The eastern road", "The river mouths"],
    sides: &[],
    won: "The river is full of broken ships. No enemy will say the name of Egypt again without fear, or so it will be written.",
    lost: "The river mouths are open, and the Two Lands with them.",
    after: "Egypt was the only great kingdom that says it stopped the Sea Peoples. Many of them were settled afterwards, some in the king's own strongholds, and the Peleset became the Philistines. Egypt paid for its victory. Its trade was gone, its lands in Canaan were lost within a few decades, and Ramses III was murdered in a plot by his own household.",
    town: true,
    begin, turn, set,
};

fn set() -> Set {
    let west = [(38.0, -4.0), (40.0, 34.0), (44.0, 58.0), (50.0, 80.0), (56.0, 104.0), (58.0, 134.0)];
    let east = [(98.0, -4.0), (94.0, 34.0), (90.0, 58.0), (82.0, 80.0), (68.0, 104.0), (58.0, 124.0)];
    let coast = |x: f32| 27.0 + 3.0 * sin(x / 13.0) - 5.0 * mound(x, 0.0, (68.0, 0.0), 26.0);
    let wet = move |x: f32, y: f32| (coast(x) - y).max(4.6 - away(x, y, &west)).max(3.6 - away(x, y, &east));
    let river = move |x: f32, y: f32| away(x, y, &west).min(away(x, y, &east));
    let wood = move |x: f32, y: f32| {
        let green = river(x, y);
        let town = mound(x, y, (66.0, 84.0), 26.0);
        if town > 0.3 || y < 36.0 || green < 6.0 { 0.0 } else if green < 18.0 { 0.36 } else { 0.05 }
    };
    let lush = move |x: f32, y: f32| (1.05 - river(x, y) / 26.0).clamp(-0.4, 0.95);
    let fords = [(88.0, 62.0, 4.6), (74.0, 95.0, 4.2)];
    let mut map = draw(LANDS[0], 128, 1177, &Plan { wet: &wet, fords: &fords, hill: &|x, _| 2.0 * ((x - 112.0) / 16.0).max(0.0), wood: &wood, lush: &lush });
    map.starts = vec![CITY];
    for (k, x, y, n) in [
        (NodeKind::Berry, 60, 72, 8), (NodeKind::ClayPit, 72, 76, 9), (NodeKind::Vein, 64, 60, 9), (NodeKind::Tree, 56, 62, 34), (NodeKind::Tree, 76, 66, 34),
        (NodeKind::Tree, 66, 50, 34), (NodeKind::Fish, 40, 40, 5), (NodeKind::Fish, 62, 14, 6), (NodeKind::Fish, 92, 44, 4), (NodeKind::Berry, 70, 46, 8), (NodeKind::ClayPit, 58, 46, 7), (NodeKind::Tree, 30, 66, 24),
    ] {
        map.patch(k, x, y, n);
    }
    Set { map, seats: vec![Civ::Egypt] }
}

fn begin(w: &mut World) {
    w.endow(0, Era::Great, [900, 900, 500, 500], &[Tech::Irrigation, Tech::SeedStores, Tech::SharpAxes, Tech::OxCarts, Tech::ForgedBlades, Tech::HideArmour, Tech::ReedArrows]);
    let (cx, cy) = CITY;
    w.raise(0, BuildingKind::Palace, cx - 2, cy - 2);
    for (dx, dy) in [(-7, -5), (-4, -7), (0, -7), (4, -6), (6, -3), (6, 1), (-7, 3), (-3, 5), (-11, 1), (-10, 4), (-6, 7), (-14, -3), (-13, -7)] {
        w.raise(0, BuildingKind::Dwelling, cx + dx, cy + dy);
    }
    w.raise(0, BuildingKind::Granary, cx - 7, cy - 1);
    w.raise(0, BuildingKind::Storehouse, cx - 2, cy - 18);
    w.raise(0, BuildingKind::Smithy, cx + 1, cy + 5);
    w.raise(0, BuildingKind::MusterYard, cx + 8, cy - 9);
    w.raise(0, BuildingKind::BowLodge, cx - 8, cy - 14);
    w.raise(0, BuildingKind::Stables, cx + 6, cy - 14);
    for (dx, dy) in [(-2, 9), (-1, 13), (-8, -20), (-11, -10)] {
        w.raise(0, BuildingKind::Field, cx + dx, cy + dy);
    }
    w.haven(0, (48, 62));
    w.raise(0, BuildingKind::Watchtower, 50, 42);
    w.raise(0, BuildingKind::Watchtower, 84, 44);
    let east = (100, 62);
    w.enter(RAMSES, 0, UnitKind::King, (cx + 3, cy + 2), east);
    let hands = w.muster(0, &[(UnitKind::Settler, 22)], (cx - 4, cy - 4), CITY);
    w.muster(0, &[(UnitKind::Spearman, 10), (UnitKind::RoyalGuard, 4)], (cx + 12, cy - 6), east);
    w.muster(0, &[(UnitKind::NubianBowman, 10)], (cx + 6, cy - 18), east);
    w.muster(0, &[(UnitKind::Chariot, 5), (UnitKind::Outrunner, 1)], (cx + 14, cy - 14), east);
    w.muster(0, &[(UnitKind::Galley, 3), (UnitKind::BoardingShip, 1)], (42, 46), (40, 10));
    w.employ(hands);
    w.tale().places = vec![Place { name: 0, at: V2::tile(122, 58), r: 5 }, Place { name: 1, at: V2::tile(40, 28), r: 5 }, Place { name: 1, at: V2::tile(94, 28), r: 5 }];
    w.tale().clock = Some((0, sec(HOSTS[0])));
    w.count(HOMES, 0, SPARE);
    w.mark(PALACE, Mark::Open);
    w.mark(HOMES, Mark::Open);
}

/// When the host comes by land, and the ships by sea, in seconds.
const HOSTS: [u32; 3] = [240, 330, 600];
const FLEETS: [u32; 4] = [480, 660, 780, 900];

fn turn(w: &mut World) {
    let t = w.tick;
    let who = w.raiders();
    if t == sec(3) {
        w.say(0);
    }
    for (k, at) in HOSTS.into_iter().enumerate() {
        if t == sec(at) {
            let n = w.grade([16, 12, 13][k]);
            let band = w.muster(who, &[(UnitKind::SeaRaider, n)], (123, 58), CITY);
            w.tale().memo[LANDED] += band.len() as i32;
            w.send(who, band, V2::tile(CITY.0, CITY.1), true);
            let carts = w.muster(who, &[(UnitKind::OxCart, [3, 2, 2][k])], (124, 58), CITY);
            w.tale().memo[CARTS] += carts.len() as i32;
            w.send(who, carts, V2::tile(CITY.0, CITY.1), false);
            if k == 0 {
                w.mark(FOLK, Mark::Open);
                w.say(1);
                w.mark(HOST, Mark::Open);
                w.tale().clock = Some((1, sec(FLEETS[0])));
            }
        }
    }
    if t == sec(HOSTS[0] + 9) {
        w.say(2);
    }
    for (k, at) in FLEETS.into_iter().enumerate() {
        if t == sec(at) {
            let ships = w.grade([3, 4, 4, 5][k]);
            // Up one mouth of the river and then the other, and the last of them up both.
            for (n, x, to) in [(ships - ships / 2, 32, (54, 74)), (ships / 2, 100, (82, 66))] {
                let fleet = w.fleet(n, [4, 5, 6, 6][k], (x, 4), to, k % 2 == 1);
                w.tale().memo[SAILED] += fleet.len() as i32;
            }
            match k {
                0 => {
                    w.say(3);
                    w.mark(FLEET, Mark::Open);
                }
                1 => w.say(4),
                3 => w.say(5),
                _ => {}
            }
            w.tale().clock = FLEETS.get(k + 1).map(|n| (2, sec(*n)));
        }
    }
    if t.is_multiple_of(40) && w.stage() < 2 {
        w.hunt(who, |_| true);
    }
    let mut memo = w.story.as_ref().unwrap().memo;
    for e in &w.events {
        match e {
            Event::Died { kind: UnitKind::RaiderShip | UnitKind::HornedShip, .. } => memo[SUNK] += 1,
            Event::Died { kind: UnitKind::SeaRaider | UnitKind::HornedRaider, .. } => memo[FELLED] += 1,
            Event::Died { kind: UnitKind::OxCart, .. } => memo[GONE] += 1,
            Event::Fell { owner: 0, kind, .. } if !matches!(kind, BuildingKind::Palisade | BuildingKind::Gate | BuildingKind::Field) => memo[LOST] += 1,
            _ => {}
        }
    }
    w.tale().memo = memo;
    if !t.is_multiple_of(10) {
        return;
    }
    carts(w);
    w.count(HOMES, memo[LOST].min(SPARE), SPARE);
    if memo[LOST] > SPARE && w.is(HOMES, Mark::Open) {
        w.mark(HOMES, Mark::Failed);
    }
    let hall = w.bldgs.iter().any(|b| b.owner == 0 && b.done && b.kind == BuildingKind::Palace);
    if !hall || !w.lives(RAMSES) {
        return w.lost(PALACE);
    }
    w.count(HOST, memo[FELLED].min(memo[LANDED]), memo[LANDED]);
    w.count(FLEET, memo[SUNK], memo[SAILED]);
    if t > sec(FLEETS[3]) + 40 {
        let afloat = w.count_of(|u| u.owner == who && u.kind.sea());
        let ashore = w.count_of(|u| u.owner == who && !u.kind.sea() && u.kind.military());
        if afloat == 0 && w.is(FLEET, Mark::Open) {
            w.mark(FLEET, Mark::Done);
        }
        if ashore == 0 && w.is(HOST, Mark::Open) {
            w.mark(HOST, Mark::Done);
        }
        if afloat + ashore == 0 {
            if w.stage() == 0 {
                w.say(6);
                w.go(1);
            } else if w.here() >= sec(5) {
                end(w);
            }
        } else if ashore == 0 && w.stage() == 0 && t > sec(FLEETS[3] + 240) {
            // Nobody is left to fight for. Whoever is still afloat gives up.
            let left: Vec<Id> = w.units.iter().filter(|u| u.owner == who).map(|u| u.id).collect();
            for id in left {
                let x = if w.units.get(id).unwrap().pos.tx() < 66 { 32 } else { 100 };
                w.send(who, vec![id], V2::tile(x, 3), false);
            }
            w.say(7);
            w.go(2);
        } else if w.stage() == 2 && w.here() >= sec(20) {
            w.mark(FLEET, Mark::Done);
            w.say(6);
            end(w);
        }
    }
}

/// Families left on the road by then have got away.
fn end(w: &mut World) {
    if w.is(FOLK, Mark::Open) {
        w.mark(FOLK, Mark::Failed);
    }
    w.told();
}

/// The families keep behind their warriors. With none left near them they turn round, and give
/// themselves up to the first of the king's men to reach them.
fn carts(w: &mut World) {
    let who = w.raiders();
    let all: Vec<(Id, V2, V2)> = w.units.iter().filter(|u| u.owner == who && u.kind == UnitKind::OxCart && u.hp > 0).map(|u| (u.id, u.pos, match u.order {
        Order::Move { to } => to,
        _ => u.pos,
    })).collect();
    let (city, road) = (V2::tile(CITY.0, CITY.1), V2::tile(125, 58));
    for (id, at, to) in all {
        let near = |w: &World, p: u8, r: i32| w.units.iter().any(|u| u.owner == p && u.kind.military() && !u.kind.sea() && u.hp > 0 && u.pos.dist(at) < r * ONE);
        if near(w, 0, 3) && !near(w, who, 9) {
            w.units.take(id.idx());
            w.units.forget(id);
            let folk = w.muster(0, &[(UnitKind::Settler, 3)], (at.tx(), at.ty()), CITY);
            w.send(0, folk, city, false);
            let n = &mut w.tale().memo[TAKEN];
            *n += 1;
            if *n == 1 {
                w.say(8);
                w.say(9);
            }
        } else if near(w, who, 18) {
            // Not into the fight itself.
            if to != city && !near(w, 0, 14) {
                w.send(who, vec![id], city, false);
            } else if to == city && near(w, 0, 14) {
                w.give(id, Order::Idle, false);
            }
        } else if at.tx() >= 122 && to != city {
            w.units.take(id.idx());
            w.units.forget(id);
            w.tale().memo[GONE] += 1;
        } else if to != road {
            w.send(who, vec![id], road, false);
        }
    }
    let memo = w.story.as_ref().unwrap().memo;
    if w.is(FOLK, Mark::Open) {
        w.count(FOLK, memo[TAKEN].min(FAMILIES), FAMILIES);
        // Seven come in all.
        if memo[TAKEN] >= FAMILIES {
            w.mark(FOLK, Mark::Done);
        } else if memo[GONE] > 7 - FAMILIES {
            w.mark(FOLK, Mark::Failed);
        }
    }
}
