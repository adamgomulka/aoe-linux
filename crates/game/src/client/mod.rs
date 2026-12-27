//! The game client. It knows nothing about windows: input arrives as plain events and
//! frames go to any texture, so tests can play it exactly as a person would.

pub mod archive;
pub mod coach;
mod court;
pub mod cx;
pub mod friends;
pub mod game;
pub mod hud;
pub mod keys;
mod lore;
pub mod menu;
pub mod reel;
pub mod store;
mod talk;
pub mod tales;

use crate::audio::{Audio, Sfx};
use crate::render::{gpu::*, ui::*, world::*};
use cc_sim::*;
use cx::*;
use game::Game;
use reel::Reel;
use std::collections::HashSet;
use std::path::PathBuf;
use store::*;
use wgpu::*;
pub use winit::keyboard::KeyCode;

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Btn {
    Left,
    Right,
    Middle,
}
#[derive(Copy, Clone, Debug)]
pub enum Ev {
    Key(KeyCode, bool),
    Letter(char),
    Button(Btn, bool),
    /// Pointer position in pixels.
    Move(f32, f32),
    Wheel(f32),
    /// Pointer inside the window, window focused.
    Here(bool),
    Focus(bool),
}
/// Things only the window shell can do.
#[derive(Copy, Clone, PartialEq, Debug)]
pub enum Want {
    Quit,
    Fullscreen(bool),
    Vsync(bool),
}

#[derive(Copy, Clone, PartialEq, Debug)]
pub enum Screen {
    Title,
    Setup,
    Stories,
    Together,
    Load,
    Settings,
    Help,
    Archive,
    Play,
}

impl Screen {
    /// Opened from a match as well as from the title, and left for wherever that was.
    fn aside(self) -> bool {
        matches!(self, Screen::Settings | Screen::Help | Screen::Load | Screen::Archive)
    }
}

pub struct Client {
    pub g: Gpu,
    pub r: World3d,
    pub ui: Ui,
    pub au: Audio,
    /// Stands in for the sound device behind the menus.
    hush: Audio,
    pub io: Io,
    pub set: Settings,
    pub store: Store,
    pub screen: Screen,
    /// Where Settings, Help and Load return to.
    pub back: Screen,
    pub game: Option<Game>,
    /// Computer players fighting behind the menus.
    pub demo: Option<Game>,
    demo_rx: Option<std::sync::mpsc::Receiver<World>>,
    pub setup: Setup,
    pub party: friends::Party,
    pub archive: archive::Archive,
    pub wants: Vec<Want>,
    pub time: f32,
    pub timings: bool,
    pub spots: Vec<(String, R)>,
    pub frame_ms: [f32; 120],
    pub frame_i: usize,
    pub cpu_ms: f32,
    shown_map: u64,
    maps: u64,
    pub notice: Option<(String, f32)>,
    /// The interface is put away, to see only the land.
    pub bare: bool,
    /// A picture is wanted of this frame.
    snap: bool,
    /// How the last picture came out.
    painted: Option<std::sync::mpsc::Receiver<Result<(), String>>>,
}

pub struct Setup {
    pub tale: Tale,
    pub civ: Civ,
    pub map: MapKind,
    pub size: i32,
    pub foes: usize,
    pub level: Difficulty,
    pub reveal: bool,
    pub collapse: bool,
    /// Rivals who stand with you from the start, and whether envoys may bring more to your side.
    pub allies: usize,
    pub envoys: bool,
    pub seed: u64,
}

#[derive(Default)]
pub struct Io {
    pub mouse: [f32; 2],
    pub down: HashSet<KeyCode>,
    pub held: [bool; 3],
    pub inside: bool,
    pub focus: bool,
    pub queue: Vec<Ev>,
}

impl Io {
    /// Command on a Mac. Elsewhere that key belongs to the desktop.
    fn command(&self) -> bool {
        keys::MAC && (self.down.contains(&KeyCode::SuperLeft) || self.down.contains(&KeyCode::SuperRight))
    }
}

impl Client {
    /// `dir` overrides where settings and saves live; `mute` skips opening a sound device.
    pub fn new(g: Gpu, dir: Option<PathBuf>, mute: bool) -> Client {
        let mut r = World3d::new(&g);
        let (sheet, cells) = r.icons(&g);
        let ui = Ui::new(&g, sheet, cells);
        let store = Store::new(dir);
        let set = store.settings(g.rt);
        r.shadows = set.shadows;
        r.samples = set.samples;
        r.detail = set.detail;
        let au = Audio::new(mute);
        au.volume(set.sfx, set.song);
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
        Client {
            g, r, ui, au, hush: Audio::new(true), io: Io { focus: true, ..Default::default() }, set, store, screen: Screen::Title, back: Screen::Title, game: None, demo: None, demo_rx: None,
            setup: Setup { tale: Tale::LESSON, civ: Civ::Egypt, map: MapKind::Riverlands, size: 128, foes: 1, level: Difficulty::Steady, reveal: false, collapse: true, allies: 0, envoys: true, seed },
            party: friends::Party::default(), archive: archive::Archive::default(), wants: Vec::new(), time: 0.0, timings: false, spots: Vec::new(), frame_ms: [0.0; 120], frame_i: 0, cpu_ms: 0.0, shown_map: 0, maps: 0, notice: None, bare: false, snap: false, painted: None,
        }
    }

    pub fn event(&mut self, e: Ev) {
        match e {
            Ev::Move(x, y) => {
                self.io.mouse = [x, y];
                self.io.inside = true;
            }
            Ev::Key(k, d) => {
                if d { self.io.down.insert(k) } else { self.io.down.remove(&k) };
            }
            Ev::Button(b, d) => self.io.held[b as usize] = d,
            Ev::Here(h) => self.io.inside = h,
            Ev::Focus(f) => {
                self.io.focus = f;
                if !f {
                    self.io.down.clear();
                    self.io.held = [false; 3];
                }
            }
            Ev::Wheel(_) | Ev::Letter(_) => {}
        }
        self.io.queue.push(match e {
            Ev::Key(k, true) if self.io.command() => Ev::Key(keys::chord(k), true),
            Ev::Letter(_) if self.io.command() => return,
            e => e,
        });
    }

    pub fn start(&mut self, w: World) {
        let me = w.cfg.seats.iter().position(|s| s.ai.is_none()).unwrap_or(0) as u8;
        self.seat(w, me);
    }
    fn seat(&mut self, w: World, me: u8) {
        self.maps += 1;
        let reel = Reel::begin(&w, me);
        let mut g = Game::new(w, me, self.maps);
        g.reel = Some(reel);
        self.enter(g);
    }
    /// Watch a match from its beginning.
    pub fn screen(&mut self, reel: Reel) {
        self.maps += 1;
        match Game::screening(reel, self.maps) {
            Ok(g) => self.enter(g),
            Err(e) => self.say(format!("Could not show this match: {e}")),
        }
    }
    fn enter(&mut self, g: Game) {
        self.game = Some(g);
        self.demo = None;
        self.demo_rx = None;
        self.screen = Screen::Play;
    }
    pub fn new_game(&mut self) {
        let s = &self.setup;
        let mut rng = Rng(s.seed);
        let mut seats = vec![Seat { civ: s.civ, ai: None }];
        // Every rival is a different people.
        let mut rest: Vec<Civ> = Civ::ALL.into_iter().filter(|c| *c != s.civ).collect();
        for _ in 0..s.foes {
            seats.push(Seat { civ: rest.swap_remove(rng.below(rest.len() as i32) as usize), ai: Some(s.level) });
        }
        let mut w = World::new(Config { seed: s.seed, map: s.map, size: s.size, seats, reveal: s.reveal, collapse: s.collapse });
        // Whoever stands with you stands with your other friends too.
        for a in 0..=s.allies.min(s.foes - 1) as u8 {
            (0..a).for_each(|b| w.ally(a, b));
        }
        w.court.closed = !s.envoys;
        self.setup.seed = rng.next();
        self.start(w);
    }
    pub fn leave(&mut self) {
        self.game = None;
        self.screen = Screen::Title;
    }

    fn run_demo(&mut self) {
        if self.game.is_some() {
            return;
        }
        if self.demo.is_none() && self.demo_rx.is_none() {
            let (tx, rx) = std::sync::mpsc::channel();
            let seed = self.setup.seed;
            std::thread::spawn(move || {
                let seats = (0..2).map(|i| Seat { civ: Civ::ALL[(seed as usize / 7 + i) % 8], ai: Some(Difficulty::Fierce) }).collect();
                let mut w = World::new(Config { seed, map: MapKind::ALL[(seed / 3) as usize % MapKind::ALL.len()], size: 96, seats, reveal: true, collapse: false });
                for _ in 0..TPS * 60 * 14 {
                    w.step(&[]);
                }
                let _ = tx.send(w);
            });
            self.demo_rx = Some(rx);
        }
        if let Some(rx) = &self.demo_rx
            && let Ok(w) = rx.try_recv()
        {
            self.maps += 1;
            let mut d = Game::new(w, 0, self.maps);
            d.cam.dist = 21.0;
            d.goal = d.cam;
            self.demo = Some(d);
            self.demo_rx = None;
        }
        // Start over once a match is decided.
        if self.demo.as_ref().is_some_and(|d| d.w.winner.is_some()) {
            self.demo = None;
        }
    }

    /// Advance and draw one frame.
    pub fn frame(&mut self, out: &TextureView, w: u32, h: u32, dt: f32) {
        let began = std::time::Instant::now();
        self.time += dt;
        self.frame_ms[self.frame_i % 120] = dt * 1000.0;
        self.frame_i += 1;
        // The pages of the menu are laid out for 1000 lines or more.
        let zoom = if self.screen == Screen::Play { self.set.zoom } else { self.set.zoom.min(1.08) };
        self.ui.begin(w, h, zoom);
        let evs = std::mem::take(&mut self.io.queue);
        self.spots.clear();
        self.run_demo();
        let s = self.ui.scale;
        let has = |a: KeyCode, b: KeyCode| self.io.down.contains(&a) || self.io.down.contains(&b);
        let mut cx = Cx {
            g: &self.g, ui: &mut self.ui, au: &mut self.au, spots: &mut self.spots, m: [self.io.mouse[0] / s, self.io.mouse[1] / s],
            click: false, rclick: false, up: false, held: self.io.held, wheel: 0.0, keys: Vec::new(), typed: String::new(),
            shift: has(KeyCode::ShiftLeft, KeyCode::ShiftRight), ctrl: has(KeyCode::ControlLeft, KeyCode::ControlRight) || self.io.command(), alt: has(KeyCode::AltLeft, KeyCode::AltRight),
            over: false, mute: false, tip: None, time: self.time,
        };
        for e in &evs {
            match e {
                Ev::Key(k, true) => cx.keys.push(*k),
                Ev::Letter(c) => cx.typed.push(*c),
                Ev::Button(Btn::Left, true) => cx.click = true,
                Ev::Button(Btn::Left, false) => cx.up = true,
                Ev::Button(Btn::Right, true) => cx.rclick = true,
                Ev::Wheel(d) => cx.wheel += d,
                _ => {}
            }
        }
        let keys = cx.keys.clone();
        let mut go = Vec::new();
        if self.screen == Screen::Play {
            if let Some(game) = &mut self.game {
                game.frame(&mut cx, &self.io, &self.set, &self.r, dt, &mut go);
            }
        } else {
            menu::draw(&mut cx, self.screen, &mut self.setup, &mut self.set, &mut self.store, &mut self.party, &mut self.archive, self.g.rt, self.game.is_some(), &mut go);
        }
        if self.timings {
            hud::timings(&mut cx, &self.r, &self.g, &self.frame_ms, self.cpu_ms, self.game.as_ref().or(self.demo.as_ref()));
        }
        self.snap = keys.contains(&KeyCode::F12);
        self.bare &= self.screen == Screen::Play && !keys.contains(&KeyCode::Escape) && self.game.as_ref().is_none_or(|g| g.speech.is_none());
        if self.bare {
            cx.ui.wipe();
        }
        if let Some((t, at)) = &self.notice
            && self.time - at < 3.0 && !self.snap
        {
            let (t, cw) = (t.clone(), cx.ui.size[0] / 2.0);
            let tw = cx.ui.width(Font::Body, 20.0, &t) + 48.0;
            cx.panel(R::new(cw - tw / 2.0, 90.0, tw, 44.0));
            cx.center(Font::Body, 20.0, cw, 99.0, BONE, &t);
        }
        for k in keys {
            match k {
                KeyCode::F3 => self.timings = !self.timings,
                KeyCode::F8 if self.screen == Screen::Play => {
                    self.bare = !self.bare;
                    self.notice = self.bare.then(|| (format!("{} brings everything back, {} takes a picture", keys::name(KeyCode::F8), keys::name(KeyCode::F12)), self.time));
                }
                KeyCode::F11 => {
                    self.set.fullscreen = !self.set.fullscreen;
                    go.push(Go::Apply);
                }
                _ => {}
            }
        }
        self.dispatch(go);
        self.sit_down();
        // Others do not wait while someone reads the help page.
        if self.screen != Screen::Play && let Some(g) = self.game.as_mut().filter(|g| g.net.is_some()) {
            g.advance(dt, &self.r, &mut self.au, self.time);
        }
        self.render(out, w, h, dt);
        if self.snap {
            self.picture(w, h);
        }
        match self.painted.as_ref().map(|p| p.try_recv()) {
            Some(Ok(Ok(()))) => self.say("Picture saved in Pictures, under Clay & Crown"),
            Some(Ok(Err(e))) => self.say(format!("Could not save the picture: {e}")),
            _ => {}
        }
        self.cpu_ms += (began.elapsed().as_secs_f32() * 1000.0 - self.cpu_ms) * 0.05;
    }

    /// Draw this moment once more, to keep.
    fn picture(&mut self, w: u32, h: u32) {
        let t = self.g.texture("picture", w, h, self.g.out, TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC, 1, 1);
        self.render(&view(&t), w, h, 0.0);
        let mut px = self.g.read(&t, 4);
        if self.g.out == TextureFormat::Bgra8Unorm {
            px.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
        }
        let to = self.store.picture(self.game.as_ref().map(|g| &g.w), self.game.as_ref().map_or(0, |g| g.me));
        let (tx, rx) = std::sync::mpsc::channel();
        self.painted = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(store::paint(&to, w, h, &px));
        });
    }

    /// The program is about to end, whatever is going on. A match keeps its place.
    #[cfg(target_os = "macos")]
    pub fn close(&mut self) {
        if self.game.as_ref().is_some_and(|g| g.outcome.is_none() && g.film.is_none()) {
            self.dispatch(vec![Go::Save(Slot::Auto)]);
        }
    }

    /// A match with others has begun.
    fn sit_down(&mut self) {
        if let Some((w, me)) = self.party.begun.take() {
            self.setup.seed = Rng(self.setup.seed).next();
            self.seat(w, me);
            let g = self.game.as_mut().unwrap();
            g.net = self.party.session.take();
        }
    }
    /// Should the pointer stay inside the window? In a match it belongs at the edges, where it
    /// moves the view, and not on the next screen. Any menu lets it go.
    pub fn holds(&self) -> bool {
        self.set.hold && self.io.focus && self.screen == Screen::Play && self.game.as_ref().is_some_and(|g| !g.menu && !g.ended())
    }
    /// Someone else is waiting for this machine.
    pub fn in_company(&self) -> bool {
        self.party.session.is_some() || self.game.as_ref().is_some_and(|g| g.net.is_some())
    }
    /// Time passes while nothing is drawn, for a match with others goes on.
    pub fn unseen(&mut self, dt: f32) {
        self.time += dt;
        if self.screen == Screen::Together {
            self.party.poll();
            self.sit_down();
        }
        if let Some(g) = self.game.as_mut().filter(|g| g.net.is_some()) {
            g.advance(dt, &self.r, &mut self.hush, self.time);
        }
    }

    fn say(&mut self, t: impl Into<String>) {
        self.notice = Some((t.into(), self.time));
    }

    fn dispatch(&mut self, go: Vec<Go>) {
        for a in go {
            match a {
                Go::LookUp(e) => {
                    self.archive.look_up(e);
                    self.dispatch(vec![Go::To(Screen::Archive)]);
                }
                Go::To(s) => {
                    if s.aside() && !self.screen.aside() {
                        self.back = self.screen;
                    }
                    self.screen = s;
                }
                Go::Back => {
                    self.party.leave();
                    self.screen = if matches!(self.screen, Screen::Setup | Screen::Stories | Screen::Together) { Screen::Title } else { self.back };
                }
                Go::Begin => self.new_game(),
                Go::Tell(t, l) => {
                    (self.setup.tale, self.setup.level) = (t, l);
                    self.start(World::tell(t, l));
                }
                Go::Choose(t) => {
                    self.leave();
                    self.setup.tale = t;
                    self.screen = Screen::Stories;
                }
                Go::Won(t, l) => {
                    if let Err(e) = self.store.tell(t, l) {
                        self.say(format!("Could not note this victory: {e}"));
                    }
                }
                Go::Leave => self.leave(),
                Go::Quit => self.wants.push(Want::Quit),
                Go::Apply => {
                    let fell_back = self.set.shadows == Shadows::Traced && !self.g.rt;
                    if fell_back {
                        self.set.shadows = Shadows::Map;
                    }
                    self.r.shadows = self.set.shadows;
                    self.r.samples = self.set.samples;
                    self.r.detail = self.set.detail;
                    self.au.volume(self.set.sfx, self.set.song);
                    self.wants.push(Want::Fullscreen(self.set.fullscreen));
                    self.wants.push(Want::Vsync(self.set.vsync));
                    if let Err(e) = self.store.save_settings(&self.set) {
                        self.say(format!("Settings could not be saved: {e}"));
                    }
                }
                Go::Save(slot) => {
                    if let Some(g) = &self.game {
                        // Someone who opens it later plays on with computers in the other seats.
                        let r = if g.net.is_some() {
                            World::load(&g.w.save()).and_then(|mut w| {
                                let mut reel = g.reel.clone();
                                for p in crate::net::alone(&mut w, g.me) {
                                    reel.iter_mut().for_each(|r| r.abandon(w.tick, p));
                                }
                                self.store.save(&w, g.me, slot, reel.as_ref())
                            })
                        } else {
                            self.store.save(&g.w, g.me, slot, g.reel.as_ref())
                        };
                        match (r, slot) {
                            (Err(e), _) => self.say(format!("Could not save: {e}")),
                            (_, Slot::Auto) => {}
                            _ => self.say("Game saved"),
                        }
                    }
                }
                Go::Load(p) => match self.store.load(&p) {
                    Ok((w, reel)) => {
                        self.start(w);
                        // It can later be watched from its beginning, not from here.
                        if let Some(g) = self.game.as_mut().filter(|_| reel.is_some()) {
                            g.reel = reel;
                        }
                    }
                    Err(e) => {
                        self.au.play(Sfx::Deny);
                        self.say(format!("Could not load: {e}"));
                    }
                },
                Go::LoadQuick => match self.store.list().iter().find(|s| s.quick).map(|s| s.path.clone()) {
                    Some(p) => self.dispatch(vec![Go::Load(p)]),
                    None => self.say(format!("No quick save yet. {} makes one.", keys::name(KeyCode::F5))),
                },
                Go::Shelve => {
                    if let Some(g) = &self.game && let Some(r) = &g.reel && let Err(e) = self.store.shelve(&g.w, r) {
                        self.say(format!("Could not keep this match: {e}"));
                    }
                }
                Go::Rewatch => {
                    if let Some(r) = self.game.as_ref().and_then(|g| g.reel.clone().or(g.film.as_ref().map(|f| f.reel.clone()))) {
                        self.screen(r);
                    }
                }
                Go::Watch(p) => match self.store.reel(&p) {
                    Ok(r) => self.screen(r),
                    Err(e) => self.say(format!("Could not show this match: {e}")),
                },
                Go::Forget(p) => {
                    if let Err(e) = self.store.forget(&p) {
                        self.say(format!("Could not delete: {e}"));
                    }
                }
            }
        }
    }

    fn render(&mut self, out: &TextureView, w: u32, h: u32, dt: f32) {
        let mut enc = self.g.device.create_command_encoder(&CommandEncoderDescriptor { label: Some("frame") });
        let reading = self.screen == Screen::Archive;
        if reading {
            let size = self.ui.size;
            self.archive.play(dt, self.time, &self.r, &mut self.hush, size, &mut self.maps);
        } else {
            self.archive.close();
        }
        let live = self.game.is_some() && !reading;
        let playing = self.screen == Screen::Play;
        // The wind drops while the match stands still.
        self.au.weather(self.game.as_ref().filter(|g| playing && !g.still()).map_or(0.0, |g| g.w.storm()));
        let shown = if reading { self.archive.game() } else { self.game.as_mut().or(self.demo.as_mut()) };
        match shown {
            Some(game) => {
                if !live && !reading {
                    game.drift(dt);
                    game.advance(dt, &self.r, &mut self.hush, self.time);
                }
                let fresh = self.shown_map != game.serial;
                if fresh {
                    self.shown_map = game.serial;
                    self.r.set_map(&self.g, &game.w.map);
                }
                let fresh = std::mem::take(&mut game.fresh) || fresh;
                self.r.grid = playing && game.placing();
                game.present(&self.g, &mut self.r, &mut self.ui, self.time, dt, fresh, live);
                let f = Frame { cam: game.view(), dry: game.w.dryness(), dusk: game.w.dusk(), storm: game.w.storm(), flash: game.flash(), time: self.time, moving: &game.scene.moving, decals: &game.scene.decals, fog: live && !game.open() };
                self.r.render(&self.g, &mut enc, out, w, h, &f);
            }
            None => {
                enc.begin_render_pass(&RenderPassDescriptor {
                    label: Some("blank"),
                    color_attachments: &[Some(RenderPassColorAttachment { view: out, depth_slice: None, resolve_target: None, ops: Operations { load: LoadOp::Clear(Color { r: 0.07, g: 0.045, b: 0.035, a: 1.0 }), store: StoreOp::Store } })],
                    ..Default::default()
                });
            }
        }
        self.ui.draw(&self.g, &mut enc, out, self.time);
        self.g.queue.submit([enc.finish()]);
        self.r.after_submit();
    }
}
