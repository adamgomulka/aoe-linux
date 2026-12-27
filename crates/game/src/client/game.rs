//! One match as seen by one player: camera, selection, orders and presentation.

use super::keys::MAC;
use super::archive::Entry;
use super::cx::*;
use super::reel::{Film, Reel};
use super::store::{Settings, Slot};
use super::{Io, KeyCode, Screen};
use crate::audio::{Audio, Sfx};
use crate::net::{self, News, Session};
use crate::render::models::{Id as M, Prop};
use crate::render::{gpu::Gpu, ui::*, world::*};
use crate::scene::*;
use cc_sim::cmd::wall_tiles;
use cc_sim::math::Rect;
use cc_sim::units::{Order, Target, Unit};
use cc_sim::*;
use glam::{Vec2, Vec3, Vec4, vec2, vec3};

#[derive(Copy, Clone, PartialEq, Debug)]
pub enum Mode {
    Normal,
    Attack,
    /// Choosing where a ship sets its passengers down.
    Unload,
    /// Choosing the far end of a round.
    Patrol,
    Place(BuildingKind),
    /// Corner already chosen, if any.
    Wall(Option<(i32, i32)>),
}
#[derive(Copy, Clone, PartialEq, Debug)]
pub enum Page {
    Root,
    Village,
    War,
}
#[derive(Copy, Clone, PartialEq, Debug)]
pub enum Hit {
    Unit(Id),
    Building(Id),
    Node(u32),
    /// Where a road leaves the land.
    Road(u8),
    Ground,
}
#[derive(Copy, Clone, PartialEq, Debug)]
pub enum Act {
    Page(Page),
    Place(BuildingKind),
    Attack,
    Patrol,
    Hold,
    /// Everyone indoors, or everyone back to work.
    Alarm,
    /// Out of the chosen building.
    Doors,
    Explore,
    Unload,
    Venture(u8),
    Stop,
    Train(UnitKind),
    /// New units stay by the building again.
    Unrally,
    Learn(Tech),
    Advance,
    Sell(Res),
    Buy(Res),
    Delete,
}
/// One button of the command grid.
pub struct Cell {
    pub slot: usize,
    pub icon: M,
    pub name: String,
    pub desc: String,
    pub cost: Option<Cost>,
    pub block: Option<String>,
    pub act: Act,
    pub badge: String,
    pub on: bool,
}
pub struct Note {
    pub text: String,
    pub color: Rgba,
    pub born: f32,
}
struct Mark {
    at: V2,
    color: Rgba,
    born: f32,
}

/// Goods won or lost, rising from where it happened.
pub struct Float {
    pub at: V2,
    pub res: Res,
    pub n: i32,
    pub born: f32,
}

pub const KEYS: [(KeyCode, &str); 15] = [
    (KeyCode::KeyQ, "Q"), (KeyCode::KeyW, "W"), (KeyCode::KeyE, "E"), (KeyCode::KeyR, "R"), (KeyCode::KeyT, "T"),
    (KeyCode::KeyA, "A"), (KeyCode::KeyS, "S"), (KeyCode::KeyD, "D"), (KeyCode::KeyF, "F"), (KeyCode::KeyG, "G"),
    (KeyCode::KeyZ, "Z"), (KeyCode::KeyX, "X"), (KeyCode::KeyC, "C"), (KeyCode::KeyV, "V"), (KeyCode::Delete, "Del"),
];
const DIGITS: [KeyCode; 9] = [
    KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6, KeyCode::Digit7, KeyCode::Digit8, KeyCode::Digit9,
];
const SPEEDS: [f32; 5] = [0.5, 1.0, 1.5, 2.0, 3.0];
pub const NEAR: f32 = 9.0;
pub const FAR: f32 = 52.0;
const HOME_YAW: f32 = std::f32::consts::FRAC_PI_4;
const AUTOSAVE: u32 = TPS * 180;

pub struct Game {
    pub w: World,
    pub me: u8,
    pub serial: u64,
    /// Not drawn yet, so nothing on the ground is up to date.
    pub fresh: bool,
    pub scene: Scene,
    pub cam: Camera,
    pub goal: Camera,
    pub sel: Vec<Id>,
    pub bsel: Option<Id>,
    pub nsel: Option<u32>,
    groups: [Vec<Id>; 9],
    pub mode: Mode,
    pub page: Page,
    pub cmds: Vec<Cmd>,
    acc: f32,
    pub speed: f32,
    pub paused: bool,
    pub menu: bool,
    pub notes: Vec<Note>,
    marks: Vec<Mark>,
    pub pings: Vec<(V2, f32)>,
    /// Places that players point out to each other: where, when, and who.
    pub looks: Vec<(V2, f32, u8)>,
    /// What is being written to the others, and whether to everyone.
    pub speech: Option<(String, bool)>,
    pub floats: Vec<Float>,
    /// The king whose envoys are being dealt with, letters not yet read, and since when the top one is open.
    pub envoy: Option<u8>,
    pub letters: Vec<(u8, Letter)>,
    pub letter_at: Option<((u8, Letter), f32)>,
    pub greeted: u8,
    drag: Option<[f32; 2]>,
    /// Where the pointer took hold of the land, with Alt held, to pull it along.
    grip: Option<[f32; 2]>,
    last_click: (f32, Option<UnitKind>),
    last_group: (usize, f32),
    pub sell: Res,
    /// Keep playing on as a spectator after the end.
    pub watching: bool,
    pub outcome: Option<bool>,
    idle_i: usize,
    pub mini_drag: bool,
    over: bool,
    pub screen: [f32; 2],
    pub hover: Hit,
    ground: V2,
    pub now: f32,
    saved: u32,
    pub tick_ms: f32,
    stalled: f32,
    /// When hunger was last reported, and how hard the ground is shaking.
    hungry: f32,
    shake: f32,
    /// When lightning last struck, and whether its thunder is still to come.
    bolt: (f32, bool),
    tour: f32,
    /// How many lines of a story have been spoken, and the one being spoken.
    pub heard: usize,
    pub voice: Option<(u8, f32)>,
    noted: bool,
    /// In the lesson: what to do next, and what to point at.
    pub advice: Option<super::coach::Hint>,
    /// The others at the table, if this is not a match against computers alone.
    pub net: Option<Session>,
    /// Since when the next turn has been missing.
    held: Option<f32>,
    /// Everything ordered so far, and whether it has been put on the shelf.
    pub reel: Option<Reel>,
    kept: bool,
    /// A match being watched again.
    pub film: Option<Film>,
}

fn seg_dist(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let d = b - a;
    let t = ((p - a).dot(d) / d.length_squared().max(1e-4)).clamp(0.0, 1.0);
    p.distance(a + d * t)
}
fn fixed(p: Vec3) -> V2 {
    V2 { x: (p.x * ONE as f32) as i32, y: (p.z * ONE as f32) as i32 }
}

impl Game {
    pub fn new(w: World, me: u8, serial: u64) -> Game {
        // Start on the player's hall, or wherever they have most to look at in a loaded game.
        let at = w.bldgs.iter().find(|b| b.owner == me && b.kind == BuildingKind::Palace).map(|b| b.rect().center().to_f32()).unwrap_or((w.players[me as usize].start.0 as f32, w.players[me as usize].start.1 as f32));
        let cam = Camera { at: vec3(at.0, 0.0, at.1), dist: 26.0, yaw: HOME_YAW, pitch: 0.85 };
        let n = w.map.n;
        let saved = w.tick;
        let heard = w.story.as_ref().map_or(0, |s| s.said.len());
        Game {
            w, me, serial, fresh: true, scene: Scene::new(n), cam, goal: cam, sel: vec![], bsel: None, nsel: None, groups: Default::default(), mode: Mode::Normal, page: Page::Root,
            cmds: vec![], acc: 0.0, speed: 1.0, paused: false, menu: false, notes: vec![], marks: vec![], pings: vec![], looks: vec![], speech: None, floats: vec![], envoy: None, letters: vec![], letter_at: None, greeted: 0, drag: None, grip: None, last_click: (-9.0, None),
            last_group: (0, -9.0), sell: Res::Food, watching: false, outcome: None, idle_i: 0, mini_drag: false, over: false, screen: [1920.0, 1080.0], hover: Hit::Ground,
            ground: V2::default(), now: 0.0, saved, tick_ms: 0.0, stalled: -99.0, hungry: -99.0, shake: 0.0, bolt: (-99.0, false), tour: 0.0, heard, voice: None, noted: false, advice: None, net: None, held: None, reel: None, kept: false, film: None,
        }
    }
    pub fn placing(&self) -> bool {
        matches!(self.mode, Mode::Place(_) | Mode::Wall(_))
    }
    pub fn note(&mut self, t: impl Into<String>, color: Rgba) {
        self.notes.push(Note { text: t.into(), color, born: self.now });
        if self.notes.len() > 6 {
            self.notes.remove(0);
        }
    }
    pub fn pname(&self, p: u8) -> String {
        if let Some(d) = self.tale() {
            return match p.checked_sub(1).and_then(|i| d.sides.get(i as usize)) {
                _ if p == self.me => "You".into(),
                Some(n) => n.to_string(),
                None => "Raiders".into(),
            };
        }
        if p == self.w.raiders() {
            return "Raiders".into();
        }
        let c = self.w.players[p as usize].civ.name();
        if p == self.me { format!("You ({c})") } else { format!("{} {c}", ["Red", "Blue", "Teal", "Gold", "Violet", "White"][p as usize % 6]) }
    }
    pub fn mine(&self) -> Vec<Id> {
        self.sel.iter().copied().filter(|i| self.w.units.get(*i).is_some_and(|u| u.owner == self.me)).collect()
    }
    pub fn settlers(&self) -> Vec<Id> {
        self.mine().into_iter().filter(|i| self.w.units.get(*i).unwrap().kind == UnitKind::Settler).collect()
    }
    pub fn building(&self) -> Option<&Building> {
        self.bsel.and_then(|b| self.w.bldgs.get(b))
    }
    pub fn clear(&mut self) {
        self.sel.clear();
        self.bsel = None;
        self.nsel = None;
        self.page = Page::Root;
        self.mode = Mode::Normal;
    }
    pub fn stock(&self) -> Cost {
        self.w.players[self.me as usize].stock
    }

    // ---- view maths ----------------------------------------------------------------

    fn vp(&self) -> glam::Mat4 {
        self.cam.vp(self.screen[0] / self.screen[1])
    }
    /// World point to design units.
    pub fn project(&self, p: Vec3) -> Option<Vec2> {
        let c = self.vp() * p.extend(1.0);
        (c.w > 0.3).then(|| vec2((c.x / c.w * 0.5 + 0.5) * self.screen[0], (0.5 - c.y / c.w * 0.5) * self.screen[1]))
    }
    fn ray(&self, m: [f32; 2]) -> (Vec3, Vec3) {
        let ndc = vec2(m[0] / self.screen[0] * 2.0 - 1.0, 1.0 - m[1] / self.screen[1] * 2.0);
        let f = self.vp().inverse() * Vec4::new(ndc.x, ndc.y, 0.01, 1.0);
        let eye = self.cam.eye();
        (eye, (f.truncate() / f.w - eye).normalize())
    }
    /// Where a screen point meets the plane at height 0.
    pub fn on_plane(&self, m: [f32; 2]) -> Vec3 {
        let (o, d) = self.ray(m);
        o + d * (o.y / (-d.y).max(0.02)).min(400.0)
    }
    /// Smoothed position used for drawing.
    pub fn pos(&self, u: &Unit) -> Vec3 {
        let ((ax, az), (bx, bz)) = (u.was.to_f32(), u.pos.to_f32());
        let (x, z) = (ax + (bx - ax) * self.acc, az + (bz - az) * self.acc);
        vec3(x, level(&self.w.map, u.kind, x, z), z)
    }
    pub fn sees(&self, u: &Unit) -> bool {
        u.owner == self.me || self.open() || self.w.visible(self.me, u.pos)
    }
    /// What is under a screen point, and the ground there.
    pub fn pick(&self, m: [f32; 2], r: &World3d) -> (Hit, V2) {
        let (o, d) = self.ray(m);
        let p = vec2(m[0], m[1]);
        let mut best: Option<(f32, Id)> = None;
        for u in self.w.units.iter().filter(|u| self.sees(u)) {
            let a = self.pos(u);
            if (a - self.cam.at).length() > self.cam.dist * 2.5 + 10.0 {
                continue;
            }
            let tall = r.height_of(M::Unit(u.kind)) * 0.8;
            let (Some(f), Some(h)) = (self.project(a), self.project(a + vec3(0.0, tall, 0.0))) else { continue };
            let px = f.distance(h) / tall;
            let dist = seg_dist(p, f, h);
            if dist < (px * u.kind.def().radius as f32 / ONE as f32 * 1.1).max(8.0) {
                let score = dist + (a - o).length() * 0.5;
                if best.is_none_or(|b| score < b.0) {
                    best = Some((score, u.id));
                }
            }
        }
        // Walk the ray down through building and tree volumes to the ground.
        let map = &self.w.map;
        let mut t = ((o.y - 5.0) / (-d.y).max(0.02)).max(0.0);
        let mut hit = Hit::Ground;
        let mut q = o + d * t;
        for _ in 0..1200 {
            q = o + d * t;
            let g = ground(map, q.x, q.z).max(WATER);
            if q.y <= g {
                break;
            }
            let (tx, tz) = (q.x.floor() as i32, q.z.floor() as i32);
            if hit == Hit::Ground && map.inside(tx, tz) && self.w.explored(self.me, tx, tz) {
                let i = map.at(tx, tz);
                if map.bld_at[i] != cc_sim::map::NONE {
                    if let Some(b) = self.w.building_at(tx, tz).filter(|b| self.w.seen_building(self.me, b)) {
                        let late = self.w.players[b.owner as usize].era >= Era::Late;
                        let h = if b.kind == BuildingKind::Field { 0.2 } else { r.height_of(M::Building(b.kind, late)) * 0.85 };
                        if q.y < g + h {
                            hit = Hit::Building(b.id);
                        }
                    }
                } else if map.node_at[i] != cc_sim::map::NONE {
                    let k = map.nodes[map.node_at[i] as usize].kind;
                    let near = (q.x.fract() - 0.5).abs().max((q.z.fract() - 0.5).abs());
                    if q.y < g + if k == NodeKind::Tree { 1.5 } else { 0.7 } && near < 0.45 {
                        hit = Hit::Node(map.node_at[i]);
                    }
                }
            }
            t += 0.05 + (q.y - g).max(0.0) * 0.05;
        }
        let n = map.n as f32 - 0.02;
        q.x = q.x.clamp(0.02, n);
        q.z = q.z.clamp(0.02, n);
        if matches!(hit, Hit::Ground | Hit::Node(_)) && let Some(i) = self.w.road_at(fixed(q), false, 3 * ONE / 2).or_else(|| self.w.road_at(fixed(q), true, 3 * ONE / 2)) {
            hit = Hit::Road(i);
        }
        (best.map(|b| Hit::Unit(b.1)).unwrap_or(hit), fixed(q))
    }

    // ---- frame ---------------------------------------------------------------------

    pub fn look_at(&mut self, p: V2) {
        let (x, z) = p.to_f32();
        self.goal.at = vec3(x, self.goal.at.y, z);
    }

    fn camera(&mut self, cx: &mut Cx, io: &Io, set: &Settings, dt: f32, modal: bool) {
        self.screen = cx.ui.size;
        let g = &mut self.goal;
        let (s, c) = g.yaw.sin_cos();
        let (right, fwd) = (vec3(c, 0.0, -s), vec3(-s, 0.0, -c));
        if !modal {
            let k = |k| io.down.contains(&k) as i32 as f32;
            let mut mv = vec2(k(KeyCode::ArrowRight) - k(KeyCode::ArrowLeft), k(KeyCode::ArrowUp) - k(KeyCode::ArrowDown));
            if set.edge && io.inside && io.focus && !io.held[2] && self.grip.is_none() {
                let e = 3.0;
                mv.x += (cx.m[0] >= self.screen[0] - e) as i32 as f32 - (cx.m[0] <= e) as i32 as f32;
                mv.y += (cx.m[1] <= e) as i32 as f32 - (cx.m[1] >= self.screen[1] - e) as i32 as f32;
            }
            if mv != Vec2::ZERO {
                let mv = mv.clamp(Vec2::NEG_ONE, Vec2::ONE).normalize();
                g.at += (right * mv.x + fwd * mv.y) * dt * g.dist * (0.5 + 1.6 * set.scroll);
            }
            for (key, a) in [(KeyCode::BracketLeft, -1.0), (KeyCode::BracketRight, 1.0)] {
                if cx.key(key) {
                    g.yaw += a * HOME_YAW;
                }
            }
            if cx.key(KeyCode::Home) || cx.key(KeyCode::Backslash) {
                g.yaw = HOME_YAW;
                g.dist = 26.0;
            }
            let wheel = cx.wheel;
            if wheel != 0.0 && !self.over {
                let to = (g.dist * 0.88f32.powf(wheel)).clamp(NEAR, FAR);
                let k = 1.0 - to / g.dist;
                g.dist = to;
                // Zoom toward the pointer.
                let p = self.on_plane(cx.m);
                let at = self.cam.at;
                self.goal.at += vec3(p.x - at.x, 0.0, p.z - at.z).clamp_length_max(self.cam.dist) * k * 0.8;
            }
            let grip = self.grip.is_some() && io.held[0];
            if io.held[2] || grip {
                if let Some(d) = self.drag.filter(|_| grip || self.mode == Mode::Normal && !io.held[0]) {
                    let k = self.cam.dist * 2.0 * (Camera::FOV / 2.0).tan() / self.screen[1];
                    let (dx, dy) = ((cx.m[0] - d[0]) * k, (cx.m[1] - d[1]) * k);
                    let mv = -right * dx + fwd * dy / self.cam.pitch.sin();
                    self.goal.at += mv;
                    self.cam.at += mv;
                }
                self.drag = Some(cx.m);
            } else if !io.held[0] && !cx.up {
                self.drag = None;
            }
        }
        self.ease(dt);
    }
    fn ease(&mut self, dt: f32) {
        let n = self.w.map.n as f32;
        let g = &mut self.goal;
        g.at.x = g.at.x.clamp(2.0, n - 2.0);
        g.at.z = g.at.z.clamp(2.0, n - 2.0);
        g.at.y = ground(&self.w.map, g.at.x, g.at.z).max(WATER) * 0.7;
        let zoom = ((g.dist - NEAR) / (FAR - NEAR)).clamp(0.0, 1.0);
        g.pitch = 0.70 + 0.30 * zoom.sqrt();
        let k = 1.0 - (-dt * 13.0).exp();
        // Long jumps cut instead of flying across the map.
        if self.cam.at.distance(g.at) > 40.0 {
            self.cam.at = g.at;
        }
        self.cam.at += (g.at - self.cam.at) * k;
        self.cam.dist += (g.dist - self.cam.dist) * k;
        self.cam.yaw += (g.yaw - self.cam.yaw) * k;
        self.cam.pitch += (g.pitch - self.cam.pitch) * k;
    }
    /// Slow tour for the title screen.
    pub fn drift(&mut self, dt: f32) {
        self.tour += dt;
        self.goal.yaw += dt * 0.035;
        let p = (self.tour / 24.0) as usize % self.w.peoples() as usize;
        let s = self.w.players[p].start;
        self.goal.at = vec3(s.0 as f32, 0.0, s.1 as f32 + 1.0);
        self.goal.dist = 23.0;
        self.ease(dt);
    }

    /// Step the rules at their fixed rate, whatever the frame rate.
    pub fn advance(&mut self, dt: f32, r: &World3d, au: &mut Audio, now: f32) {
        self.now = now;
        self.meet(au);
        // A match with others does not stop because someone opens a menu.
        if self.wind() || self.still() {
            return;
        }
        let hurry = self.net.as_ref().map_or(1.0, |n| n.hurry());
        self.acc += (dt * TPS as f32 * self.speed * hurry).min(6.0 * hurry);
        while self.acc >= 1.0 {
            let me = self.me;
            if self.film.is_some() {
                self.acc -= 1.0;
                self.cmds.clear();
                if !self.play_on() {
                    self.acc = 0.0;
                    break;
                }
                self.scene.react(&self.w, me, &self.cam, r, now, au);
                self.hear(au);
                continue;
            }
            let cmds: Vec<(u8, Cmd)> = match &mut self.net {
                None => self.cmds.drain(..).map(|c| (me, c)).collect(),
                Some(n) => match n.turn(&mut self.cmds, &self.w) {
                    Some(t) => t,
                    None => {
                        // Stand still at the end of this step until the next one is known.
                        self.acc = 0.999;
                        self.held.get_or_insert(now);
                        break;
                    }
                },
            };
            self.held = None;
            self.acc -= 1.0;
            let t = std::time::Instant::now();
            if let Some(r) = &mut self.reel {
                r.take(self.w.tick, &cmds);
            }
            self.w.step(&cmds);
            self.tick_ms += (t.elapsed().as_secs_f32() * 1000.0 - self.tick_ms) * 0.05;
            if let Some(n) = &mut self.net {
                n.after(&self.w);
            }
            self.scene.react(&self.w, me, &self.cam, r, now, au);
            self.hear(au);
        }
        au.heat(self.scene.heat);
        let since = now - self.bolt.0;
        if self.bolt.1 && since > 1.2 {
            self.bolt.1 = false;
            au.play_at(Sfx::Thunder, 0.5 + 0.4 * (now * 7.0).sin(), 0.8);
        }
        if self.w.storm() > 0.7 && since > 6.0 + 4.0 * (self.bolt.0 * 3.1).sin().abs() {
            self.bolt = (now, true);
        }
    }
    /// 0 to 1: how bright the last lightning still is. It swells and fades, and never flickers.
    pub fn flash(&self) -> f32 {
        let t = self.now - self.bolt.0;
        if (0.0..1.5).contains(&t) { (t * 9.0).min(1.0) * (-t * 4.0).exp() * self.w.storm() } else { 0.0 }
    }
    /// Nothing said before now is said again.
    pub fn caught_up(&mut self) {
        self.heard = self.w.story.as_ref().map_or(0, |s| s.said.len());
        self.voice = None;
        self.pings.clear();
        self.looks.clear();
        self.floats.clear();
        self.notes.clear();
        self.acc = 0.0;
    }
    /// This is no victory of today.
    pub fn shown(&mut self) {
        (self.noted, self.kept) = (true, true);
    }
    /// Is time standing still?
    pub fn still(&self) -> bool {
        self.paused || self.menu && self.net.is_none()
    }
    /// Rain, in slanting strokes over the whole view.
    fn rain(&self, cx: &mut Cx) {
        let storm = self.w.storm();
        if storm < 0.05 {
            return;
        }
        let [w, h] = cx.ui.size;
        // A light shower must still be seen against bright grass.
        let (many, strong) = (storm.powf(0.45) * 560.0, storm.powf(0.12));
        for i in 0..many as u32 {
            // Near drops are long, fast and few.
            let mut r = Rng(i as u64);
            let (place, near, start) = (r.unit(), r.unit().powi(2), r.unit());
            let (len, speed) = (26.0 + 60.0 * near, 1.5 + 1.6 * near);
            let t = self.now * speed + start * 7.0;
            let y = t.fract() * (h + 120.0) - 100.0;
            let x = (place + t.floor() * 0.381).fract() * (w + h * 0.3) - y * 0.28;
            cx.ui.line([x, y], [x - len * 0.28, y + len], 1.1 + near, [0.72, 0.80, 0.88, (0.10 + 0.16 * near) * strong * (storm * 8.0).min(1.0)]);
        }
    }

    /// Hear from the others at the table.
    fn meet(&mut self, au: &mut Audio) {
        let Some(n) = &mut self.net else { return };
        if let Some(w) = n.poll(&self.w) {
            self.w = w;
            self.scene = Scene::new(self.w.map.n);
            self.serial = self.serial.wrapping_add(1 << 40);
            // What came before did not go the way the others saw it.
            self.reel = Some(Reel::begin(&self.w, self.me));
        }
        let was = self.paused;
        (self.paused, self.speed) = (n.paused(), n.speed());
        let (over, news) = (n.over(), n.news());
        if self.paused != was {
            self.note(if self.paused { "The match is paused" } else { "The match goes on" }, DIM);
        }
        for n in news {
            match n {
                News::Left(p) => self.note(format!("{} left the match", self.pname(p)), BAD),
                News::Word(from, word, all) => self.told(from, word, all, au),
                News::Mended => self.note("Out of step with the host: the world was sent again", DIM),
            }
        }
        if over {
            self.net = None;
            self.paused = false;
            for p in net::alone(&mut self.w, self.me) {
                if let Some(r) = &mut self.reel {
                    r.abandon(self.w.tick, p);
                }
            }
            self.note("The host has left. Regents rule for the others, and you play on alone.", BAD);
        }
    }
    /// Seconds the match has stood still for want of the next turn.
    pub fn held(&self) -> f32 {
        self.held.filter(|_| !self.paused).map_or(0.0, |t| self.now - t)
    }

    fn hear(&mut self, au: &mut Audio) {
        let me = self.me;
        for e in std::mem::take(&mut self.w.events) {
            match e {
                Event::Alarm { owner, at } if owner == me => {
                    self.pings.push((at, self.now));
                    self.note("Your people are under attack", BAD);
                }
                Event::Learned { tech, owner } if owner == me => self.note(format!("{} learned", tech.def().name), GOOD),
                Event::NewEra { era, owner } => {
                    let t = if owner == me { format!("You have entered the {}", era.name()) } else { format!("{} entered the {}", self.pname(owner), era.name()) };
                    self.note(t, OCHRE);
                }
                Event::Monument { owner } => {
                    let who = if owner == me { "You have".to_string() } else { format!("{} has", self.pname(owner)) };
                    self.note(format!("{who} raised a Great Temple. Eight minutes remain."), if owner == me { GOOD } else { BAD });
                    au.play(Sfx::Alarm);
                }
                Event::Woe { woe, owner, at } => self.woe(woe, owner, at),
                Event::Goal { goal, mark } => {
                    let t = self.tale().map_or("", |d| d.goals[goal as usize].text);
                    match mark {
                        story::Mark::Done => {
                            self.note(format!("Done: {t}"), GOOD);
                            au.play(Sfx::Learned);
                        }
                        story::Mark::Failed => {
                            self.note(format!("Failed: {t}"), BAD);
                            au.play(Sfx::Alarm);
                        }
                        story::Mark::Open if self.w.tick > TPS => {
                            self.note(format!("New goal: {t}"), OCHRE);
                            au.play(Sfx::Omen);
                        }
                        _ => {}
                    }
                }
                Event::Sold { owner, at, res, n } if owner == me => self.floats.push(Float { at, res, n, born: self.now }),
                Event::Robbed { owner, by, at, res, n } if owner == me || by == me => {
                    self.floats.push(Float { at, res, n: if by == me { n } else { -n }, born: self.now });
                    let what = format!("{n} {}", res.name().to_lowercase());
                    if by == me { self.note(format!("Merchants robbed: {what} taken"), GOOD) } else { self.note(format!("Your merchants were robbed of {what}"), BAD) }
                }
                Event::Letter { from, to, what } => self.hear_letter(from, to, what, au),
                Event::Regent { owner } if owner != me => self.note(format!("A regent now rules for {}", self.pname(owner)), OCHRE),
                Event::Explored { owner, .. } if owner == me => self.note("Exploring done: no new ground within reach", GOOD),
                Event::Defeated { owner } if owner != me => self.note(format!("{} is defeated", self.pname(owner)), OCHRE),
                Event::Fell { kind, owner, .. } if owner == me && kind != BuildingKind::Palisade => self.note(format!("{} lost", kind.def().name), BAD),
                _ => {}
            }
        }
        if self.outcome.is_none() {
            let end = if self.w.winner.is_some_and(|p| self.w.friends(p, me)) { Some(true) } else if self.w.winner.is_some() || self.w.players[me as usize].defeated { Some(false) } else { None };
            if let Some(won) = end {
                self.outcome = Some(won);
                self.clear();
                if let Some(r) = &mut self.reel {
                    r.close(&self.w, won);
                }
                au.play(if won { Sfx::Win } else { Sfx::Lose });
            }
        }
    }

    fn woe(&mut self, woe: Woe, owner: u8, at: V2) {
        let mine = owner == self.me;
        match woe {
            Woe::Omens => match self.w.fall.as_ref().and_then(|f| f.first) {
                Some(p) if p == self.me => self.note("You rule as a Great King. Omens gather: store grain, mend walls.", OCHRE),
                Some(p) => self.note(format!("{} rules as a Great King. Omens gather: store grain, mend walls.", self.pname(p)), OCHRE),
                None => self.note("Omens gather over every land. Store grain, mend walls.", OCHRE),
            },
            Woe::Drought => self.note("The rains fail. Fields yield less; the sea does not.", BAD),
            Woe::Famine => self.note("Famine. Your people now eat from the stores.", BAD),
            Woe::Raiders(wave) => {
                let civ = self.w.players[self.me as usize].civ;
                self.note(match (self.w.overland(self.me), wave) {
                    (true, 1) if civ == Civ::Assyria => "Raiders set out: Mushki and Kaska, down from the northern mountains",
                    (true, 1) => "Raiders set out: the Aramaeans, from the dry lands to the west",
                    (true, _) if civ == Civ::Assyria => "More raiders: the Aramaeans, driven on by drought",
                    (true, _) => "More raiders: the Aramaeans, and the Sutians with them",
                    (_, 1) => "Raiders set out: Shardana, Shekelesh, Eqwesh, Lukka and Teresh",
                    _ => "More raiders: Peleset, Tjekker, Shekelesh, Danuna and Weshesh",
                }, BAD)
            }
            Woe::TinCut => self.note("The roads are cut. Tin runs short, and merchants bring less home.", BAD),
            Woe::Quake => {
                if mine || self.w.visible(self.me, at) {
                    self.shake = 1.0;
                }
                if mine {
                    self.pings.push((at, self.now));
                    self.note("The earth shakes under your town", BAD);
                } else {
                    self.note(format!("An earthquake strikes {}", self.pname(owner)), DIM);
                }
            }
            Woe::Revolt if mine => {
                self.pings.push((at, self.now));
                self.note("Your own people rise against the Palace", BAD);
            }
            Woe::Hunger if mine && self.now - self.hungry > 40.0 => {
                self.hungry = self.now;
                self.note("There is not enough food. Your people weaken.", BAD);
            }
            _ => {}
        }
    }
    /// The last page is open, with what came of it all.
    pub fn ended(&self) -> bool {
        self.outcome.is_some() && !self.watching
    }
    /// The camera, unsteady for a moment after an earthquake.
    pub fn view(&self) -> Camera {
        let s = self.shake * self.shake * 0.16 * (self.cam.dist / 26.0).max(0.5);
        let t = self.now * 41.0;
        Camera { at: self.cam.at + vec3(t.sin() + (t * 1.7).sin() * 0.6, 0.0, (t * 1.3).cos() + (t * 2.1).sin() * 0.6) * s, ..self.cam }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn frame(&mut self, cx: &mut Cx, io: &Io, set: &Settings, r: &World3d, dt: f32, go: &mut Vec<Go>) {
        self.now = cx.time;
        self.write(cx);
        self.shake = (self.shake - dt * 0.5).max(0.0);
        let ended = self.ended();
        let modal = self.menu || ended;
        self.camera(cx, io, set, dt, modal);
        self.advance(dt, r, cx.au, cx.time);
        self.tidy();
        self.rain(cx);
        self.overlays(cx, r);
        self.labels(cx);
        cx.mute = modal;
        self.hud(cx, r, go);
        cx.mute = false;
        self.slate(cx);
        if self.outcome == Some(true) && !self.noted {
            self.noted = true;
            if let Some(s) = &self.w.story {
                go.push(Go::Won(s.tale, s.level));
            }
        }
        if self.outcome.is_some() && !self.kept && self.reel.is_some() {
            self.kept = true;
            go.push(Go::Shelve);
        }
        if ended && self.w.story.is_some() {
            self.epilogue(cx, go);
        } else if ended {
            self.ending(cx, go);
        } else if self.menu {
            self.pause_menu(cx, go);
        } else {
            self.input(cx, io, r, go);
        }
        self.over = cx.over;
        let live = self.outcome.is_none();
        if live && self.w.tick >= self.saved + AUTOSAVE {
            self.saved = self.w.tick;
            go.push(Go::Save(Slot::Auto));
        }
    }

    fn tidy(&mut self) {
        let (w, me, watching) = (&self.w, self.me, self.open());
        self.sel.retain(|i| w.units.get(*i).is_some_and(|u| u.owner == me || watching || w.visible(me, u.pos)));
        if self.bsel.is_some_and(|b| w.bldgs.get(b).is_none()) {
            self.bsel = None;
            self.page = Page::Root;
        }
        if self.nsel.is_some_and(|n| w.map.nodes[n as usize].amount <= 0) {
            self.nsel = None;
        }
        for g in &mut self.groups {
            // Passengers keep their place in a group while they are aboard.
            g.retain(|i| w.units.held(*i));
        }
        if self.placing() && self.settlers().is_empty() {
            self.mode = Mode::Normal;
        }
        let now = self.now;
        self.marks.retain(|m| now - m.born < 0.6);
        self.pings.retain(|p| now - p.1 < 12.0);
        self.looks.retain(|p| now - p.1 < 12.0);
        self.floats.retain(|f| now - f.born < 2.2);
        self.notes.retain(|n| now - n.born < 9.0);
        // Say why a queue has stopped, but not constantly.
        let p = &self.w.players[me as usize];
        let stuck = self.w.bldgs.iter().any(|b| b.owner == me && b.queue.front().is_some_and(|j| j.left == 0 || matches!(j.what, Work::Train(k) if p.pop + k.def().pop > p.pop_cap)));
        if stuck && now - self.stalled > 25.0 && p.pop_cap < POP_LIMIT {
            self.stalled = now;
            self.note("No room for more people. Build a House.", OCHRE);
        }
    }

    // ---- input ---------------------------------------------------------------------

    fn deny(&mut self, cx: &mut Cx, why: impl Into<String>) {
        cx.au.play(Sfx::Deny);
        self.note(why, BAD);
    }

    fn input(&mut self, cx: &mut Cx, io: &Io, r: &World3d, go: &mut Vec<Go>) {
        let live = self.outcome.is_none();
        if cx.key(KeyCode::Escape) {
            if self.mode != Mode::Normal {
                self.mode = Mode::Normal;
            } else if self.page != Page::Root {
                self.page = Page::Root;
            } else {
                self.menu = true;
                return;
            }
        }
        if cx.key(KeyCode::F10) {
            self.menu = true;
        }
        if cx.key(KeyCode::F1) {
            go.push(Go::To(Screen::Help));
        }
        if cx.key(KeyCode::F2) {
            let unit = self.sel.first().and_then(|i| self.w.units.get(*i)).map(|u| Entry::Unit(u.kind, crate::scene::civ_of(&self.w, u.owner).unwrap_or(Civ::Hatti)));
            go.push(match unit.or(self.building().map(|b| Entry::Building(b.kind))) {
                Some(e) => Go::LookUp(e),
                None => Go::To(Screen::Archive),
            });
        }
        if cx.key(KeyCode::F5) && live {
            go.push(Go::Save(Slot::Quick));
        }
        if cx.key(KeyCode::F9) {
            go.push(Go::LoadQuick);
        }
        if cx.key(KeyCode::KeyP) || cx.key(KeyCode::Pause) {
            match &mut self.net {
                Some(n) => n.pause(!self.paused),
                None => self.paused = !self.paused,
            }
        }
        let up = cx.key(KeyCode::Equal) || cx.key(KeyCode::NumpadAdd);
        let down = cx.key(KeyCode::Minus) || cx.key(KeyCode::NumpadSubtract);
        if up || down {
            let i = SPEEDS.iter().position(|s| *s == self.speed).unwrap_or(1);
            let to = self.pace(up).unwrap_or(SPEEDS[if up { (i + 1).min(4) } else { i.saturating_sub(1) }]);
            match &mut self.net {
                Some(Session::Guest(_)) => self.note("Only the host sets the speed", DIM),
                Some(Session::Host(h)) => h.pace(h.paused, to),
                None => self.speed = to,
            }
            if !matches!(self.net, Some(Session::Guest(_))) {
                self.note(format!("Game speed {to}x"), DIM);
            }
        }
        if cx.key(KeyCode::Space)
            && let Some(p) = self.pings.iter().copied().chain(self.looks.iter().map(|l| (l.0, l.1))).max_by(|a, b| a.1.total_cmp(&b.1))
        {
            self.look_at(p.0);
        }
        if cx.key(KeyCode::Period) && self.film.is_none() {
            self.next_idle(cx);
        }
        if cx.key(KeyCode::Comma) && self.film.is_none() {
            self.next_band(cx);
        }
        if cx.key(KeyCode::KeyB) && live && self.w.doors_open() {
            self.alarm(cx);
        }
        if cx.key(KeyCode::KeyH) {
            let halls: Vec<(Id, V2)> = self.w.bldgs.iter().filter(|b| b.owner == self.me && matches!(b.kind, BuildingKind::Palace | BuildingKind::Tent)).map(|b| (b.id, b.rect().center())).collect();
            if let Some((id, at)) = halls.iter().position(|h| Some(h.0) == self.bsel).map(|i| halls[(i + 1) % halls.len()]).or(halls.first().copied()) {
                self.clear();
                self.bsel = Some(id);
                self.look_at(at);
                cx.au.play(Sfx::Select);
            }
        }
        for (i, k) in DIGITS.into_iter().enumerate() {
            if !cx.key(k) {
                continue;
            }
            if cx.ctrl {
                self.groups[i] = self.mine();
                let n = self.groups[i].len();
                self.note(format!("Group {} set: {n}", i + 1), DIM);
            } else if !self.groups[i].is_empty() {
                let g = self.groups[i].clone();
                if cx.shift {
                    for u in g {
                        if !self.sel.contains(&u) {
                            self.sel.push(u);
                        }
                    }
                } else {
                    let twice = self.last_group.0 == i && cx.time - self.last_group.1 < 0.4;
                    self.last_group = (i, cx.time);
                    self.clear();
                    self.sel = g;
                    if twice && let Some(u) = self.sel.first().and_then(|u| self.w.units.get(*u)) {
                        let p = u.pos;
                        self.look_at(p);
                    }
                }
                cx.au.play(Sfx::Select);
            }
        }
        if live {
            for c in self.cells() {
                let k = KEYS[c.slot].0;
                if cx.key(k) || MAC && k == KeyCode::Delete && cx.key(KeyCode::Backspace) {
                    self.act(cx, c, go);
                    break;
                }
            }
        }

        let (hit, at) = self.pick(cx.m, r);
        self.hover = if cx.over { Hit::Ground } else { hit };
        self.ground = at;
        if self.mini_drag {
            return;
        }
        if cx.alt && cx.click && !cx.over {
            (self.grip, self.drag) = (Some(cx.m), Some(cx.m));
        }
        if let Some(from) = self.grip {
            if !io.held[0] {
                (self.grip, self.drag) = (None, None);
                // Let go where it was pressed: that pointed at a place, and pulled nothing.
                if self.net.is_some() && (cx.m[0] - from[0]).abs().max((cx.m[1] - from[1]).abs()) < 7.0 {
                    self.point(cx, at);
                }
            }
            return;
        }
        match self.mode {
            Mode::Normal => {
                if cx.click && !cx.over {
                    self.drag = Some(cx.m);
                } else if !io.held[0] && !cx.up && !io.held[2] {
                    self.drag = None;
                }
                if cx.up && let Some(d) = self.drag.take() {
                    let b = R::new(d[0].min(cx.m[0]), d[1].min(cx.m[1]), (d[0] - cx.m[0]).abs(), (d[1] - cx.m[1]).abs());
                    if b.w > 7.0 || b.h > 7.0 { self.select_box(cx, b) } else { self.select(cx, hit) }
                }
                if cx.rclick && !cx.over && live {
                    self.order(cx, hit, at);
                }
            }
            Mode::Attack => {
                if cx.click && !cx.over {
                    self.strike(cx, hit, at);
                    if !cx.shift {
                        self.mode = Mode::Normal;
                    }
                }
                if cx.rclick {
                    self.mode = Mode::Normal;
                }
            }
            Mode::Patrol => {
                if cx.click && !cx.over {
                    self.cmds.push(Cmd::Patrol { units: self.mine(), to: at });
                    self.mark(at, BAD);
                    cx.au.play(Sfx::OrderArms);
                    self.mode = Mode::Normal;
                }
                if cx.rclick {
                    self.mode = Mode::Normal;
                }
            }
            Mode::Unload => {
                if cx.click && !cx.over {
                    self.unload(cx, at);
                    if !cx.shift {
                        self.mode = Mode::Normal;
                    }
                }
                if cx.rclick {
                    self.mode = Mode::Normal;
                }
            }
            Mode::Place(kind) => {
                if cx.rclick {
                    self.mode = Mode::Normal;
                } else if cx.click && !cx.over {
                    let (x, y) = self.spot_for(kind);
                    match self.w.can_place(self.me, kind, x, y) {
                        Err(n) => self.deny(cx, no_text(n)),
                        Ok(()) if !self.w.afford(self.me, self.w.building_cost(self.me, kind)) => self.short(cx, self.w.building_cost(self.me, kind)),
                        Ok(()) => {
                            let units = self.settlers();
                            self.cmds.push(Cmd::Place { kind, x, y, units, queue: cx.shift });
                            cx.au.play(Sfx::Place);
                            if !cx.shift {
                                self.mode = Mode::Normal;
                                self.page = Page::Root;
                            }
                        }
                    }
                }
            }
            Mode::Wall(from) => {
                let here = (at.tx(), at.ty());
                if cx.rclick {
                    self.mode = if from.is_some() { Mode::Wall(None) } else { Mode::Normal };
                } else if cx.click && !cx.over {
                    self.mode = Mode::Wall(Some(here));
                } else if cx.up && let Some(f) = from {
                    self.cmds.push(Cmd::Wall { from: f, to: here, units: self.settlers() });
                    cx.au.play(Sfx::Place);
                    self.mode = if cx.shift { Mode::Wall(None) } else { Mode::Normal };
                    self.page = if cx.shift { Page::War } else { Page::Root };
                }
            }
        }
    }

    fn spot_for(&self, k: BuildingKind) -> (i32, i32) {
        let s = k.def().size;
        let half = ONE * (s - 1) / 2;
        ((self.ground.x - half).div_euclid(ONE), (self.ground.y - half).div_euclid(ONE))
    }
    fn next_idle(&mut self, cx: &mut Cx) {
        let idle: Vec<(Id, V2)> = self.w.units.iter().filter(|u| u.owner == self.me && matches!(u.kind, UnitKind::Settler | UnitKind::FishingBoat) && u.idle()).map(|u| (u.id, u.pos)).collect();
        if idle.is_empty() {
            self.note("Every settler is busy", DIM);
            return;
        }
        self.idle_i = (self.idle_i + 1) % idle.len();
        let (id, at) = idle[self.idle_i];
        self.clear();
        self.sel = vec![id];
        self.look_at(at);
        cx.au.play(Sfx::Select);
    }
    /// Soldiers, or ships of war, that stand about with nothing to do, one band after another.
    fn next_band(&mut self, cx: &mut Cx) {
        let mut idle: Vec<(Id, V2, bool)> = self.w.units.iter()
            .filter(|u| u.owner == self.me && u.kind.military() && u.kind != UnitKind::King && u.idle())
            .map(|u| (u.id, u.pos, u.kind.sea())).collect();
        let mut bands: Vec<Vec<(Id, V2, bool)>> = Vec::new();
        while let Some(first) = idle.first().copied() {
            let (band, rest) = idle.into_iter().partition(|u| u.2 == first.2 && u.1.dist(first.1) < 9 * ONE);
            bands.push(band);
            idle = rest;
        }
        if bands.is_empty() {
            self.note("No soldier stands idle", DIM);
            return;
        }
        let now = bands.iter().position(|b| b.iter().any(|u| self.sel.contains(&u.0)));
        let band = &bands[now.map_or(0, |i| (i + 1) % bands.len())];
        let at = band[0].1;
        let sel = band.iter().map(|u| u.0).collect();
        self.clear();
        self.sel = sel;
        self.look_at(at);
        cx.au.play(Sfx::Select);
    }
    pub fn idle_button(&mut self, cx: &mut Cx) {
        self.next_idle(cx);
    }

    fn select_box(&mut self, cx: &mut Cx, b: R) {
        let mut found: Vec<(Id, bool)> = self.w.units.iter().filter(|u| u.owner == self.me)
            .filter(|u| self.project(self.pos(u) + vec3(0.0, 0.35, 0.0)).is_some_and(|p| b.has([p.x, p.y])))
            .map(|u| (u.id, u.kind.military())).collect();
        if found.is_empty() {
            return;
        }
        // A king is not swept off to battle by accident.
        if !cx.ctrl && found.len() > 1 {
            found.retain(|f| self.w.units.get(f.0).unwrap().kind != UnitKind::King);
        }
        // A sweep over a mixed crowd means the soldiers, unless a lone guard stands among
        // many settlers. Hold Ctrl for everyone.
        let arms = found.iter().filter(|f| f.1).count();
        if !cx.ctrl {
            let want = arms * 4 >= found.len();
            found.retain(|f| f.1 == want);
        }
        let old = if cx.shift { self.mine() } else { vec![] };
        self.clear();
        self.sel = old;
        for (id, _) in found {
            if !self.sel.contains(&id) {
                self.sel.push(id);
            }
        }
        self.greet(cx);
    }
    fn greet(&mut self, cx: &mut Cx) {
        let arms = self.sel.iter().filter_map(|i| self.w.units.get(*i)).any(|u| u.kind.military());
        cx.au.play(if arms { Sfx::SelectArms } else { Sfx::Select });
    }
    fn select(&mut self, cx: &mut Cx, hit: Hit) {
        match hit {
            Hit::Unit(id) => {
                let u = self.w.units.get(id).unwrap();
                let (kind, owner) = (u.kind, u.owner);
                let twice = cx.time - self.last_click.0 < 0.35 && self.last_click.1 == Some(kind);
                self.last_click = (cx.time, Some(kind));
                if owner != self.me {
                    self.clear();
                    self.sel = vec![id];
                } else if twice || cx.ctrl {
                    let all = R::new(0.0, 0.0, self.screen[0], self.screen[1]);
                    let same: Vec<Id> = self.w.units.iter().filter(|u| u.owner == self.me && u.kind == kind)
                        .filter(|u| self.project(self.pos(u)).is_some_and(|p| all.has([p.x, p.y]))).map(|u| u.id).collect();
                    self.clear();
                    self.sel = same;
                } else if cx.shift {
                    let old = self.mine();
                    self.clear();
                    self.sel = old;
                    match self.sel.iter().position(|x| *x == id) {
                        Some(i) => drop(self.sel.remove(i)),
                        None => self.sel.push(id),
                    }
                } else {
                    self.clear();
                    self.sel = vec![id];
                }
                self.greet(cx);
            }
            Hit::Building(b) => {
                self.clear();
                self.bsel = Some(b);
                cx.au.play(Sfx::Select);
            }
            Hit::Node(n) => {
                self.clear();
                self.nsel = Some(n);
                cx.au.play(Sfx::Click);
            }
            Hit::Ground | Hit::Road(_) => {
                if !cx.shift {
                    self.clear();
                }
            }
        }
    }
    fn mark(&mut self, at: V2, color: Rgba) {
        self.marks.push(Mark { at, color, born: self.now });
    }
    /// Right click: do the sensible thing with whatever was clicked.
    pub fn order(&mut self, cx: &mut Cx, hit: Hit, at: V2) {
        let units = self.mine();
        let queue = cx.shift;
        if units.is_empty() {
            if let Some(b) = self.building().filter(|b| b.owner == self.me && b.done && (b.kind.trains().next().is_some())) {
                let building = b.id;
                // A click on the building itself calls new units back to its door.
                if hit == Hit::Building(building) {
                    self.cmds.push(Cmd::Unrally { building });
                } else {
                    self.cmds.push(Cmd::Rally { building, to: at });
                }
                self.mark(at, OCHRE);
                cx.au.play(Sfx::Order);
            }
            return;
        }
        let arms = units.iter().filter_map(|i| self.w.units.get(*i)).any(|u| u.kind.military());
        match hit {
            // Walkers sent to one of their own ships climb aboard.
            Hit::Unit(ship) if self.w.units.get(ship).is_some_and(|s| s.owner == self.me && s.kind.def().hold > 0) => {
                let feet: Vec<Id> = units.iter().copied().filter(|i| !self.w.units.get(*i).unwrap().kind.sea()).collect();
                if !feet.is_empty() {
                    let to = self.w.units.get(ship).unwrap().pos;
                    self.cmds.push(Cmd::Board { units: feet, ship, queue });
                    self.mark(to, GOOD);
                    cx.au.play(if arms { Sfx::OrderArms } else { Sfx::Order });
                    return;
                }
            }
            Hit::Road(road) if !self.merchants(Some(road)).is_empty() => {
                let gone = self.merchants(Some(road));
                let rest: Vec<Id> = units.into_iter().filter(|i| !gone.contains(i)).collect();
                self.cmds.push(Cmd::Venture { units: gone, road, queue });
                if !rest.is_empty() {
                    self.cmds.push(Cmd::Move { units: rest, to: at, attack: false, queue });
                }
                self.mark(at, GOOD);
                cx.au.play(Sfx::Order);
                return;
            }
            // Physicians see to a wounded friend; whoever is with them comes along.
            Hit::Unit(who) if self.w.units.get(who).is_some_and(|u| self.w.can_tend(self.me, u)) && self.healers().iter().any(|i| *i != who) => {
                let healers = self.healers();
                let rest: Vec<Id> = units.into_iter().filter(|i| !healers.contains(i)).collect();
                let to = self.w.units.get(who).unwrap().pos;
                self.cmds.push(Cmd::Tend { units: healers, who, queue });
                if !rest.is_empty() {
                    self.cmds.push(Cmd::Move { units: rest, to: at, attack: false, queue });
                }
                self.mark(to, GOOD);
                cx.au.play(Sfx::Order);
                return;
            }
            // Soldiers sent to a Palace or a Watchtower man its walls.
            Hit::Building(b) if self.w.can_shelter(self.me, b) => {
                let b = self.w.bldgs.get(b).unwrap();
                let (to, building, whole) = (b.rect().center(), b.id, b.hp >= b.max_hp);
                // Settlers come for shelter only when there is nothing to mend or to hand in.
                let (work, hide): (Vec<Id>, Vec<Id>) = units.into_iter().partition(|i| self.w.units.get(*i).is_some_and(|u| u.kind == UnitKind::Settler && (u.carry > 0 && b.kind.def().drop & (1 << u.carry_res as u8) != 0 || !whole)));
                if !work.is_empty() {
                    self.cmds.push(Cmd::Work { units: work, building, queue });
                }
                if !hide.is_empty() {
                    self.cmds.push(Cmd::Shelter { units: hide, building, queue });
                }
                self.mark(to, GOOD);
                cx.au.play(if arms { Sfx::OrderArms } else { Sfx::Order });
                return;
            }
            // A laden ship sent onto dry land puts its people ashore there.
            Hit::Ground if !self.w.map.wet(at.tx(), at.ty()) && !self.laden().is_empty() => {
                let laden = self.laden();
                let rest: Vec<Id> = units.into_iter().filter(|i| !laden.contains(i)).collect();
                self.unload(cx, at);
                if !rest.is_empty() {
                    self.cmds.push(Cmd::Move { units: rest, to: at, attack: false, queue });
                }
                return;
            }
            _ => {}
        }
        let (cmd, to, color) = match hit {
            Hit::Unit(id) => {
                let u = self.w.units.get(id).unwrap();
                if self.w.friends(u.owner, self.me) { (Cmd::Move { units, to: at, attack: false, queue }, at, GOOD) } else { (Cmd::Attack { units, target: Target::Unit(id), queue }, u.pos, BAD) }
            }
            Hit::Building(id) => {
                let b = self.w.bldgs.get(id).unwrap();
                let c = b.rect().center();
                if b.owner == self.me { (Cmd::Work { units, building: id, queue }, c, GOOD) } else if self.w.friends(b.owner, self.me) { (Cmd::Move { units, to: at, attack: false, queue }, at, GOOD) } else { (Cmd::Attack { units, target: Target::Building(id), queue }, c, BAD) }
            }
            Hit::Node(n) => (Cmd::Gather { units, node: n, queue }, self.w.map.nodes[n as usize].pos(), GOOD),
            Hit::Ground | Hit::Road(_) => (Cmd::Move { units, to: at, attack: false, queue }, at, GOOD),
        };
        self.cmds.push(cmd);
        self.mark(to, color);
        cx.au.play(if arms { Sfx::OrderArms } else { Sfx::Order });
    }
    /// Are settlers hiding, or running to?
    pub fn alarmed(&self) -> bool {
        let folk = |u: &Unit| u.owner == self.me && !u.kind.military();
        self.w.within.iter().any(|w| folk(&w.1)) || self.w.units.iter().any(|u| folk(u) && matches!(u.order, Order::Shelter { .. }))
    }
    fn alarm(&mut self, cx: &mut Cx) {
        if self.alarmed() {
            self.cmds.push(Cmd::AllClear { building: None });
            self.note("All clear: back to work", GOOD);
            cx.au.play(Sfx::Order);
        } else if self.w.bldgs.iter().any(|b| self.w.can_shelter(self.me, b.id)) {
            self.cmds.push(Cmd::Alarm);
            self.note("The alarm sounds: settlers run for cover", BAD);
            cx.au.play(Sfx::Alarm);
        } else {
            self.deny(cx, "There is no Palace or Watchtower to run to");
        }
    }
    /// A road and the way it leads, for there can be two of a kind.
    pub fn road_name(&self, i: u8) -> String {
        let Some(r) = self.w.roads.get(i as usize) else { return String::new() };
        let n = self.w.map.n;
        let (x, y) = r.land.or(r.sea).unwrap_or((n / 2, n / 2));
        let gap = [y, n - 1 - x, n - 1 - y, x];
        let side = (0..4).min_by_key(|i| gap[*i]).unwrap();
        format!("{}, {}", r.name(), ["north", "east", "south", "west"][side])
    }
    /// Selected physicians.
    fn healers(&self) -> Vec<Id> {
        self.mine().into_iter().filter(|i| self.w.units.get(*i).unwrap().kind.heals()).collect()
    }
    /// Selected merchants free to go, all of them or those who could take a certain road.
    fn merchants(&self, road: Option<u8>) -> Vec<Id> {
        let end = |sea: bool| road.is_none_or(|r| self.w.roads.get(r as usize).is_some_and(|r| r.end(sea).is_some()));
        self.mine().into_iter().filter(|i| self.w.units.get(*i).is_some_and(|u| u.kind.trades() && u.cargo.is_empty() && end(u.kind.sea()))).collect()
    }
    /// Selected ships with someone aboard.
    fn laden(&self) -> Vec<Id> {
        self.mine().into_iter().filter(|i| !self.w.units.get(*i).unwrap().cargo.is_empty()).collect()
    }
    fn unload(&mut self, cx: &mut Cx, at: V2) {
        let units = self.laden();
        let Some((_, to)) = units.first().and_then(|s| self.w.landing_for(*s, at)) else {
            self.deny(cx, "No shore there that this ship can reach");
            return;
        };
        self.cmds.push(Cmd::Land { units, to: at, queue: cx.shift });
        self.mark(to, GOOD);
        cx.au.play(Sfx::Order);
    }
    fn strike(&mut self, cx: &mut Cx, hit: Hit, at: V2) {
        let units = self.mine();
        let foe = match hit {
            Hit::Unit(i) => self.w.units.get(i).filter(|u| !self.w.friends(u.owner, self.me)).map(|u| Target::Unit(u.id)),
            Hit::Building(i) => self.w.bldgs.get(i).filter(|b| !self.w.friends(b.owner, self.me)).map(|b| Target::Building(b.id)),
            _ => None,
        };
        self.cmds.push(match foe {
            Some(target) => Cmd::Attack { units, target, queue: cx.shift },
            None => Cmd::March { units, to: at, queue: cx.shift },
        });
        self.mark(at, BAD);
        cx.au.play(Sfx::OrderArms);
    }
    /// Send whoever is chosen to a place, without a pointer.
    #[cfg(test)]
    pub fn send_there(&mut self, at: V2) {
        self.cmds.push(Cmd::Move { units: self.mine(), to: at, attack: false, queue: false });
    }
    /// Minimap right click.
    pub fn send_to(&mut self, cx: &mut Cx, at: V2) {
        self.order(cx, Hit::Ground, at);
    }

    // ---- command grid --------------------------------------------------------------

    pub fn cells(&self) -> Vec<Cell> {
        let mut v = Vec::new();
        let late = self.w.players[self.me as usize].era >= Era::Late;
        let cell = |slot, icon, name: &str, desc: &str, act| Cell { slot, icon, name: name.into(), desc: desc.into(), cost: None, block: None, act, badge: String::new(), on: false };
        let mine = self.mine();
        if !mine.is_empty() {
            let settlers = !self.settlers().is_empty();
            let arms = mine.iter().filter_map(|i| self.w.units.get(*i)).any(|u| u.kind.military());
            let list: &[BuildingKind] = match self.page {
                Page::Village if settlers => {
                    use BuildingKind::*;
                    &[Dwelling, Granary, Storehouse, Field, Palace, Smithy, Exchange, Monument, Harbour]
                }
                Page::War if settlers => {
                    use BuildingKind::*;
                    &[MusterYard, BowLodge, Stables, SiegeYard, Watchtower, Palisade, Gate]
                }
                _ => {
                    if settlers {
                        v.push(cell(0, M::Building(BuildingKind::Dwelling, late), "Village buildings", "Homes, stores, fields and crafts.", Act::Page(Page::Village)));
                        v.push(cell(1, M::Building(BuildingKind::Watchtower, late), "War buildings", "Training grounds and defences.", Act::Page(Page::War)));
                    }
                    if arms {
                        let mut c = cell(5, M::Prop(Prop::Swords), "Attack-move", "Advance as one body and fight anything met on the way. Then click a place or a target.", Act::Attack);
                        c.on = self.mode == Mode::Attack;
                        v.push(c);
                        let all = |f: fn(&Order) -> bool| mine.iter().filter_map(|i| self.w.units.get(*i)).filter(|u| u.kind.military()).all(|u| f(&u.order));
                        let mut c = cell(10, M::Prop(Prop::Patrol), "Patrol", "Walk to and fro between here and there, and fight whoever turns up. Then click the far end.", Act::Patrol);
                        c.on = self.mode == Mode::Patrol || all(|o| matches!(o, Order::Patrol { .. }));
                        v.push(c);
                        let mut c = cell(11, M::Prop(Prop::Hold), "Hold ground", "Stand here and strike only what comes within reach, without giving chase.", Act::Hold);
                        c.on = all(|o| *o == Order::Hold);
                        v.push(c);
                    }
                    if self.explorers().next().is_some() {
                        let mut c = cell(7, M::Prop(Prop::Explore), "Explore", "Uncover the map without further orders, keeping clear of danger. Any other order ends it.", Act::Explore);
                        c.on = self.explorers().all(|u| u.order == Order::Explore);
                        v.push(c);
                    }
                    if mine.iter().filter_map(|i| self.w.units.get(*i)).any(|u| u.kind.def().hold > 0) {
                        let mut c = cell(8, M::Prop(Prop::Unload), "Unload", "Put everyone aboard ashore. Then click where they should go.", Act::Unload);
                        c.on = self.mode == Mode::Unload;
                        c.block = self.laden().is_empty().then(|| "Nobody is aboard. Right-click the ship with people selected.".into());
                        v.push(c);
                    }
                    if !settlers && let Some(u) = self.merchants(None).first().and_then(|i| self.w.units.get(*i)) {
                        let c = self.w.region_of(u);
                        let market = self.w.market(self.me, u.kind.sea(), u.pos, c).map(|m| m.1.center());
                        for (i, road) in self.w.roads.iter().enumerate().filter(|(_, r)| r.end(u.kind.sea()).is_some()) {
                            let who = self.merchants(Some(i as u8));
                            let worth = match market {
                                Some(at) => {
                                    let ban = self.w.shut_out(self.me).map_or(String::new(), |e| format!(" The {} keep some of it back for another {}.", self.pname(e.from), clock(e.until.saturating_sub(self.w.tick))));
                                    format!("About {} {} a journey.{ban}", self.w.fetch(self.me, u.kind, road, at), road.gives.name().to_lowercase())
                                }
                                None => format!("There is no {} to bring them to.", if u.kind.sea() { "Harbour" } else { "Merchants' Quarter" }),
                            };
                            let mut c = cell(i, res_icon(road.gives), &self.road_name(i as u8), &format!("{} {worth}", road.desc()), Act::Venture(i as u8));
                            c.block = market.is_none().then(|| worth.clone());
                            c.on = who.iter().all(|w| self.w.units.get(*w).is_some_and(|u| u.order == Order::Venture { road: i as u8 }));
                            v.push(c);
                        }
                    }
                    v.push(cell(6, M::Prop(Prop::Stop), "Stop", "Drop every order.", Act::Stop));
                    if !mine.iter().filter_map(|i| self.w.units.get(*i)).any(|u| u.kind == UnitKind::King) {
                        v.push(cell(14, M::Prop(Prop::Bin), "Dismiss", "Send one selected unit away for good.", Act::Delete));
                    }
                    &[]
                }
            };
            for (i, k) in list.iter().enumerate() {
                // A story ends in its own way, not with a temple.
                if *k == BuildingKind::Monument && self.w.story.is_some() {
                    continue;
                }
                let d = k.def();
                let mut c = cell(i, M::Building(*k, late), d.name, d.desc, Act::Place(*k));
                c.cost = Some(self.w.building_cost(self.me, *k));
                if self.w.players[self.me as usize].era < d.era {
                    c.block = Some(no_text(No::Era(d.era)));
                }
                c.on = self.mode == Mode::Place(*k) || (*k == BuildingKind::Palisade && matches!(self.mode, Mode::Wall(_)));
                v.push(c);
            }
            if !list.is_empty() {
                v.push(cell(13, M::Prop(Prop::Flag), "Back", "Return to the first page.", Act::Page(Page::Root)));
            }
            return v;
        }
        let Some(b) = self.building().filter(|b| b.owner == self.me) else { return v };
        if b.done {
            let me = self.me;
            for (i, k) in b.kind.trains().filter(|k| k.open_to(self.w.players[me as usize].civ)).enumerate() {
                let d = k.def();
                // The Merchants' Quarter needs its first rows for barter.
                let i = if b.kind == BuildingKind::Exchange { 10 + i } else { i };
                let mut c = cell(i, self.pic(k), d.name, k.desc(self.w.players[me as usize].civ), Act::Train(k));
                c.cost = Some(self.w.unit_cost(me, k));
                c.block = self.w.can_train(me, k).err().map(no_text);
                let n = b.queue.iter().filter(|j| j.what == Work::Train(k)).count();
                if n > 0 {
                    c.badge = n.to_string();
                }
                v.push(c);
            }
            for (i, t) in b.kind.techs().filter(|t| !self.w.players[me as usize].has(*t)).enumerate() {
                let d = t.def();
                let mut c = cell(5 + i, M::Prop(Prop::Tech(t)), d.name, d.desc, Act::Learn(t));
                c.cost = Some(self.w.tech_cost(me, t));
                c.block = self.w.can_research(me, t).err().map(no_text);
                v.push(c);
            }
            if b.rally.is_some() {
                v.push(cell(11, M::Prop(Prop::Flag), "Clear rally point", "New units stay by this building again. A right click on the building does the same.", Act::Unrally));
            }
            if self.w.can_shelter(me, b.id) {
                let mut c = if self.alarmed() {
                    cell(12, M::Prop(Prop::Horn), "All clear", "Everyone out of every building and back to work. The key B does the same from anywhere.", Act::Alarm)
                } else {
                    cell(12, M::Prop(Prop::Horn), "Sound the alarm", "Settlers and caravans close by run for the nearest Palace or Watchtower with room. The key B does the same from anywhere.", Act::Alarm)
                };
                c.on = self.alarmed();
                v.push(c);
                let n = self.w.inside(b.id).count();
                if n > 0 {
                    let mut c = cell(13, M::Prop(Prop::Doors), "Let them out", "Everyone out of this building.", Act::Doors);
                    c.badge = n.to_string();
                    v.push(c);
                }
            }
            if b.kind == BuildingKind::Palace
                && let Some(e) = self.w.players[me as usize].era.next()
            {
                let need = format!("{} of {} different buildings from this era raised.", self.w.era_buildings(me).min(self.w.era_needs(me)), self.w.era_needs(me));
                let mut c = cell(10, M::Prop(Prop::Era(e as u8)), &format!("Enter the {}", e.name()), &format!("Opens new buildings, soldiers and crafts. {need}"), Act::Advance);
                c.cost = Some(e.advance().0);
                c.block = self.w.can_advance(me).err().map(no_text);
                v.push(c);
            }
            if b.kind == BuildingKind::Exchange {
                for r in Res::ALL {
                    let mut c = cell(r as usize, res_icon(r), &format!("Sell {}", r.name()), "Choose what to give, then what to take below.", Act::Sell(r));
                    c.on = self.sell == r;
                    v.push(c);
                    if r != self.sell {
                        let n = self.w.trade_rate(me, self.sell, r);
                        let mut c = cell(5 + r as usize, res_icon(r), &format!("Take {}", r.name()), &format!("100 {} brings {n} {}. Each trade worsens the next.", self.sell.name(), r.name()), Act::Buy(r));
                        c.badge = format!("+{n}");
                        let mut cost = [0; 4];
                        cost[self.sell as usize] = 100;
                        c.cost = Some(cost);
                        v.push(c);
                    }
                }
            }
        }
        if b.kind == BuildingKind::Tent {
            return v;
        }
        v.push(cell(14, M::Prop(Prop::Bin), if b.done { "Demolish" } else { "Cancel building" }, if b.done { "Pull this building down." } else { "Stop work and recover most of the cost." }, Act::Delete));
        v
    }
    fn explorers(&self) -> impl Iterator<Item = &Unit> {
        self.sel.iter().filter_map(|i| self.w.units.get(*i)).filter(|u| u.owner == self.me && u.kind.explores())
    }
    fn short(&mut self, cx: &mut Cx, c: Cost) {
        let have = self.stock();
        let r = Res::ALL.into_iter().find(|r| have[*r as usize] < c[*r as usize]).unwrap_or(Res::Food);
        self.deny(cx, format!("Not enough {}", r.name()));
    }
    pub fn act(&mut self, cx: &mut Cx, c: Cell, _go: &mut Vec<Go>) {
        if let Some(b) = c.block {
            self.deny(cx, b);
            return;
        }
        if let Some(cost) = c.cost
            && !self.w.afford(self.me, cost)
        {
            self.short(cx, cost);
            return;
        }
        cx.au.play(Sfx::Click);
        let building = self.bsel.unwrap_or(Id(u32::MAX));
        match c.act {
            Act::Page(p) => {
                self.page = p;
                self.mode = Mode::Normal;
            }
            Act::Place(BuildingKind::Palisade) => self.mode = Mode::Wall(None),
            Act::Place(k) => self.mode = Mode::Place(k),
            Act::Attack => self.mode = Mode::Attack,
            Act::Patrol => self.mode = Mode::Patrol,
            Act::Hold => self.cmds.push(Cmd::Hold { units: self.mine() }),
            Act::Alarm => self.alarm(cx),
            Act::Doors => self.cmds.push(Cmd::AllClear { building: Some(building) }),
            Act::Explore => {
                let units = self.explorers().map(|u| u.id).collect();
                self.cmds.push(Cmd::Explore { units });
            }
            Act::Unload => self.mode = Mode::Unload,
            Act::Venture(road) => self.cmds.push(Cmd::Venture { units: self.merchants(Some(road)), road, queue: cx.shift }),
            Act::Stop => self.cmds.push(Cmd::Stop { units: self.mine() }),
            Act::Train(kind) => {
                for _ in 0..if cx.shift { 5 } else { 1 } {
                    self.cmds.push(Cmd::Train { building, kind });
                }
            }
            Act::Unrally => self.cmds.push(Cmd::Unrally { building }),
            Act::Learn(tech) => self.cmds.push(Cmd::Research { building, tech }),
            Act::Advance => self.cmds.push(Cmd::Advance { building }),
            Act::Sell(r) => self.sell = r,
            Act::Buy(buy) => self.cmds.push(Cmd::Trade { sell: self.sell, buy }),
            Act::Delete => match self.mine().first() {
                Some(u) => self.cmds.push(Cmd::DeleteUnit { unit: *u }),
                None => self.cmds.push(Cmd::DeleteBuilding { building }),
            },
        }
    }

    // ---- presentation --------------------------------------------------------------

    /// Hand the frame's instances, decals, fog and minimap to the renderer.
    #[allow(clippy::too_many_arguments)]
    pub fn present(&mut self, g: &Gpu, r: &mut World3d, ui: &mut Ui, now: f32, dt: f32, fresh: bool, live: bool) {
        let me = self.me;
        if self.watching && self.film.is_none() && !self.w.cfg.reveal {
            // The match is over for this player: show everything.
            self.w.cfg.reveal = true;
            self.w.players[me as usize].sight.fill(2);
        }
        self.scene.refresh_fixed(g, r, &self.w, me, fresh);
        self.scene.decals.clear();
        self.scene.build(r, &self.w, me, self.acc, dt, now);
        self.scene.fog(g, r, &self.w, me, if fresh { 9.0 } else { dt });
        if live {
            self.adorn(r);
            if let Some(px) = self.scene.minimap(&self.w, me, now) {
                ui.set_minimap(g, self.w.map.n as u32, &px);
            }
        }
        self.scene.flush(g, r);
    }

    fn ring(&mut self, x: f32, z: f32, s: f32, c: Rgba) {
        self.scene.decals.push(Decal { pos: [x, z], size: [s, s], color: c, kind: 0, a: 0.0, b: 0.0, c: 0.0 });
    }
    fn square(&mut self, q: Rect, c: Rgba, fill: f32) {
        let (x, z) = q.center().to_f32();
        let s = (q.x1 - q.x0) as f32 / 2.0 + if fill > 0.0 { 0.0 } else { 0.34 };
        // Around a harbour the outline lies on the quay, not under it.
        let lift = if q.tiles().any(|(x, y)| self.w.map.wet(x, y)) { 0.31 } else { 0.0 };
        self.scene.decals.push(Decal { pos: [x, z], size: [s, s], color: c, kind: 1, a: if fill > 0.0 { 0.05 } else { 0.1 }, b: fill, c: lift });
    }
    fn hue(&self, owner: u8) -> Rgba {
        if owner == self.me { [0.95, 0.90, 0.70, 0.95] } else if owner == GAIA { [0.9, 0.7, 0.25, 0.9] } else if self.w.friends(owner, self.me) { [0.45, 0.80, 0.55, 0.95] } else { [0.95, 0.22, 0.10, 0.95] }
    }
    fn adorn(&mut self, r: &World3d) {
        // Stones around the places that matter in a story.
        let places: Vec<(V2, i32)> = self.w.story.iter().flat_map(|s| s.places.iter().map(|p| (p.at, p.r))).collect();
        for (at, r) in places {
            let (x, z) = at.to_f32();
            let n = (r * 5).clamp(12, 90);
            for i in 0..n {
                let a = i as f32 / n as f32 * std::f32::consts::TAU + self.now * 0.02;
                let (x, z) = (x + a.cos() * r as f32, z + a.sin() * r as f32);
                // Nothing glows on land nobody has seen. The minimap shows the way there.
                if !self.w.explored(self.me, x.floor() as i32, z.floor() as i32) {
                    continue;
                }
                let glow = 0.45 + 0.25 * (self.now * 1.6 - i as f32 * 0.25).sin();
                self.scene.decals.push(Decal { pos: [x, z], size: [0.22, 0.22], color: [0.95, 0.75, 0.30, glow], kind: 3, a: 0.0, b: 0.0, c: 0.0 });
            }
        }
        let hover = match self.hover {
            Hit::Unit(i) if !self.sel.contains(&i) => Some(i),
            _ => None,
        };
        let rings: Vec<(Vec3, f32, Rgba)> = self.sel.iter().map(|i| (*i, 1.0)).chain(hover.map(|h| (h, 0.45)))
            .filter_map(|(i, a)| self.w.units.get(i).map(|u| (self.pos(u), u.kind.def().radius as f32 / ONE as f32 * 1.45, fade(self.hue(u.owner), a)))).collect();
        for (p, s, c) in rings {
            self.ring(p.x, p.z, s, c);
        }
        if let Some((q, owner, rally)) = self.building().map(|b| (b.rect(), b.owner, b.rally)) {
            self.square(q, self.hue(owner), 0.0);
            if owner == self.me && let Some((to, _)) = rally {
                let (x, z) = to.to_f32();
                self.scene.moving.push(Inst { pos: [x, ground(&self.w.map, x, z), z], mesh: r.mesh(M::Prop(Prop::Flag)), flags: self.me as u32, scale: 0.9, ..Default::default() });
                self.ring(x, z, 0.4, [0.95, 0.75, 0.3, 0.9]);
            }
        }
        if let Hit::Building(b) = self.hover
            && self.bsel != Some(b)
            && let Some((q, o)) = self.w.bldgs.get(b).map(|b| (b.rect(), b.owner))
        {
            self.square(q, fade(self.hue(o), 0.4), 0.0);
        }
        if let Hit::Road(i) = self.hover && let Some(r) = self.w.roads.get(i as usize).cloned() {
            for e in [r.end(false), r.end(true)].into_iter().flatten() {
                let (x, z) = e.to_f32();
                self.ring(x, z, 1.2, [0.95, 0.75, 0.3, 0.8]);
            }
        }
        let node = match self.hover {
            Hit::Node(n) if !self.placing() => Some((n, 0.45)),
            _ => None,
        };
        for (n, a) in self.nsel.map(|n| (n, 1.0)).into_iter().chain(node) {
            let (x, z) = self.w.map.nodes[n as usize].pos().to_f32();
            self.ring(x, z, 0.62, fade(self.hue(GAIA), a));
        }
        let marks: Vec<Decal> = self.marks.iter().map(|m| {
            let (x, z) = m.at.to_f32();
            Decal { pos: [x, z], size: [0.75; 2], color: m.color, kind: 2, a: (self.now - m.born) / 0.6, b: 0.0, c: 0.0 }
        }).collect();
        self.scene.decals.extend(marks);
        let looks: Vec<Decal> = self.looks.iter().filter(|l| self.now - l.1 < 8.0).map(|l| {
            let (x, z) = l.0.to_f32();
            Decal { pos: [x, z], size: [1.6; 2], color: super::hud::livery(&self.w, l.2), kind: 2, a: ((self.now - l.1) * 0.9).fract(), b: 0.0, c: 0.0 }
        }).collect();
        self.scene.decals.extend(looks);
        // Buildings about to be placed.
        let plan: Vec<(BuildingKind, i32, i32)> = match self.mode {
            Mode::Place(k) => {
                let (x, y) = self.spot_for(k);
                vec![(k, x, y)]
            }
            Mode::Wall(from) => {
                let here = (self.ground.tx(), self.ground.ty());
                wall_tiles(from.unwrap_or(here), here).into_iter().map(|(x, y)| (BuildingKind::Palisade, x, y)).collect()
            }
            _ => vec![],
        };
        let mut left = self.stock();
        for (k, x, y) in plan {
            let mut ok = self.w.can_place(self.me, k, x, y).is_ok();
            for (l, c) in left.iter_mut().zip(self.w.building_cost(self.me, k)) {
                *l -= c;
                ok &= *l >= 0;
            }
            let s = k.def().size;
            let c = Rect::sized(x, y, s).center().to_f32();
            self.scene.moving.push(Inst { fade: if ok { 0.72 } else { 0.38 }, ..building_inst(r, &self.w, k, self.me, c.0, c.1, 1.0) });
            self.square(Rect::sized(x, y, s), if ok { [0.35, 0.85, 0.35, 0.9] } else { [0.95, 0.20, 0.10, 0.9] }, 1.0);
        }
    }
    pub fn drag_box(&self, m: [f32; 2], held: bool) -> Option<R> {
        let d = self.drag.filter(|_| held && self.mode == Mode::Normal)?;
        let b = R::new(d[0].min(m[0]), d[1].min(m[1]), (d[0] - m[0]).abs(), (d[1] - m[1]).abs());
        (b.w > 7.0 || b.h > 7.0).then_some(b)
    }
    pub fn task(u: &Unit) -> String {
        match u.order {
            Order::Idle => "Idle".into(),
            Order::Move { .. } => "Moving".into(),
            Order::AttackMove { .. } => "Advancing".into(),
            Order::March { .. } => "On the march".into(),
            Order::Patrol { .. } => "On patrol".into(),
            Order::Hold => "Holding ground".into(),
            Order::Shelter { .. } => "Taking cover".into(),
            Order::Attack { .. } => "Fighting".into(),
            Order::Gather { kind, .. } => if u.returning { format!("Carrying {} home", u.carry_res.name().to_lowercase()) } else if kind == NodeKind::Fish { "Fishing".into() } else { format!("Gathering {}", kind.res().name().to_lowercase()) },
            Order::Farm { .. } => if u.returning { "Carrying food home".into() } else { "Working a field".into() },
            Order::Build { .. } => "Building".into(),
            Order::DropOff { .. } => "Delivering".into(),
            Order::Explore => "Exploring".into(),
            Order::Board { .. } => "Going aboard".into(),
            Order::Land { .. } => "Putting people ashore".into(),
            Order::Tend { .. } => "Tending the wounded".into(),
            Order::Venture { .. } if u.carry > 0 => format!("Bringing {} home", u.carry_res.name().to_lowercase()),
            Order::Venture { .. } => "Setting out for far lands".into(),
        }
    }
}
