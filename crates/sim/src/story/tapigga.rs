//! The first lesson: a governor's first year on the Hittite frontier, one letter at a time.
//!
//! The king's real letters to Himuili at Tapigga set the tasks. How each is done, key by key, is
//! the client's affair; here is only what counts as done.

use super::*;
use crate::map::{NodeKind, Plan, away, draw};
use crate::units::Order;

const KASKA: u8 = 1;
const SCOUT: u8 = 0;

const TOWN: (i32, i32) = (60, 60);
const CAMP: (i32, i32) = (25, 25);
/// Settlers at the start.
const HANDS: i32 = 5;

pub const BERRIES: usize = 0;
pub const SETTLERS: usize = 1;
pub const TREES: usize = 2;
pub const HOUSE: usize = 3;
pub const GRANARY: usize = 4;
pub const FIELD: usize = 5;
pub const SPY: usize = 6;
pub const YARD: usize = 7;
pub const LEVY: usize = 8;
pub const ERA: usize = 9;
pub const TOWER: usize = 10;
pub const ALARM: usize = 11;
pub const RAID: usize = 12;
pub const CAMPED: usize = 13;

/// One letter: what it asks for, the line that says so, and what the king sends along with it.
struct Step {
    goals: &'static [usize],
    line: u8,
    aid: Cost,
}
const STEPS: [Step; 11] = [
    Step { goals: &[BERRIES], line: 0, aid: [0; 4] },
    Step { goals: &[SETTLERS, TREES], line: 1, aid: [150, 0, 0, 0] },
    Step { goals: &[HOUSE], line: 2, aid: [0, 45, 0, 0] },
    Step { goals: &[GRANARY], line: 3, aid: [0, 100, 0, 0] },
    Step { goals: &[FIELD], line: 4, aid: [0, 70, 0, 0] },
    Step { goals: &[SPY], line: 5, aid: [0; 4] },
    Step { goals: &[YARD], line: 6, aid: [0, 140, 0, 0] },
    Step { goals: &[LEVY, ERA], line: 7, aid: [700, 90, 0, 0] },
    Step { goals: &[TOWER], line: 8, aid: [0, 50, 120, 0] },
    Step { goals: &[ALARM, RAID], line: 9, aid: [100, 60, 0, 0] },
    Step { goals: &[CAMPED], line: 10, aid: [100, 60, 0, 0] },
];
const WATCH: u8 = 9;
const HUNT: u8 = 10;

/// Its own notes: when everything asked for was done, whether the camp has been found, how many came.
const MET: usize = 0;
const FOUND: usize = 1;
const CAME: usize = 2;

const KING: &str = "Letter from the king";
const HATTI: Option<Civ> = Some(Civ::Hatti);

pub static TALE: TaleDef = TaleDef {
    name: "The King's Letters",
    year: "Before 1350 BC",
    place: "Tapigga, on the northern frontier",
    civ: Civ::Hatti,
    lead: "the Hittites",
    face: UnitKind::King,
    brief: "The first lesson, in about ten minutes. Tapigga is a small town at the edge of the Hittite kingdom. Past its fields are wooded hills, and in the hills live the Kaska, who come down when the harvest is in. You are Himuili, the new governor. The king writes often, and he wants to know everything.",
    advice: "Each letter asks for one thing, and the line at the foot of the screen says how to do it. Take your time. Nobody attacks before you have a watchtower.",
    goals: &[
        GoalDef { text: "Put four settlers to picking berries", must: true },
        GoalDef { text: "Train three settlers", must: true },
        GoalDef { text: "Send three settlers to fell trees", must: true },
        GoalDef { text: "Build a House", must: true },
        GoalDef { text: "Build a Granary", must: true },
        GoalDef { text: "Sow a Field", must: true },
        GoalDef { text: "Send the scout to explore", must: true },
        GoalDef { text: "Build a Muster Yard", must: true },
        GoalDef { text: "Call up five Levies", must: true },
        GoalDef { text: "Enter the Middle Bronze Age", must: true },
        GoalDef { text: "Raise a Watchtower", must: true },
        GoalDef { text: "Bring the settlers inside", must: false },
        GoalDef { text: "Beat off the Kaska", must: true },
        GoalDef { text: "Pull down the Kaska camp", must: true },
    ],
    lines: &[
        Line { who: KING, face: UnitKind::King, civ: HATTI, text: "Say to Himuili: I have put Tapigga in your hands. The town is half empty and its stores are bare. See to it first of all that the people eat." },
        Line { who: KING, face: UnitKind::King, civ: HATTI, text: "I am sending you people to settle on the land. Give them work, and do not press them for taxes yet. And lay in firewood: I want to know how much, and how long the logs are." },
        Line { who: "Town headman", face: UnitKind::Settler, civ: HATTI, text: "The new families are sleeping under their carts, my lord. They will need a roof before more of them come." },
        Line { who: "Letter from Kassu, overseer of the heralds", face: UnitKind::RoyalGuard, civ: HATTI, text: "They complain to me that you sent the seed grain to the wrong places. Where do you keep it? Build a granary, and count what goes in." },
        Line { who: "Letter from Kassu, overseer of the heralds", face: UnitKind::RoyalGuard, civ: HATTI, text: "Good. Now see that it is sown. Berries do not last, and a field feeds one family year after year." },
        Line { who: "Town headman", face: UnitKind::Settler, civ: HATTI, text: "There are strange tracks on the paths to the north. Pipitahi has a good horse, and should go and spy out the hills." },
        Line { who: "Town headman", face: UnitKind::Settler, civ: HATTI, text: "With the scout away, my lord, there is nobody under arms in the whole town. We should have a yard where they can drill." },
        Line { who: KING, face: UnitKind::King, civ: HATTI, text: "I have received what you wrote about the enemy. Be very much on your guard. Call up the men of the district and let the town grow: I am sending grain for both." },
        Line { who: KING, face: UnitKind::King, civ: HATTI, text: "Your title is lord of the watchtower, and I hear that Tapigga has no watchtower. I am sending clay for the bricks. And have the rain gutters cleaned." },
        Line { who: "Pipitahi", face: UnitKind::Outrunner, civ: HATTI, text: "The Kaska are coming down out of the hills! Bring the people inside, and bar the doors!" },
        Line { who: KING, face: UnitKind::King, civ: HATTI, text: "You asked me for horses. I had some here with me, and they are yours. My orders are to follow a beaten enemy for three days. Find where they came from, and leave nothing standing." },
        Line { who: "Pipitahi", face: UnitKind::Outrunner, civ: HATTI, text: "I have found them. The Kaska have huts in a clearing, up in the hills to the north-west, and their young men are sharpening spears." },
        Line { who: KING, face: UnitKind::King, civ: HATTI, text: "I have heard, and I approve. Now, about the vines at Kasasa: they are ripe. Have them harvested, and let nobody do them harm." },
    ],
    clocks: &["The Kaska are here in"],
    cast: &["Pipitahi"],
    places: &["Kaska camp"],
    sides: &["The Kaska"],
    won: "Tapigga is fed, housed and guarded, and the road to the north is quiet. That is all a governor has to do. He only has to do it every day.",
    lost: "The Kaska have burned the governor's house, and the people of Tapigga have fled south.",
    after: "The letters are real. More than a hundred clay tablets were dug up at Maşat Höyük in Turkey, many of them from the king. He tells Himuili to be on guard against the enemy, promises him horses, and asks after the vines of Kasasa. Kassu scolds him over seed grain. The king's standing orders to his governors really do go down to gutters and firewood. In the end the Kaska did burn the town, and the letters lay safe under the ruins. The words you read here were written for the game.",
    town: true,
    begin, turn, set,
};

fn set() -> Set {
    let river = [(-4.0, 88.0), (24.0, 83.0), (52.0, 86.0), (76.0, 80.0), (100.0, 84.0)];
    let path = [(60.0, 60.0), (48.0, 50.0), (40.0, 36.0), (25.0, 25.0)];
    let wet = |x: f32, y: f32| 2.8 - away(x, y, &river);
    let hill = |x: f32, y: f32| {
        let edge = (24.0 - x.min(y)).max(0.0) / 24.0;
        let k = edge * edge * (3.0 - 2.0 * edge);
        5.5 * k * (1.0 - 0.85 * mound(x, y, (25.0, 25.0), 17.0)) + 1.6 * mound(x, y, (88.0, 40.0), 18.0)
    };
    let wood = |x: f32, y: f32| {
        let clear = mound(x, y, (60.0, 60.0), 24.0).max(mound(x, y, (25.0, 25.0), 15.0));
        if clear > 0.12 || away(x, y, &path) < 5.0 { return 0.0 }
        let copse = mound(x, y, (86.0, 58.0), 13.0).max(mound(x, y, (78.0, 32.0), 12.0)).max(mound(x, y, (38.0, 70.0), 11.0)).max(mound(x, y, (60.0, 93.0), 14.0));
        ((58.0 - (x + y) * 0.5) / 22.0).clamp(0.12, 1.0).max(copse)
    };
    let mut map = draw(LANDS[0], 96, 1353, &Plan { wet: &wet, fords: &[], hill: &hill, wood: &wood, lush: &|x, y| 0.45 + (x + y) / 500.0 });
    map.starts = vec![TOWN, CAMP];
    Set { map, seats: vec![Civ::Hatti, Civ::Hatti] }
}

fn begin(w: &mut World) {
    w.endow(0, Era::Early, [100, 60, 40, 0], &[]);
    w.endow(KASKA, Era::Early, [0; 4], &[]);
    let (x, y) = TOWN;
    w.raise(0, BuildingKind::Palace, x - 2, y - 2);
    w.raise(0, BuildingKind::Dwelling, x - 7, y + 3);
    for (kind, dx, dy, n) in [(NodeKind::Berry, 7, 2, 9), (NodeKind::Tree, -5, 10, 22), (NodeKind::ClayPit, 5, -8, 5), (NodeKind::Vein, 11, -5, 5)] {
        w.map.patch(kind, x + dx, y + dy, n);
    }
    w.muster(0, &[(UnitKind::Settler, HANDS)], (x + 1, y + 5), CAMP);
    w.enter(SCOUT, 0, UnitKind::Outrunner, (x - 4, y + 1), CAMP);

    let (cx, cy) = CAMP;
    for (dx, dy) in [(-4, -3), (2, -4), (-4, 2), (3, 1)] {
        if let Some(b) = w.raise(KASKA, BuildingKind::Dwelling, cx + dx, cy + dy) {
            // Huts, not houses.
            let b = w.bldgs.get_mut(b).unwrap();
            (b.hp, b.max_hp) = (170, 170);
        }
    }
    band(w, 4, 24, CAMP);
    ask(w, 0);
}

/// Kaska at the camp, no better armed than the villagers they come to rob.
fn band(w: &mut World, n: i32, hp: i32, at: (i32, i32)) -> Vec<Id> {
    let men = w.muster(KASKA, &[(UnitKind::LandRaider, n)], at, TOWN);
    for m in &men {
        let u = w.units.get_mut(*m).unwrap();
        (u.hp, u.max_hp) = (hp, hp);
    }
    men
}

/// Open the next letter.
fn ask(w: &mut World, step: u8) {
    w.go(step);
    w.tale().memo[MET] = 0;
    for g in STEPS[step as usize].goals {
        w.mark(*g, Mark::Open);
    }
    aid(w);
}
/// Nobody should be stuck for want of a few logs.
fn aid(w: &mut World) {
    let need = STEPS[w.stage() as usize].aid;
    for (have, need) in w.players[0].stock.iter_mut().zip(need) {
        *have = (*have).max(need);
    }
}

/// How far along something is.
fn progress(w: &World, goal: usize) -> (i32, i32) {
    let folk = || w.units.iter().chain(w.unseen()).filter(|u| u.owner == 0 && u.hp > 0);
    let at_work = |k: NodeKind| w.count_of(|u| u.owner == 0 && matches!(u.order, Order::Gather { kind, .. } if kind == k));
    let built = |k: BuildingKind| w.bldgs.iter().filter(|b| b.owner == 0 && b.done && b.kind == k).count() as i32;
    let one = |yes: bool| (yes as i32, 1);
    match goal {
        BERRIES => (at_work(NodeKind::Berry), 4),
        SETTLERS => (folk().filter(|u| u.kind == UnitKind::Settler).count() as i32 - HANDS, 3),
        TREES => (at_work(NodeKind::Tree), 3),
        HOUSE => one(built(BuildingKind::Dwelling) > 1),
        GRANARY => one(built(BuildingKind::Granary) > 0),
        FIELD => one(w.count_of(|u| u.owner == 0 && matches!(u.order, Order::Farm { .. })) > 0),
        SPY => one(w.person(SCOUT).and_then(|i| w.units.get(i)).is_none_or(|u| u.order == Order::Explore) || w.explored(0, CAMP.0, CAMP.1)),
        YARD => one(built(BuildingKind::MusterYard) > 0),
        LEVY => (folk().filter(|u| u.kind.military() && u.kind != UnitKind::Outrunner).count() as i32, 5),
        ERA => one(w.players[0].era > Era::Early),
        TOWER => one(built(BuildingKind::Watchtower) > 0),
        ALARM => (w.within.iter().filter(|x| x.1.owner == 0 && x.1.kind == UnitKind::Settler).count() as i32, 4),
        RAID => {
            let s = w.story.as_ref().unwrap();
            let of = s.memo[CAME];
            (of - s.band.iter().filter(|i| w.units.get(**i).is_some_and(|u| u.hp > 0)).count() as i32, of.max(1))
        }
        _ => (4 - w.bldgs.iter().filter(|b| b.owner == KASKA && b.hp > 0).count() as i32, 4),
    }
}

fn turn(w: &mut World) {
    let t = w.tick;
    if !t.is_multiple_of(5) {
        return;
    }
    if !w.bldgs.iter().any(|b| b.owner == 0 && b.kind == BuildingKind::Palace && b.hp > 0) {
        let g = STEPS.iter().rev().flat_map(|s| s.goals).copied().find(|g| w.is(*g, Mark::Open)).unwrap_or(CAMPED);
        return w.lost(g);
    }
    if w.stage() as usize >= STEPS.len() {
        if w.here() >= sec(7) {
            w.told();
        }
        return;
    }
    let step = &STEPS[w.stage() as usize];
    if w.here() == sec(2) {
        w.say(step.line);
    }
    if w.here() > 0 && w.here().is_multiple_of(sec(40)) {
        aid(w);
    }
    if w.stage() > 5 && w.stage() < WATCH && w.story.as_ref().unwrap().memo[FOUND] == 0 && w.explored(0, CAMP.0, CAMP.1) && w.here() > sec(12) {
        w.tale().memo[FOUND] = 1;
        w.say(11);
    }
    for g in step.goals {
        if w.is(*g, Mark::Open) {
            let (have, of) = progress(w, *g);
            if of > 1 {
                w.count(*g, have, of);
            }
            // The raid counts as beaten only once it has come.
            if have >= of {
                w.mark(*g, Mark::Done);
            }
        }
    }
    match w.stage() {
        WATCH => raid(w),
        HUNT if w.here() > 0 && w.here().is_multiple_of(sec(100)) && w.count_of(|u| u.owner == 0 && u.kind.military()) < 5 => {
            w.muster(0, &[(UnitKind::Levy, 4)], (TOWN.0, TOWN.1 + 5), CAMP);
        }
        _ => {}
    }
    let met = step.goals.iter().all(|g| w.is(*g, Mark::Done) || !TALE.goals[*g].must);
    let since = w.story.as_ref().unwrap().memo[MET] as u32;
    if met && since == 0 {
        w.tale().memo[MET] = t as i32;
    } else if met && t >= since + sec(2) {
        next(w);
    }
}

fn next(w: &mut World) {
    let now = w.stage();
    if now == WATCH {
        w.tale().clock = None;
        if w.is(ALARM, Mark::Open) {
            w.mark(ALARM, Mark::Failed);
        }
        // What the king had with him.
        w.muster(0, &[(UnitKind::Chariot, 4)], (TOWN.0 + 2, TOWN.1 + 7), CAMP);
        w.tale().places.push(Place { name: 0, at: V2::tile(CAMP.0, CAMP.1), r: 8 });
    }
    if now == HUNT {
        w.say(12);
        w.tale().places.clear();
        return w.go(now + 1);
    }
    ask(w, now + 1);
}

/// Four men over the hills, with time enough to get everyone indoors.
fn raid(w: &mut World) {
    let h = w.here();
    if h == 5 {
        let at = w.tick + sec(55);
        w.tale().clock = Some((0, at));
    }
    if h == sec(14) {
        let men = band(w, 4, 36, (CAMP.0 + 5, CAMP.1 + 5));
        w.tale().memo[CAME] = men.len() as i32;
        w.tale().band = men;
    }
    if h > sec(14) && (h - sec(14)).is_multiple_of(sec(20)) || h == sec(14) {
        let men: Vec<Id> = w.story.as_ref().unwrap().band.iter().copied().filter(|i| w.units.get(*i).is_some_and(|u| !matches!(u.order, Order::Attack { .. }))).collect();
        w.send(KASKA, men, V2::tile(TOWN.0, TOWN.1), true);
    }
    if h >= sec(60) {
        w.tale().clock = None;
    }
}
