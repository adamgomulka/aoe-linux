//! The Archive: everything in the game, with what it does, what it fears and what is known of it.
//! Whatever is being read about stands on a small stage beside the page.

use super::cx::*;
use super::game::Game;
use super::lore::{self, Lore, TROUBLES};
use crate::audio::{Audio, Sfx};
use crate::render::models::{Id as M, Prop};
use crate::render::{ui::*, world::*};
use crate::scene::ground;
use cc_sim::*;
use glam::vec3;
use winit::keyboard::KeyCode;

/// One page of the Archive.
#[derive(Copy, Clone, PartialEq, Debug)]
pub enum Entry {
    /// A unit, as a certain people field it.
    Unit(UnitKind, Civ),
    Building(BuildingKind),
    Craft(Tech),
    Age(Era),
    People(Civ),
    Trouble(usize),
}
pub const SHELVES: [&str; 6] = ["Soldiers", "Ships", "Buildings", "Crafts", "Peoples", "Collapse"];

/// What stands on each shelf, in the order it is met.
pub fn shelf(i: usize) -> Vec<Entry> {
    use UnitKind::*;
    let unit = |k: UnitKind| {
        let civ = k.def().civ.unwrap_or(match k {
            ChariotWarrior => Civ::Mycenae,
            SeaRaider | HornedRaider | RaiderShip | OxCart => Civ::Egypt,
            Caravan | LandRaider => Civ::Assyria,
            _ => Civ::Hatti,
        });
        Entry::Unit(k, civ)
    };
    match i {
        0 => [
            Settler, Levy, Spearman, GreatShield, Slinger, Archer, Outrunner, Caravan, Swordsman, PanoplyBearer, Sapper, Physician, NubianBowman, Chariot, HeavyChariot, Maryannu, ChariotWarrior, Ram, SiegeTower,
            RoyalGuard,
        ].map(unit).into_iter().chain([Entry::Unit(RoyalGuard, Civ::Egypt)]).chain([King, HornedRaider, SeaRaider, OxCart, LandRaider, Gazelle].map(unit)).collect(),
        1 => [FishingBoat, Merchantman, IngotShip, Galley, BoardingShip, RaiderShip].map(unit).to_vec(),
        2 => BuildingKind::ALL.map(Entry::Building).to_vec(),
        3 => Era::ALL.map(Entry::Age).into_iter().chain(Tech::ALL.map(Entry::Craft)).collect(),
        4 => Civ::ALL.map(Entry::People).to_vec(),
        _ => (0..TROUBLES.len()).map(Entry::Trouble).collect(),
    }
}

impl Entry {
    fn shelf(self) -> usize {
        match self {
            Entry::Unit(k, _) => k.sea() as usize,
            Entry::Building(_) => 2,
            Entry::Craft(_) | Entry::Age(_) => 3,
            Entry::People(_) => 4,
            Entry::Trouble(_) => 5,
        }
    }
    pub fn name(self) -> String {
        match self {
            Entry::Unit(UnitKind::RoyalGuard, Civ::Egypt) => "Royal Guard of Egypt".into(),
            Entry::Unit(k, _) => k.def().name.into(),
            Entry::Building(k) => k.def().name.into(),
            Entry::Craft(t) => t.def().name.into(),
            Entry::Age(e) => e.name().into(),
            Entry::People(c) => c.name().into(),
            Entry::Trouble(i) => TROUBLES[i].name.into(),
        }
    }
    fn picture(self) -> M {
        match self {
            Entry::Unit(k, c) => M::of(k, Some(c)),
            Entry::Building(k) => M::Building(k, true),
            Entry::Craft(t) => M::Prop(Prop::Tech(t)),
            Entry::Age(e) => M::Prop(Prop::Era(e as u8)),
            Entry::People(c) => super::menu::emblem(c),
            Entry::Trouble(i) => match i {
                0 => M::Building(BuildingKind::Field, true),
                1 => M::Building(BuildingKind::Granary, true),
                2 => M::Unit(UnitKind::HornedRaider),
                3 => M::Unit(UnitKind::SeaRaider),
                4 => M::Unit(UnitKind::LandRaider),
                5 => M::Unit(UnitKind::Caravan),
                6 => M::Rubble(2),
                _ => M::Unit(UnitKind::Levy),
            },
        }
    }
    /// What to put on the stage, whose it is, and from how far to look at it.
    fn staged(self) -> (Exhibit, Civ, f32) {
        let of = |k: UnitKind| if k.sea() { 13.0 } else if k.def().radius > 420 { 8.5 } else if k.def().radius > 300 { 7.0 } else { 5.6 };
        let house = |k: BuildingKind| [6.0, 8.5, 12.0, 14.5, 17.0][k.def().size as usize];
        match self {
            Entry::Unit(k, c) => (Exhibit::Unit(k), c, of(k)),
            Entry::Building(k @ (BuildingKind::Palisade | BuildingKind::Gate)) => (Exhibit::Building(k), Civ::Egypt, 10.0),
            Entry::Building(k) => (Exhibit::Building(k), if k == BuildingKind::MusterYard { Civ::Mycenae } else { Civ::Egypt }, house(k)),
            Entry::Craft(t) => (Exhibit::Building(t.def().at), Civ::Hatti, house(t.def().at)),
            Entry::Age(e) => {
                let (k, c) = [(UnitKind::Settler, Civ::Babylon), (UnitKind::Caravan, Civ::Assyria), (UnitKind::Chariot, Civ::Egypt), (UnitKind::King, Civ::Egypt)][e as usize];
                (Exhibit::Unit(k), c, of(k))
            }
            Entry::People(c) => (Exhibit::People, c, 8.5),
            Entry::Trouble(i) => {
                let t = &TROUBLES[i];
                (t.shown, t.civ, match t.shown { Exhibit::Dry(k) => house(k), Exhibit::Ruin => 15.0, _ => 8.0 })
            }
        }
    }
    fn lore(self) -> Lore {
        match self {
            Entry::Unit(k, c) => lore::unit(k, c),
            Entry::Building(k) => lore::building(k),
            Entry::Craft(t) => lore::craft(t),
            Entry::Age(e) => lore::age(e).1,
            Entry::People(c) => lore::people(c),
            Entry::Trouble(i) => {
                let l = &TROUBLES[i].lore;
                Lore { ..*l }
            }
        }
    }
}

/// Everybody of a class, in a sentence.
fn folk(c: Class) -> &'static str {
    match c {
        Class::Worker => "settlers and caravans",
        Class::Infantry => "foot soldiers",
        Class::Spear => "spears",
        Class::Archer => "archers",
        Class::Rider => "chariots and riders",
        Class::Siege => "siege engines",
        Class::Building => "buildings",
        Class::Beast => "game",
        Class::Ship => "ships",
    }
}
fn list(v: Vec<String>) -> String {
    match v.len() {
        0 => "nothing in particular".into(),
        1 => v[0].clone(),
        n => format!("{} and {}", v[..n - 1].join(", "), v[n - 1]),
    }
}
/// Whom it strikes harder than others, most of all first.
fn strong(k: UnitKind) -> Option<String> {
    let mut b: Vec<_> = k.def().bonus.iter().filter(|b| b.1 > 0).collect();
    b.sort_by_key(|b| -b.1);
    (!b.is_empty()).then(|| list(b.iter().map(|b| format!("{} (+{})", folk(b.0), b.1)).collect()))
}
/// Who strikes it harder than others, worst first.
fn weak(k: UnitKind) -> Option<String> {
    let class = k.def().class;
    let mut v: Vec<(i32, &str)> = UnitKind::ALL.into_iter().filter_map(|u| u.def().bonus.iter().find(|b| b.0 == class && b.1 > 0).map(|b| (b.1, u.def().name))).collect();
    v.sort_by_key(|x| -x.0);
    v.dedup_by_key(|x| x.1);
    v.truncate(4);
    (!v.is_empty()).then(|| list(v.into_iter().map(|(n, name)| format!("{name} (+{n})")).collect()))
}

struct Stage {
    of: Entry,
    game: Game,
    home: Vec<(Id, V2)>,
    at: V2,
    far: f32,
    /// Ticks at which they last set out, and whether they are away from their places.
    left: u32,
    away: bool,
    seen: glam::Vec3,
}

pub struct Archive {
    pub shelf: usize,
    pub open: [usize; 6],
    stage: Option<Stage>,
    turn: f32,
    pull: Option<f32>,
    /// Room left under the text, for the tests.
    pub spare: f32,
}
impl Default for Archive {
    fn default() -> Archive {
        Archive { shelf: 0, open: [0; 6], stage: None, turn: 0.75, pull: None, spare: 0.0 }
    }
}

const PANEL: f32 = 940.0;

impl Archive {
    pub fn entry(&self) -> Entry {
        shelf(self.shelf)[self.open[self.shelf]]
    }
    pub fn look_up(&mut self, e: Entry) {
        // Both kinds of raiders' ship are one entry, and so is a guard who is not Egypt's.
        let same = |x: &Entry| match (*x, e) {
            (Entry::Unit(UnitKind::RoyalGuard, a), Entry::Unit(UnitKind::RoyalGuard, b)) => (a == Civ::Egypt) == (b == Civ::Egypt),
            (Entry::Unit(a, _), Entry::Unit(b, _)) => a == b || a == UnitKind::RaiderShip && b == UnitKind::HornedShip,
            (a, b) => a == b,
        };
        let s = e.shelf();
        if let Some(i) = shelf(s).iter().position(same) {
            self.shelf = s;
            self.open[s] = i;
        }
    }
    pub fn game(&mut self) -> Option<&mut Game> {
        self.stage.as_mut().map(|s| &mut s.game)
    }
    /// Nobody is reading: take the stage down.
    pub fn close(&mut self) {
        self.stage = None;
    }

    /// Put what is being read about on the stage, let it move a little, and walk round it.
    pub fn play(&mut self, dt: f32, now: f32, r: &World3d, hush: &mut Audio, size: [f32; 2], serial: &mut u64) {
        let e = self.entry();
        if self.stage.as_ref().is_none_or(|s| s.of != e) {
            let (what, civ, far) = e.staged();
            let (w, whose, at) = World::exhibit(what, civ);
            // The ground is the same for all, so it is laid only once.
            let ground_id = self.stage.as_ref().map_or_else(|| { *serial += 1; *serial }, |s| s.game.serial);
            self.turn = 0.35;
            let me = if whose == GAIA { 0 } else { whose };
            let walks = matches!(what, Exhibit::Unit(_) | Exhibit::Band(_)) && whose != GAIA;
            let home = if walks { w.units.iter().map(|u| (u.id, u.pos)).collect() } else { Vec::new() };
            let (x, z) = at.to_f32();
            let seen = vec3(x, ground(&w.map, x, z).max(WATER), z);
            self.stage = Some(Stage { of: e, game: Game::new(w, me, ground_id), home, at, far, left: 0, away: false, seen });
        }
        if self.pull.is_none() {
            self.turn += dt * 0.12;
        }
        let turn = self.turn;
        let s = self.stage.as_mut().unwrap();
        // A few steps out and back, so that legs, wheels and sails are seen moving.
        let since = s.game.w.tick.saturating_sub(s.left);
        if !s.home.is_empty() && since > TPS * if s.away { 7 } else { 5 } {
            s.left = s.game.w.tick;
            s.away = !s.away;
            for (id, p) in &s.home {
                let d = if !s.away { V2::default() } else if s.game.w.units.get(*id).is_some_and(|u| u.kind.sea()) { V2::new(0, 7 * ONE) } else { V2::new(3 * ONE, 3 * ONE) };
                s.game.cmds.push(Cmd::Move { units: vec![*id], to: V2::new(p.x + d.x, p.y + d.y), attack: false, queue: false });
            }
        }
        s.game.advance(dt, r, hush, now);
        let lead = s.home.first().and_then(|h| s.game.w.units.get(h.0)).map(|u| s.game.pos(u));
        let (x, z) = s.at.to_f32();
        let to = lead.unwrap_or(vec3(x, ground(&s.game.w.map, x, z).max(WATER), z));
        s.seen += (to - s.seen) * (1.0 - (-dt * 5.0).exp());
        // The thing stands in the middle of what the panel leaves free.
        let [w, h] = size;
        let free = (w - PANEL - 30.0).max(200.0);
        let aspect = w / h;
        let dist = s.far * (h * 0.85 / free).max(1.0);
        let across = (w - free / 2.0) / w * 2.0 - 1.0;
        let right = vec3(turn.cos(), 0.0, -turn.sin());
        let rise = s.far * 0.09;
        let c = Camera { at: s.seen + vec3(0.0, rise, 0.0) - right * across * dist * (Camera::FOV * 0.5).tan() * aspect, dist, yaw: turn, pitch: 0.36 + (s.far - 5.6).max(0.0) * 0.015 };
        (s.game.cam, s.game.goal) = (c, c);
    }

    pub fn page(&mut self, cx: &mut Cx, go: &mut Vec<Go>) {
        let [_, h] = cx.ui.size;
        let r = R::new(30.0, 30.0, PANEL - 30.0, h - 60.0);
        super::menu::head(cx, r, "The Archive");
        let (x, wide) = (r.x + 32.0, r.w - 64.0);
        let bw = (wide - 50.0) / 6.0;
        for (i, t) in SHELVES.into_iter().enumerate() {
            if cx.button(R::new(x + i as f32 * (bw + 10.0), r.y + 98.0, bw, 42.0), t, self.shelf == i) {
                self.shelf = i;
            }
        }
        let all = shelf(self.shelf);
        // The arrow keys walk along the shelf.
        let n = all.len();
        let at = self.open[self.shelf];
        for (k, to) in [(KeyCode::ArrowRight, (at + 1) % n), (KeyCode::ArrowLeft, (at + n - 1) % n), (KeyCode::ArrowDown, (at + 9).min(n - 1)), (KeyCode::ArrowUp, at.saturating_sub(9))] {
            if cx.key(k) {
                self.open[self.shelf] = to;
            }
        }
        let gap = 6.0;
        let side = (wide - gap * 8.0) / 9.0;
        let tall = if h < 1040.0 { side * 0.80 } else { side * 0.92 };
        let top = r.y + 154.0;
        let mut under = None;
        for (i, e) in all.iter().enumerate() {
            let q = R::new(x + (i % 9) as f32 * (side + gap), top + (i / 9) as f32 * (tall + gap), side, tall);
            let on = self.open[self.shelf] == i;
            let name = e.name();
            cx.spot(&name, q);
            let hot = cx.hot(q);
            cx.ui.frame(q, if on { CELL_HI } else { CELL }, if on || hot { OCHRE } else { LINE }, 5.0, if on { 2.5 } else { 1.2 });
            let s = tall - 6.0;
            cx.icon(e.picture(), R::new(q.x + (side - s) / 2.0, q.y + 3.0, s, s), WHITE);
            if hot {
                if !on {
                    under = Some((q, name, i >= 9));
                }
                if cx.click {
                    self.open[self.shelf] = i;
                    cx.click = false;
                    cx.au.play(Sfx::Click);
                }
            }
        }
        self.spare = r.y + r.h - self.detail(cx, x, top + all.len().div_ceil(9) as f32 * (tall + gap) + 14.0, wide);
        if let Some((q, name, above)) = under {
            let w = cx.ui.width(Font::Bold, 18.0, &name) + 24.0;
            let b = R::new((q.x + q.w / 2.0 - w / 2.0).clamp(r.x + 8.0, r.x + r.w - w - 8.0), if above { q.y - 28.0 } else { q.y + q.h - 4.0 }, w, 32.0);
            cx.ui.frame(b, PANEL_LO, OCHRE, 4.0, 1.0);
            cx.center(Font::Bold, 18.0, b.x + w / 2.0, b.y + 5.0, BONE, &name);
        }
        cx.text(Font::Body, 17.0, x, r.y + r.h - 38.0, DIM, "The arrow keys walk along the shelf. Drag the picture to turn it.");
        if cx.button(R::new(r.x + r.w - 196.0, r.y + 32.0, 164.0, 46.0), "Back", false) {
            go.push(Go::Back);
        }
        // Drag the stage to turn it.
        let free = cx.m[0] > r.x + r.w;
        if cx.held[0] && (free && cx.click || self.pull.is_some()) {
            if let Some(was) = self.pull {
                self.turn -= (cx.m[0] - was) * 0.008;
            }
            self.pull = Some(cx.m[0]);
        } else {
            self.pull = None;
        }
    }

    /// Returns where the text ends.
    fn detail(&self, cx: &mut Cx, x: f32, top: f32, wide: f32) -> f32 {
        let e = self.entry();
        let mut y = top;
        cx.text(Font::Title, 34.0, x, y, BONE, &e.name());
        y += 44.0;
        // What it is, in a line.
        let (line, desc) = match e {
            Entry::Unit(k, c) => {
                let d = k.def();
                let who = match k {
                    UnitKind::SeaRaider | UnitKind::HornedRaider | UnitKind::RaiderShip | UnitKind::LandRaider => "Comes with the collapse".to_string(),
                    UnitKind::King => "In stories only".into(),
                    UnitKind::Gazelle => "Wild".into(),
                    UnitKind::OxCart => "Only in the story of the Eighth Year".into(),
                    UnitKind::Chariot => format!("{}. {}. All peoples outside the Aegean", d.from.def().name, d.era.name()),
                    UnitKind::ChariotWarrior => format!("{}. {}. Mycenaeans and Minoans", d.from.def().name, d.era.name()),
                    UnitKind::RoyalGuard if c == Civ::Egypt => format!("{}. {}. Egyptians", d.from.def().name, d.era.name()),
                    _ => format!("{}. {}. {}", d.from.def().name, d.era.name(), d.civ.map_or("All peoples", |c| c.name())),
                };
                (who, k.desc(c).to_string())
            }
            Entry::Building(k) => (if k.built() { k.def().era.name().to_string() } else { "In stories only".into() }, k.def().desc.to_string()),
            Entry::Craft(t) => {
                let d = t.def();
                let after = d.needs.map_or(String::new(), |n| format!(". Follows {}", n.def().name));
                (format!("{}. {}{after}", d.at.def().name, d.era.name()), d.desc.to_string())
            }
            Entry::Age(a) => (lore::age(a).0.to_string(), match a {
                Era::Early => "Settlers, Levies and the first fields. Everyone begins here.".into(),
                _ => {
                    let units: Vec<String> = UnitKind::ALL.into_iter().filter(|u| u.trained() && u.def().era == a && u.def().civ.is_none() && *u != UnitKind::ChariotWarrior).map(|u| u.def().name.to_string()).collect();
                    format!("Opens the {}.", list(units))
                }
            }),
            Entry::People(c) => (c.epithet().to_string(), c.traits().join(". ") + "."),
            Entry::Trouble(i) => (TROUBLES[i].when.to_string(), TROUBLES[i].does.to_string()),
        };
        cx.text(Font::Bold, 18.0, x, y, OCHRE, &line);
        y += 27.0;
        y = cx.para(19.0, x, y, wide, BONE, &desc) + 8.0;
        let cost = match e {
            Entry::Unit(k, _) if k.trained() => Some(k.def().cost),
            Entry::Building(k) if k.built() => Some(k.def().cost),
            Entry::Craft(t) => Some(t.def().cost),
            Entry::Age(a) if a != Era::Early => Some(a.advance().0),
            _ => None,
        };
        let mut facts: Vec<(&str, String)> = Vec::new();
        match e {
            Entry::Unit(k, _) => {
                let d = k.def();
                facts.push(("Health", d.hp.to_string()));
                if d.atk > 0 {
                    facts.push(("Strikes for", d.atk.to_string()));
                    if d.range > ONE {
                        facts.push(("Reach", format!("{:.1}", d.range as f32 / ONE as f32)));
                    }
                }
                facts.push(("Armour", format!("{} blade, {} pierce", d.armor[0], d.armor[1])));
                facts.push(("Pace", format!("{:.1}", d.speed as f32 * TPS as f32 / ONE as f32)));
                if d.hold > 0 {
                    facts.push(("Carries", d.hold.to_string()));
                }
            }
            Entry::Building(k) => {
                let d = k.def();
                facts.push(("Health", d.hp.to_string()));
                facts.push(("Armour", format!("{} blade, {} pierce", d.armor[0], d.armor[1])));
                if d.pop > 0 {
                    facts.push(("Houses", d.pop.to_string()));
                }
                if d.atk > 0 {
                    facts.push(("Arrows for", d.atk.to_string()));
                }
            }
            _ => {}
        }
        if cost.is_some() || !facts.is_empty() {
            let mut fx = x;
            if let Some(c) = cost {
                fx += cx.cost(x - 3.0, y + 3.0, c, [9999; 4]) + 12.0;
            }
            for (k, v) in facts {
                fx += cx.text(Font::Body, 18.0, fx, y + 3.0, DIM, k) + 7.0;
                fx += cx.text(Font::Bold, 18.0, fx, y + 3.0, BONE, &v) + 20.0;
            }
            y += 34.0;
        }
        let mut row = |cx: &mut Cx, k: &str, v: String| {
            let kw = cx.text(Font::Bold, 18.0, x, y, OCHRE, k) + 9.0;
            y = cx.para(18.0, x + kw, y, wide - kw, BONE, &v) + 3.0;
        };
        match e {
            Entry::Unit(k, _) => {
                if let Some(s) = strong(k) {
                    row(cx, "Strikes hardest at", s);
                }
                if let Some(s) = weak(k) {
                    row(cx, "Beware of", s);
                }
            }
            Entry::Building(k) => {
                let t: Vec<String> = k.trains().map(|u| u.def().name.to_string()).collect();
                if !t.is_empty() {
                    row(cx, "Trains", list(t));
                }
                let t: Vec<String> = k.techs().map(|t| t.def().name.to_string()).collect();
                if !t.is_empty() {
                    row(cx, "Teaches", list(t));
                }
            }
            Entry::People(c) => row(cx, "When the age falls", ["they flourish", "they hold firm", "they struggle", "they fall hard, and rise later", "they fall hardest of all"][c.fragility() as usize - 1].into()),
            _ => {}
        }
        // What is known.
        let l = e.lore();
        y += 8.0;
        cx.ui.line([x, y], [x + wide, y], 1.0, fade(LINE, 0.8));
        y += 13.0;
        let hw = cx.text(Font::Title, 24.0, x, y - 4.0, BONE, "What is known");
        let c = match l.grade { "Attested" => GOOD, "Debated" => OCHRE, _ => DIM };
        let gw = cx.ui.width(Font::Bold, 17.0, l.grade) + 20.0;
        cx.ui.frame(R::new(x + hw + 16.0, y - 2.0, gw, 27.0), INK, c, 5.0, 1.2);
        cx.text(Font::Bold, 17.0, x + hw + 26.0, y + 1.0, c, l.grade);
        if !l.from.is_empty() {
            cx.right(Font::Body, 17.0, x + wide, y + 1.0, DIM, &format!("After {}", l.from));
        }
        cx.para(if cx.ui.size[1] < 1040.0 { 20.0 } else { 22.0 }, x, y + 36.0, wide, BONE, l.text)
    }
}
