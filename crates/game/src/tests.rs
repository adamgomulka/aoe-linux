//! Plays the game through the same events a person produces and checks what happened.
//!
//! Needs a graphics card: Vulkan, or Metal on a Mac. `CC_SOFT=1` uses the processor instead; `CC_SHOTS=dir` keeps
//! screenshots of every scene.

#[path = "../../sim/tests/general/mod.rs"]
mod general;

use crate::client::game::*;
use crate::client::store::*;
use crate::client::*;
use crate::render::models::Id as M;
use crate::render::{gpu::*, world::*};
use cc_sim::units::{Order, Target};
use cc_sim::*;
use glam::vec3;
use std::path::PathBuf;
use wgpu::*;

/// Write a picture to the folder in `CC_SHOTS`, if there is one.
fn keep(name: &str, w: u32, h: u32, px: &[u8]) {
    if let Some(d) = std::env::var_os("CC_SHOTS") {
        std::fs::create_dir_all(&d).unwrap();
        let f = std::fs::File::create(PathBuf::from(d).join(format!("{name}.png"))).unwrap();
        let mut e = png::Encoder::new(std::io::BufWriter::new(f), w, h);
        e.set_color(png::ColorType::Rgba);
        e.set_compression(png::Compression::Fast);
        e.write_header().unwrap().write_image_data(px).unwrap();
    }
}

/// A place at the graphics card. Each test fills some 700 MB of it, so only a few may at once,
/// and fewer still on a Mac, where that comes out of everybody's memory.
struct Permit;
const PLACES: u32 = if cfg!(target_os = "macos") { 3 } else { 8 };
static TAKEN: (std::sync::Mutex<u32>, std::sync::Condvar) = (std::sync::Mutex::new(0), std::sync::Condvar::new());
impl Permit {
    fn wait() -> Permit {
        let mut n = TAKEN.1.wait_while(TAKEN.0.lock().unwrap(), |n| *n >= PLACES).unwrap();
        *n += 1;
        Permit
    }
}
impl std::ops::Drop for Permit {
    fn drop(&mut self) {
        *TAKEN.0.lock().unwrap() -= 1;
        TAKEN.1.notify_one();
    }
}

struct Bot {
    c: Client,
    out: Texture,
    w: u32,
    h: u32,
    dir: PathBuf,
    /// Given back last of all.
    _permit: Permit,
}

fn soft() -> bool {
    std::env::var_os("CC_SOFT").is_some()
}

impl Bot {
    fn new(name: &str, w: u32, h: u32, rt: bool) -> Bot {
        let _permit = Permit::wait();
        let dir = std::env::temp_dir().join(format!("cc-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let g = Gpu::new(instance(), None, soft(), rt).expect("a graphics device");
        let out = g.texture("test", w, h, g.out, TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC, 1, 1);
        Bot { c: Client::new(g, Some(dir.clone()), true), out, w, h, dir, _permit }
    }
    /// Close the game and open it again.
    fn restart(&mut self) {
        let g = Gpu::new(instance(), None, soft(), self.c.g.rt).expect("a graphics device");
        self.out = g.texture("test", self.w, self.h, g.out, TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC, 1, 1);
        self.c = Client::new(g, Some(self.dir.clone()), true);
    }
    fn play(name: &str, cfg: Config) -> Bot {
        let mut b = Bot::new(name, 1920, 1080, true);
        b.c.start(World::new(cfg));
        b.run(3);
        b
    }
    fn run(&mut self, n: usize) {
        for _ in 0..n {
            self.c.frame(&view(&self.out), self.w, self.h, 1.0 / 30.0);
        }
        let _ = self.c.g.device.poll(PollType::Wait { submission_index: None, timeout: None });
        let e = self.c.g.errors.lock().unwrap();
        assert!(e.is_empty(), "graphics errors: {e:?}");
    }
    /// Let game time pass without drawing it all.
    fn pass(&mut self, sec: u32) {
        let g = self.game();
        for _ in 0..sec * TPS {
            let cmds: Vec<(u8, Cmd)> = g.cmds.drain(..).map(|c| (g.me, c)).collect();
            if let Some(r) = &mut g.reel {
                r.take(g.w.tick, &cmds);
            }
            g.w.step(&cmds);
        }
        self.run(2);
    }
    fn game(&mut self) -> &mut Game {
        self.c.game.as_mut().expect("in a match")
    }
    fn to(&mut self, x: f32, y: f32) {
        self.c.event(Ev::Move(x, y));
        self.run(1);
    }
    fn button(&mut self, b: Btn, x: f32, y: f32) {
        self.to(x, y);
        self.c.event(Ev::Button(b, true));
        self.run(1);
        self.c.event(Ev::Button(b, false));
        self.run(1);
    }
    fn drag(&mut self, a: [f32; 2], b: [f32; 2]) {
        self.to(a[0], a[1]);
        self.c.event(Ev::Button(Btn::Left, true));
        self.run(1);
        self.to((a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0);
        self.to(b[0], b[1]);
        self.c.event(Ev::Button(Btn::Left, false));
        self.run(1);
    }
    fn key(&mut self, k: KeyCode) {
        self.c.event(Ev::Key(k, true));
        self.run(1);
        self.c.event(Ev::Key(k, false));
        self.run(1);
    }
    /// Click a widget by its name.
    fn press(&mut self, label: &str) {
        let r = self.c.spots.iter().find(|s| s.0 == label).unwrap_or_else(|| panic!("no '{label}' among {:?}", self.c.spots.iter().map(|s| &s.0).collect::<Vec<_>>())).1;
        let s = self.c.ui.scale;
        self.button(Btn::Left, r.mid()[0] * s, r.mid()[1] * s);
    }
    fn has(&self, label: &str) -> bool {
        self.c.spots.iter().any(|s| s.0 == label)
    }
    /// Pixel of a map position, after bringing it into view.
    fn aim(&mut self, p: V2) -> (f32, f32) {
        self.game().look_at(p);
        self.run(40);
        self.at(p)
    }
    fn at(&mut self, p: V2) -> (f32, f32) {
        let s = self.c.ui.scale;
        let g = self.game();
        let (x, z) = p.to_f32();
        let q = g.project(vec3(x, crate::scene::ground(&g.w.map, x, z) + 0.05, z)).expect("on screen");
        (q.x * s, q.y * s)
    }
    /// The same for something afloat.
    fn at_sea(&mut self, p: V2) -> (f32, f32) {
        let s = self.c.ui.scale;
        let (x, z) = p.to_f32();
        let q = self.game().project(vec3(x, crate::render::world::WATER, z)).expect("on screen");
        (q.x * s, q.y * s)
    }
    fn shot(&mut self, name: &str) {
        self.run(1);
        let px = self.c.g.read(&self.out, 4);
        // Never blank: some variety of colour must have been drawn.
        let mut seen = std::collections::HashSet::new();
        for p in px.chunks_exact(4).step_by(997) {
            seen.insert([p[0], p[1], p[2]]);
        }
        assert!(seen.len() > 40, "{name} looks blank: {} colours", seen.len());
        keep(name, self.w, self.h, &px);
    }
    fn units(&mut self, k: UnitKind) -> Vec<Id> {
        let g = self.game();
        g.w.units.iter().filter(|u| u.owner == g.me && u.kind == k).map(|u| u.id).collect()
    }
    fn free_spot(&mut self, k: BuildingKind, near: V2, min: i32) -> (i32, i32) {
        let g = self.game();
        let s = k.def().size;
        (min..25).flat_map(|r| cc_sim::cmd::ring(near.tx(), near.ty(), r)).find(|(x, y)| {
            g.w.can_place(g.me, k, *x, *y).is_ok() && cc_sim::math::Rect::sized(*x, *y, s).grow(1).tiles().all(|(a, b)| g.w.map.inside(a, b) && g.w.map.buildable(a, b))
        }).expect("room to build")
    }
}
impl std::ops::Drop for Bot {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn duel(seed: u64) -> Config {
    Config { seed, map: MapKind::Riverlands, size: 96, reveal: false, collapse: false, seats: vec![Seat { civ: Civ::Egypt, ai: None }, Seat { civ: Civ::Mycenae, ai: Some(Difficulty::Gentle) }] }
}
fn home(b: &mut Bot) -> V2 {
    let g = b.game();
    g.w.bldgs.iter().find(|x| x.owner == g.me && x.kind == BuildingKind::Palace).unwrap().rect().center()
}

#[test]
fn menus_lead_everywhere_and_back() {
    let mut b = Bot::new("menus", 1920, 1080, true);
    b.run(2);
    for _ in 0..400 {
        if b.c.demo.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
        b.run(1);
    }
    assert!(b.c.demo.is_some(), "the title battle never appeared");
    b.run(20);
    b.shot("title");
    assert!(!b.has("Continue"), "nothing to continue yet");
    b.press("How to Play");
    b.shot("help");
    b.key(KeyCode::Escape);
    b.press("Settings");
    b.shot("settings");
    b.press("Shadow map");
    assert_eq!(b.c.r.shadows, Shadows::Map);
    b.shot("settings-shadow-map");
    b.press("None");
    b.press("Off ");
    assert_eq!((b.c.r.shadows, b.c.r.samples), (Shadows::Off, 1));
    b.run(3);
    b.press("Large");
    b.run(1);
    b.press("Music");
    b.press("Done");
    assert_eq!(b.c.screen, Screen::Title);
    let kept = Store::new(Some(b.dir.clone())).settings(true);
    assert_eq!(kept, b.c.set, "settings survive a restart");
    b.press("Settings");
    b.press("Normal");
    if b.c.g.rt {
        b.press("Ray traced");
    }
    b.press("4x");
    b.press("Done");
    b.press("New Game");
    b.press("Assyrians");
    b.press("Deep Wood");
    b.press("3");
    b.press("Fierce");
    b.press("Large");
    b.press("One");
    b.shot("setup");
    b.press("Begin");
    let g = b.game();
    let mut civs: Vec<Civ> = g.w.cfg.seats.iter().map(|s| s.civ).collect();
    civs.sort_by_key(|c| *c as u8);
    civs.dedup();
    assert_eq!((civs.len(), g.w.cfg.collapse), (4, true), "every rival is a different people");
    assert_eq!((g.w.cfg.map, g.w.cfg.size, g.w.peoples(), g.w.players[0].civ), (MapKind::DeepWood, 176, 4, Civ::Assyria));
    assert!(g.w.friends(0, 1) && g.w.foes(0, 2) && g.w.foes(1, 3), "one rival stands with you");
    b.run(30);
    b.shot("first-look");
    b.key(KeyCode::Escape);
    b.shot("pause");
    let t = b.game().w.tick;
    b.run(20);
    assert_eq!(b.game().w.tick, t, "time stands still in the menu");
    b.press("Save Game");
    b.press("Settings");
    b.press("Done");
    assert!(b.has("Resume"), "back to the pause menu, not the title");
    b.press("Main Menu");
    assert!(b.c.game.is_none());
    b.press("Load Game");
    b.shot("load");
    b.press("Back");
    b.press("Continue");
    assert_eq!(b.game().w.peoples(), 4);
    assert!(b.game().w.tick >= t);
}

#[test]
fn a_settlement_grows_by_mouse_and_keyboard() {
    let mut b = Bot::play("settle", duel(5));
    let hall = home(&mut b);
    b.aim(hall);
    // Sweep up the settlers.
    b.drag([500.0, 160.0], [1400.0, 780.0]);
    let all = b.units(UnitKind::Settler);
    let mut sel = b.game().sel.clone();
    sel.sort();
    assert_eq!(sel, all, "the box takes every settler");
    b.shot("selected");

    // Berries, by right click.
    let berry = {
        let g = b.game();
        g.w.map.nodes.iter().filter(|n| n.kind == NodeKind::Berry).min_by_key(|n| n.pos().dist(hall)).unwrap().pos()
    };
    let (x, y) = b.aim(berry);
    b.button(Btn::Right, x, y - 6.0);
    b.run(3);
    let g = b.game();
    let busy = g.w.units.iter().filter(|u| u.owner == 0 && matches!(u.order, Order::Gather { kind: NodeKind::Berry, .. })).count();
    assert_eq!(busy, all.len(), "right-clicking berries sends settlers to pick them");

    // Train with the hall's first button, queue five with Shift, cancel one.
    b.key(KeyCode::KeyH);
    b.run(30);
    b.key(KeyCode::KeyQ);
    b.run(3);
    b.shot("hall");
    let id = b.game().bsel.unwrap();
    assert_eq!(b.game().w.bldgs.get(id).unwrap().queue.len(), 1);
    b.game().w.players[0].stock = [5000, 5000, 5000, 5000];
    b.c.event(Ev::Key(KeyCode::ShiftLeft, true));
    b.press("Settler");
    b.c.event(Ev::Key(KeyCode::ShiftLeft, false));
    b.run(3);
    assert_eq!(b.game().w.bldgs.get(id).unwrap().queue.len(), 6);
    b.press("Queue 3");
    b.run(3);
    assert_eq!(b.game().w.bldgs.get(id).unwrap().queue.len(), 5);

    // Rally on a tree: newcomers start chopping.
    let tree = {
        let g = b.game();
        g.w.map.nodes.iter().filter(|n| n.kind == NodeKind::Tree && g.w.explored(0, n.x, n.y)).min_by_key(|n| n.pos().dist(hall)).unwrap().pos()
    };
    let (x, y) = b.aim(tree);
    b.button(Btn::Right, x, y - 8.0);
    b.run(3);
    assert!(b.game().w.bldgs.get(id).unwrap().rally.is_some());
    // It can be cleared, by a right click on the building or by its button, and set anew.
    for by_button in [false, true] {
        assert!(b.has("Clear rally point"));
        b.shot("rally");
        if by_button {
            b.press("Clear rally point");
        } else {
            let (x, y) = b.aim(hall);
            b.button(Btn::Right, x, y);
        }
        b.run(3);
        assert_eq!((b.game().w.bldgs.get(id).unwrap().rally, b.game().bsel), (None, Some(id)), "by button: {by_button}");
        assert!(!b.has("Clear rally point"));
        let (x, y) = b.aim(tree);
        b.button(Btn::Right, x, y - 8.0);
        b.run(3);
        assert!(b.game().w.bldgs.get(id).unwrap().rally.is_some());
    }
    let trained = b.game().w.players[0].stats.trained;
    b.pass(25);
    assert_eq!(b.game().w.players[0].stats.trained, trained, "nobody is trained without a roof");
    let (tx, ty) = b.free_spot(BuildingKind::MusterYard, hall, 5);
    b.game().w.found(0, BuildingKind::Palace, tx, ty, true);
    b.pass(45);
    let chopping = b.game().w.units.iter().filter(|u| u.owner == 0 && matches!(u.order, Order::Gather { kind: NodeKind::Tree, .. })).count();
    assert!(chopping >= 1, "a rallied settler works the tree");

    // Place a Dwelling with the grid keys.
    b.game().w.players[0].stock = [5000, 5000, 5000, 5000];
    let one = b.units(UnitKind::Settler)[0];
    b.game().clear();
    b.game().sel = vec![one];
    b.run(1);
    b.key(KeyCode::KeyQ);
    assert_eq!(b.game().page, Page::Village);
    b.key(KeyCode::KeyQ);
    assert_eq!(b.game().mode, Mode::Place(BuildingKind::Dwelling));
    let (tx, ty) = b.free_spot(BuildingKind::Dwelling, hall, 5);
    let (x, y) = b.aim(V2 { x: (tx + 1) * ONE, y: (ty + 1) * ONE });
    b.to(x, y);
    b.shot("placing");
    b.button(Btn::Left, x, y);
    b.run(3);
    let homes: Vec<(i32, i32)> = b.game().w.bldgs.iter().filter(|q| q.owner == 0 && q.kind == BuildingKind::Dwelling).map(|q| (q.x, q.y)).collect();
    assert_eq!(homes, [(tx, ty)], "the building lands under the pointer");
    assert_eq!(b.game().mode, Mode::Normal);
    b.pass(12);
    b.shot("building");
    b.pass(50);
    assert!(b.game().w.bldgs.iter().any(|q| q.kind == BuildingKind::Dwelling && q.owner == 0 && q.done), "one settler finishes a home in a minute");

    // A wall, dragged.
    b.game().clear();
    b.game().sel = vec![one];
    b.run(1);
    b.key(KeyCode::KeyW);
    b.press("Palisade");
    let (tx, ty) = b.free_spot(BuildingKind::MusterYard, hall, 9);
    let mid = |x: i32, y: i32| V2 { x: x * ONE + ONE / 2, y: y * ONE + ONE / 2 };
    b.aim(mid(tx, ty));
    let (p, q) = (b.at(mid(tx, ty)), b.at(mid(tx + 3, ty)));
    b.to(p.0, p.1);
    b.c.event(Ev::Button(Btn::Left, true));
    b.run(1);
    b.to(q.0, q.1);
    b.shot("wall");
    b.c.event(Ev::Button(Btn::Left, false));
    b.run(4);
    let wall = b.game().w.bldgs.iter().filter(|q| q.kind == BuildingKind::Palisade).count();
    assert_eq!(wall, 4, "one post for each tile dragged over");
}

#[test]
fn armies_obey_and_battles_look_like_battles() {
    let mut cfg = duel(9);
    cfg.reveal = true;
    cfg.map = MapKind::OpenSteppe;
    let mut b = Bot::play("army", cfg);
    let hall = home(&mut b);
    let field = {
        let g = b.game();
        let n = g.w.map.n / 2;
        g.w.map.nearest_free(n, n, None, 30).map(|(x, y)| V2::tile(x, y)).unwrap()
    };
    for p in 0..2u8 {
        b.game().w.players[p as usize].era = Era::Late;
        for i in 0..36 {
            let k = [UnitKind::Spearman, UnitKind::Swordsman, UnitKind::Archer, UnitKind::Chariot, UnitKind::NubianBowman, UnitKind::SiegeTower][i as usize % 6];
            let k = if p == 1 && k == UnitKind::NubianBowman { UnitKind::PanoplyBearer } else { k };
            let at = V2 { x: field.x + (i % 9 - 4) * 900, y: field.y + (i / 9) * 900 + if p == 0 { 5 * ONE } else { -9 * ONE } };
            b.game().w.spawn(p, k, at);
        }
    }
    b.run(2);
    b.aim(field);
    // Double-click takes every spearman in view.
    let spear = b.units(UnitKind::Spearman);
    let at = b.game().w.units.get(spear[0]).unwrap().pos;
    let (x, y) = b.at(at);
    b.button(Btn::Left, x, y - 12.0);
    assert_eq!(b.game().sel.len(), 1);
    b.button(Btn::Left, x, y - 12.0);
    assert_eq!(b.game().sel.len(), spear.len(), "double-click selects the kind");
    // Groups.
    b.c.event(Ev::Key(KeyCode::ControlLeft, true));
    b.key(KeyCode::Digit1);
    b.c.event(Ev::Key(KeyCode::ControlLeft, false));
    b.game().clear();
    b.key(KeyCode::Digit1);
    assert_eq!(b.game().sel.len(), spear.len(), "a group comes back");
    // Everyone, then attack-move.
    let mine: Vec<Id> = b.game().w.units.iter().filter(|u| u.owner == 0 && u.kind.military()).map(|u| u.id).collect();
    b.game().clear();
    b.game().sel = mine.clone();
    b.run(1);
    b.shot("army");
    b.key(KeyCode::KeyA);
    assert_eq!(b.game().mode, Mode::Attack);
    let (x, y) = b.at(V2 { x: field.x, y: field.y - 6 * ONE });
    b.button(Btn::Left, x, y);
    b.run(3);
    assert!(b.game().w.units.iter().filter(|u| u.owner == 0 && matches!(u.order, Order::March { .. } | Order::Attack { .. })).count() > 30);
    b.run(150);
    b.shot("battle");
    b.run(150);
    b.shot("battle-late");
    let mut lost = 0;
    for _ in 0..12 {
        lost = b.game().w.players.iter().map(|p| p.stats.losses).sum::<u32>();
        if lost > 5 {
            break;
        }
        b.pass(5);
    }
    assert!(lost > 5, "a fight has casualties, saw {lost}");
    // Enemy buildings can be attacked by right click.
    let foe = {
        let g = b.game();
        let q = g.w.bldgs.iter().find(|q| q.owner == 1 && q.kind == BuildingKind::Palace).unwrap();
        (q.id, q.rect().center())
    };
    let left: Vec<Id> = mine.into_iter().filter(|i| b.game().w.units.get(*i).is_some()).collect();
    if !left.is_empty() {
        b.game().sel = left.clone();
        let (x, y) = b.aim(foe.1);
        b.button(Btn::Right, x, y);
        b.run(3);
        assert!(b.game().w.units.iter().any(|u| u.owner == 0 && matches!(u.order, Order::Attack { target: Target::Building(t), .. } if t == foe.0)), "right-click attacks a building");
    }
    let _ = hall;
}

/// Everything there is, close enough to judge.
#[test]
fn every_unit_and_building_can_be_seen() {
    let mut b = Bot::new("parade", 1920, 1080, true);
    let seats = || vec![Seat { civ: Civ::Hatti, ai: None }, Seat { civ: Civ::Canaan, ai: None }];
    let look = |b: &mut Bot, at: V2, dist: f32, name: &str| {
        b.game().clear();
        b.game().look_at(at);
        b.game().goal.dist = dist;
        b.run(45);
        b.shot(name);
    };
    let mut w = World::new(Config { seed: 4, map: MapKind::OpenSteppe, size: 128, reveal: true, collapse: false, seats: seats() });
    // The widest clear ground.
    let clear = |w: &World, r: i32| {
        (0..60).flat_map(|k| cc_sim::cmd::ring(w.map.n / 2, w.map.n / 2, k)).find(|(x, y)| cc_sim::math::Rect::sized(*x - r, *y - r, 2 * r + 1).tiles().all(|(a, b)| w.map.inside(a, b) && w.map.buildable(a, b)))
    };
    let (x, y) = (5..14).rev().find_map(|r| clear(&w, r)).expect("open ground");
    let land: Vec<UnitKind> = UnitKind::ALL.into_iter().filter(|k| !k.sea()).collect();
    for (i, k) in land.iter().enumerate() {
        let tall = matches!(k, UnitKind::Ram | UnitKind::SiegeTower);
        let (c, r) = (i as i32 % 6 - 3, if tall { -2 } else { i as i32 / 6 - 1 });
        // Rows run across the screen: x + y rises to the right.
        w.spawn(0, *k, V2 { x: x * ONE + (c - r) * 1150, y: y * ONE - (c + r) * 1150 });
    }
    let mid = V2::tile(x, y);
    b.c.start(w.clone());
    look(&mut b, mid, 11.0, "parade-units");
    // Kings, each in the dress of his own people.
    let civs = [Civ::Egypt, Civ::Hatti, Civ::Canaan, Civ::Assyria];
    let mut w = World::new(Config { seats: civs.map(|civ| Seat { civ, ai: None }).to_vec(), size: 176, ..w.cfg.clone() });
    let (kx, ky) = (5..14).rev().find_map(|r| clear(&w, r)).expect("open ground");
    for p in 0..4 {
        let c = p as i32 * 2 - 3;
        w.spawn(p, UnitKind::King, V2 { x: kx * ONE + c * 900, y: ky * ONE - c * 900 });
    }
    b.c.start(w);
    b.game().paused = true;
    look(&mut b, V2::tile(kx, ky), 9.0, "parade-kings");
    let w = World::new(Config { seed: 4, map: MapKind::OpenSteppe, size: 128, reveal: true, collapse: false, seats: seats() });
    for (n, set) in BuildingKind::ALL.chunks(6).enumerate() {
        let mut w = World::new(w.cfg.clone());
        for (i, k) in set.iter().filter(|k| **k != BuildingKind::Harbour).enumerate() {
            let (c, r) = (i as i32 % 3 - 1, i as i32 / 3);
            w.found(0, *k, x - 1 + (c - r) * 4, y - 1 - (c + r) * 4, true);
        }
        b.c.start(w);
        look(&mut b, mid, 19.0, &format!("parade-buildings-{n}"));
    }
    let mut w = World::new(Config { seed: 4, map: MapKind::MiddleSea, size: 96, reveal: true, collapse: false, seats: seats() });
    let (x, y) = haven(&w, 0);
    w.found(0, BuildingKind::Harbour, x, y, true);
    w.step(&[]);
    let mut at = V2::tile(x + 1, y + 1);
    let mut placed = 0;
    let fleet: Vec<UnitKind> = UnitKind::ALL.into_iter().filter(|k| k.sea()).collect();
    for r in 2..12 {
        for (tx, ty) in cc_sim::cmd::ring(x + 1, y + 1, r) {
            let p = V2::tile(tx, ty);
            if placed < fleet.len() && w.map.free(true, tx, ty, 0) && w.map.region(true, tx, ty) != 0 && w.units.iter().all(|u| u.pos.dist(p) > 2 * ONE + ONE / 2) {
                w.spawn(0, fleet[placed], p);
                placed += 1;
                at = V2 { x: (at.x + p.x) / 2, y: (at.y + p.y) / 2 };
            }
        }
    }
    assert_eq!(placed, fleet.len());
    b.c.start(w);
    look(&mut b, at, 11.0, "parade-ships");
    look(&mut b, at, 22.0, "parade-harbour");
}

fn haven(w: &World, p: u8) -> (i32, i32) {
    let s = w.players[p as usize].start;
    let home = w.map.nearest_free(s.0, s.1, None, 8).map(|(x, y)| w.map.comp_at(x, y)).unwrap();
    (4..40)
        .flat_map(|r| cc_sim::cmd::ring(s.0, s.1, r))
        .find(|(x, y)| w.can_place(p, BuildingKind::Harbour, *x, *y).is_ok() && w.map.touches(cc_sim::math::Rect::sized(*x, *y, 3), home))
        .expect("a shore to build on")
}

/// A harbour raised, a ship filled and emptied and a scout sent off, all by mouse and keyboard.
#[test]
fn the_sea_is_crossed_by_mouse_and_keyboard() {
    let mut cfg = duel(3);
    cfg.map = MapKind::BrokenIsles;
    let mut b = Bot::play("sea", cfg);
    let hall = home(&mut b);
    let g = b.game();
    g.w.players[0].stock = [5000; 4];
    g.w.players[0].era = Era::Middle;
    // Off exploring at a key press, then called back by any other order.
    let scout = g.w.units.iter().find(|u| u.owner == 0 && u.kind == UnitKind::Outrunner).unwrap().id;
    g.sel = vec![scout];
    b.run(1);
    assert!(b.has("Explore"));
    b.key(KeyCode::KeyD);
    b.run(3);
    assert_eq!(b.game().w.units.get(scout).unwrap().order, Order::Explore);
    let known = |g: &Game| (0..g.w.map.n * g.w.map.n).filter(|i| g.w.explored(0, i % g.w.map.n, i / g.w.map.n)).count();
    let before = known(b.game());
    b.pass(30);
    let after = known(b.game());
    assert!(after > before + 150, "an explorer uncovers ground: {before} then {after}");
    b.shot("exploring");
    b.key(KeyCode::KeyS);
    b.run(3);
    assert_ne!(b.game().w.units.get(scout).unwrap().order, Order::Explore, "Stop ends it");

    // The harbour, from the build menu.
    let builders = b.units(UnitKind::Settler);
    // The shore has to be known before anyone can build there.
    b.game().w.players[0].sight.iter_mut().for_each(|t| *t = (*t).max(1));
    let (hx, hy) = haven(&b.game().w, 0);
    b.game().clear();
    b.game().sel = builders.clone();
    b.run(1);
    b.key(KeyCode::KeyQ);
    b.press("Harbour");
    assert_eq!(b.game().mode, Mode::Place(BuildingKind::Harbour));
    let mid = V2 { x: hx * ONE + 3 * ONE / 2, y: hy * ONE + 3 * ONE / 2 };
    b.aim(mid);
    let (x, y) = b.at_sea(mid);
    b.to(x, y);
    b.shot("placing-harbour");
    b.button(Btn::Left, x, y);
    b.run(3);
    let port = b.game().w.bldgs.iter().find(|q| q.owner == 0 && q.kind == BuildingKind::Harbour).map(|q| (q.id, q.x, q.y));
    let (port, px, py) = port.expect("a harbour is laid out");
    assert_eq!((px, py), (hx, hy), "it lands under the pointer");
    b.pass(60);
    assert!(b.game().w.bldgs.get(port).unwrap().done, "five settlers finish it in a minute");

    // A merchantman, once there is room for one more.
    let (tx, ty) = b.free_spot(BuildingKind::Dwelling, hall, 5);
    b.game().w.found(0, BuildingKind::Dwelling, tx, ty, true);
    b.game().w.players[0].stock = [5000; 4];
    b.game().clear();
    b.game().bsel = Some(port);
    b.run(1);
    b.shot("harbour");
    b.press("Merchantman");
    b.pass(60);
    let ship = *b.units(UnitKind::Merchantman).first().expect("a ship is launched");

    // Settlers go aboard at a right click on it.
    b.game().clear();
    b.game().sel = builders.clone();
    let at = b.game().w.units.get(ship).unwrap().pos;
    b.aim(at);
    let (x, y) = b.at_sea(at);
    b.button(Btn::Right, x, y - 14.0);
    b.run(3);
    let going = builders.iter().filter(|i| matches!(b.game().w.units.get(**i).unwrap().order, Order::Board { .. })).count();
    assert_eq!(going, builders.len(), "right-clicking a ship boards it");
    b.pass(60);
    assert_eq!(b.game().w.units.get(ship).unwrap().cargo.len(), builders.len(), "everyone is aboard");
    b.game().clear();
    b.game().sel = vec![ship];
    b.run(2);
    b.shot("laden");

    // And ashore again on another island, with the Unload button.
    // Labels of land are renumbered as things are built, so always ask afresh.
    let isle = |w: &World, p: V2| w.map.nearest_free(p.tx(), p.ty(), None, 8).map(|(x, y)| w.map.comp_at(x, y)).unwrap();
    let far = {
        let w = &b.game().w;
        let (n, home) = (w.map.n, isle(w, hall));
        // Not just a gap between clay pits: somewhere with room to live.
        let mut room = std::collections::HashMap::new();
        (0..n * n).filter(|i| w.map.free(false, i % n, i / n, 0)).for_each(|i| *room.entry(w.map.comp_at(i % n, i / n)).or_insert(0) += 1);
        (0..n * n).map(|i| (i % n, i / n)).filter(|(x, y)| w.map.free(false, *x, *y, 0) && w.map.comp_at(*x, *y) != home && room[&w.map.comp_at(*x, *y)] > 80).map(|(x, y)| V2::tile(x, y))
            .filter(|p| w.landing_for(ship, *p).is_some()).min_by_key(|p| p.dist(hall)).expect("another island")
    };
    b.key(KeyCode::KeyF);
    assert_eq!(b.game().mode, Mode::Unload);
    let (x, y) = b.aim(far);
    b.button(Btn::Left, x, y);
    b.run(3);
    assert!(matches!(b.game().w.units.get(ship).unwrap().order, Order::Land { .. }), "the ship sets out to land them");
    b.run(60);
    b.shot("crossing");
    b.pass(120);
    b.shot("landed");
    let g = b.game();
    assert!(g.w.units.get(ship).unwrap().cargo.is_empty(), "the hold is empty");
    for i in &builders {
        let u = g.w.units.get(*i).expect("settlers survive the crossing");
        assert_ne!(isle(&g.w, u.pos), isle(&g.w, hall), "ashore on the other island");
        assert!(u.pos.dist(far) < 6 * ONE, "near the place that was clicked");
    }
}

/// From the omens through raid and earthquake to the reckoning.
#[test]
fn the_collapse_is_shown_and_can_be_outlasted() {
    let mut cfg = duel(6);
    cfg.map = MapKind::MiddleSea;
    cfg.collapse = true;
    // Nobody but the raiders attacks.
    cfg.seats[1].ai = None;
    let mut b = Bot::play("fall", cfg);
    let hall = home(&mut b);
    b.game().w.players[0].sight.iter_mut().for_each(|t| *t = (*t).max(1));
    b.game().w.players[0].era = Era::Late;
    for k in [BuildingKind::Granary, BuildingKind::Dwelling, BuildingKind::Exchange, BuildingKind::Watchtower, BuildingKind::MusterYard, BuildingKind::Dwelling, BuildingKind::Watchtower] {
        let (x, y) = b.free_spot(k, hall, 5);
        b.game().w.found(0, k, x, y, true);
    }
    for i in 0..30 {
        let g = b.game();
        // The rival gets a guard as well, to be there at the end.
        for p in 0..2 {
            let s = g.w.players[p as usize].start;
            let (x, y) = g.w.map.nearest_free(s.0 + i % 6 - 3, s.1 + 4 + i / 6, None, 20).unwrap();
            g.w.spawn(p, UnitKind::RoyalGuard, V2::tile(x, y));
        }
    }
    b.game().w.players[0].stock = [30_000; 4];
    b.game().w.players[1].stock = [15_000; 4];
    assert!(!b.has("Collapse"));
    b.game().w.players[0].era = Era::Great;
    b.pass(1);
    assert!(b.has("Collapse"), "the omens are announced");
    b.aim(hall);
    b.shot("omens");
    b.pass(cc_sim::fall::OMENS / TPS + 122);
    assert!(b.game().w.sky().famine);
    let find = |g: &Game| g.w.units.iter().find(|u| u.owner == g.w.raiders()).map(|u| u.pos);
    for _ in 0..30 {
        if find(b.game()).is_some() {
            break;
        }
        b.pass(1);
    }
    b.pass(20);
    let at = find(b.game()).expect("raiders are on their way");
    b.game().w.cfg.reveal = true;
    b.game().w.players[0].sight.iter_mut().for_each(|s| *s = 2);
    b.aim(at);
    b.game().goal.dist = 13.0;
    b.run(40);
    b.shot("raiders");
    // An earthquake while watching the town.
    b.game().goal.dist = 24.0;
    b.aim(hall);
    let whole: i32 = b.game().w.bldgs.iter().filter(|q| q.owner == 0).map(|q| q.hp).sum();
    b.game().w.quake(0);
    let g = b.game();
    let e = g.w.events.clone();
    assert!(e.iter().any(|e| matches!(e, Event::Woe { woe: Woe::Quake, owner: 0, .. })));
    assert!(g.w.bldgs.iter().filter(|q| q.owner == 0).map(|q| q.hp).sum::<i32>() < whole);
    b.pass(60);
    b.shot("drought");
    for _ in 0..90 {
        if b.game().w.winner.is_some() {
            break;
        }
        b.pass(10);
    }
    b.run(5);
    let g = b.game();
    assert_eq!((g.w.winner, g.w.how, g.outcome), (Some(0), Some(Triumph::Endured), Some(true)));
    b.shot("endured");
}

/// Tribes from the dry lands walk in on Assyria, and are named for what they are.
#[test]
fn inland_peoples_are_raided_overland() {
    let mut cfg = duel(12);
    cfg.map = MapKind::OpenSteppe;
    cfg.collapse = true;
    cfg.reveal = true;
    cfg.seats = vec![Seat { civ: Civ::Assyria, ai: None }, Seat { civ: Civ::Hatti, ai: None }];
    let mut b = Bot::play("overland", cfg);
    let hall = home(&mut b);
    let g = b.game();
    // The first band is about to set out.
    g.w.tick += 119 * TPS;
    g.w.fall = Some(cc_sim::fall::Fall { at: g.w.tick - 119 * TPS, first: None });
    b.run(60);
    let told: String = b.game().notes.iter().map(|n| n.text.as_str()).collect();
    assert!(told.contains("Mushki") && !told.contains("Shardana"), "the notice names who is coming: {told}");
    for _ in 0..40 {
        if b.game().w.units.iter().any(|u| u.kind == UnitKind::LandRaider) {
            break;
        }
        b.pass(1);
    }
    let g = b.game();
    let band: Vec<(Id, V2)> = g.w.units.iter().filter(|u| u.kind == UnitKind::LandRaider).map(|u| (u.id, u.pos)).collect();
    assert!(!band.is_empty() && !g.w.units.iter().any(|u| u.kind == UnitKind::SeaRaider));
    // Chariots ride out to meet them half way.
    let mid = band[0].1.toward(hall, band[0].1.dist(hall) / 2);
    for i in 0..6 {
        let (x, y) = g.w.map.nearest_free(mid.tx() + i % 3 * 2, mid.ty() + i / 3 * 2, None, 12).unwrap();
        g.w.spawn(0, if i % 2 == 0 { UnitKind::Chariot } else { UnitKind::HeavyChariot }, V2::tile(x, y));
    }
    let mut flown = [false; 2];
    for _ in 0..1200 {
        let g = b.game();
        for s in g.w.shots.iter().filter(|s| s.blow.owner == 0) {
            assert_eq!(s.kind, ShotKind::Arrow);
            if let Some(u) = s.blow.from.and_then(|u| g.w.units.get(u)) {
                flown[(u.kind == UnitKind::HeavyChariot) as usize] = true;
            }
        }
        if flown == [true; 2] {
            break;
        }
        g.w.step(&[]);
    }
    assert_eq!(flown, [true; 2], "arrows fly from both kinds of chariot");
    let g = b.game();
    let (id, at) = g.w.units.iter().find(|u| u.kind == UnitKind::LandRaider).map(|u| (u.id, u.pos)).expect("a raider is still standing");
    g.sel = vec![id];
    // Look closely, and let only an instant pass.
    b.game().paused = true;
    b.game().goal.dist = 10.0;
    b.aim(at);
    b.shot("overland");
    let g = b.game();
    g.clear();
    let at = g.w.units.iter().filter(|u| u.owner == 0 && matches!(u.kind, UnitKind::Chariot | UnitKind::HeavyChariot)).map(|u| u.pos).min_by_key(|p| p.dist2(at)).unwrap();
    b.game().goal.dist = 8.0;
    b.aim(at);
    b.shot("chariots");
}

/// The pictures on buttons are as large as they can be and stay in their own cell.
#[test]
fn unit_pictures_fill_their_buttons() {
    let mut b = Bot::new("pictures", 640, 360, true);
    let (sheet, cells) = b.c.r.icons(&b.c.g);
    let (w, h) = (sheet.width(), sheet.height());
    let px = b.c.g.read(&sheet, 4);
    keep("pictures", w, h, &px);
    for (k, id) in UnitKind::ALL.map(|k| (k, M::Unit(k))).into_iter().chain([(UnitKind::RoyalGuard, M::Sherden)]).chain([Civ::Egypt, Civ::Canaan, Civ::Assyria].map(|c| (UnitKind::King, M::King(c)))) {
        let c = cells[&id];
        let (x0, y0) = ((c[0] * w as f32).round() as u32, (c[1] * h as f32).round() as u32);
        let drawn = |x: u32, y: u32| px[(((y0 + y) * w + x0 + x) * 4 + 3) as usize] > 8;
        let edge = (0..ICON).filter(|i| drawn(*i, 0) || drawn(*i, ICON - 1) || drawn(0, *i) || drawn(ICON - 1, *i)).count();
        assert_eq!(edge, 0, "the {} spills out of its button", k.def().name);
        let rows = (0..ICON).filter(|y| (0..ICON).any(|x| drawn(x, *y))).count();
        let cols = (0..ICON).filter(|x| (0..ICON).any(|y| drawn(*x, y))).count();
        assert!(rows.max(cols) as u32 > ICON * 6 / 10, "the {} is small on its button: {cols} x {rows}", k.def().name);
    }
}

/// From the menu into a story, through its goals and voices, to both of its ends.
#[test]
fn stories_are_chosen_told_and_ended() {
    let mut b = Bot::new("stories", 1920, 1080, true);
    b.run(2);
    b.press("Stories");
    b.shot("stories-page");
    b.press("The Eighth Year");
    b.press("Gentle");
    b.shot("stories-page-2");
    for t in Tale::ALL {
        if b.c.game.is_some() {
            b.key(KeyCode::Escape);
            b.press("Main Menu");
            b.press("Stories");
        }
        b.press(t.def().name);
        b.press("Begin");
        b.run(20);
        assert!(b.c.screen == Screen::Play && b.has("Goals"));
        b.pass(3);
        b.run(12);
        assert!(b.has("Voice"), "{t:?}: nobody speaks");
        // The rings around its places keep to land that has been seen.
        let g = b.game();
        let stones: Vec<_> = g.scene.decals.iter().filter(|d| d.kind == 3 && d.size == [0.22; 2]).map(|d| (d.pos[0] as i32, d.pos[1] as i32)).collect();
        let marked = g.w.story.as_ref().unwrap().places.iter().any(|p| g.w.explored(0, p.at.tx(), p.at.ty()));
        assert!(!marked || !stones.is_empty(), "{t:?}");
        assert!(stones.iter().all(|(x, y)| g.w.explored(0, *x, *y)), "{t:?}");
        b.shot(&format!("story-{t:?}-1"));
        // Clicking someone away lets the next one speak.
        b.press("Voice");
        assert!(!b.has("Voice"));
        b.pass(75);
        b.run(20);
        b.shot(&format!("story-{t:?}-2"));
    }
    // A king is left behind by a sweep over his army, and cannot be dismissed.
    let king = |b: &mut Bot| b.game().w.units.iter().find(|u| u.owner == 0 && u.kind == UnitKind::King).unwrap().clone();
    let k = king(&mut b);
    let (x, y) = b.aim(k.pos);
    b.drag([x - 300.0, y - 200.0], [x + 300.0, y + 200.0]);
    assert!(b.game().sel.len() > 3 && !b.game().sel.contains(&k.id));
    let k = king(&mut b);
    b.game().sel = vec![k.id];
    b.run(2);
    assert!(b.has("Attack-move") && !b.has("Dismiss"));
    b.shot("story-king");
    // Saved and opened again, it goes on as a story.
    b.key(KeyCode::F5);
    b.key(KeyCode::F9);
    assert!(b.has("Goals") && b.game().w.story.is_some());
    // Lost with its king.
    let k = king(&mut b);
    b.game().w.units.get_mut(k.id).unwrap().hp = 0;
    b.pass(1);
    assert_eq!(b.game().outcome, Some(false));
    b.shot("story-lost");
    b.press("Play Again");
    assert!(b.game().outcome.is_none() && b.game().w.tick < 5);
    // Won: every enemy of the first story struck down as it comes.
    b.key(KeyCode::Escape);
    b.press("Main Menu");
    b.press("Stories");
    b.press(Tale::Qadesh.def().name);
    b.press("Begin");
    for _ in 0..90 {
        for u in b.game().w.units.iter_mut().filter(|u| u.owner == 1 && u.pos.tx() < 60) {
            u.hp = 0;
        }
        b.pass(5);
        if b.game().outcome.is_some() {
            break;
        }
    }
    assert_eq!(b.game().outcome, Some(true));
    b.run(3);
    b.shot("story-won");
    assert!(b.c.store.told(Tale::Qadesh).is_some() && b.c.store.told(Tale::Ugarit).is_none());
    b.press("Next Story");
    assert!(b.c.screen == Screen::Stories && b.c.setup.tale == Tale::Sinaranu);
    b.shot("stories-page-won");
}

/// A match is played with a break in the middle, kept, and watched again to the same end.
#[test]
fn a_match_can_be_watched_again() {
    let mut cfg = duel(12);
    cfg.seats = vec![Seat { civ: Civ::Egypt, ai: None }, Seat { civ: Civ::Hatti, ai: Some(Difficulty::Fierce) }];
    let mut b = Bot::play("reel", cfg);
    let mut marks = Vec::new();
    for i in 0..5 {
        // Some orders, given the way a person gives them.
        let men = b.game().w.units.iter().filter(|u| u.owner == 0).map(|u| u.id).collect::<Vec<_>>();
        let home = b.game().w.bldgs.iter().find(|q| q.owner == 0).unwrap().id;
        let to = V2::tile(30 + i * 7, 40);
        b.game().cmds.extend([Cmd::Train { building: home, kind: UnitKind::Settler }, Cmd::Move { units: men, to, attack: false, queue: false }]);
        b.run(20);
        b.pass(50);
        marks.push((b.game().w.tick, b.game().w.hash()));
        if i == 2 {
            b.key(KeyCode::F5);
            b.pass(20);
            b.key(KeyCode::F9);
            b.run(2);
            assert_eq!(b.game().reel.as_ref().unwrap().from, 0, "the reel goes on after loading");
        }
    }
    b.game().cmds.push(Cmd::Resign);
    b.run(4);
    assert_eq!(b.game().outcome, Some(false));
    let end = b.game().reel.as_ref().unwrap().end;
    b.shot("film-result");
    b.press("Main Menu");
    b.press("Load Game");
    b.press("Past Matches");
    b.run(2);
    b.shot("film-shelf");
    let name = b.c.store.matches()[0].name.clone();
    assert!(name.starts_with("Egyptians, ") && name.ends_with("lost after 4 min"), "{name}");
    b.press(&name);
    b.run(2);
    // The same worlds, in any order.
    let goto = |b: &mut Bot, t: u32| {
        b.game().paused = true;
        b.game().wind_to(t);
        for _ in 0..400 {
            b.run(1);
            if b.game().w.tick == t {
                return;
            }
        }
        panic!("never got to {t}");
    };
    for (t, h) in [marks[1], marks[4], marks[0], marks[3], marks[2]] {
        goto(&mut b, t);
        assert_eq!(b.game().w.hash(), h, "a different match at {t}");
    }
    // Through other eyes, and through none. What is shown does not touch the match.
    b.press("Hittites' eyes");
    b.run(50);
    assert_eq!(b.game().me, 1);
    b.shot("film-rival");
    b.press("See everything");
    let at = b.game().w.players[1].start;
    b.game().look_at(V2::tile(at.0, at.1));
    b.run(40);
    b.shot("film-all");
    b.press("4x");
    b.press("Go On");
    b.run(60);
    let t = b.game().w.tick;
    assert!(t > marks[2].0 + 100, "{t}");
    goto(&mut b, marks[0].0);
    b.press("Egyptians' eyes");
    assert_eq!(b.game().w.hash(), marks[0].1);
    // Nobody can give orders to the past.
    b.game().cmds.push(Cmd::Resign);
    goto(&mut b, end - 40);
    b.press("Go On");
    b.run(60);
    let g = b.game();
    assert_eq!((g.film.as_ref().unwrap().over, g.watching, g.w.tick), (true, false, end));
    assert!(g.w.players[0].defeated);
    assert!(g.film.as_ref().unwrap().reel.true_to(&g.w));
    b.shot("film-end");
    b.press("Watch Again");
    assert!(b.game().w.tick < 5 && b.game().film.is_some());
    assert_eq!(b.c.store.matches().len(), 1, "watching adds nothing to the shelf");
}

/// The voyage to Crete with everything on the way: copper, pirates, a storm in a cove, and landfall.
#[test]
fn a_cargo_of_copper_crosses_the_sea() {
    let mut b = Bot::new("voyage", 1920, 1080, true);
    b.run(3);
    b.press("Stories");
    b.press(Tale::Sinaranu.def().name);
    b.run(2);
    b.shot("voyage-page");
    b.press("Gentle");
    b.press("Begin");
    b.run(8);
    b.shot("voyage-ugarit");
    let mut leg = 0;
    let mut kept = 0;
    let lead = b.game().w.story.as_ref().unwrap().cast[0].0;
    let mut calm = 0;
    while b.game().outcome.is_none() {
        let g = b.game();
        assert!(g.w.tick < 20 * 60 * TPS, "still at sea");
        for _ in 0..TPS {
            let orders = general::general(&g.w, Tale::Sinaranu, &mut leg);
            g.w.step(&orders);
        }
        let (stage, storm) = (g.w.story.as_ref().unwrap().stage, g.w.storm());
        let Some(at) = g.w.units.get(lead).map(|u| u.pos) else { panic!("Sinaranu is lost") };
        // The first sight of each thing worth a look.
        let ours: Vec<V2> = g.w.units.iter().filter(|u| u.owner == 0 && u.kind.sea()).map(|u| u.pos).collect();
        let fight = g.w.units.iter().filter(|u| g.w.foes(0, u.owner) && u.kind.sea()).map(|u| u.pos).find(|p| ours.iter().any(|o| o.dist(*p) < 8 * ONE));
        let name = match () {
            _ if kept & 1 == 0 && stage == 1 => Some((1, "voyage-enkomi")),
            _ if kept & 2 == 0 && stage == 2 && fight.is_some() => Some((2, "voyage-pirates")),
            _ if kept & 4 == 0 && storm > 0.3 && stage == 3 => Some((4, "voyage-swell")),
            _ if kept & 8 == 0 && storm == 1.0 && g.w.story.as_ref().unwrap().since + 25 * TPS < g.w.tick => Some((8, "voyage-storm")),
            _ if kept & 16 == 0 && stage == 5 && fight.is_some() => Some((16, "voyage-later")),
            _ => None,
        };
        if stage < 3 {
            calm = calm.max((storm * 100.0) as i32);
        }
        if let Some((bit, name)) = name {
            kept |= bit;
            b.game().look_at(fight.filter(|_| bit == 2 || bit == 16).unwrap_or(at));
            b.run(50);
            b.shot(name);
        }
        b.run(1);
    }
    assert_eq!((b.game().outcome, calm), (Some(true), 0));
    assert_eq!(kept & 15, 15, "something on the way was missed");
    let at = b.game().w.units.get(lead).unwrap().pos;
    b.game().look_at(at);
    b.run(20);
    b.shot("voyage-kommos");
}

/// The host comes with its families behind it, and they are brought in when it is beaten.
#[test]
fn families_follow_the_host_in_ox_carts() {
    let mut b = Bot::new("carts", 1920, 1080, true);
    b.run(3);
    b.press("Stories");
    b.press(Tale::EighthYear.def().name);
    b.press("Begin");
    b.pass(262);
    let who = b.game().w.raiders();
    let carts = |b: &mut Bot| b.game().w.units.iter().filter(|u| u.owner == who && u.kind == UnitKind::OxCart).map(|u| u.pos).collect::<Vec<_>>();
    let at = carts(&mut b)[0];
    // Someone has to be there to see them.
    let scout = b.game().w.spawn(0, UnitKind::Outrunner, at - V2 { x: 9 * ONE, y: 5 * ONE });
    b.game().w.step(&[(0, Cmd::Hold { units: vec![scout] })]);
    b.game().look_at(at - V2 { x: ONE, y: 0 });
    b.game().goal.dist = 13.0;
    b.run(45);
    while b.has("Voice") {
        b.press("Voice");
        b.run(2);
    }
    b.shot("carts-road");
    for u in b.game().w.units.iter_mut().filter(|u| u.owner == who && u.kind == UnitKind::SeaRaider) {
        u.hp = 0;
    }
    b.pass(1);
    let to = carts(&mut b)[0];
    b.game().w.step(&[(0, Cmd::Move { units: vec![scout], to, attack: false, queue: false })]);
    b.pass(12);
    b.run(3);
    assert!(b.game().w.story.as_ref().unwrap().memo[6] > 0, "nobody was brought in");
    assert!(b.has("Voice"));
    b.shot("carts-taken");
}

/// The last season at Pylos: the watch, the call to the towns, and the harbour at the end.
#[test]
fn the_watch_of_pylos_reaches_the_ships() {
    let mut b = Bot::new("pylos", 1920, 1080, true);
    b.run(3);
    b.press("Stories");
    b.press(Tale::Pylos.def().name);
    b.run(2);
    b.shot("pylos-page");
    b.press("Gentle");
    b.press("Begin");
    b.run(20);
    b.shot("pylos-palace");
    let (mut march, mut kept) = (0, 0);
    while b.game().outcome.is_none() {
        let g = b.game();
        assert!(g.w.tick < 20 * 60 * TPS, "still on the coast");
        for _ in 0..TPS {
            let orders = general::general(&g.w, Tale::Pylos, &mut march);
            g.w.step(&orders);
        }
        let s = g.w.story.as_ref().unwrap();
        let at = |n: u8| s.places.iter().find(|p| p.name == n).map(|p| p.at);
        let hall = V2::tile(g.w.players[0].start.0, g.w.players[0].start.1);
        let sail = g.w.units.iter().find(|u| u.owner == g.w.raiders() && u.kind.sea() && g.w.visible(0, u.pos)).map(|u| u.pos);
        let fight = g.w.units.iter().find(|u| u.owner == g.w.raiders() && !u.kind.sea() && u.pose == units::Pose::Fight && g.w.visible(0, u.pos)).map(|u| u.pos);
        let late = (g.w.tick - s.since) / TPS;
        let look = match () {
            _ if kept & 1 == 0 && s.stage == 0 && sail.is_some() => Some((1, "pylos-sails", sail)),
            _ if kept & 2 == 0 && s.stage == 0 && fight.is_some() => Some((2, "pylos-landing", fight)),
            _ if kept & 4 == 0 && s.stage == 1 && late > 12 => Some((4, "pylos-call", at(2))),
            _ if kept & 8 == 0 && s.stage == 1 && late > 50 => Some((8, "pylos-road", at(0))),
            _ if kept & 16 == 0 && s.stage == 2 && late > 34 => Some((16, "pylos-fire", Some(hall))),
            _ if kept & 32 == 0 && s.stage == 2 && late > 62 => Some((32, "pylos-harbour", at(0))),
            _ => None,
        };
        if let Some((bit, name, Some(p))) = look {
            kept |= bit;
            b.game().look_at(p);
            // Smoke takes a while to gather, and is best seen with nobody talking.
            b.run(if bit == 16 { 200 } else { 50 });
            while bit == 16 && b.has("Voice") {
                b.press("Voice");
                b.run(2);
            }
            b.shot(name);
        }
        b.run(1);
    }
    assert_eq!((b.game().outcome, kept), (Some(true), 63), "something was missed");
    b.run(20);
    b.shot("pylos-won");
}

/// Two dresses among the Sea Peoples, as on the walls of Medinet Habu, and one of them in the Pharaoh's guard.
#[test]
fn raiders_and_guards_are_dressed_as_on_the_reliefs() {
    let mut cfg = duel(12);
    cfg.map = MapKind::OpenSteppe;
    cfg.reveal = true;
    cfg.seats = vec![Seat { civ: Civ::Egypt, ai: None }, Seat { civ: Civ::Hatti, ai: None }];
    let mut b = Bot::play("dress", cfg);
    let g = b.game();
    let n = g.w.map.n / 2;
    let (x, y) = g.w.map.nearest_free(n, n, None, 30).unwrap();
    let who = g.w.raiders();
    // In rows across the screen: the raiders in front, a guard of Egypt and one of Hatti behind.
    let row = [[(who, UnitKind::HornedRaider), (who, UnitKind::SeaRaider)], [(0, UnitKind::RoyalGuard), (1, UnitKind::RoyalGuard)]];
    let mut ids = Vec::new();
    for (r, kinds) in row.into_iter().enumerate() {
        for c in 0..4 {
            let (p, k) = kinds[c as usize / 2];
            let (c, r) = (c * 900 - 1350, 700 - r as i32 * 1500);
            ids.push((p, k, g.w.spawn(p, k, V2 { x: x * ONE + c + r, y: y * ONE - c + r })));
        }
    }
    g.paused = true;
    g.goal.dist = 6.0;
    g.look_at(V2::tile(x, y));
    b.run(45);
    for (id, n) in [(M::Unit(UnitKind::HornedRaider), 2), (M::Unit(UnitKind::SeaRaider), 2), (M::Sherden, 2), (M::Unit(UnitKind::RoyalGuard), 2)] {
        let m = b.c.r.mesh(id);
        assert_eq!(b.game().scene.moving.iter().filter(|i| i.mesh == m).count(), n, "{id:?}");
    }
    let guard = ids.iter().find(|(p, k, _)| (*p, *k) == (0, UnitKind::RoyalGuard)).unwrap().2;
    b.game().sel = vec![guard];
    assert_eq!(b.game().pic(UnitKind::RoyalGuard), M::Sherden, "the button shows the same man");
    b.shot("dress");
    b.game().sel = vec![ids[0].2];
    b.shot("dress-raider");
}

/// Around the Aegean a warrior rides to the fight and steps down for it.
#[test]
fn aegean_warriors_step_down_to_fight() {
    let mut cfg = duel(12);
    cfg.map = MapKind::OpenSteppe;
    cfg.reveal = true;
    cfg.seats = vec![Seat { civ: Civ::Crete, ai: None }, Seat { civ: Civ::Mycenae, ai: None }];
    let mut b = Bot::play("aegean", cfg);
    let g = b.game();
    let n = g.w.map.n / 2;
    let (x, y) = g.w.map.nearest_free(n, n, None, 30).unwrap();
    for p in 0..2u8 {
        for i in 0..8 {
            let k = if i % 2 == p as i32 { UnitKind::ChariotWarrior } else if p == 0 { UnitKind::GreatShield } else { UnitKind::PanoplyBearer };
            let (x, y) = g.w.map.nearest_free(x + i % 4 * 2 - 3, y + if p == 0 { 6 + i / 4 * 2 } else { -4 - i / 4 * 2 }, None, 8).unwrap();
            g.w.spawn(p, k, V2::tile(x, y));
        }
    }
    let at = V2::tile(x, y);
    let mine: Vec<Id> = g.w.units.iter().filter(|u| u.owner == 0 && u.kind.military() && u.pos.dist(at) < 20 * ONE).map(|u| u.id).collect();
    g.cmds.push(Cmd::Move { units: mine, to: at, attack: true, queue: false });
    b.game().goal.dist = 12.0;
    b.game().look_at(at);
    let (up, down) = (b.c.r.mesh(M::Unit(UnitKind::ChariotWarrior)), b.c.r.mesh(M::Afoot));
    let drawn = |b: &mut Bot, m: u32| b.game().scene.moving.iter().filter(|i| i.mesh == m).count();
    b.run(3);
    assert_eq!((drawn(&mut b, up), drawn(&mut b, down)), (8, 0), "everyone rides out");
    b.shot("aegean-ride");
    for _ in 0..60 {
        b.run(5);
        if drawn(&mut b, down) > 2 {
            break;
        }
    }
    assert!(drawn(&mut b, down) > 2, "warriors stand beside their chariots to fight");
    b.run(6);
    b.shot("aegean-fight");
}

/// A caravan is trained, sent off by right click, comes home laden, and can be robbed.
#[test]
fn merchants_go_abroad_and_come_home() {
    let mut cfg = duel(12);
    cfg.map = MapKind::OpenSteppe;
    cfg.reveal = true;
    let mut b = Bot::play("trade", cfg);
    let near = home(&mut b);
    let g = b.game();
    g.w.players[0].era = Era::Middle;
    g.w.players[0].stock = [900; 4];
    let (x, y) = b.free_spot(BuildingKind::Exchange, near, 5);
    let market = b.game().w.found(0, BuildingKind::Exchange, x, y, true);
    let (x, y) = b.free_spot(BuildingKind::Dwelling, near, 5);
    b.game().w.found(0, BuildingKind::Dwelling, x, y, true);
    b.run(5);
    b.game().bsel = Some(market);
    b.run(2);
    b.press("Caravan");
    b.pass(24);
    let who = *b.units(UnitKind::Caravan).first().expect("a caravan sets out");
    assert!(matches!(b.game().w.units.get(who).unwrap().order, Order::Venture { .. }), "by itself, without a word");
    // By button to one road, then by right click to another.
    b.game().clear();
    b.game().sel = vec![who];
    b.run(2);
    let g = b.game();
    let [grain, cedar] = [Res::Food, Res::Timber].map(|r| g.w.roads.iter().position(|q| q.gives == r).unwrap() as u8);
    let name = g.road_name(grain);
    b.press(&name);
    b.run(3);
    assert_eq!(b.game().w.units.get(who).unwrap().order, Order::Venture { road: grain });
    let end = b.game().w.roads[cedar as usize].end(false).unwrap();
    b.game().goal.dist = 12.0;
    let (x, y) = b.aim(end);
    b.to(x, y);
    b.run(3);
    assert_eq!(b.game().hover, game::Hit::Road(cedar));
    b.shot("road");
    b.button(Btn::Right, x, y);
    b.run(3);
    assert_eq!(b.game().w.units.get(who).unwrap().order, Order::Venture { road: cedar });
    // Hurry it along, there and back.
    b.game().w.units.get_mut(who).unwrap().pos = end;
    b.pass(2);
    assert_eq!(b.game().w.abroad.len(), 1);
    b.pass(26);
    let u = b.game().w.units.get(who).expect("back again").clone();
    assert!(u.carry > 0 && u.carry_res == Res::Timber);
    b.game().sel = vec![who];
    b.game().look_at(u.pos);
    b.run(40);
    b.shot("laden-caravan");
    let door = b.game().w.bldgs.get(market).unwrap().rect().center();
    let (x, y) = b.game().w.map.nearest_free(door.tx() + 3, door.ty() + 3, None, 5).unwrap();
    b.game().w.units.get_mut(who).unwrap().pos = V2::tile(x, y);
    let before = b.game().w.players[0].stock[1];
    b.game().look_at(door);
    for _ in 0..40 {
        b.run(6);
        if b.game().w.players[0].stock[1] > before {
            break;
        }
    }
    assert_eq!(b.game().w.players[0].stock[1], before + u.carry);
    assert_eq!(b.game().floats.len(), 1);
    b.game().clear();
    b.game().bsel = Some(market);
    b.run(12);
    b.shot("sold");
    // Robbers get the next load.
    b.game().w.step(&[(0, Cmd::Stop { units: vec![who] })]);
    let u = b.game().w.units.get_mut(who).unwrap();
    (u.carry, u.carry_res, u.hp) = (40, Res::Food, 5);
    let at = u.pos;
    let (x, y) = b.game().w.map.nearest_free(at.tx() + 1, at.ty() + 1, None, 5).unwrap();
    let thief = b.game().w.spawn(1, UnitKind::Swordsman, V2::tile(x, y));
    b.run(6);
    b.game().w.step(&[(1, Cmd::Attack { units: vec![thief], target: Target::Unit(who), queue: false })]);
    for _ in 0..60 {
        b.run(6);
        if b.game().w.units.get(who).is_none() {
            break;
        }
    }
    assert!(b.game().w.units.get(who).is_none());
    assert!(b.game().notes.iter().any(|n| n.text.contains("robbed of 40 food")));
}

#[test]
fn quick_save_restores_the_moment_and_the_end_is_shown() {
    let mut b = Bot::play("save", duel(21));
    b.pass(60);
    b.key(KeyCode::F5);
    let (tick, hash) = (b.game().w.tick, b.game().w.players[0].stock);
    b.pass(30);
    b.key(KeyCode::F9);
    let g = b.game();
    assert!(g.w.tick <= tick + 4 && g.w.tick + 8 >= tick, "tick {} after saving at {tick}", g.w.tick);
    assert_eq!(g.w.players[0].stock[1], hash[1]);
    b.pass(500);
    b.key(KeyCode::Escape);
    b.press("Resign");
    b.run(4);
    assert_eq!(b.game().outcome, Some(false));
    let s = b.c.ui.scale;
    b.to(900.0 * s, 640.0 * s);
    b.shot("defeat");
    b.press("Keep Watching");
    b.run(5);
    b.shot("watching");
    b.key(KeyCode::Escape);
    b.press("Main Menu");
    assert_eq!(b.c.screen, Screen::Title);
}

/// Every page of the Archive opens, fits, and has something standing beside it.
/// Trees and buildings are changed in place as they come and go. The picture must be the one
/// that laying everything out afresh would give, shadows and all.
#[test]
fn small_changes_add_up() {
    let mut b = Bot::play("changes", Config {
        seed: 5, map: MapKind::DeepWood, size: 96, reveal: true, collapse: false,
        seats: vec![Seat { civ: Civ::Hatti, ai: Some(Difficulty::Fierce) }, Seat { civ: Civ::Egypt, ai: Some(Difficulty::Fierce) }],
    });
    let at = home(&mut b);
    b.aim(at);
    b.game().goal.dist = 30.0;
    let trees = |g: &Game| g.w.map.nodes.iter().filter(|n| n.kind == NodeKind::Tree && n.amount > 0).count();
    let (wood, town) = (trees(b.game()), b.game().w.bldgs.len());
    for i in 0..72 {
        b.pass(10);
        if i == 50 {
            let g = b.game();
            let lost: Vec<Id> = g.w.bldgs.iter().filter(|x| x.kind == BuildingKind::Dwelling && x.done).map(|x| x.id).take(3).collect();
            assert!(!lost.is_empty());
            lost.into_iter().for_each(|x| g.w.bldgs.get_mut(x).unwrap().hp = 0);
        }
    }
    b.run(60);
    let now = (trees(b.game()), b.game().w.bldgs.len());
    assert!(now.0 + 10 < wood && now.1 > town + 12, "{wood} trees and {town} buildings became {now:?}");
    let still = |b: &mut Bot| {
        for _ in 0..40 {
            b.c.frame(&view(&b.out), b.w, b.h, 0.0);
        }
        b.c.g.read(&b.out, 4)
    };
    b.game().scene.look_again();
    let mended = still(&mut b);
    b.game().fresh = true;
    let afresh = still(&mut b);
    keep("changes-mended", b.w, b.h, &mended);
    keep("changes-afresh", b.w, b.h, &afresh);
    let off = mended.chunks_exact(4).zip(afresh.chunks_exact(4)).filter(|(p, q)| p.iter().zip(*q).any(|(a, b)| a.abs_diff(*b) > 2)).count();
    assert!(off < 20, "{off} pixels differ");
}

#[test]
fn everything_can_be_looked_up() {
    use crate::client::archive::{Entry, SHELVES, shelf};
    let mut b = Bot::new("archive", 1920, 1080, true);
    b.run(2);
    b.press("The Archive");
    let shown = ["Spearman", "War Chariot", "Ox-cart", "Royal Guard of Egypt", "Galley", "Raiders' Ship", "Palace", "Gate", "Harbour", "Tin Bronze", "Minoans", "Babylonians", "King", "Siege Tower", "Caravan", "Drought", "The Sea Peoples", "Earthquakes"];
    for (i, s) in SHELVES.into_iter().enumerate() {
        b.press(s);
        for e in shelf(i) {
            let name = e.name();
            b.press(&name);
            b.run(2);
            assert_eq!(b.c.archive.entry(), e);
            assert!(b.c.archive.spare > 44.0, "{name}: the text runs {} over", 44.0 - b.c.archive.spare);
            let w = &b.c.archive.game().unwrap().w;
            assert!(w.units.len() + w.bldgs.len() > 0, "{name}: an empty stage");
            if shown.contains(&name.as_str()) {
                b.run(50);
                b.shot(&format!("archive-{}", name.replace([' ', '\''], "-").to_lowercase()));
            }
        }
    }
    // The largest letters leave the least room.
    b.c.set.zoom = 1.2;
    for (i, s) in SHELVES.into_iter().enumerate() {
        b.press(s);
        for e in shelf(i) {
            b.press(&e.name());
            b.run(1);
            assert!(b.c.archive.spare > 44.0, "{}: the text runs {} over", e.name(), 44.0 - b.c.archive.spare);
        }
    }
    b.c.set.zoom = 1.0;
    b.key(KeyCode::Escape);
    assert_eq!(b.c.screen, Screen::Title);
    b.run(2);
    b.shot("archive-title");
    // From a match it opens on whatever is selected, and leads back to the match.
    b.c.start(World::new(Config { seed: 4, map: MapKind::Riverlands, size: 96, reveal: false, collapse: false, seats: vec![Seat { civ: Civ::Egypt, ai: None }] }));
    b.run(3);
    b.key(KeyCode::KeyH);
    b.key(KeyCode::F2);
    b.run(2);
    assert_eq!(b.c.archive.entry(), Entry::Building(BuildingKind::Palace));
    b.press("Back");
    b.run(2);
    assert_eq!(b.c.screen, Screen::Play);
    assert!(b.c.archive.game().is_none());
    b.shot("archive-back");
}

#[test]
fn every_land_and_shadow_mode_draws() {
    let mut b = Bot::new("lands", 1600, 900, true);
    for (i, map) in MapKind::ALL.into_iter().enumerate() {
        let seats = (0..2).map(|k| Seat { civ: Civ::ALL[(i + k) % 8], ai: Some(Difficulty::Fierce) }).collect();
        let mut w = World::new(Config { seed: 30 + i as u64, map, size: 96, reveal: true, collapse: false, seats });
        for _ in 0..TPS * 60 * 20 {
            w.step(&[]);
        }
        b.c.start(w);
        // Look at the most watery place near home, to see shores and reflections.
        let g = b.game();
        let wet = (0..g.w.map.n * g.w.map.n).filter(|i| g.w.map.terrain[*i as usize] == Terrain::Water).map(|i| V2::tile(i % g.w.map.n, i / g.w.map.n));
        let s = V2::tile(g.w.players[0].start.0, g.w.players[0].start.1);
        let look = wet.min_by_key(|p| p.dist(s)).unwrap_or(s);
        b.aim(look);
        b.game().goal.dist = 30.0;
        b.run(30);
        b.shot(&format!("land-{}", map.name().replace(' ', "-").to_lowercase()));
        if i == 0 {
            b.c.r.shadows = Shadows::Map;
            b.run(3);
            b.shot("land-shadow-map");
            b.c.r.shadows = if b.c.g.rt { Shadows::Traced } else { Shadows::Map };
        }
    }
    b.key(KeyCode::F3);
    b.run(130);
    b.shot("timings");
}

#[test]
fn pictures_are_kept_with_or_without_the_interface() {
    let mut b = Bot::play("pictures", duel(5));
    b.key(KeyCode::F12);
    b.run(1);
    b.key(KeyCode::F8);
    b.run(1);
    assert!(b.c.bare);
    b.shot("bare-with-a-word");
    b.key(KeyCode::F12);
    b.run(1);
    let album = b.dir.join("pictures");
    let t = std::time::Instant::now();
    let names = loop {
        let mut n: Vec<_> = std::fs::read_dir(&album).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "png")).collect();
        if n.len() == 2 {
            n.sort();
            break n;
        }
        assert!(t.elapsed().as_secs() < 20, "{n:?}");
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    let px: Vec<Vec<u8>> = names.iter().map(|p| {
        let mut r = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(p).unwrap())).read_info().unwrap();
        let mut px = vec![0; r.output_buffer_size().unwrap()];
        let i = r.next_frame(&mut px).unwrap();
        assert_eq!((i.width, i.height, i.color_type), (1920, 1080, png::ColorType::Rgb));
        px
    }).collect();
    // The panels are gone, and the land is where it was.
    let at = |k: usize, x: usize, y: usize| &px[k][(y * 1920 + x) * 3..][..3];
    let far = |x: usize, y: usize| at(0, x, y).iter().zip(at(1, x, y)).map(|(a, b)| a.abs_diff(*b) as u32).sum::<u32>();
    let (panel, land) = ((0..200).map(|i| far(20 + i, 900)).sum::<u32>(), (0..200).map(|i| far(900 + i, 300)).sum::<u32>());
    assert!(panel > 2000 && land < panel / 4, "{panel} and {land}");
    for (n, p) in ["picture-full", "picture-bare"].iter().zip(&px) {
        keep(n, 1920, 1080, &p.chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect::<Vec<_>>());
    }
    // The menu is never hidden.
    b.key(KeyCode::Escape);
    b.run(1);
    assert!(!b.c.bare);
}

#[test]
fn it_rains_now_and_then() {
    let mut b = Bot::new("rain", 1920, 1080, true);
    b.c.start(World::new(duel(4)));
    b.pass(60);
    let mut worst = (0.0, 0);
    let mut w = b.game().w.clone();
    for t in 0..45 * 60 {
        w.tick = t * TPS;
        if w.storm() > worst.0 {
            worst = (w.storm(), w.tick);
        }
    }
    b.shot("dry");
    b.game().w.tick = worst.1;
    b.run(30);
    assert!(b.game().w.storm() > 0.2);
    b.shot("rain");
}

#[test]
fn without_ray_tracing_hardware_the_shadow_map_takes_over() {
    let mut b = Bot::new("nort", 1280, 720, false);
    assert!(!b.c.g.rt);
    assert_eq!(b.c.set.shadows, Shadows::Map);
    b.c.start(World::new(duel(3)));
    b.run(20);
    b.shot("no-ray-tracing");
}

/// Each way of drawing shadows works from the first frame on, not only after another was shown.
#[test]
fn a_saved_choice_of_shadows_holds_from_the_start() {
    for mode in ["off", "map", "traced"] {
        let name = format!("shadows-{mode}");
        let mut b = Bot::new(&name, 960, 540, true);
        std::fs::create_dir_all(&b.dir).unwrap();
        std::fs::write(b.dir.join("settings"), format!("shadows = {mode}\n")).unwrap();
        b.restart();
        let want = match mode { "off" => Shadows::Off, "traced" if b.c.g.rt => Shadows::Traced, _ => Shadows::Map };
        b.c.start(World::new(duel(3)));
        b.run(5);
        assert_eq!(b.c.r.shadows, want);
        b.shot(&name);
    }
}

#[test]
fn odd_settings_and_damaged_saves_are_survived() {
    let dir = std::env::temp_dir().join(format!("cc-test-{}-odd", std::process::id()));
    std::fs::create_dir_all(dir.join("saves")).unwrap();
    std::fs::write(dir.join("settings"), "sound = NaN\nmusic = 900\nantialiasing = 77\nnonsense\ninterface_scale = -4\nshadows = traced\n").unwrap();
    std::fs::write(dir.join("saves/bad.ccsave"), b"CCSAVE04 this is not a world").unwrap();
    std::fs::write(dir.join("saves/other.ccsave"), b"hello").unwrap();
    let mut s = Store::new(Some(dir.clone()));
    let v = s.settings(false);
    assert_eq!((v.sfx, v.song, v.samples, v.zoom, v.shadows), (0.7, 1.0, 4, 0.7, Shadows::Map));
    let list = s.list();
    assert_eq!(list.len(), 2);
    for f in list {
        assert!(s.load(&f.path).is_err());
        assert_eq!(f.foreign, f.name == "other");
    }
    // A match from an earlier version is put aside, never written over.
    for old in [b"CCSAVE01 first", b"CCSAVE02 other"] {
        std::fs::write(dir.join("saves/Autosave.ccsave"), old).unwrap();
        s.save(&World::new(duel(3)), 0, Slot::Auto, None).unwrap();
        assert!(s.load(&dir.join("saves/Autosave.ccsave")).is_ok());
    }
    s.save(&World::new(duel(3)), 0, Slot::Auto, None).unwrap();
    assert_eq!(std::fs::read(dir.join("saves/Autosave, earlier version.ccsave")).unwrap(), b"CCSAVE01 first");
    assert_eq!(std::fs::read(dir.join("saves/Autosave, earlier version (2).ccsave")).unwrap(), b"CCSAVE02 other");
    assert_eq!(s.list().len(), 5);
    // A single changed letter anywhere is noticed, and a file from before there were seals still opens.
    let (p, w) = (dir.join("saves/Autosave.ccsave"), World::new(duel(3)));
    let whole = std::fs::read(&p).unwrap();
    for k in 0..200 {
        let mut b = whole.clone();
        let at = k * (b.len() - 9) / 199;
        b[at] ^= 1 << (k % 8);
        std::fs::write(&p, b).unwrap();
        assert!(s.load(&p).is_err(), "letter {at} of {}", whole.len());
    }
    std::fs::write(&p, w.save()).unwrap();
    assert_eq!(s.load(&p).unwrap().0.hash(), w.hash());
    let mut r = reel::Reel::begin(&w, 0);
    r.close(&w, true);
    s.shelve(&w, &r).unwrap();
    let p = s.matches()[0].path.clone();
    assert!(s.reel(&p).unwrap().true_to(&w));
    let mut b = std::fs::read(&p).unwrap();
    b[5000] ^= 4;
    std::fs::write(&p, b).unwrap();
    assert_eq!(s.reel(&p).err().as_deref(), Some("the file is damaged"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn every_sound_is_audible_and_clean() {
    let pcm = crate::audio::Audio::demo(20.0);
    let peak = pcm.iter().map(|v| v.unsigned_abs()).max().unwrap();
    assert!(peak > 8000 && peak < 32_100, "peak {peak}");
    let tail = &pcm[pcm.len() - 48_000 * 2 * 15..];
    let rms = (tail.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / tail.len() as f64).sqrt();
    assert!((400.0..9000.0).contains(&rms), "music level {rms}");
    let mean = tail.iter().map(|v| *v as f64).sum::<f64>() / tail.len() as f64;
    assert!(mean.abs() < 200.0, "no constant offset, saw {mean}");
}

/// Gifts, treaties and refusals, from the score list to the last day of peace.
#[test]
fn kings_write_to_each_other() {
    let mut cfg = duel(21);
    cfg.size = 128;
    cfg.collapse = true;
    cfg.seats.push(Seat { civ: Civ::Hatti, ai: Some(Difficulty::Steady) });
    let mut b = Bot::play("court", cfg);
    let near = home(&mut b);
    b.game().w.players[0].stock = [2000; 4];
    for p in 0..3 {
        b.game().w.players[p].era = Era::Middle;
    }
    let mycenae = b.game().pname(1);
    let hatti = b.game().pname(2);
    // No merchants, no envoys.
    b.press(&mycenae);
    b.run(2);
    assert!(b.has("Envoys"));
    b.press("Give timber");
    b.press("Offer a treaty");
    b.run(4);
    assert_eq!((b.game().w.regard(1, 0), b.game().w.court.offers.len()), (0, 0));
    b.key(KeyCode::Escape);
    b.run(1);
    assert!(!b.has("Envoys") && !b.game().menu, "Escape closes the envoys first");
    let (x, y) = b.free_spot(BuildingKind::Exchange, near, 5);
    b.game().w.found(0, BuildingKind::Exchange, x, y, true);
    b.run(3);
    // A stranger is turned away.
    b.press(&mycenae);
    b.run(1);
    b.press("Offer a treaty");
    b.run(3);
    assert!(b.game().w.offered(0, 1));
    for _ in 0..90 {
        b.run(3);
        if b.has("Letter") {
            break;
        }
    }
    assert!(b.has("Letter") && b.game().w.foes(0, 1));
    b.run(10);
    b.shot("letter-refused");
    // Gifts change his mind.
    b.c.event(Ev::Key(KeyCode::ShiftLeft, true));
    b.run(1);
    b.press("Give copper");
    b.c.event(Ev::Key(KeyCode::ShiftLeft, false));
    b.run(3);
    assert_eq!(b.game().w.players[0].stock[3], 1500);
    assert!(b.game().w.regard(1, 0) > 40);
    b.press("Offer a treaty");
    for _ in 0..90 {
        b.run(3);
        if b.game().w.friends(0, 1) {
            break;
        }
    }
    assert!(b.game().w.friends(0, 1), "won over");
    b.run(16);
    b.shot("letter-sworn");
    assert!(b.has("Call off the treaty"));
    // Who has a brother gets no second, but the two can close the roads to a third.
    b.press(&hatti);
    b.run(1);
    assert!(!b.has("Offer a treaty"));
    b.shot("roads-open");
    b.press("Close the roads to them");
    b.run(14);
    assert!(b.game().w.shut_out(2).is_some() && !b.has("Close the roads to them"));
    b.shot("roads-closed");
    b.press(&mycenae);
    b.run(1);
    b.press("Call off the treaty");
    b.run(8);
    b.shot("treaty-ends");
    assert!(b.game().w.parting(0, 1).is_some());
    b.pass(46);
    assert!(b.game().w.foes(0, 1));
    // A letter from the other king, answered on the spot.
    b.game().envoy = None;
    let (x, y) = {
        let w = &b.game().w;
        let s = w.players[2].start;
        (4..20).flat_map(|r| cmd::ring(s.0, s.1, r)).find(|(x, y)| w.can_place(2, BuildingKind::Exchange, *x, *y).is_ok()).unwrap()
    };
    b.game().w.found(2, BuildingKind::Exchange, x, y, true);
    b.game().letters.clear();
    b.game().w.step(&[(2, Cmd::Treaty { with: 0 })]);
    b.run(14);
    assert!(b.has("Swear a treaty") && b.has("Refuse"));
    b.shot("letter-offer");
    b.press("Swear a treaty");
    b.run(4);
    assert!(b.game().w.friends(0, 2));
}

/// Patrol and hold ground by button, take cover by right click, and the alarm by key.
#[test]
fn standing_orders_and_the_alarm() {
    let mut cfg = duel(12);
    cfg.map = MapKind::OpenSteppe;
    let mut b = Bot::play("orders", cfg);
    let near = home(&mut b);
    let hall = b.game().w.bldgs.iter().find(|q| q.owner == 0 && q.kind == BuildingKind::Palace).unwrap().id;
    let (x, y) = b.free_spot(BuildingKind::Granary, near, 7);
    let field = V2::tile(x + 1, y + 1);
    let men: Vec<Id> = (0..8).map(|i| b.game().w.spawn(0, if i % 2 == 0 { UnitKind::Spearman } else { UnitKind::Archer }, field + V2::new((i % 4 - 2) * ONE, i / 4 * ONE))).collect();
    b.run(3);
    b.game().clear();
    b.game().sel = men.clone();
    b.run(2);
    b.press("Hold ground");
    b.run(3);
    let all = |b: &mut Bot, f: fn(&Order) -> bool| men.iter().all(|i| b.game().w.units.get(*i).is_some_and(|u| f(&u.order)));
    assert!(all(&mut b, |o| *o == Order::Hold));
    b.press("Patrol");
    assert_eq!(b.game().mode, Mode::Patrol);
    b.shot("orders-army");
    let (x, y) = b.aim(near);
    b.button(Btn::Left, x, y);
    b.run(3);
    assert!(all(&mut b, |o| matches!(o, Order::Patrol { .. })), "off on their round");
    assert_eq!(b.game().mode, Mode::Normal);
    // Into the Palace.
    let door = b.game().w.bldgs.get(hall).unwrap().rect().center();
    let (x, y) = b.aim(door);
    b.button(Btn::Right, x, y);
    b.pass(25);
    assert_eq!(b.game().w.inside(hall).count(), men.len());
    // The alarm brings the settlers in as well; the same key sends them back.
    let folk = b.units(UnitKind::Settler).len();
    b.key(KeyCode::KeyB);
    b.run(3);
    assert!(b.game().alarmed());
    b.pass(25);
    assert_eq!(b.game().w.inside(hall).count(), men.len() + folk);
    b.game().clear();
    b.game().bsel = Some(hall);
    b.run(3);
    b.shot("orders-inside");
    assert!(b.has("Let them out") && b.has("All clear"));
    b.key(KeyCode::KeyB);
    b.run(3);
    assert_eq!(b.game().w.inside(hall).count(), 0);
    assert_eq!(b.units(UnitKind::Settler).len(), folk);
    assert!(b.has("Sound the alarm") && !b.has("Let them out"));
    b.run(30);
    b.shot("orders-out");
    // Bands that stand idle are found one after another; whoever holds ground is not idle.
    let orders: Vec<Cmd> = vec![Cmd::Stop { units: men.clone() }];
    b.game().cmds.extend(orders);
    let far = b.game().w.players[1].start;
    let away = V2::tile((far.0 + 64) / 2, (far.1 + 64) / 2);
    let other: Vec<Id> = (0..3).map(|i| b.game().w.spawn(0, UnitKind::Slinger, away + V2::new(i * ONE, 0))).collect();
    let guard = b.game().w.spawn(0, UnitKind::Spearman, near + V2::new(4 * ONE, 0));
    b.game().cmds.push(Cmd::Hold { units: vec![guard] });
    b.run(4);
    b.game().clear();
    let mut seen: Vec<Vec<Id>> = Vec::new();
    for _ in 0..4 {
        b.key(KeyCode::Comma);
        b.run(2);
        let sel = b.game().sel.clone();
        assert!(!sel.is_empty() && !sel.contains(&guard));
        if seen.contains(&sel) {
            break;
        }
        seen.push(sel);
    }
    assert!(seen.len() >= 2 && seen.iter().any(|s| other.iter().all(|i| s.contains(i))), "{seen:?}");
    assert!(men.iter().filter(|i| b.game().w.units.get(**i).is_some()).all(|i| seen.iter().any(|s| s.contains(i))));
}

/// Two whole games on this machine play one match: table, orders, pause, and one leaving.
#[test]
fn two_play_together() {
    let mut host = Bot::new("host", 1920, 1080, true);
    let mut guest = Bot::new("guest", 1280, 720, true);
    for b in [&mut host, &mut guest] {
        b.c.party.local = true;
        b.run(2);
        b.press("Play Together");
    }
    host.shot("together");
    host.press("Host a Match");
    host.run(2);
    assert!(host.has("Waiting for guests"));
    // Type the address, with a slip of the finger.
    let port = match &host.c.party.session {
        Some(crate::net::Session::Host(h)) => h.port,
        _ => panic!("not hosting"),
    };
    use KeyCode::*;
    let digit = |d: char| [Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9][d.to_digit(10).unwrap() as usize];
    for c in "127.0.0.1".chars() {
        guest.key(if c == '.' { Period } else { digit(c) });
    }
    guest.key(KeyX);
    guest.key(Backspace);
    guest.c.event(Ev::Key(ShiftLeft, true));
    guest.key(Semicolon);
    guest.c.event(Ev::Key(ShiftLeft, false));
    port.to_string().chars().for_each(|c| guest.key(digit(c)));
    assert_eq!(guest.c.party.typed, format!("127.0.0.1:{port}"));
    guest.shot("together-address");
    guest.press("Join");
    let both = |a: &mut Bot, b: &mut Bot, what: &str, f: &mut dyn FnMut(&mut Bot, &mut Bot) -> bool| {
        for _ in 0..600 {
            a.run(1);
            b.run(1);
            if f(a, b) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("never came to {what}");
    };
    both(&mut host, &mut guest, "one table", &mut |a, b| a.has("Begin") && b.has("Cypriots"));
    // Egypt is the host's; the guest moves on to Cyprus, and only the host sets the terms.
    guest.press("Cypriots");
    host.press("Players: Rivals");
    host.press("Small");
    host.press("2");
    assert!(!guest.has("Large"), "a guest cannot change the terms");
    both(&mut host, &mut guest, "the same terms", &mut |a, b| {
        let (Some(crate::net::Session::Host(h)), Some(crate::net::Session::Guest(g))) = (&a.c.party.session, &b.c.party.session) else { return false };
        g.table.as_ref() == Some(&h.table) && h.table.people == [Civ::Egypt, Civ::Cyprus]
    });
    host.shot("table-host");
    guest.shot("table-guest");
    host.press("Begin");
    both(&mut host, &mut guest, "a match", &mut |a, b| a.c.screen == Screen::Play && b.c.screen == Screen::Play);
    assert_eq!((host.game().me, guest.game().me), (0, 1));
    assert_eq!(host.game().w.peoples(), 4);
    assert!(host.game().w.friends(0, 1));
    // An order from each reaches both worlds.
    for b in [&mut host, &mut guest] {
        let s = b.units(UnitKind::Settler);
        b.game().sel = s;
        let at = home(b) + V2::new(5 * ONE, 5 * ONE);
        assert_eq!(b.game().mine().len(), 5);
        b.game().send_there(at);
    }
    let moving = |b: &mut Bot, p: u8| b.game().w.units.iter().filter(|u| u.owner == p && matches!(u.order, Order::Move { .. })).count() >= 4;
    both(&mut host, &mut guest, "orders on both sides", &mut |a, b| [0, 1].into_iter().all(|p| moving(a, p) && moving(b, p)));
    both(&mut host, &mut guest, "ten seconds", &mut |a, b| a.game().w.tick > 220 && b.game().w.tick > 220);
    guest.shot("together-play");
    // They talk. The letters are words now, not orders.
    let write = |b: &mut Bot, t: &str| {
        b.key(Enter);
        for c in t.chars() {
            b.c.event(Ev::Letter(c));
            b.key(if c == 'b' { KeyB } else { KeyA });
        }
    };
    let army = guest.game().sel.clone();
    write(&mut guest, "Raiders by the north bank, hełp!!");
    guest.key(Backspace);
    assert_eq!(guest.game().speech, Some(("Raiders by the north bank, hełp!".into(), false)));
    assert_eq!(guest.game().sel, army);
    guest.shot("together-writing");
    guest.key(Tab);
    guest.key(Enter);
    assert!(guest.game().speech.is_none());
    let heard = |b: &mut Bot, t: &str| b.game().notes.iter().any(|n| n.text.ends_with(t));
    both(&mut host, &mut guest, "a word", &mut |a, _| heard(a, ": Raiders by the north bank, hełp!"));
    write(&mut host, "never sent");
    host.key(Escape);
    assert!(host.game().speech.is_none() && !host.game().menu);
    // The host points at the guest's palace.
    let there = home(&mut guest);
    let at = host.aim(there);
    host.c.event(Ev::Key(AltLeft, true));
    host.button(Btn::Left, at.0, at.1);
    host.c.event(Ev::Key(AltLeft, false));
    both(&mut host, &mut guest, "a sign", &mut |_, b| b.game().looks.len() == 1);
    let (at, _, who) = guest.game().looks[0];
    assert!(who == 0 && at.dist(there) < 8 * ONE, "{at:?} is not near {there:?}");
    guest.key(Space);
    guest.run(20);
    host.shot("together-heard");
    guest.shot("together-look");
    // The guest stops the clock, and the menu alone does not.
    guest.key(KeyP);
    both(&mut host, &mut guest, "a pause", &mut |a, b| a.game().paused && b.game().paused);
    host.key(KeyP);
    both(&mut host, &mut guest, "going on", &mut |a, b| !a.game().paused && !b.game().paused);
    host.press("Menu");
    let t = host.game().w.tick;
    both(&mut host, &mut guest, "time passing behind the menu", &mut |a, b| a.game().menu && a.game().w.tick > t + 20 && b.game().w.tick > t + 20);
    // Same step, same world.
    let mut seen = std::collections::HashMap::new();
    both(&mut host, &mut guest, "a common step", &mut |a, b| {
        seen.insert(a.game().w.tick, a.game().w.hash());
        let (t, h) = (b.game().w.tick, b.game().w.hash());
        seen.get(&t).is_some_and(|x| {
            assert_eq!(*x, h, "worlds differ at step {t}");
            true
        })
    });
    // The host goes home; the guest plays on, with regents for the rest.
    host.press("Main Menu");
    host.run(2);
    assert_eq!(host.c.screen, Screen::Title);
    let mut empty = Bot::new("spare", 320, 200, false);
    both(&mut empty, &mut guest, "being alone", &mut |_, b| b.game().net.is_none());
    assert!(guest.game().w.ais.iter().enumerate().all(|(i, a)| a.is_none() == (i == 1)));
    let t = guest.game().w.tick;
    guest.run(30);
    assert!(guest.game().w.tick > t);
    guest.shot("together-alone");
    // The whole of it can be watched again: the orders of both, and the hour the host left.
    guest.game().cmds.push(Cmd::Resign);
    guest.run(6);
    guest.press("Watch Again");
    let end = guest.game().film.as_ref().unwrap().reel.end;
    assert!(end > t && guest.game().w.tick < 5);
    guest.game().wind_to(end);
    for _ in 0..200 {
        guest.run(1);
        if guest.game().w.tick == end {
            break;
        }
    }
    let g = guest.game();
    assert!(g.w.tick == end && g.film.as_ref().unwrap().reel.true_to(&g.w), "it went another way");
}

/// The first lesson from the title page to the end, taken by someone who knows nothing about the
/// game and does exactly what the line at the foot of the screen says, with mouse and keys.
#[test]
fn the_lesson_teaches_itself() {
    use crate::client::coach::Aim;
    let mut b = Bot::new("lesson", 1920, 1080, true);
    b.run(2);
    b.press("Learn to Play");
    b.run(5);
    assert_eq!(b.game().tale().unwrap().name, Tale::LESSON.def().name);
    let mut heard: Vec<String> = Vec::new();
    let mut still = 0;
    for _ in 0..500 {
        if b.game().outcome.is_some() {
            break;
        }
        let Some((text, aim)) = b.game().advice.clone() else {
            // Between two letters.
            b.pass(1);
            still += 1;
            assert!(still < 30, "nothing to do after {:?}", heard.last());
            continue;
        };
        still = 0;
        if !heard.contains(&text) {
            b.run(4);
            b.shot(&format!("lesson-{:02}", heard.len()));
            heard.push(text.clone());
        }
        let low = text.to_lowercase();
        let land = match &aim {
            Some(Aim::Land(at, _)) => Some(*at),
            Some(Aim::Key(k)) => {
                assert!(b.has(k), "pointing at '{k}', which is not there: {text}");
                None
            }
            None => None,
        };
        let press = low.split("press ").nth(1).and_then(|s| s.split([',', '.', ' ']).next()).filter(|k| k.len() == 1).map(|k| KEYS.iter().map(|k| (k.0, k.1)).chain([(KeyCode::KeyB, "B"), (KeyCode::KeyH, "H")]).find(|q| q.1.to_lowercase() == k).unwrap().0);
        if low.contains("click open ground") {
            let k = match b.game().mode { Mode::Place(k) => k, m => panic!("{m:?}: {text}") };
            let near = home(&mut b);
            let (x, y) = b.free_spot(k, near, 5);
            let s = k.def().size;
            let (x, y) = b.aim(V2::new(x * ONE + s * ONE / 2, y * ONE + s * ONE / 2));
            b.button(Btn::Left, x, y);
        } else if low.contains("drag a box") && land.is_some() {
            let (x, y) = b.aim(land.unwrap());
            let more = low.contains("hold shift");
            if more {
                b.c.event(Ev::Key(KeyCode::ShiftLeft, true));
            }
            b.drag([x - 260.0, y - 200.0], [x + 260.0, y + 200.0]);
            if more {
                b.c.event(Ev::Key(KeyCode::ShiftLeft, false));
            }
        } else if low.contains("right-click") && let Some(land) = land && !low.contains("going up") {
            let (x, y) = b.aim(land);
            b.button(Btn::Right, x, y);
            b.pass(1);
        } else if let Some(k) = press {
            let shift = low.contains("hold shift");
            if shift {
                b.c.event(Ev::Key(KeyCode::ShiftLeft, true));
            }
            for _ in 0..if low.contains("three times") { 3 } else if low.contains("twice") { 2 } else { 1 } {
                b.key(k);
            }
            if shift {
                b.c.event(Ev::Key(KeyCode::ShiftLeft, false));
            }
            b.run(2);
        } else if low.contains("click") && let Some(land) = land && !low.contains("going up") {
            let (x, y) = b.aim(land);
            b.button(Btn::Left, x, y);
        } else {
            b.pass(2);
        }
        b.run(2);
    }
    println!("{} minutes, {} hints", b.game().w.tick / TPS / 60, heard.len());
    for h in &heard {
        println!("  {h}");
    }
    let last = b.game().advice.clone();
    assert_eq!(b.game().outcome, Some(true), "stuck at: {last:?}");
    b.run(10);
    b.shot("lesson-end");
    assert!(b.c.store.told(Tale::LESSON).is_some());
    b.press("Next Story");
    b.shot("stories-page-learned");
    b.key(KeyCode::Escape);
    assert!(!b.has("Learn to Play"), "no longer new to this");
    b.press("How to Play");
    b.shot("help-lesson");
    b.press("Play the First Lesson");
    b.run(3);
    assert!(b.c.screen == Screen::Play && b.game().w.story.is_some());
}

/// A building held over the corner of the map once ended the game.
#[test]
fn buildings_can_be_held_over_the_edge_of_the_land() {
    let mut b = Bot::play("edge", duel(5));
    let n = b.game().w.map.n;
    for (x, y) in [(0, 0), (n - 1, 0), (0, n - 1), (n - 1, n - 1)] {
        for kind in [BuildingKind::Palace, BuildingKind::Harbour, BuildingKind::Palisade] {
            let settlers = b.units(UnitKind::Settler);
            b.game().sel = settlers;
            b.game().mode = Mode::Place(kind);
            b.game().look_at(V2::tile(x, y));
            b.run(30);
            for (mx, my) in [(300.0, 400.0), (960.0, 540.0), (1500.0, 300.0), (960.0, 200.0), (960.0, 900.0)] {
                b.button(Btn::Left, mx, my);
            }
        }
    }
    assert!(b.game().w.bldgs.iter().all(|q| q.x >= 0 && q.y >= 0 && q.x < n && q.y < n));
}

/// The land may be drawn with fewer pixels than the screen has, but it stays under the pointer.
#[test]
fn the_pointer_is_true_at_any_render_resolution() {
    let mut b = Bot::play("grain", duel(5));
    let who = b.units(UnitKind::Settler)[0];
    let at = b.game().w.units.get(who).unwrap().pos;
    b.aim(at);
    b.game().paused = true;
    let mut whole: Vec<f32> = Vec::new();
    for (detail, size) in [(Some(1.0), [1920, 1080]), (Some(0.75), [1440, 810]), (Some(0.5), [960, 540]), (None, [1920, 1080])] {
        b.c.set.detail = detail;
        b.c.r.detail = detail;
        b.game().sel.clear();
        // Long enough that the next click is not the second of two.
        b.run(20);
        // On a Mac the game itself holds back only above 2240 x 1260.
        assert_eq!(b.c.r.grain, size);
        let (x, y) = b.at(at);
        b.button(Btn::Left, x, y - 12.0);
        assert_eq!(b.game().sel, [who], "at {detail:?}");
        b.game().sel.clear();
        b.to(5.0, 500.0);
        b.shot(&format!("grain-{}", size[1]));
        // Tiles of 24 pixels are as bright as before, which they would not be if anything had moved.
        let px = b.c.g.read(&b.out, 4);
        let tiles: Vec<f32> = (0..45 * 80).map(|t| (0..576).map(|i| {
            let k = ((t / 80 * 24 + i / 24) * 1920 + t % 80 * 24 + i % 24) * 4;
            px[k..k + 3].iter().map(|v| *v as f32).sum::<f32>()
        }).sum::<f32>() / (576.0 * 3.0)).collect();
        if whole.is_empty() {
            whole = tiles;
        } else {
            let off = whole.iter().zip(&tiles).map(|(a, b)| (a - b).abs()).sum::<f32>() / tiles.len() as f32;
            assert!(off < 1.5, "off by {off} at {detail:?}");
        }
    }
}

#[test]
fn the_land_can_be_pulled_without_a_middle_button() {
    let mut b = Bot::play("pull", duel(5));
    let hall = home(&mut b);
    b.aim(hall);
    let who = b.units(UnitKind::Settler);
    b.game().sel = who.clone();
    let mut went = Vec::new();
    for (key, btn) in [(None, Btn::Middle), (Some(KeyCode::AltLeft), Btn::Left)] {
        b.aim(hall);
        let from = b.game().goal.at;
        b.to(960.0, 400.0);
        key.into_iter().for_each(|k| b.c.event(Ev::Key(k, true)));
        b.c.event(Ev::Button(btn, true));
        b.run(1);
        for i in 1..=10 {
            b.to(960.0 + 20.0 * i as f32, 400.0 + 8.0 * i as f32);
        }
        b.c.event(Ev::Button(btn, false));
        b.run(1);
        key.into_iter().for_each(|k| b.c.event(Ev::Key(k, false)));
        b.run(1);
        went.push(b.game().goal.at - from);
        // Neither a box nor a click: whoever was chosen still is.
        assert_eq!(b.game().sel, who);
        let still = b.game().goal.at;
        b.to(300.0, 300.0);
        assert_eq!(b.game().goal.at, still, "let go");
    }
    assert!(went[0].length() > 3.0 && went[0].distance(went[1]) < 0.2, "{went:?}");
}

/// The pointer stays at the edges of the window while they move the view, and nowhere else.
#[test]
fn the_pointer_is_held_only_during_play() {
    let mut b = Bot::new("hold", 1920, 1080, false);
    b.run(2);
    assert!(!b.c.holds(), "free on the title page");
    b.c.start(World::new(duel(5)));
    b.run(2);
    assert!(b.c.holds());
    b.key(KeyCode::Escape);
    assert!(!b.c.holds(), "free in the menu");
    b.press("Settings");
    assert!(!b.c.holds());
    b.key(KeyCode::Escape);
    b.press("Resume");
    b.run(1);
    assert!(b.c.holds());
    b.c.event(Ev::Focus(false));
    assert!(!b.c.holds(), "free for other programs");
    b.c.event(Ev::Focus(true));
    assert!(b.c.holds());
    b.game().outcome = Some(true);
    assert!(!b.c.holds(), "free once it is over");
    b.game().watching = true;
    assert!(b.c.holds(), "looking around afterwards");
    b.c.set.hold = false;
    assert!(!b.c.holds());
    b.c.store.save_settings(&b.c.set).unwrap();
    assert!(!b.c.store.settings(false).hold, "the choice is kept");
}

/// Everything within reach of someone whose keyboard has no Home, no forward Delete, and an fn key
/// to be held for the rest.
#[cfg(target_os = "macos")]
#[test]
fn an_apple_keyboard_is_enough() {
    use KeyCode::*;
    let mut b = Bot::play("apple", duel(5));
    let cmd = |b: &mut Bot, k: KeyCode, c: char| {
        b.c.event(Ev::Key(SuperLeft, true));
        b.c.event(Ev::Letter(c));
        b.key(k);
        b.c.event(Ev::Key(SuperLeft, false));
        b.run(1);
    };
    let men = b.units(UnitKind::Settler);
    b.game().sel = men.clone();
    cmd(&mut b, Digit4, '4');
    b.game().sel.clear();
    b.key(Digit4);
    assert_eq!(b.game().sel, men, "Command makes a group");
    // The letters of a chord are no orders of their own.
    cmd(&mut b, KeyS, 's');
    assert!(b.c.store.list().iter().any(|s| s.quick));
    assert_eq!((b.game().mode, b.game().sel.len()), (Mode::Normal, men.len()));
    cmd(&mut b, KeyL, 'l');
    assert!(b.game().sel.is_empty(), "loaded anew");
    cmd(&mut b, KeyU, 'u');
    assert!(b.c.bare);
    cmd(&mut b, KeyU, 'u');
    assert!(!b.c.bare);
    cmd(&mut b, KeyT, 't');
    assert!(b.c.timings);
    let front = b.game().goal.yaw;
    b.key(BracketRight);
    assert_ne!(b.game().goal.yaw, front);
    b.key(Backslash);
    assert_eq!(b.game().goal.yaw, front);
    cmd(&mut b, KeyI, 'i');
    assert_eq!(b.c.screen, Screen::Archive);
    b.key(Escape);
    cmd(&mut b, Slash, '/');
    assert_eq!(b.c.screen, Screen::Help);
    b.key(Escape);
    let one = b.units(UnitKind::Settler)[0];
    b.game().sel = vec![one];
    b.run(1);
    b.key(Backspace);
    b.pass(1);
    assert!(b.game().w.units.get(one).is_none(), "the key marked delete does");
    // Command and Q by mistake costs nothing.
    b.pass(20);
    let now = b.game().w.hash();
    b.c.close();
    let p = b.c.store.list().iter().find(|s| s.name == "Autosave").unwrap().path.clone();
    assert_eq!(b.c.store.load(&p).unwrap().0.hash(), now);
}

/// Someone who presses everything, everywhere. `CC_WILD=40` lets in that many of them.
#[test]
fn a_monkey_cannot_break_anything() {
    use KeyCode::*;
    const KEYS: [KeyCode; 52] = [
        KeyQ, KeyW, KeyE, KeyR, KeyT, KeyA, KeyS, KeyD, KeyF, KeyG, KeyZ, KeyX, KeyC, KeyV, KeyB, KeyH, KeyP, Delete, Digit1, Digit2, Digit3, Escape, Escape, Enter, Space, Period, Comma,
        Minus, Equal, F1, F2, F3, F5, F9, F10, ArrowLeft, ArrowRight, ArrowUp, ArrowDown, BracketLeft, BracketRight, Home, Tab, Backspace, ShiftLeft, ControlLeft, KeyM, Digit9,
        AltLeft, SuperLeft, Backslash, Slash,
    ];
    let n: u64 = std::env::var("CC_WILD").ok().and_then(|v| v.parse().ok()).unwrap_or(4);
    let monkey = |seed: u64| {
        let mut b = Bot::new(&format!("monkey-{seed}"), 960, 540, seed % 4 == 0);
        b.c.party.local = true;
        let mut r = Rng(seed * 31 + 7);
        b.run(2);
        let mut log: Vec<String> = Vec::new();
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            match seed % 4 {
                // A match well under way, the title page, a story, or a match watched again.
                0 | 3 => {
                    let mut w = World::new(Config { seed, map: MapKind::ALL[r.below(6) as usize], size: 96, reveal: false, collapse: true, seats: Civ::ALL[r.below(5) as usize..][..3].iter().enumerate().map(|(i, c)| Seat { civ: *c, ai: (i > 0).then_some(Difficulty::Steady) }).collect() });
                    // Someone else played it so far.
                    w.apply(0, Cmd::Regent);
                    for _ in 0..(6 + r.below(14) as u32) * 60 * TPS {
                        w.step(&[]);
                    }
                    w.ais[0] = None;
                    w.cfg.seats[0].ai = None;
                    b.c.start(w);
                    if seed % 4 == 3 {
                        b.pass(60);
                        b.game().cmds.push(Cmd::Resign);
                        b.run(5);
                        b.press("Watch Again");
                    }
                }
                2 => b.c.start(World::tell(Tale::ALL[r.below(Tale::ALL.len() as i32) as usize], Difficulty::Steady)),
                _ => {}
            }
            for _ in 0..500 {
                let (x, y) = (r.unit() * 960.0, r.unit() * 540.0);
                match r.below(20) {
                    0..=7 => {
                        let spots: Vec<String> = b.c.spots.iter().map(|s| s.0.clone()).filter(|s| s != "Quit").collect();
                        if !spots.is_empty() {
                            let s = spots[r.below(spots.len() as i32) as usize].clone();
                            log.push(format!("press {s} on {:?}", b.c.screen));
                            b.press(&s);
                        }
                    }
                    8..=9 => {
                        log.push(format!("click {x:.0},{y:.0}"));
                        b.button(Btn::Left, x, y);
                    }
                    10..=11 => {
                        log.push(format!("right-click {x:.0},{y:.0}"));
                        b.button(Btn::Right, x, y);
                    }
                    12..=13 => {
                        log.push(format!("drag from {x:.0},{y:.0}"));
                        b.drag([x, y], [r.unit() * 960.0, r.unit() * 540.0]);
                    }
                    14..=17 => {
                        let k = KEYS[r.below(KEYS.len() as i32) as usize];
                        log.push(format!("{k:?}"));
                        if r.below(5) == 0 {
                            b.c.event(Ev::Key(k, r.below(2) == 0));
                        } else {
                            b.key(k);
                        }
                    }
                    18 => {
                        b.c.event(Ev::Wheel(r.unit() * 6.0 - 3.0));
                        b.run(1);
                    }
                    _ => {
                        log.push("wait".into());
                        b.run(15);
                    }
                }
            }
        }));
        if done.is_err() {
            let k = log.len().saturating_sub(14);
            panic!("monkey {seed}, after {} deeds: {}", log.len(), log[k..].join("; "));
        }
    };
    let bad: Vec<String> = std::thread::scope(|s| {
        let all: Vec<_> = (0..n).map(|k| s.spawn(move || monkey(k))).collect();
        all.into_iter().filter_map(|h| h.join().err()).map(|e| e.downcast_ref::<String>().cloned().unwrap_or_default()).collect()
    });
    assert!(bad.is_empty(), "{} of {n}\n{}", bad.len(), bad.join("\n"));
}
