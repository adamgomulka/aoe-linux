//! Matches kept to be watched again. The rules give the same outcome for the same orders, so
//! a match is no more than the world it began with and every order given since.

use super::cx::*;
use super::game::*;
use super::hud::livery;
use crate::net::RULES;
use crate::render::ui::*;
use crate::scene::Scene;
use cc_sim::*;
use serde::{Deserialize, Serialize};
use winit::keyboard::KeyCode;

pub const REEL_TAG: &[u8; 8] = b"CCREEL01";
/// Marks a reel at the end of a saved game.
const TAIL: &[u8; 8] = b"CCSOFAR1";
/// Room between a saved world and its reel, which later versions read as fields left empty.
const GAP: usize = 256;

#[derive(Clone, Serialize, Deserialize)]
struct Order {
    /// How many steps the world had taken when it was given.
    at: u32,
    who: u8,
    cmd: Cmd,
    /// Given between two steps instead of with the next one.
    early: bool,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Reel {
    /// Whose match it was, and how it ended for them.
    pub me: u8,
    pub won: Option<bool>,
    start: Vec<u8>,
    pub from: u32,
    pub end: u32,
    /// Fingerprint of the last world, to tell whether it came out the same.
    seal: u64,
    orders: Vec<Order>,
}

impl Reel {
    pub fn begin(w: &World, me: u8) -> Reel {
        Reel { me, won: None, start: w.save(), from: w.tick, end: w.tick, seal: 0, orders: Vec::new() }
    }
    /// What is about to be ordered in the next step.
    pub fn take(&mut self, tick: u32, cmds: &[(u8, Cmd)]) {
        if self.won.is_none() {
            self.orders.extend(cmds.iter().map(|(who, cmd)| Order { at: tick, who: *who, cmd: cmd.clone(), early: false }));
        }
    }
    /// A seat handed to a regent before the next step.
    pub fn abandon(&mut self, tick: u32, who: u8) {
        self.orders.push(Order { at: tick, who, cmd: Cmd::Regent, early: true });
    }
    pub fn close(&mut self, w: &World, won: bool) {
        if self.won.is_none() {
            (self.won, self.end, self.seal) = (Some(won), w.tick, w.hash());
        }
    }
    /// Did it come out the same as then?
    #[cfg(test)]
    pub fn true_to(&self, w: &World) -> bool {
        w.tick == self.end && w.hash() == self.seal
    }
    pub fn world(&self) -> Result<World, String> {
        World::load(&self.start)
    }

    pub fn save(&self) -> Vec<u8> {
        let mut v = REEL_TAG.to_vec();
        v.extend(RULES.to_le_bytes());
        v.extend(postcard::to_allocvec(self).expect("a reel serialises"));
        v
    }
    pub fn load(b: &[u8]) -> Result<Reel, String> {
        let b = b.strip_prefix(&REEL_TAG[..]).filter(|b| b.len() > 8).ok_or("not a match from Clay & Crown")?;
        if b[..8] != RULES.to_le_bytes() {
            return Err("played by the rules of another version".into());
        }
        postcard::from_bytes(&b[8..]).map_err(|e| format!("damaged: {e}"))
    }
    /// The world as it stands with everything that led to it.
    pub fn pack(w: &World, so_far: Option<&Reel>) -> Vec<u8> {
        let mut v = w.save();
        if let Some(r) = so_far {
            let r = Reel { end: w.tick, seal: w.hash(), ..r.clone() }.save();
            v.extend([0; GAP]);
            v.extend(&r);
            v.extend((r.len() as u32).to_le_bytes());
            v.extend(TAIL);
        }
        v
    }
    /// The reel a saved game brought with it, if it still fits.
    pub fn unpack(b: &[u8], w: &World) -> Option<Reel> {
        let b = b.strip_suffix(&TAIL[..])?;
        let (b, n) = b.split_last_chunk::<4>()?;
        let r = Reel::load(b.get(b.len().checked_sub(u32::from_le_bytes(*n) as usize)?..)?).ok()?;
        (r.end == w.tick && r.won.is_none() && r.seal == w.hash()).then_some(r)
    }
}

const PACES: [f32; 5] = [0.5, 1.0, 2.0, 4.0, 8.0];
/// Worlds kept on the way, to go back to.
const EVERY: u32 = 60 * TPS;

/// A reel being watched.
pub struct Film {
    pub reel: Reel,
    next: usize,
    kept: Vec<(u32, Vec<u8>)>,
    /// Where to wind to.
    goal: Option<u32>,
    /// See everything, or only what the chosen people saw.
    pub all: bool,
    /// What they saw, put aside while everything is shown.
    aside: Vec<u8>,
    lifted: Option<(u8, bool)>,
    pub over: bool,
}
impl Film {
    pub fn new(reel: Reel) -> Film {
        Film { reel, next: 0, kept: Vec::new(), goal: None, all: false, aside: Vec::new(), lifted: None, over: false }
    }
    /// Show the whole land. Nothing may be stepped until the veil is back.
    fn lift(&mut self, w: &mut World, me: u8) {
        if self.all && self.lifted.is_none() {
            self.aside.clear();
            self.aside.resize(w.players[me as usize].sight.len(), 2);
            std::mem::swap(&mut self.aside, &mut w.players[me as usize].sight);
            self.lifted = Some((me, w.cfg.reveal));
            w.cfg.reveal = true;
        }
    }
    fn veil(&mut self, w: &mut World) {
        if let Some((me, was)) = self.lifted.take() {
            std::mem::swap(&mut self.aside, &mut w.players[me as usize].sight);
            w.cfg.reveal = was;
        }
    }
    fn step(&mut self, w: &mut World) {
        if w.tick.is_multiple_of(EVERY) && self.kept.last().is_none_or(|k| k.0 < w.tick) {
            self.kept.push((w.tick, w.save()));
        }
        let mut now = Vec::new();
        while let Some(o) = self.reel.orders.get(self.next).filter(|o| o.at <= w.tick) {
            if o.early { w.apply(o.who, o.cmd.clone()) } else { now.push((o.who, o.cmd.clone())) }
            self.next += 1;
        }
        w.step(&now);
    }
    /// The nearest world kept before a moment.
    fn back(&mut self, to: u32) -> Option<World> {
        let w = match self.kept.iter().rev().find(|k| k.0 <= to) {
            Some(k) => World::load(&k.1),
            None => self.reel.world(),
        }.ok()?;
        self.next = self.reel.orders.partition_point(|o| o.at < w.tick);
        Some(w)
    }
}

impl Game {
    pub fn screening(reel: Reel, serial: u64) -> Result<Game, String> {
        let mut g = Game::new(reel.world()?, reel.me, serial);
        (g.watching, g.outcome) = (true, Some(reel.won.unwrap_or(false)));
        g.shown();
        g.film = Some(Film::new(reel));
        Ok(g)
    }
    /// Is the whole land open to view?
    pub fn open(&self) -> bool {
        self.w.cfg.reveal || self.film.as_ref().map_or(self.watching, |f| f.all)
    }
    /// One step of a match being watched.
    pub fn play_on(&mut self) -> bool {
        let Some(f) = &mut self.film else { return false };
        f.veil(&mut self.w);
        let more = self.w.tick < f.reel.end;
        if more {
            f.step(&mut self.w);
        } else if !f.over {
            f.over = true;
            // The results come up again at the end, as they did then.
            (self.watching, self.me) = (false, f.reel.me);
        }
        f.lift(&mut self.w, self.me);
        more
    }
    /// Wind on or back a little in each frame until the wanted moment is reached.
    pub fn wind(&mut self) -> bool {
        let Some(f) = &mut self.film else { return false };
        let Some(to) = f.goal else { return false };
        f.veil(&mut self.w);
        let from = std::time::Instant::now();
        if to < self.w.tick || f.kept.last().is_some_and(|k| k.0 <= to && k.0 > self.w.tick) {
            let Some(w) = f.back(to) else { return false };
            self.w = w;
            self.renew();
        }
        let f = self.film.as_mut().unwrap();
        while self.w.tick < to && from.elapsed().as_millis() < 12 {
            f.step(&mut self.w);
        }
        if self.w.tick >= to {
            f.goal = None;
        }
        f.lift(&mut self.w, self.me);
        self.caught_up();
        true
    }
    pub fn wind_to(&mut self, to: u32) {
        if let Some(f) = &mut self.film {
            f.goal = Some(to.clamp(f.reel.from, f.reel.end));
            f.over = false;
        }
    }
    fn look_through(&mut self, who: Option<u8>) {
        let Some(f) = &mut self.film else { return };
        f.veil(&mut self.w);
        f.all = who.is_none();
        self.me = who.unwrap_or(f.reel.me);
        f.lift(&mut self.w, self.me);
        self.fresh = true;
        // Someone who never came here looks at their own town instead.
        let here = self.goal.at;
        if !self.w.explored(self.me, here.x as i32, here.z as i32) {
            let home = self.w.bldgs.iter().filter(|b| b.owner == self.me).max_by_key(|b| b.kind == BuildingKind::Palace).map(|b| b.rect().center());
            let at = home.or_else(|| self.w.units.iter().find(|u| u.owner == self.me).map(|u| u.pos));
            if let Some(p) = at {
                self.look_at(p);
            }
        }
    }

    /// Everything to steer by while watching.
    pub fn film_panel(&mut self, cx: &mut Cx) {
        let Some(f) = &self.film else { return };
        let (from, end, all, goal) = (f.reel.from, f.reel.end, f.all, f.goal);
        let [w, h] = cx.ui.size;
        let story = self.w.story.is_some();
        let n = if story { 1 } else { self.w.peoples() };
        let rows = (n as usize + 1).div_ceil(2) as f32;
        let q = R::new(w - 402.0, h - 186.0 - rows * 40.0, 390.0, 174.0 + rows * 40.0);
        cx.banded(q);
        let (x, mut y) = (q.x + 16.0, q.y + 24.0);
        let at = goal.unwrap_or(self.w.tick);
        cx.text(Font::Bold, 21.0, x, y, OCHRE, if goal.is_some() { "Winding" } else { "A match played before" });
        cx.right(Font::Bold, 19.0, q.x + q.w - 16.0, y + 1.0, BONE, &format!("{} of {}", clock(at), clock(end)));
        y += 32.0;
        let bar = R::new(x, y, q.w - 32.0, 26.0);
        cx.spot("Moment", bar);
        let hot = cx.hot(bar);
        let part = (at.max(from) - from) as f32 / (end - from).max(1) as f32;
        cx.ui.frame(R::new(bar.x, bar.y + 8.0, bar.w, 10.0), INK, LINE, 4.0, 1.0);
        cx.ui.fill(R::new(bar.x, bar.y + 8.0, bar.w * part, 10.0), TERRA, 4.0);
        cx.ui.frame(R::new(bar.x + bar.w * part - 8.0, bar.y + 2.0, 16.0, 22.0), if hot { OCHRE } else { BONE }, INK, 5.0, 1.5);
        if hot {
            let t = from + (((cx.m[0] - bar.x) / bar.w).clamp(0.0, 1.0) * (end - from) as f32) as u32;
            cx.center(Font::Bold, 17.0, cx.m[0].clamp(q.x + 40.0, q.x + q.w - 40.0), q.y - 26.0, BONE, &clock(t));
            if cx.click {
                cx.click = false;
                self.wind_to(t);
            }
        }
        y += 36.0;
        let bw = (q.w - 32.0 - 16.0) / 3.0;
        for (i, label) in ["Back 30 s", if self.paused { "Go On" } else { "Pause" }, "On 30 s"].into_iter().enumerate() {
            if cx.button(R::new(x + i as f32 * (bw + 8.0), y, bw, 34.0), label, i == 1 && self.paused) {
                match i {
                    0 => self.wind_to(at.saturating_sub(30 * TPS)),
                    1 => self.paused = !self.paused,
                    _ => self.wind_to(at + 30 * TPS),
                }
            }
        }
        y += 40.0;
        let bw = (q.w - 32.0 - 32.0) / 5.0;
        for (i, p) in PACES.into_iter().enumerate() {
            if cx.button(R::new(x + i as f32 * (bw + 8.0), y, bw, 34.0), &format!("{p}x"), self.speed == p) {
                self.speed = p;
            }
        }
        y += 42.0;
        let bw = (q.w - 32.0 - 8.0) / 2.0;
        for i in 0..=n {
            let who = i.checked_sub(1);
            let b = R::new(x + (i % 2) as f32 * (bw + 8.0), y + (i / 2) as f32 * 40.0, bw, 34.0);
            let label = match who {
                None => "See everything".into(),
                Some(p) => format!("{}' eyes", self.w.players[p as usize].civ.name()),
            };
            if cx.button(b, &label, if all { who.is_none() } else { who == Some(self.me) }) {
                self.look_through(who);
            }
            if let Some(p) = who {
                cx.ui.frame(R::new(b.x + 9.0, b.y + 10.0, 13.0, 13.0), livery(&self.w, p), INK, 3.0, 1.0);
            }
        }
        if cx.key(KeyCode::Comma) {
            self.wind_to(at.saturating_sub(30 * TPS));
        }
        if cx.key(KeyCode::Period) {
            self.wind_to(at + 30 * TPS);
        }
    }
    /// The next faster or slower pace for a match being watched.
    pub fn pace(&self, up: bool) -> Option<f32> {
        self.film.as_ref()?;
        let i = PACES.iter().position(|p| *p == self.speed).unwrap_or(1);
        Some(PACES[if up { (i + 1).min(PACES.len() - 1) } else { i.saturating_sub(1) }])
    }
    /// Another world in place of this one.
    pub fn renew(&mut self) {
        self.scene = Scene::new(self.w.map.n);
        self.serial = self.serial.wrapping_add(1 << 40);
        self.clear();
        self.caught_up();
    }
}
