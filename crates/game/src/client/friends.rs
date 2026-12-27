//! Playing together: finding a table, and the table itself before a match.

use super::cx::*;
use super::menu::{emblem, head};
use crate::net::*;
use crate::render::models::{Id as M, Prop};
use crate::render::ui::*;
use crate::scene::team_rgb;
use cc_sim::*;
use winit::keyboard::KeyCode;

#[derive(Default)]
pub struct Party {
    pub session: Option<Session>,
    ear: Option<Ear>,
    /// An address being typed.
    pub typed: String,
    pub said: Option<String>,
    /// The match has begun: the world, and the player's seat in it.
    pub begun: Option<(World, u8)>,
    /// Keep to this machine and call out to nobody.
    pub local: bool,
    here: Option<String>,
}

fn letter(k: KeyCode, shift: bool) -> Option<char> {
    use KeyCode::*;
    Some(match k {
        Digit0 | Numpad0 => '0',
        Digit1 | Numpad1 => '1',
        Digit2 | Numpad2 => '2',
        Digit3 | Numpad3 => '3',
        Digit4 | Numpad4 => '4',
        Digit5 | Numpad5 => '5',
        Digit6 | Numpad6 => '6',
        Digit7 | Numpad7 => '7',
        Digit8 | Numpad8 => '8',
        Digit9 | Numpad9 => '9',
        Period | NumpadDecimal => '.',
        Semicolon if shift => ':',
        Minus | NumpadSubtract => '-',
        k => {
            let n = format!("{k:?}");
            return n.strip_prefix("Key").and_then(|c| c.chars().next()).map(|c| c.to_ascii_lowercase());
        }
    })
}

impl Party {
    pub fn leave(&mut self) {
        self.session = None;
        self.ear = None;
        self.begun = None;
        self.here = None;
    }
    /// Keep the talk going, whether or not anything is drawn.
    pub fn poll(&mut self) {
        match &mut self.session {
            Some(Session::Host(h)) => h.wait(),
            Some(Session::Guest(g)) => {
                if let Some(w) = g.wait() {
                    self.begun = Some((w, g.seat));
                } else if let Some(why) = g.failed.take() {
                    self.said = Some(why);
                    self.session = None;
                }
            }
            None => {}
        }
    }

    pub fn page(&mut self, cx: &mut Cx, civ: &mut Civ, seed: u64, go: &mut Vec<Go>) {
        self.poll();
        if self.begun.is_some() {
            return;
        }
        if self.session.is_some() { self.table(cx, civ, seed) } else { self.door(cx, *civ, go) }
    }

    /// Host, or find a host.
    fn door(&mut self, cx: &mut Cx, civ: Civ, go: &mut Vec<Go>) {
        let [w, h] = cx.ui.size;
        let r = R::new(w / 2.0 - 560.0, h / 2.0 - 330.0, 1120.0, 660.0);
        head(cx, r, "Play Together");
        let (a, b, top) = (r.x + 36.0, r.x + 460.0, r.y + 116.0);
        cx.text(Font::Bold, 24.0, a, top, OCHRE, "Host a match");
        cx.para(18.0, a, top + 36.0, 370.0, BONE, "Up to six players on one network, each on their own machine, with computer kings in the empty seats. The host picks the land and the terms.");
        if cx.button(R::new(a, top + 190.0, 300.0, 54.0), "Host a Match", true) {
            match Host::open(civ, self.local) {
                Ok(h) => {
                    self.session = Some(Session::Host(Box::new(h)));
                    self.said = None;
                    self.here = here().filter(|a| !self.local && !a.is_loopback()).map(|a| a.to_string());
                }
                Err(e) => self.said = Some(e),
            }
        }
        cx.text(Font::Bold, 24.0, b, top, OCHRE, "Join a match on this network");
        if self.ear.is_none() && !self.local {
            self.ear = Ear::new();
        }
        let found = self.ear.as_mut().map(|e| e.found()).unwrap_or_default();
        let mut y = top + 40.0;
        let wide = r.x + r.w - 36.0 - b;
        for f in found.iter().take(4) {
            let q = R::new(b, y, wide, 56.0);
            let name = format!("Join {}", f.at);
            cx.spot(&name, q);
            let hot = cx.hot(q) && !f.foreign && f.people < 6;
            cx.ui.frame(q, if hot { CELL_HI } else { CELL }, if hot { OCHRE } else { LINE }, 5.0, 1.5);
            cx.icon(emblem(f.civ), R::new(q.x + 8.0, q.y + 2.0, 52.0, 52.0), WHITE);
            cx.text(Font::Bold, 21.0, q.x + 72.0, q.y + 7.0, BONE, &format!("{} on {}", f.civ.name(), f.map.name()));
            let n = if f.people == 1 { "1 player".to_string() } else { format!("{} players", f.people) };
            cx.text(Font::Body, 16.0, q.x + 72.0, q.y + 32.0, DIM, &if f.foreign { "Another version of the game".to_string() } else { format!("{n} at the table, {}", f.at.ip()) });
            if hot && cx.click {
                cx.click = false;
                cx.au.play(crate::audio::Sfx::Click);
                self.knock(&f.at.to_string(), civ);
            }
            y += 64.0;
        }
        if found.is_empty() {
            cx.text(Font::Body, 19.0, b, y + 6.0, DIM, "Listening for hosts...");
        }
        let y = top + 316.0;
        cx.text(Font::Bold, 20.0, b, y, OCHRE, "Or type the host's address");
        for k in std::mem::take(&mut cx.keys) {
            match (k, letter(k, cx.shift)) {
                (KeyCode::Backspace, _) => { self.typed.pop(); }
                (_, Some(c)) if self.typed.len() < 40 => self.typed.push(c),
                (KeyCode::Enter | KeyCode::NumpadEnter, _) if !self.typed.is_empty() => {
                    let to = self.typed.clone();
                    self.knock(&to, civ);
                }
                _ => cx.keys.push(k),
            }
        }
        let q = R::new(b, y + 32.0, wide - 136.0, 50.0);
        cx.ui.frame(q, INK, OCHRE, 5.0, 1.5);
        let tw = cx.text(Font::Bold, 23.0, q.x + 14.0, q.y + 10.0, BONE, &self.typed);
        if cx.time.fract() < 0.55 {
            cx.ui.fill(R::new(q.x + 16.0 + tw, q.y + 11.0, 2.0, 28.0), OCHRE, 0.0);
        }
        if cx.button(R::new(q.x + q.w + 12.0, q.y, 124.0, 50.0), "Join", !self.typed.is_empty()) && !self.typed.is_empty() {
            let to = self.typed.clone();
            self.knock(&to, civ);
        }
        if let Some(t) = &self.said {
            cx.para(19.0, a, r.y + r.h - 78.0, 760.0, BAD, t);
        }
        if cx.button(R::new(r.x + r.w - 200.0, r.y + r.h - 78.0, 164.0, 54.0), "Back", false) {
            go.push(Go::Back);
        }
    }
    fn knock(&mut self, to: &str, civ: Civ) {
        self.said = None;
        self.session = Some(Session::Guest(Box::new(Guest::join(to, civ))));
    }

    /// Everyone at the table, and the terms of the match.
    fn table(&mut self, cx: &mut Cx, civ: &mut Civ, seed: u64) {
        let [w, h] = cx.ui.size;
        let (t, seat, hosts) = match self.session.as_ref().unwrap() {
            Session::Host(h) => (Some(h.table.clone()), 0, true),
            Session::Guest(g) => (g.table.clone(), g.seat, false),
        };
        let r = R::new(w / 2.0 - 620.0, h / 2.0 - 385.0, 1240.0, 770.0);
        let Some(mut t) = t else {
            let r = R::new(w / 2.0 - 300.0, h / 2.0 - 110.0, 600.0, 220.0);
            head(cx, r, "Knocking...");
            if cx.button(R::new(r.x + r.w - 200.0, r.y + r.h - 78.0, 164.0, 54.0), "Stop", false) {
                self.session = None;
            }
            return;
        };
        head(cx, r, if hosts { "Your Table" } else { "At the Host's Table" });
        let (x, vx, top) = (r.x + 36.0, r.x + 560.0, r.y + 104.0);
        cx.text(Font::Bold, 20.0, x, top, OCHRE, "Who plays");
        for i in 0..MAX_PLAYERS {
            let q = R::new(x, top + 30.0 + i as f32 * 48.0, 480.0, 42.0);
            cx.ui.frame(q, CELL, LINE, 5.0, 1.5);
            let c = team_rgb(i as u8).map(|c| c as f32 / 255.0);
            cx.ui.frame(R::new(q.x + 12.0, q.y + 12.0, 18.0, 18.0), [c[0], c[1], c[2], 1.0], INK, 3.0, 1.0);
            let (icon, who, dim) = match t.people.get(i) {
                Some(c) => (Some(emblem(*c)), if i == seat as usize { format!("You: {}", c.name()) } else if i == 0 { format!("The host: {}", c.name()) } else { c.name().to_string() }, false),
                None if i < t.people.len() + t.foes => (Some(M::Prop(Prop::Era(3))), format!("Computer king, {}", t.level.name()), false),
                None => (None, "Open seat".to_string(), true),
            };
            if let Some(m) = icon {
                cx.icon(m, R::new(q.x + 38.0, q.y + 1.0, 40.0, 40.0), WHITE);
            }
            cx.text(Font::Bold, 19.0, q.x + 88.0, q.y + 9.0, if dim { DIM } else { BONE }, &who);
        }
        cx.text(Font::Bold, 20.0, vx, top, OCHRE, "Your people");
        let cw = (r.x + r.w - 36.0 - vx - 12.0) / 2.0;
        let mut want = None;
        for (i, c) in Civ::ALL.into_iter().enumerate() {
            let q = R::new(vx + (i % 2) as f32 * (cw + 12.0), top + 30.0 + (i / 2) as f32 * 60.0, cw, 54.0);
            let on = t.people.get(seat as usize) == Some(&c);
            let taken = !on && t.people.contains(&c);
            cx.spot(c.name(), q);
            let hot = cx.hot(q) && !taken;
            cx.ui.frame(q, if on { CELL_HI } else { CELL }, if on || hot { OCHRE } else { LINE }, 6.0, if on { 2.5 } else { 1.5 });
            cx.icon(emblem(c), R::new(q.x + q.w - 54.0, q.y + 2.0, 50.0, 50.0), if taken { fade(WHITE, 0.3) } else { WHITE });
            cx.text(Font::Title, 23.0, q.x + 14.0, q.y + 12.0, if taken { DIM } else { BONE }, c.name());
            if taken {
                cx.right(Font::Body, 16.0, q.x + q.w - 62.0, q.y + 18.0, DIM, "taken");
            }
            if hot && cx.click {
                want = Some(c);
                cx.au.play(crate::audio::Sfx::Click);
            }
        }
        if let Some(l) = t.people.get(seat as usize) {
            for (i, t) in l.traits().into_iter().enumerate() {
                cx.text(Font::Body, 16.0, vx, top + 272.0 + i as f32 * 19.0, DIM, t);
            }
        }
        let mut y = top + 340.0;
        // Only the host's clicks count here.
        let was = t.clone();
        cx.mute = !hosts;
        cx.text(Font::Bold, 20.0, x, y, OCHRE, "Land");
        let lw = (r.w - 72.0 - 50.0) / 6.0;
        for (i, k) in MapKind::ALL.into_iter().enumerate() {
            if cx.button(R::new(x + i as f32 * (lw + 10.0), y + 30.0, lw, 46.0), k.name(), t.map == k) {
                t.map = k;
            }
        }
        y += 92.0;
        for (dx, n) in [(0.0, "Size"), (420.0, "Computer kings"), (820.0, "Their skill")] {
            cx.text(Font::Bold, 20.0, x + dx, y, OCHRE, n);
        }
        y += 30.0;
        for (i, (n, v)) in [("Small", 96), ("Medium", 128), ("Large", 176)].into_iter().enumerate() {
            if cx.button(R::new(x + i as f32 * 128.0, y, 120.0, 46.0), n, t.size == v) {
                t.size = v;
            }
        }
        for n in 0..=5usize {
            let open = n <= t.room();
            if cx.button(R::new(x + 420.0 + n as f32 * 60.0, y, 52.0, 46.0), &n.to_string(), t.foes == n) && open {
                t.foes = n;
            }
        }
        for (i, d) in Difficulty::ALL.into_iter().enumerate() {
            if cx.button(R::new(x + 820.0 + i as f32 * 118.0, y, 110.0, 46.0), d.name(), t.level == d) {
                t.level = d;
            }
        }
        y += 66.0;
        for (i, (on, a, b, v)) in [
            (t.together, "Players: Allied", "Players: Rivals", 0), (t.reveal, "Map: Revealed", "Map: Unexplored", 1),
            (t.collapse, "Collapse: Comes", "Collapse: Never", 2), (t.envoys, "Treaties: By Envoy", "Treaties: None", 3),
        ].into_iter().enumerate() {
            if cx.button(R::new(x + i as f32 * 260.0, y, 248.0, 42.0), if on { a } else { b }, on) {
                let f = [&mut t.together, &mut t.reveal, &mut t.collapse, &mut t.envoys];
                for (k, f) in f.into_iter().enumerate() {
                    *f ^= k == v;
                }
            }
        }
        cx.mute = false;
        let full = t.people.len() > 1;
        let by = r.y + r.h - 78.0;
        let line = match (&self.here, hosts, full) {
            (Some(a), true, _) => format!("Others find this table under Play Together. If they do not, they can type {a}, and the firewall here must let port {} through.", match &self.session { Some(Session::Host(h)) => h.port, _ => PORT }),
            (None, true, _) => "Others on this network find this table under Play Together.".to_string(),
            _ => "The host sets the terms, and begins when everyone is ready.".to_string(),
        };
        cx.para(17.0, x, by, 690.0, DIM, &line);
        if hosts && cx.button(R::new(r.x + r.w - 296.0, by, 260.0, 54.0), if full { "Begin" } else { "Waiting for guests" }, full) && full {
            if let Some(Session::Host(h)) = &mut self.session {
                self.begun = Some((h.begin(seed), 0));
            }
            return;
        }
        if cx.button(R::new(r.x + r.w - if hosts { 476.0 } else { 200.0 }, by, 164.0, 54.0), "Leave", false) {
            self.session = None;
            return;
        }
        match self.session.as_mut().unwrap() {
            Session::Host(h) => {
                if t != was {
                    t.tidy();
                    h.table = t;
                }
                if let Some(c) = want {
                    *civ = c;
                    h.choose(c);
                }
            }
            Session::Guest(g) => if let Some(c) = want {
                *civ = c;
                g.choose(c);
            },
        }
    }
}
