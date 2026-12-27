//! Stories as the player meets them: the page to choose one, goals and voices during it,
//! and what became of it all afterwards.

use super::cx::*;
use super::game::*;
use super::store::Store;
use super::Setup;
use crate::audio::Sfx;
use crate::render::models::Id as M;
use crate::render::ui::*;
use crate::scene::ground;
use cc_sim::story::Mark;
use cc_sim::*;
use glam::vec3;
use winit::keyboard::KeyCode;

/// A box, ticked, crossed or empty.
fn tick(cx: &mut Cx, x: f32, y: f32, m: Mark) {
    let c = match m { Mark::Done => GOOD, Mark::Failed => BAD, _ => DIM };
    cx.ui.frame(R::new(x, y, 18.0, 18.0), INK, c, 4.0, 1.5);
    match m {
        Mark::Done => {
            cx.ui.line([x + 4.0, y + 9.5], [x + 8.0, y + 13.5], 2.6, c);
            cx.ui.line([x + 7.4, y + 13.5], [x + 14.5, y + 4.5], 2.6, c);
        }
        Mark::Failed => {
            cx.ui.line([x + 5.0, y + 5.0], [x + 13.0, y + 13.0], 2.4, c);
            cx.ui.line([x + 13.0, y + 5.0], [x + 5.0, y + 13.0], 2.4, c);
        }
        _ => {}
    }
}

/// Choosing a story.
pub fn page(cx: &mut Cx, s: &mut Setup, store: &mut Store, go: &mut Vec<Go>) {
    let [w, h] = cx.ui.size;
    let r = R::new(w / 2.0 - 680.0, h / 2.0 - 460.0, 1360.0, 920.0);
    cx.banded(r);
    cx.text(Font::Title, 44.0, r.x + 36.0, r.y + 32.0, BONE, "Stories");
    let (x, mut y) = (r.x + 36.0, r.y + 108.0);
    for t in Tale::ALL {
        let d = t.def();
        let q = R::new(x, y, 440.0, 104.0);
        let on = s.tale == t;
        cx.spot(d.name, q);
        let hot = cx.hot(q);
        cx.ui.frame(q, if on { CELL_HI } else { CELL }, if on || hot { OCHRE } else { LINE }, 6.0, if on { 2.5 } else { 1.5 });
        cx.icon(M::of(d.face, Some(d.civ)), R::new(q.x + 14.0, q.y + 2.0, 100.0, 100.0), WHITE);
        cx.text(Font::Bold, 17.0, q.x + 132.0, q.y + 8.0, OCHRE, d.year);
        if t == Tale::LESSON {
            cx.right(Font::Bold, 17.0, q.x + q.w - 14.0, q.y + 8.0, GOOD, "First lesson");
        }
        cx.text(Font::Title, 25.0, q.x + 132.0, q.y + 27.0, BONE, d.name);
        cx.text(Font::Body, 17.0, q.x + 132.0, q.y + 57.0, DIM, d.place);
        if let Some(l) = store.told(t) {
            tick(cx, q.x + 132.0, q.y + 80.0, Mark::Done);
            let how = if t == Tale::LESSON { "Learned".into() } else { format!("Won, {}", l.name()) };
            cx.text(Font::Bold, 16.0, q.x + 158.0, q.y + 79.0, GOOD, &how);
        }
        if hot && cx.click {
            s.tale = t;
            cx.au.play(Sfx::Click);
        }
        y += 112.0;
    }
    let d = s.tale.def();
    let (x, tw) = (r.x + 512.0, r.w - 548.0);
    let mut y = r.y + 104.0;
    cx.text(Font::Title, 36.0, x, y, BONE, d.name);
    y += 50.0;
    cx.text(Font::Bold, 19.0, x, y, OCHRE, &format!("{}. {}. You lead {}.", d.year, d.place, d.lead));
    y += 38.0;
    y = cx.para(20.0, x, y, tw, BONE, d.brief) + 18.0;
    cx.text(Font::Bold, 20.0, x, y, OCHRE, "What must be done");
    y += 32.0;
    // A long list goes in two columns.
    let rows = if d.goals.len() > 7 { d.goals.len().div_ceil(2) } else { d.goals.len() };
    for (i, g) in d.goals.iter().enumerate() {
        let (x, y) = (x + (i / rows) as f32 * tw / 2.0, y + (i % rows) as f32 * 30.0);
        tick(cx, x, y + 3.0, Mark::Open);
        let gw = cx.text(Font::Body, 20.0, x + 30.0, y, BONE, g.text);
        if !g.must {
            cx.text(Font::Body, 18.0, x + 42.0 + gw, y + 2.0, DIM, "if you can");
        }
    }
    y += rows as f32 * 30.0;
    y += 14.0;
    cx.text(Font::Bold, 20.0, x, y, OCHRE, "A word of advice");
    cx.para(19.0, x, y + 30.0, tw, DIM, d.advice);
    let by = r.y + r.h - 78.0;
    let lesson = s.tale == Tale::LESSON;
    if !lesson {
        cx.text(Font::Bold, 20.0, x, by - 74.0, OCHRE, "How hard");
        for (i, l) in Difficulty::ALL.into_iter().enumerate() {
            if cx.button(R::new(x + 112.0 + i as f32 * 136.0, by - 86.0, 128.0, 46.0), l.name(), s.level == l) {
                s.level = l;
            }
        }
    }
    if cx.button(R::new(r.x + r.w - 296.0, by, 260.0, 54.0), "Begin", true) || cx.key(KeyCode::Enter) {
        go.push(Go::Tell(s.tale, if lesson { Difficulty::Gentle } else { s.level }));
    }
    if cx.button(R::new(r.x + r.w - 476.0, by, 164.0, 54.0), "Back", false) {
        go.push(Go::Back);
    }
}

impl Game {
    pub fn tale(&self) -> Option<&'static story::TaleDef> {
        self.w.story.as_ref().map(|s| s.tale.def())
    }

    /// Name of the story, and what the clock is running down to.
    pub fn title_bar(&mut self, cx: &mut Cx) {
        let Some((d, clk)) = self.w.story.as_ref().map(|s| (s.tale.def(), s.clock)) else { return };
        let c = cx.ui.size[0] / 2.0;
        let tw = cx.ui.width(Font::Title, 25.0, d.name) + 48.0;
        let line = clk.filter(|c| c.1 > self.w.tick).map(|c| (format!("{} {}", d.clocks[c.0 as usize], clock(c.1 - self.w.tick)), c.1 - self.w.tick < 20 * TPS));
        let lw = line.as_ref().map_or(0.0, |l| cx.ui.width(Font::Bold, 20.0, &l.0) + 48.0);
        let q = R::new(c - tw.max(lw) / 2.0, 10.0, tw.max(lw), if line.is_some() { 78.0 } else { 50.0 });
        cx.panel(q);
        cx.center(Font::Title, 25.0, c, q.y + 9.0, BONE, d.name);
        if let Some((t, soon)) = line {
            cx.spot("Clock", q);
            cx.center(Font::Bold, 20.0, c, q.y + 44.0, if soon { BAD } else { OCHRE }, &t);
        }
    }

    /// What is asked of the player, and how far along it is.
    pub fn goals(&mut self, cx: &mut Cx) {
        let Some(s) = &self.w.story else { return };
        let d = s.tale.def();
        // A lesson has many small ones: what is asked now, and the last thing done.
        let last = s.goals.iter().rposition(|g| g.mark == Mark::Done);
        let shown = |i: usize, g: &story::Goal| if s.tale == Tale::LESSON { g.mark == Mark::Open || Some(i) == last } else { g.mark != Mark::Hidden };
        let rows: Vec<(Vec<String>, Mark, String, bool)> = s.goals.iter().zip(d.goals).enumerate().filter(|(i, (g, _))| shown(*i, g)).map(|(_, (g, d))| {
            let n = if g.of > 0 && g.mark != Mark::Failed { format!("{} of {}", g.have.clamp(0, g.of), g.of) } else { String::new() };
            (cx.ui.wrap(Font::Body, 18.0, 236.0, d.text), g.mark, n, d.must)
        }).collect();
        let sides: Vec<u8> = (1..self.w.peoples()).collect();
        let line = 22.0;
        let hh: f32 = rows.iter().map(|r| r.0.len() as f32 * line + if r.2.is_empty() { 8.0 } else { 28.0 }).sum();
        let q = R::new(cx.ui.size[0] - 332.0, 70.0, 320.0, 48.0 + hh + if sides.is_empty() { 0.0 } else { 14.0 + 25.0 * sides.len() as f32 });
        let over = cx.over;
        cx.panel(q);
        cx.over = over;
        cx.spot("Goals", q);
        cx.text(Font::Bold, 19.0, q.x + 16.0, q.y + 10.0, OCHRE, "Goals");
        let mut y = q.y + 40.0;
        for (t, m, n, must) in rows {
            tick(cx, q.x + 16.0, y + 2.0, m);
            let c = match m { Mark::Open if must => BONE, Mark::Open => mix(BONE, DIM, 0.6), _ => DIM };
            for l in t {
                cx.text(Font::Body, 18.0, q.x + 46.0, y, c, &l);
                y += line;
            }
            if !n.is_empty() {
                cx.text(Font::Bold, 17.0, q.x + 46.0, y - 1.0, if m == Mark::Done { GOOD } else { OCHRE }, &n);
                y += 20.0;
            }
            y += 8.0;
        }
        if !sides.is_empty() {
            cx.ui.line([q.x + 14.0, y + 1.0], [q.x + q.w - 14.0, y + 1.0], 1.0, fade(LINE, 0.7));
            y += 10.0;
            for p in sides {
                cx.ui.frame(R::new(q.x + 18.0, y + 4.0, 13.0, 13.0), super::hud::livery(&self.w, p), INK, 3.0, 1.0);
                let ally = if self.w.friends(self.me, p) { ", with you" } else { "" };
                cx.text(Font::Body, 17.0, q.x + 46.0, y, DIM, &format!("{}{ally}", self.pname(p)));
                y += 25.0;
            }
        }
    }

    /// Whoever is speaking, one at a time.
    pub fn voices(&mut self, cx: &mut Cx) {
        let Some(s) = self.w.story.as_ref().filter(|_| self.outcome.is_none() || self.film.as_ref().is_some_and(|f| !f.over)) else { return };
        let d = s.tale.def();
        // A quick pupil does not wait for yesterday's letter to be read out.
        let lesson = s.tale == Tale::LESSON;
        if lesson && s.said.len() > self.heard && self.voice.is_some_and(|v| cx.time > v.1 + 5.0) {
            self.voice = None;
        }
        if self.voice.is_none() && let Some((t, line)) = s.said.get(self.heard).copied() {
            self.heard += 1;
            // Nothing is worth hearing long after it was said.
            let stale = if lesson && s.said.len() > self.heard { 10 } else { 60 };
            if self.w.tick < t + stale * TPS {
                self.voice = Some((line, cx.time));
                cx.au.play(Sfx::Ready);
            }
        }
        let Some((i, at)) = self.voice else { return };
        let l = &d.lines[i as usize];
        let (age, long) = (cx.time - at, 4.0 + l.text.len() as f32 / 15.0);
        let a = (age / 0.25).min((long - age) / 0.5).clamp(0.0, 1.0);
        let lines = cx.ui.wrap(Font::Body, 20.0, 560.0, l.text);
        let hh = (54.0 + lines.len() as f32 * 26.0).max(116.0);
        let q = R::new(cx.ui.size[0] / 2.0 - 360.0, 100.0 - 14.0 * (1.0 - a), 720.0, hh);
        cx.ui.fill(R::new(q.x + 3.0, q.y + 5.0, q.w, q.h), fade(INK, 0.35 * a), 8.0);
        cx.ui.frame(q, fade(PANEL_LO, a), fade(OCHRE, a), 6.0, 1.5);
        cx.over |= q.has(cx.m);
        cx.spot("Voice", q);
        cx.ui.frame(R::new(q.x + 10.0, q.y + 10.0, 96.0, 96.0), fade(CELL, a), fade(LINE, a), 5.0, 1.5);
        cx.icon(M::of(l.face, l.civ), R::new(q.x + 12.0, q.y + 12.0, 92.0, 92.0), fade(WHITE, a));
        cx.text(Font::Bold, 20.0, q.x + 124.0, q.y + 12.0, fade(OCHRE, a), l.who);
        for (k, t) in lines.iter().enumerate() {
            cx.text(Font::Body, 20.0, q.x + 124.0, q.y + 40.0 + k as f32 * 26.0, fade(BONE, a), t);
        }
        let done = cx.hot(q) && cx.click;
        if done {
            cx.click = false;
        }
        if done || age > long {
            self.voice = None;
        }
    }

    /// Names over the heads of the few who have one, and over the places that matter.
    pub fn labels(&mut self, cx: &mut Cx) {
        let Some(s) = &self.w.story else { return };
        let d = s.tale.def();
        let mut tags: Vec<(glam::Vec3, &str, Rgba)> = Vec::new();
        for (id, n) in &s.cast {
            if let Some(u) = self.w.units.get(*id).filter(|u| self.sees(u)) {
                let c = if u.owner == self.me { BONE } else if self.w.friends(self.me, u.owner) { GOOD } else { BAD };
                tags.push((self.pos(u) + vec3(0.0, 2.05, 0.0), d.cast[*n as usize], c));
            }
        }
        for p in &s.places {
            let (x, z) = p.at.to_f32();
            if self.w.explored(self.me, p.at.tx(), p.at.ty()) {
                // On the far side of the ring, clear of whatever stands inside.
                let (x, z) = (x - self.cam.yaw.sin() * p.r as f32, z - self.cam.yaw.cos() * p.r as f32);
                tags.push((vec3(x, ground(&self.w.map, x, z) + 0.4, z), d.places[p.name as usize], OCHRE));
            }
        }
        let k = (30.0 / self.cam.dist).clamp(0.75, 1.1);
        for (at, t, c) in tags {
            if let Some(p) = self.project(at) {
                let size = 18.0 * k;
                let tw = cx.ui.width(Font::Bold, size, t) + 14.0;
                cx.ui.fill(R::new(p.x - tw / 2.0, p.y - size * 0.7, tw, size * 1.45), fade(INK, 0.55), 4.0);
                cx.center(Font::Bold, size, p.x, p.y - size * 0.62, c, t);
            }
        }
    }

    /// How the story came out, and how it really went.
    pub fn epilogue(&mut self, cx: &mut Cx, go: &mut Vec<Go>) {
        let [w, h] = cx.ui.size;
        cx.ui.fill(R::new(0.0, 0.0, w, h), fade(INK, 0.55), 0.0);
        cx.over = true;
        let Some(s) = self.w.story.clone() else { return };
        let d = s.tale.def();
        let won = self.outcome == Some(true);
        let q = R::new(w / 2.0 - 520.0, h / 2.0 - 370.0, 1040.0, 740.0);
        cx.banded(q);
        let (x, tw) = (q.x + 40.0, q.w - 80.0);
        cx.text(Font::Title, 56.0, x, q.y + 30.0, if won { OCHRE } else { BONE }, if !won { "Defeat" } else if s.tale == Tale::LESSON { "Well Governed" } else { "Victory" });
        cx.right(Font::Title, 28.0, x + tw, q.y + 36.0, BONE, d.name);
        cx.right(Font::Body, 19.0, x + tw, q.y + 72.0, DIM, &if s.tale == Tale::LESSON { d.year.into() } else { format!("{}, {}", d.year, s.level.name()) });
        let mut y = q.y + 112.0;
        let end = if won { d.won } else if self.w.winner.is_some() { d.lost } else { "You gave up the field." };
        y = cx.para(23.0, x, y, tw, BONE, end) + 18.0;
        let list: Vec<_> = s.goals.iter().zip(d.goals).filter(|(g, _)| g.mark != Mark::Hidden).collect();
        let deep = if list.len() > 7 { list.len().div_ceil(2) } else { list.len() };
        for (i, (g, gd)) in list.iter().enumerate() {
            let (x, y) = (x + (i / deep) as f32 * tw / 2.0, y + (i % deep) as f32 * 30.0);
            tick(cx, x, y + 3.0, g.mark);
            let n = if g.of > 0 { format!("   {} of {}", g.have.clamp(0, g.of), g.of) } else { String::new() };
            cx.text(Font::Body, 20.0, x + 30.0, y, if g.mark == Mark::Done { BONE } else { DIM }, &format!("{}{n}", gd.text));
        }
        y += deep as f32 * 30.0;
        y += 14.0;
        let st = &self.w.players[self.me as usize].stats;
        cx.text(Font::Body, 19.0, x, y, DIM, &format!("Time {}.   Enemies defeated {}.   People lost {}.", clock(self.w.tick), st.kills, st.losses));
        y += 46.0;
        cx.ui.band(R::new(x, y, tw, 10.0), TERRA, INK);
        y += 26.0;
        cx.text(Font::Bold, 21.0, x, y, OCHRE, "What really happened");
        cx.para(20.0, x, y + 34.0, tw, BONE, d.after);
        let by = q.y + q.h - 76.0;
        let next = Tale::ALL.into_iter().skip_while(|t| *t != s.tale).nth(1).filter(|_| won);
        let main = if next.is_some() { "Next Story" } else { "Play Again" };
        if cx.button(R::new(x + tw - 220.0, by, 220.0, 50.0), main, true) {
            go.push(match next {
                Some(t) => Go::Choose(t),
                None => Go::Tell(s.tale, s.level),
            });
        }
        if cx.button(R::new(x + tw - 420.0, by, 188.0, 50.0), "Main Menu", false) {
            go.push(Go::Leave);
        }
        if cx.button(R::new(x + tw - 660.0, by, 228.0, 50.0), "Keep Watching", false) {
            self.watching = true;
        }
        if cx.button(R::new(x + tw - 868.0, by, 196.0, 50.0), "Watch Again", false) {
            go.push(Go::Rewatch);
        }
    }
}

fn mix(a: Rgba, b: Rgba, k: f32) -> Rgba {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}
