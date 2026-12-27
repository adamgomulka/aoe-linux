//! Title, new game, load, settings and help.

use super::cx::*;
use super::friends::Party;
use super::keys::{CTRL, MAC, name};
use super::store::*;
use super::{Screen, Setup};
use crate::render::models::{Id as M, Prop};
use crate::render::{ui::*, world::Shadows};
use cc_sim::*;
use winit::keyboard::KeyCode;

#[allow(clippy::too_many_arguments)]
pub fn draw(cx: &mut Cx, s: Screen, setup: &mut Setup, set: &mut Settings, store: &mut Store, party: &mut Party, archive: &mut super::archive::Archive, rt: bool, busy: bool, go: &mut Vec<Go>) {
    let [w, h] = cx.ui.size;
    cx.over = true;
    // A soft edge keeps text readable over the battle behind. The Archive has a stage there instead.
    if s != Screen::Archive {
        cx.ui.gradient(R::new(0.0, 0.0, w, h), fade(INK, if s == Screen::Title { 0.25 } else { 0.55 }), fade(INK, 0.70));
    }
    if s != Screen::Title && cx.key(KeyCode::Escape) {
        go.push(Go::Back);
    }
    match s {
        Screen::Title => title(cx, store, go),
        Screen::Setup => new_game(cx, setup, go),
        Screen::Stories => super::tales::page(cx, setup, store, go),
        Screen::Load => load(cx, store, go),
        Screen::Settings => settings(cx, set, rt, go),
        Screen::Help => help(cx, !busy, go),
        Screen::Archive => archive.page(cx, go),
        Screen::Together => {
            let seed = setup.seed;
            party.page(cx, &mut setup.civ, seed, go);
        }
        Screen::Play => {}
    }
}

fn title(cx: &mut Cx, store: &mut Store, go: &mut Vec<Go>) {
    let [w, h] = cx.ui.size;
    let c = w / 2.0;
    let y = h * 0.17;
    let tw = cx.ui.width(Font::Title, 116.0, "Clay & Crown");
    cx.ui.gradient(R::new(0.0, y - 60.0, w, 170.0), fade(INK, 0.0), fade(INK, 0.45));
    cx.ui.gradient(R::new(0.0, y + 110.0, w, 140.0), fade(INK, 0.45), fade(INK, 0.0));
    cx.center(Font::Title, 116.0, c + 3.0, y + 5.0, fade(INK, 0.7), "Clay & Crown");
    cx.center(Font::Title, 116.0, c, y, BONE, "Clay & Crown");
    cx.ui.band(R::new(c - tw / 2.0, y + 142.0, tw, 20.0), TERRA, INK);
    cx.center(Font::Body, 27.0, c + 1.0, y + 177.0, INK, "Build a kingdom of the Bronze Age, and see it through the end");
    cx.center(Font::Body, 27.0, c, y + 175.0, BONE, "Build a kingdom of the Bronze Age, and see it through the end");
    let bw = 340.0;
    let mut by = y + 252.0;
    let saves = store.list();
    let newest = saves.iter().find(|s| !s.foreign);
    let mut item = |cx: &mut Cx, label: &str| {
        let hit = cx.button(R::new(c - bw / 2.0, by, bw, 50.0), label, false);
        by += 60.0;
        hit
    };
    if let Some(s) = newest
        && item(cx, "Continue")
    {
        go.push(Go::Load(s.path.clone()));
    }
    // Someone new to this.
    if saves.is_empty() && !Tale::ALL.into_iter().any(|t| store.told(t).is_some()) && item(cx, "Learn to Play") {
        go.push(Go::Tell(Tale::LESSON, Difficulty::Gentle));
    }
    if item(cx, "New Game") {
        go.push(Go::To(Screen::Setup));
    }
    if item(cx, "Play Together") {
        go.push(Go::To(Screen::Together));
    }
    if item(cx, "Stories") {
        go.push(Go::To(Screen::Stories));
    }
    if (!saves.is_empty() || !store.matches().is_empty()) && item(cx, "Load Game") {
        store.rescan();
        go.push(Go::To(Screen::Load));
    }
    if item(cx, "The Archive") {
        go.push(Go::To(Screen::Archive));
    }
    if item(cx, "How to Play") {
        go.push(Go::To(Screen::Help));
    }
    if item(cx, "Settings") {
        go.push(Go::To(Screen::Settings));
    }
    if item(cx, "Quit") {
        go.push(Go::Quit);
    }
}

pub fn head(cx: &mut Cx, r: R, t: &str) {
    cx.banded(r);
    cx.text(Font::Title, 44.0, r.x + 36.0, r.y + 32.0, BONE, t);
}

/// The picture that stands for a people.
pub fn emblem(c: Civ) -> M {
    match c {
        Civ::Egypt => M::Unit(UnitKind::NubianBowman),
        Civ::Hatti => M::Unit(UnitKind::HeavyChariot),
        Civ::Mycenae => M::Unit(UnitKind::PanoplyBearer),
        Civ::Crete => M::Unit(UnitKind::GreatShield),
        Civ::Cyprus => M::Unit(UnitKind::IngotShip),
        Civ::Canaan => M::Unit(UnitKind::Maryannu),
        Civ::Assyria => M::Unit(UnitKind::Sapper),
        Civ::Babylon => M::Unit(UnitKind::Physician),
    }
}

fn new_game(cx: &mut Cx, s: &mut Setup, go: &mut Vec<Go>) {
    let [w, h] = cx.ui.size;
    let r = R::new(w / 2.0 - 620.0, h / 2.0 - 445.0, 1240.0, 890.0);
    head(cx, r, "New Game");
    let (x, mut y) = (r.x + 36.0, r.y + 104.0);
    cx.text(Font::Bold, 20.0, x, y, OCHRE, "Your people");
    y += 32.0;
    let cw = (r.w - 72.0 - 36.0) / 4.0;
    for (i, c) in Civ::ALL.into_iter().enumerate() {
        let q = R::new(x + (i % 4) as f32 * (cw + 12.0), y + (i / 4) as f32 * 98.0, cw, 88.0);
        let on = s.civ == c;
        cx.spot(c.name(), q);
        let hot = cx.hot(q);
        cx.ui.frame(q, if on { CELL_HI } else { CELL }, if on || hot { OCHRE } else { LINE }, 6.0, if on { 2.5 } else { 1.5 });
        cx.icon(emblem(c), R::new(q.x + q.w - 84.0, q.y + 4.0, 80.0, 80.0), WHITE);
        cx.text(Font::Title, 26.0, q.x + 14.0, q.y + 8.0, BONE, c.name());
        cx.para(16.0, q.x + 14.0, q.y + 42.0, q.w - 104.0, DIM, c.epithet());
        if hot && cx.click {
            s.civ = c;
            cx.au.play(crate::audio::Sfx::Click);
        }
    }
    y += 204.0;
    for (i, t) in s.civ.traits().into_iter().enumerate() {
        cx.text(Font::Body, 18.0, x + i as f32 * 392.0, y, BONE, t);
    }
    let fate = ["Flourishes when the age falls", "Holds firm when the age falls", "Struggles when the age falls", "Falls hard, and rises later", "Falls hardest of all"][s.civ.fragility() as usize - 1];
    cx.text(Font::Body, 18.0, x, y + 25.0, DIM, fate);
    y += 56.0;
    y += 12.0;
    let lw = (r.w - 72.0 - 50.0) / 6.0;
    cx.text(Font::Bold, 20.0, x, y, OCHRE, "Land");
    y += 30.0;
    for (i, k) in MapKind::ALL.into_iter().enumerate() {
        if cx.button(R::new(x + i as f32 * (lw + 10.0), y, lw, 46.0), k.name(), s.map == k) {
            s.map = k;
        }
    }
    cx.text(Font::Body, 18.0, x, y + 54.0, DIM, s.map.desc());
    y += 92.0;
    let row = |cx: &mut Cx, x: f32, y: f32, t: &str| {
        cx.text(Font::Bold, 20.0, x, y, OCHRE, t);
    };
    row(cx, x, y, "Size");
    row(cx, x + 420.0, y, "Rivals");
    row(cx, x + 760.0, y, "Rivals' skill");
    y += 30.0;
    for (i, (n, v)) in [("Small", 96), ("Medium", 128), ("Large", 176)].into_iter().enumerate() {
        if cx.button(R::new(x + i as f32 * 128.0, y, 120.0, 46.0), n, s.size == v) {
            s.size = v;
        }
    }
    for n in 1..=5usize {
        if cx.button(R::new(x + 420.0 + (n - 1) as f32 * 60.0, y, 52.0, 46.0), &n.to_string(), s.foes == n) {
            s.foes = n;
        }
    }
    for (i, d) in Difficulty::ALL.into_iter().enumerate() {
        if cx.button(R::new(x + 760.0 + i as f32 * 136.0, y, 128.0, 46.0), d.name(), s.level == d) {
            s.level = d;
        }
    }
    y += 62.0;
    if s.foes > 3 && s.size < 128 {
        s.size = 128;
    }
    s.allies = s.allies.min(s.foes - 1);
    row(cx, x, y, "Rivals on your side");
    y += 30.0;
    for (i, n) in ["None", "One", "Two"].into_iter().enumerate() {
        let open = i < s.foes;
        if cx.button(R::new(x + i as f32 * 128.0, y, 120.0, 46.0), n, s.allies == i) && open {
            s.allies = i;
        }
    }
    let side = match (s.allies, s.envoys) {
        (0, true) => "Everyone stands alone at first. Gifts and envoys can win you one king as a brother, if there are two rivals or more.",
        (0, false) => "Everyone stands alone to the end.",
        (_, true) => "You share sight and gates from the start, and win together. The others may still find a brother by envoy.",
        (_, false) => "You share sight and gates from the start, and win together.",
    };
    cx.para(17.0, x + 420.0, y + 2.0, r.w - 72.0 - 420.0, DIM, side);
    y += 62.0;
    if cx.button(R::new(x, y, 248.0, 42.0), if s.reveal { "Map: Revealed" } else { "Map: Unexplored" }, s.reveal) {
        s.reveal = !s.reveal;
    }
    if cx.button(R::new(x + 260.0, y, 248.0, 42.0), if s.collapse { "Collapse: Comes" } else { "Collapse: Never" }, s.collapse) {
        s.collapse = !s.collapse;
    }
    if cx.button(R::new(x + 520.0, y, 248.0, 42.0), if s.envoys { "Treaties: By Envoy" } else { "Treaties: None" }, s.envoys) {
        s.envoys = !s.envoys;
    }
    let what = if s.collapse { "Two minutes after the first Great King, drought, famine, earthquakes and raiders begin. The strongest people left when they end wins." } else { "The Bronze Age goes on until someone wins it." };
    cx.para(17.0, x, y + 54.0, 690.0, DIM, what);
    let by = r.y + r.h - 78.0;
    if cx.button(R::new(r.x + r.w - 296.0, by, 260.0, 54.0), "Begin", true) || cx.key(KeyCode::Enter) {
        go.push(Go::Begin);
    }
    if cx.button(R::new(r.x + r.w - 476.0, by, 164.0, 54.0), "Back", false) {
        go.push(Go::Back);
    }
}

fn load(cx: &mut Cx, store: &mut Store, go: &mut Vec<Go>) {
    let [w, h] = cx.ui.size;
    let r = R::new(w / 2.0 - 460.0, h / 2.0 - 380.0, 920.0, 760.0);
    head(cx, r, "Load Game");
    for (i, (label, past)) in [("Saved Games", false), ("Past Matches", true)].into_iter().enumerate() {
        if cx.button(R::new(r.x + r.w - 396.0 + i as f32 * 184.0, r.y + 36.0, 176.0, 44.0), label, store.past == past) {
            store.past = past;
        }
    }
    let past = store.past;
    let list = if past { store.matches() } else { store.list() };
    if list.is_empty() {
        cx.text(Font::Body, 22.0, r.x + 36.0, r.y + 120.0, DIM, &if past { "Every match played to its end is kept here, to be watched again.".to_string() } else { format!("No saved games yet. Press {} during a game to make one.", name(KeyCode::F5)) });
    }
    for (i, s) in list.iter().take(9).enumerate() {
        let q = R::new(r.x + 36.0, r.y + 104.0 + i as f32 * 60.0, r.w - 72.0 - 112.0, 52.0);
        cx.spot(&s.name, q);
        let hot = cx.hot(q) && !s.foreign;
        cx.ui.frame(q, if hot { CELL_HI } else { CELL }, if hot { OCHRE } else { LINE }, 5.0, 1.5);
        cx.text(Font::Bold, 21.0, q.x + 18.0, q.y + 13.0, if s.foreign { DIM } else { BONE }, &s.name);
        cx.right(Font::Body, 18.0, q.x + q.w - 18.0, q.y + 15.0, DIM, if s.foreign { "from another version" } else { &s.age });
        if hot && cx.click {
            cx.au.play(crate::audio::Sfx::Click);
            go.push(if past { Go::Watch(s.path.clone()) } else { Go::Load(s.path.clone()) });
        }
        if cx.button(R::new(q.x + q.w + 12.0, q.y, 100.0, 52.0), "Delete", false) {
            go.push(Go::Forget(s.path.clone()));
        }
    }
    if cx.button(R::new(r.x + r.w - 200.0, r.y + r.h - 78.0, 164.0, 54.0), "Back", false) {
        go.push(Go::Back);
    }
}

fn settings(cx: &mut Cx, s: &mut Settings, rt: bool, go: &mut Vec<Go>) {
    let [w, h] = cx.ui.size;
    let r = R::new(w / 2.0 - 460.0, h / 2.0 - 423.0, 920.0, 846.0);
    head(cx, r, "Settings");
    let (x, vx) = (r.x + 36.0, r.x + 330.0);
    let mut y = r.y + 110.0;
    let was = s.clone();
    let mut row = |cx: &mut Cx, t: &str| {
        cx.text(Font::Body, 21.0, x, y + 9.0, BONE, t);
        y += 58.0;
        y - 58.0
    };
    let yy = row(cx, "Shadows");
    for (i, (n, v)) in [("Ray traced", Shadows::Traced), ("Shadow map", Shadows::Map), ("None", Shadows::Off)].into_iter().filter(|v| rt || v.1 != Shadows::Traced).enumerate() {
        if cx.button(R::new(vx + i as f32 * 180.0, yy, 170.0, 44.0), n, s.shadows == v) {
            s.shadows = v;
        }
    }
    let yy = row(cx, "Edge smoothing");
    for (i, (n, v)) in [("4x", 4), ("Off ", 1)].into_iter().enumerate() {
        if cx.button(R::new(vx + i as f32 * 180.0, yy, 170.0, 44.0), n, s.samples == v) {
            s.samples = v;
        }
    }
    let yy = row(cx, "Render resolution");
    for (i, (n, v)) in [("Automatic", None), ("100%", Some(1.0)), ("75%", Some(0.75)), ("50%", Some(0.5))].into_iter().enumerate() {
        if cx.button(R::new(vx + i as f32 * 135.0, yy, 125.0, 44.0), n, s.detail == v) {
            s.detail = v;
        }
    }
    let mut pair = |cx: &mut Cx, t: &str, on: &str, off: &str, v: &mut bool| {
        let yy = row(cx, t);
        if cx.button(R::new(vx, yy, 170.0, 44.0), on, *v) {
            *v = true;
        }
        if cx.button(R::new(vx + 180.0, yy, 170.0, 44.0), off, !*v) {
            *v = false;
        }
    };
    pair(cx, "Display", "Fullscreen", "Window", &mut s.fullscreen);
    pair(cx, "Match screen refresh", "Yes", "No", &mut s.vsync);
    pair(cx, "Scroll at screen edges", "On", "Off", &mut s.edge);
    pair(cx, "Keep pointer in the game", "Yes ", "No ", &mut s.hold);
    let yy = row(cx, "Interface size");
    for (i, (n, v)) in [("Small", 0.85), ("Normal", 1.0), ("Large", 1.2)].into_iter().enumerate() {
        if cx.button(R::new(vx + i as f32 * 180.0, yy, 170.0, 44.0), n, (s.zoom - v).abs() < 0.05) {
            s.zoom = v;
        }
    }
    let mut slide = |cx: &mut Cx, t: &str, v: &mut f32| {
        let yy = row(cx, t);
        cx.slider(R::new(vx, yy, 460.0, 44.0), t, v);
        let p = format!("{:.0}%", *v * 100.0);
        cx.text(Font::Bold, 19.0, vx + 476.0, yy + 10.0, DIM, &p);
    };
    slide(cx, "Scroll speed", &mut s.scroll);
    slide(cx, "Sound effects", &mut s.sfx);
    slide(cx, "Music", &mut s.song);
    if *s != was {
        go.push(Go::Apply);
    }
    if cx.button(R::new(r.x + r.w - 200.0, r.y + r.h - 78.0, 164.0, 54.0), "Done", false) {
        go.push(Go::Back);
    }
}

/// `fresh`: nothing is lost by starting the lesson from here.
fn help(cx: &mut Cx, fresh: bool, go: &mut Vec<Go>) {
    let [w, h] = cx.ui.size;
    let r = R::new(w / 2.0 - 700.0, h / 2.0 - 480.0, 1400.0, 960.0);
    head(cx, r, "How to Play");
    let (a, b) = (r.x + 36.0, r.x + 790.0);
    let mut y = r.y + 108.0;
    let steps = [
        (M::Unit(UnitKind::Settler), "Put settlers to work", "Select settlers and right-click berries, trees, clay pits or copper veins. They carry goods to the nearest building that takes them."),
        (M::Building(BuildingKind::Dwelling, false), "House your people", "Each House holds six. Keep the Palace training settlers and build Houses before you run out of room."),
        (M::Building(BuildingKind::Field, false), "Plant fields", "Berries and gazelles run out. One settler works each Field, and it is resown for timber."),
        (M::Prop(Prop::Era(1)), "Enter a new era", "Raise two different buildings of your current era, then advance at the Palace. New eras open soldiers, crafts and buildings."),
        (M::Unit(UnitKind::Merchantman), "Take to the sea", "Build a Harbour on a shore. Right-click a Merchantman to board it, then right-click dry land to go ashore."),
        (M::Unit(UnitKind::Caravan), "Trade abroad", "Caravans from the Merchants' Quarter and empty merchant ships follow roads out of the land and bring goods home. Robbers keep what they take."),
        (M::Prop(Prop::Swords), "Fight with the right arms", "Spears stop chariots. Chariots run down archers. Archers wear down infantry. Swords cut through spears. Rams and siege towers break walls. Right-click your Palace or a Watchtower to take cover inside."),
        (M::Unit(UnitKind::SeaRaider), "Outlast the collapse", "The first Great King brings on the end of the age. Fill your stores, build Granaries, fish, and mend walls after earthquakes. The hungry revolt."),
        (M::Building(BuildingKind::Monument, true), "Win", "Destroy every rival, hold a Great Temple for eight minutes, or be the strongest people when the collapse ends."),
    ];
    for (i, t, d) in steps {
        cx.icon(i, R::new(a, y, 76.0, 76.0), WHITE);
        cx.text(Font::Bold, 21.0, a + 100.0, y, OCHRE, t);
        let end = cx.para(18.0, a + 100.0, y + 28.0, 620.0, BONE, d);
        y = (y + 90.0).max(end + 12.0);
    }
    let mut y = r.y + 108.0;
    let pair = |a, b| format!("{}, {}", name(a), name(b));
    for (k, d) in [
        ("Left click, drag", "Select; double-click selects all of a kind"),
        ("Right click", "Move, gather, attack, build, set rally point"),
        ("Shift + order", "Queue orders; train five at once"),
        ("Q W E R T ...", "Command buttons, by position on the grid"),
        ("A, then click", "Attack-move with soldiers"),
        ("Z, then click", "Patrol between here and there"),
        ("X", "Hold ground: strike, but do not chase"),
        ("B", "Alarm: settlers take cover; again for all clear"),
        ("Arrows, screen edge", "Move the view"),
        (if MAC { "Scroll, Option + drag" } else { "Wheel, middle drag" }, "Zoom; pull the view"),
        (if MAC { "[ and ], \\" } else { "[ and ]" }, if MAC { "Turn the view; reset it" } else { "Turn the view; Home resets it" }),
        (&format!("{CTRL} + drag"), "Select everyone, settlers and the king too"),
        (&format!("{CTRL} + 1 to 9"), "Make a group; the number recalls it"),
        ("D, with a scout", "Outrunners and Galleys explore by themselves"),
        (".  and  ,", "Next idle settler; next band of idle soldiers"),
        ("H", "Your Palace"),
        ("Space", "Jump to the latest alarm"),
        ("Delete", "Destroy what is selected"),
        ("Click a rival's score", "Send gifts, offer a treaty, close the roads"),
        (if MAC { "Enter, Option + click" } else { "Enter, Alt + click" }, "Write to the other players; show allies a place"),
        ("P, + and -", "Pause; change game speed"),
        (&name(KeyCode::F2), "Look up what is selected in the Archive"),
        (&pair(KeyCode::F5, KeyCode::F9), "Quick save, quick load"),
        (&pair(KeyCode::F8, KeyCode::F12), "Hide the interface; take a picture"),
        (&pair(KeyCode::F3, KeyCode::F11), "Frame timings, fullscreen"),
        ("Esc", "Cancel, or open the menu"),
    ] {
        cx.text(Font::Bold, 19.0, b, y, OCHRE, k);
        cx.text(Font::Body, 19.0, b + 200.0, y, BONE, d);
        y += 28.0;
    }
    let by = r.y + r.h - 74.0;
    if fresh && cx.button(R::new(r.x + r.w - 480.0, by, 268.0, 50.0), "Play the First Lesson", true) {
        go.push(Go::Tell(Tale::LESSON, Difficulty::Gentle));
    }
    if cx.button(R::new(r.x + r.w - 200.0, by, 164.0, 50.0), "Back", false) {
        go.push(Go::Back);
    }
}
