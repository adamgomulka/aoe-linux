//! A merchant of Ugarit sends copper and tin to Crete. That Sinaranu lived, that he was rich,
//! and that his ship came back from Crete is on a tablet of about 1260 BC; that he sailed in it
//! himself, and everything that meets him on the way, is invented. The cargo is that of the
//! ship which sank off Uluburun, on this same coast, a generation or two earlier.

use super::*;
use crate::map::{NodeKind, Plan, away, draw};
use crate::math::sin;
use crate::units::Pose;

const SINARANU: u8 = 0;

const ALASHIYA: u8 = 1;
const CRETE: u8 = 2;
const LUKKA: u8 = 3;

const UGARIT: (i32, i32) = (166, 84);
const ENKOMI: (i32, i32) = (141, 121);
const KOMMOS: (i32, i32) = (18, 150);
const NEST: (i32, i32) = (67, 38);

const HIM: usize = 0;
const COPPER: usize = 1;
const CARGO: usize = 2;
const BURN: usize = 3;
const WHOLE: usize = 4;

/// Notes: how many laden ships are left or still to come, which meetings are behind them, what
/// was said, and until when the harbour waits for those still at sea.
const LADEN: usize = 0;
const MET: usize = 1;
const SAID: usize = 2;
const WAIT: usize = 3;

pub static TALE: TaleDef = TaleDef {
    name: "Copper for Crete",
    year: "About 1260 BC",
    place: "From Ugarit to the Aegean",
    civ: Civ::Canaan,
    lead: "the ships of Ugarit",
    face: UnitKind::Merchantman,
    brief: "Sinaranu of Ugarit is one of the richest merchants on the coast, and he means to be richer. His ships have tin from the far east aboard, and glass, resin and ebony. At Enkomi on Alashiya the copper is waiting for them. Beyond that lie the cliffs of Lukka, where every cove has its pirates, and then the open water to Crete, where bronze-smiths will pay anything he asks.",
    advice: "Send the warships ahead and keep the merchants behind them. A storm breaks up whatever is not in a cove or a friendly harbour. Crews mend their hulls in both, faster in a harbour. There is timber at Ugarit for more warships, if you can spare the time.",
    goals: &[
        GoalDef { text: "Bring Sinaranu's own ship safe to Kommos, on Crete", must: true },
        GoalDef { text: "Take on copper at Enkomi, on Alashiya", must: true },
        GoalDef { text: "Bring other laden ships to Kommos with him", must: true },
        GoalDef { text: "Burn the pirates' nest on the Lukka coast", must: false },
        GoalDef { text: "Lose none of the laden ships", must: false },
    ],
    lines: &[
        Line { who: "Sinaranu", face: UnitKind::Settler, civ: Some(Civ::Canaan), text: "The tin has been weighed twice and sealed once. Good. Make sail for Alashiya, and stay together." },
        Line { who: "Harbour master", face: UnitKind::Settler, civ: Some(Civ::Cyprus), text: "Lie at the quay, Sinaranu. The copper is stacked and counted. It is only a matter of carrying it down." },
        Line { who: "Harbour master", face: UnitKind::Settler, civ: Some(Civ::Cyprus), text: "Two ships full, in ingots like stretched hides. A warship goes with you. The men of Lukka come every year and take our villages, and this year they have come early." },
        Line { who: "Pilot", face: UnitKind::Outrunner, civ: Some(Civ::Canaan), text: "Sails, coming out from behind the land! Those are no merchants." },
        Line { who: "Pilot", face: UnitKind::Outrunner, civ: Some(Civ::Canaan), text: "Look at that swell, and the haze on the mountains. A storm is coming. Get the ships into a cove, all of them!" },
        Line { who: "Pilot", face: UnitKind::Outrunner, civ: Some(Civ::Canaan), text: "It has blown itself out. Count the ships." },
        Line { who: "Pilot", face: UnitKind::Outrunner, civ: Some(Civ::Canaan), text: "The smoke in that cove is their nest. If we set men ashore, there would be fewer of them next year." },
        Line { who: "Pilot", face: UnitKind::Outrunner, civ: Some(Civ::Canaan), text: "Horned helmets, out of the open sea. Sherden! Pharaoh himself has had to fight those." },
        Line { who: "Sinaranu", face: UnitKind::Settler, civ: Some(Civ::Canaan), text: "There goes a man's weight in tin, and nine men with it. Do not stop." },
        Line { who: "Pilot", face: UnitKind::Outrunner, civ: Some(Civ::Canaan), text: "The mornings are cold. A few more days, and nothing will sail until spring." },
        Line { who: "Harbour master", face: UnitKind::Settler, civ: Some(Civ::Crete), text: "From Ugarit, through that? Bring them in! The smiths have been asking since spring." },
        Line { who: "Sinaranu", face: UnitKind::Settler, civ: Some(Civ::Canaan), text: "Is that all of us? Then unload, and send word to the palace that the price has gone up." },
        Line { who: "Pilot", face: UnitKind::Outrunner, civ: Some(Civ::Canaan), text: "Nothing left there but ash. The fishermen will sleep tonight." },
    ],
    clocks: &["The sea closes for winter in", "The storm breaks in", "The storm lasts another"],
    cast: &["Sinaranu's ship"],
    places: &["Enkomi", "Kommos", "A sheltered cove", "The pirates' nest"],
    sides: &["The men of Alashiya", "The men of Crete", "The pirates of Lukka"],
    won: "The copper goes up from the beach on men's backs, and the oil comes down. When Sinaranu sails home in spring, the king will ask nothing of what he brings.",
    lost: "What was meant for the smiths of Crete lies on the floor of the sea. Someone will find it, but not soon.",
    after: "A tablet from Ugarit says that King Ammistamru excused Sinaranu, son of Siginu, from delivering his grain, beer and oil to the palace, and that his ship was exempt when it came from Crete. What such a ship carried is known from the one that sank at Uluburun about forty years before: ten tons of copper, a ton of tin, blue glass, resin, ebony and gold, and the belongings of at least two Mycenaeans. That was enough bronze for an army of three hundred. Nobody knows whose it was, or why it sank.",
    town: true,
    begin, turn, set,
};

/// What stands in a town, and how far from its middle.
type Houses = &'static [(BuildingKind, i32, i32)];

/// Tiles outside a rounded island, negative inside it.
fn isle(x: f32, y: f32, c: (f32, f32), a: f32, b: f32) -> f32 {
    ((((x - c.0) / a).powi(2) + ((y - c.1) / b).powi(2)).sqrt() - 1.0) * a.min(b)
}
/// The south coast of Anatolia: bays, and long capes between them.
fn shore(x: f32) -> f32 {
    let m = |c: f32, r: f32| mound(x, 0.0, (c, 0.0), r);
    40.0 + 18.0 * m(118.0, 24.0) - 13.0 * m(96.0, 16.0) + 24.0 * m(80.0, 13.0) - 8.0 * m(67.0, 9.0) + 20.0 * m(54.0, 13.0) + 3.0 * sin(x / 6.0)
}
/// Where ships can lie out a storm.
const COVES: [(i32, i32); 5] = [(97, 34), (69, 48), (34, 95), (99, 120), (41, 58)];

fn set() -> Set {
    let wet = |x: f32, y: f32| {
        let north = (y - shore(x)).max(36.0 + 4.0 * sin(y / 9.0) - x);
        let east = 157.0 + 3.0 * sin(y / 11.0) - x;
        let alashiya = isle(x, y, (119.0, 116.0), 21.0, 11.0).min(away(x, y, &[(132.0, 110.0), (143.0, 101.0)]) - 2.6);
        // A bay in its western shore, and one behind Rhodes.
        let alashiya = alashiya.max(5.0 - ((x - 97.0).powi(2) + (y - 120.0).powi(2)).sqrt());
        let rhodes = isle(x, y, (30.0, 92.0), 6.0, 10.0).max(4.6 - ((x - 36.0).powi(2) + (y - 95.0).powi(2)).sqrt());
        let crete = isle(x, y, (24.0, 137.0), 22.0, 8.5);
        north.min(east).min(alashiya).min(rhodes).min(crete).min(isle(x, y, (40.0, 118.0), 3.0, 4.5))
    };
    let hill = |x: f32, y: f32| {
        let north = 9.0 * ((shore(x) - y - 5.0) / 26.0).clamp(0.0, 1.0) * ((x - 38.0) / 10.0).clamp(0.0, 1.0);
        north + 6.0 * mound(x, y, (113.0, 115.0), 13.0) + 7.0 * mound(x, y, (28.0, 134.0), 11.0) + 3.0 * mound(x, y, (28.0, 91.0), 7.0) + 5.0 * ((x - 168.0) / 8.0).max(0.0)
    };
    let wood = |x: f32, y: f32| {
        let town = [UGARIT, ENKOMI, KOMMOS, NEST].iter().map(|c| mound(x, y, (c.0 as f32, c.1 as f32), 15.0)).fold(0.0, f32::max);
        if town > 0.25 { 0.0 } else if y < 70.0 && x < 150.0 { 0.72 } else { 0.42 }
    };
    let mut map = draw(LANDS[1], 176, 1260, &Plan { wet: &wet, fords: &[], hill: &hill, wood: &wood, lush: &|x, y| if y < 70.0 { 0.6 } else if x > 150.0 { 0.5 } else { 0.38 } });
    map.starts = vec![UGARIT, ENKOMI, KOMMOS, NEST];
    for (k, x, y, n) in [
        (NodeKind::Vein, 126, 112, 8), (NodeKind::Vein, 108, 114, 7), (NodeKind::Tree, 169, 70, 18), (NodeKind::ClayPit, 168, 96, 6),
        (NodeKind::Fish, 150, 76, 5), (NodeKind::Fish, 104, 52, 5), (NodeKind::Fish, 60, 90, 6), (NodeKind::Fish, 22, 160, 5), (NodeKind::Fish, 130, 134, 5),
    ] {
        map.patch(k, x, y, n);
    }
    Set { map, seats: vec![Civ::Canaan, Civ::Cyprus, Civ::Crete, Civ::Hatti] }
}

fn begin(w: &mut World) {
    use BuildingKind::*;
    w.endow(0, Era::Late, [0, 420, 0, 170], &[Tech::ReedArrows, Tech::CedarHulls]);
    for p in [ALASHIYA, CRETE, LUKKA] {
        w.endow(p, Era::Late, [0; 4], &[]);
    }
    w.ally(0, ALASHIYA);
    w.ally(0, CRETE);
    w.ally(ALASHIYA, CRETE);
    let near = |c: (i32, i32), d: (i32, i32)| (c.0 + d.0, c.1 + d.1);
    let towns: [(u8, (i32, i32), Houses); 4] = [
        (0, UGARIT, &[(Exchange, 0, 2), (Storehouse, -2, -3), (Dwelling, 3, -4), (Dwelling, 5, 0), (Dwelling, 4, 6), (Dwelling, -1, 7), (Dwelling, 1, -8), (Dwelling, 6, -8), (Dwelling, 3, 10)]),
        (ALASHIYA, ENKOMI, &[(Smithy, -7, -4), (Smithy, -7, 0), (Dwelling, -10, -7), (Dwelling, -11, -3), (Dwelling, -11, 1), (Storehouse, -4, -7), (Watchtower, -3, -9)]),
        (CRETE, KOMMOS, &[(Exchange, 3, -7), (Storehouse, -1, -6), (Dwelling, 8, -8), (Dwelling, 8, -5), (Dwelling, -5, -8), (Watchtower, 11, -4), (Watchtower, -7, -5)]),
        (LUKKA, NEST, &[(Dwelling, -3, -5), (Dwelling, 1, -7), (Dwelling, 4, -4), (Storehouse, -1, -3), (Watchtower, 2, -2)]),
    ];
    for (p, c, list) in towns {
        for (k, dx, dy) in list {
            w.raise(p, *k, c.0 + dx, c.1 + dy);
        }
    }
    for (p, c) in [(0, near(UGARIT, (-9, 0))), (ALASHIYA, ENKOMI), (CRETE, KOMMOS)] {
        w.haven(p, c);
    }
    let west = (120, 90);
    w.enter(SINARANU, 0, UnitKind::Merchantman, (152, 86), west);
    let laden = w.muster(0, &[(UnitKind::Merchantman, 2)], (152, 90), west);
    w.muster(0, &[(UnitKind::Galley, 3), (UnitKind::BoardingShip, 1)], (147, 87), west);
    w.muster(0, &[(UnitKind::Spearman, 6), (UnitKind::Archer, 6)], (161, 90), west);
    w.muster(ALASHIYA, &[(UnitKind::Spearman, 3), (UnitKind::Settler, 6)], (ENKOMI.0 - 5, ENKOMI.1 - 2), UGARIT);
    w.muster(CRETE, &[(UnitKind::GreatShield, 3), (UnitKind::Settler, 6)], (KOMMOS.0 + 2, KOMMOS.1 - 4), ENKOMI);
    let n = w.grade(5);
    w.muster(LUKKA, &[(UnitKind::Spearman, n), (UnitKind::Archer, n - 1)], (NEST.0, NEST.1 - 1), ENKOMI);
    w.tale().band = laden;
    w.tale().memo[LADEN] = 4;
    let place = |name: u8, at: (i32, i32), r: i32| Place { name, at: V2::tile(at.0, at.1), r };
    let mut places = vec![place(0, quay(w, ALASHIYA), 6), place(1, quay(w, CRETE), 7)];
    places.extend(COVES.iter().map(|c| place(2, *c, 5)));
    w.tale().places = places;
    // The pilot has sailed this way before.
    w.players[0].sight.fill(1);
    w.mark(HIM, Mark::Open);
    w.mark(COPPER, Mark::Open);
    w.mark(WHOLE, Mark::Open);
}

/// Open water before a town's harbour.
fn quay(w: &World, p: u8) -> (i32, i32) {
    let c = w.bldgs.iter().find(|b| b.owner == p && b.kind == BuildingKind::Harbour).map_or(V2::default(), |b| b.rect().center());
    w.map.nearest(true, c.tx(), c.ty(), None, 12).unwrap_or((c.tx(), c.ty()))
}

/// How long the sea stays open, how long a storm gives notice, and how long it lasts, in seconds.
const SEASON: [u32; 3] = [1020, 840, 720];
const NOTICE: u32 = 50;
const STORM: u32 = 45;

/// 0 to 1: how hard it blows.
pub(super) fn gale(s: &Story, tick: u32) -> f32 {
    let t = tick.saturating_sub(s.since) as f32 / TPS as f32;
    match s.stage {
        3 => ((t - NOTICE as f32 * 0.4) / (NOTICE as f32 * 0.6)).clamp(0.0, 1.0) * 0.6,
        4 => 0.6 + (t / 4.0).min(1.0) * 0.4,
        5 => (1.0 - t / 18.0).max(0.0),
        _ => 0.0,
    }
}

fn turn(w: &mut World) {
    let t = w.tick;
    if t == sec(3) {
        w.say(0);
    }
    let end = sec(SEASON[w.story.as_ref().unwrap().level as usize]);
    if t + sec(120) == end {
        w.say(9);
    }
    // ---- losses
    let sunk: Vec<Id> = w.story.as_ref().unwrap().band.iter().copied().filter(|i| w.units.get(*i).is_none_or(|u| u.hp <= 0)).collect();
    if !sunk.is_empty() {
        let s = w.tale();
        s.band.retain(|i| !sunk.contains(i));
        s.memo[LADEN] -= sunk.len() as i32;
        w.mark(WHOLE, Mark::Failed);
        once(w, 8);
    }
    if !w.lives(SINARANU) {
        return w.lost(HIM);
    }
    let need = w.grade(3);
    if w.story.as_ref().unwrap().memo[LADEN] < need || t >= end {
        return w.lost(CARGO);
    }
    let him = w.person(SINARANU).unwrap();
    let Some(at) = w.units.get(him).map(|u| u.pos) else { return };
    let (x, y) = (at.tx(), at.ty());
    let place = |w: &World, k: usize| w.story.as_ref().unwrap().places[k].at;
    // ---- the way
    w.tale().clock = Some((0, end));
    match w.stage() {
        0 if at.dist(place(w, 0)) < 7 * ONE => {
            w.say(1);
            w.go(1);
        }
        1 if w.here() >= sec(14) && at.dist(place(w, 0)) < 9 * ONE => {
            let berth = quay(w, ALASHIYA);
            let ships = w.muster(0, &[(UnitKind::IngotShip, 2), (UnitKind::Galley, 1)], berth, UGARIT);
            w.tale().band.extend(&ships[..2]);
            w.mark(COPPER, Mark::Done);
            w.mark(CARGO, Mark::Open);
            w.say(2);
            w.go(2);
        }
        2 if x < 86 => {
            w.say(4);
            w.go(3);
        }
        3 if w.here() >= sec(NOTICE) => w.go(4),
        4 if w.here() >= sec(STORM) => {
            w.say(5);
            w.go(5);
        }
        _ => {}
    }
    match w.stage() {
        3 => w.tale().clock = Some((1, w.story.as_ref().unwrap().since + sec(NOTICE))),
        4 => {
            w.tale().clock = Some((2, w.story.as_ref().unwrap().since + sec(STORM)));
            if t.is_multiple_of(TPS) {
                batter(w);
            }
        }
        _ => {}
    }
    if t.is_multiple_of(TPS) {
        patch(w);
    }
    // ---- those who wait for them
    let stage = w.stage();
    let coast = y < 92;
    if stage >= 2 && x < 130 && meets(w, 1) {
        let n = w.grade(3);
        prey(w, LUKKA, &[(UnitKind::Galley, n), (UnitKind::BoardingShip, 1)], if coast { (96, 44) } else { (92, 104) }, at);
        w.say(3);
    }
    if stage >= 5 && x < 80 && w.here() > sec(6) && nest(w) > 0 && meets(w, 2) {
        let (n, m) = (w.grade(4), w.grade(1));
        prey(w, LUKKA, &[(UnitKind::Galley, n), (UnitKind::BoardingShip, m)], if coast { (67, 47) } else { (74, 74) }, at);
        w.say(3);
    }
    if stage >= 5 && x < 50 && meets(w, 4) {
        let who = w.raiders();
        let n = w.grade(4);
        prey(w, who, &[(UnitKind::HornedShip, n)], if y < 104 { (12, 112) } else { (50, 166) }, at);
        w.say(7);
    }
    if t.is_multiple_of(60) {
        for who in [LUKKA, w.raiders()] {
            chase(w, who);
        }
    }
    // ---- the nest
    if w.is(BURN, Mark::Hidden) && t.is_multiple_of(10) && w.bldgs.iter().any(|b| b.owner == LUKKA && w.building_visible(0, b)) {
        w.mark(BURN, Mark::Open);
        let (x, y) = (NEST.0, NEST.1 - 3);
        w.tale().places.push(Place { name: 3, at: V2::tile(x, y), r: 6 });
        w.say(6);
    }
    if w.is(BURN, Mark::Open) && nest(w) == 0 {
        w.mark(BURN, Mark::Done);
        w.say(12);
    }
    // ---- landfall
    let port = place(w, 1);
    let there = |w: &World, id: Id| w.units.get(id).is_some_and(|u| u.pos.dist(port) < 9 * ONE);
    let in_port = w.story.as_ref().unwrap().band.iter().filter(|i| there(w, **i)).count() as i32;
    if stage >= 2 {
        w.count(CARGO, in_port.min(need), need);
    }
    if stage >= 2 && there(w, him) {
        once(w, 10);
        // Those still on their way may come in too, while there is a chance of it.
        let out = w.story.as_ref().unwrap().band.len() as i32 - in_port;
        if in_port >= need {
            let wait = &mut w.tale().memo[WAIT];
            if *wait == 0 {
                *wait = (t + sec(60)) as i32;
            }
            if out == 0 || t as i32 > *wait {
                w.say(11);
                // An unburned nest is no feat.
                if w.is(BURN, Mark::Open) {
                    w.mark(BURN, Mark::Failed);
                }
                w.told();
            }
        }
    }
}

/// The first time only.
fn meets(w: &mut World, bit: i32) -> bool {
    let m = &mut w.tale().memo[MET];
    let new = *m & bit == 0;
    *m |= bit;
    new
}
fn once(w: &mut World, line: u8) {
    if w.story.as_ref().unwrap().memo[SAID] >> line & 1 == 0 {
        w.tale().memo[SAID] |= 1 << line;
        w.say(line);
    }
}
fn nest(w: &World) -> usize {
    w.bldgs.iter().filter(|b| b.owner == LUKKA && b.hp > 0).count()
}

/// Ships that come out of hiding to cut someone off on the way west.
fn prey(w: &mut World, who: u8, ships: &[(UnitKind, i32)], from: (i32, i32), at: V2) {
    let ahead = V2::tile((at.tx() - 16).max(4), at.ty());
    let band = w.muster(who, ships, from, (ahead.tx(), ahead.ty()));
    w.send(who, band, ahead, true);
}
/// Whoever of them is not fighting steers for the nearest sail.
fn chase(w: &mut World, who: u8) {
    let free: Vec<(Id, V2)> = w.units.iter().filter(|u| u.owner == who && u.kind.sea() && u.pose != Pose::Fight && u.hp > 0).map(|u| (u.id, u.pos)).collect();
    for (id, at) in free {
        let sail = w.units.iter().filter(|u| u.owner == 0 && u.kind.sea() && u.hp > 0).map(|u| u.pos).min_by_key(|p| p.dist2(at));
        if let Some(p) = sail.filter(|p| p.dist(at) < 24 * ONE || w.units.get(id).is_some_and(|u| u.idle()) && p.dist(at) < 45 * ONE) {
            w.send(who, vec![id], p, true);
        }
    }
}

/// Is a ship here out of the wind?
fn sheltered(w: &World, at: V2) -> bool {
    let s = w.story.as_ref().unwrap();
    s.places.iter().any(|p| p.name != 3 && at.dist(p.at) < (p.r + 1) * ONE)
        || w.bldgs.iter().any(|b| b.kind == BuildingKind::Harbour && b.owner != LUKKA && b.rect().dist(at) < 7 * ONE)
}
/// Crews that lie in a cove patch what they can.
fn patch(w: &mut World) {
    let coves: Vec<V2> = w.story.as_ref().unwrap().places.iter().filter(|p| p.name == 2).map(|p| p.at).collect();
    for u in w.units.iter_mut().filter(|u| u.owner == 0 && u.kind.sea() && u.hp > 0 && u.pose != Pose::Fight) {
        if coves.iter().any(|c| c.dist(u.pos) < 6 * ONE) {
            u.hp = (u.hp + 1).min(u.max_hp);
        }
    }
}
/// The storm strains every hull in the open sea, whoever's it is. A sound one just lives through it.
fn batter(w: &mut World) {
    let worst = w.grade(20);
    let out: Vec<Id> = w.units.iter().filter(|u| u.kind.sea() && u.hp > 0 && !sheltered(w, u.pos)).map(|u| u.id).collect();
    for id in out {
        let u = w.units.get_mut(id).unwrap();
        u.hp -= (u.max_hp * worst / 1000).max(1);
    }
}
