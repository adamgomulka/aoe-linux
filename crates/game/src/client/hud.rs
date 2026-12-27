//! Everything drawn over the world during a match.

use super::cx::*;
use super::game::*;
use super::store::Slot;
use super::Screen;
use crate::render::models::{Id as M, Prop};
use crate::render::{gpu::Gpu, ui::*, world::*};
use crate::scene::{civ_of, ground, team_rgb};
use cc_sim::fall;
use cc_sim::units::Order;
use cc_sim::*;
use glam::vec3;

const MINI: f32 = 206.0;

/// Colour of whoever owns something, raiders included.
pub fn livery(w: &World, p: u8) -> Rgba {
    if p == w.raiders() { rgb(0x3a2f42) } else { team(p) }
}
fn team(p: u8) -> Rgba {
    let c = team_rgb(p);
    [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, 1.0]
}
/// Team colours stepped to sit at similar brightness on a dark chart.
fn series(p: u8) -> Rgba {
    [team(0), team(1), rgb(0x3aa285), rgb(0xc99a2c), rgb(0xb06ac2), team(5)][p as usize % 6]
}
fn num(n: i32) -> String {
    let s = n.to_string();
    if n >= 10_000 { format!("{} {}", &s[..s.len() - 3], &s[s.len() - 3..]) } else { s }
}

impl Game {
    /// Health bars and the drag box: under the panels, over the world.
    pub fn overlays(&mut self, cx: &mut Cx, r: &World3d) {
        let bar = |cx: &mut Cx, p: glam::Vec3, w: f32, f: f32| {
            if let Some(s) = self.project(p) {
                cx.bar(R::new((s.x - w / 2.0).round(), s.y.round() - 7.0, w, 6.0), f, hp_color(f));
            }
        };
        let k = (26.0 / self.cam.dist).clamp(0.55, 1.7);
        let hover = match self.hover {
            Hit::Unit(i) => Some(i),
            _ => None,
        };
        for u in self.w.units.iter() {
            let chosen = self.sel.contains(&u.id) || hover == Some(u.id);
            let hurt = u.hp < u.max_hp && u.owner != GAIA;
            if (chosen || hurt) && self.sees(u) {
                let h = r.height_of(M::Unit(u.kind)) * 0.9 + 0.16;
                bar(cx, self.pos(u) + vec3(0.0, h, 0.0), if u.kind.def().class == Class::Siege { 48.0 } else { 34.0 } * k, u.hp as f32 / u.max_hp as f32);
            }
        }
        for b in self.w.bldgs.iter() {
            let chosen = self.bsel == Some(b.id) || self.hover == Hit::Building(b.id);
            let hurt = b.hp < b.max_hp && b.done && self.now_ticks(b.hurt_at) < 200;
            if (chosen || hurt || !b.done) && self.w.seen_building(self.me, b) {
                let late = self.w.players[b.owner as usize].era >= Era::Late;
                let (x, z) = b.rect().center().to_f32();
                let h = r.height_of(M::Building(b.kind, late));
                let at = vec3(x, ground(&self.w.map, x, z) + h + 0.2, z);
                let w = 34.0 + 22.0 * b.kind.def().size as f32;
                if !b.done {
                    if let Some(s) = self.project(at) {
                        cx.bar(R::new((s.x - w * k / 2.0).round(), s.y.round() - 7.0, w * k, 6.0), b.progress(), OCHRE);
                    }
                } else {
                    bar(cx, at, w * k, b.hp as f32 / b.max_hp as f32);
                }
            }
        }
        for f in &self.floats {
            let age = (cx.time - f.born) / 2.2;
            let (x, z) = f.at.to_f32();
            if let Some(s) = self.project(vec3(x, ground(&self.w.map, x, z) + 1.2 + age * 1.1, z)) {
                let a = (2.2 * (1.0 - age)).clamp(0.0, 1.0);
                cx.icon(res_icon(f.res), R::new(s.x - 36.0, s.y - 15.0, 30.0, 30.0), fade(WHITE, a));
                cx.text(Font::Bold, 22.0, s.x - 4.0, s.y - 13.0, fade(if f.n > 0 { BONE } else { BAD }, a), &format!("{:+}", f.n));
            }
        }
        if let Some(b) = self.drag_box(cx.m, cx.held[0]) {
            cx.ui.frame(b, fade(OCHRE, 0.10), fade(BONE, 0.9), 1.0, 1.5);
        }
    }
    fn now_ticks(&self, then: u32) -> u32 {
        if then == 0 { u32::MAX } else { self.w.tick.saturating_sub(then) }
    }

    pub fn hud(&mut self, cx: &mut Cx, r: &World3d, go: &mut Vec<Go>) {
        self.top(cx);
        if self.w.story.is_some() {
            self.title_bar(cx);
            self.goals(cx);
            self.voices(cx);
        } else {
            self.scores(cx);
            self.letter(cx);
        }
        if let Hit::Road(i) = self.hover && let Some(r) = self.w.roads.get(i as usize) {
            cx.tip = Some(Tip { title: self.road_name(i), body: format!("{} Right-click it with a caravan or an empty merchant ship.", r.desc()), cost: None, why: None });
        }
        self.map_panel(cx);
        self.notices(cx);
        self.chosen(cx);
        self.grid(cx, go);
        self.film_panel(cx);
        if !self.menu {
            self.coach(cx, r);
        }
        if let Some(t) = cx.tip.take() {
            self.tip(cx, t);
        }
    }

    fn top(&mut self, cx: &mut Cx) {
        let [w, _] = cx.ui.size;
        let p = &self.w.players[self.me as usize];
        let (era, stock, pop, cap) = (p.era, p.stock, p.pop, p.pop_cap);
        let mut hands = [0; 4];
        let mut idle = 0;
        for u in self.w.units.iter().filter(|u| u.owner == self.me && u.kind == UnitKind::Settler) {
            match u.order {
                Order::Gather { kind, .. } => hands[kind.res() as usize] += 1,
                Order::Farm { .. } => hands[0] += 1,
                Order::Idle => idle += 1,
                _ => {}
            }
        }
        let hidden = self.w.within.iter().filter(|x| x.1.owner == self.me).count();
        let town = self.tale().is_none_or(|d| d.town);
        if town {
            let q = R::new(12.0, 10.0, 690.0, 50.0);
            cx.panel(q);
            for r in Res::ALL {
                let i = r as usize;
                let x = q.x + 12.0 + i as f32 * 138.0;
                cx.icon(res_icon(r), R::new(x, q.y + 5.0, 40.0, 40.0), WHITE);
                let tw = cx.text(Font::Bold, 24.0, x + 44.0, q.y + 9.0, BONE, &num(stock[i]));
                if hands[i] > 0 {
                    cx.text(Font::Body, 16.0, x + 49.0 + tw, q.y + 17.0, DIM, &hands[i].to_string());
                }
                if cx.hot(R::new(x, q.y, 132.0, q.h)) {
                    cx.tip = Some(Tip { title: r.name().into(), body: format!("{} in store. {} settler{} bringing in more.", stock[i], hands[i], if hands[i] == 1 { "" } else { "s" }), cost: None, why: None });
                }
            }
            let x = q.x + 564.0;
            cx.icon(M::Prop(Prop::People), R::new(x, q.y + 4.0, 42.0, 42.0), WHITE);
            cx.text(Font::Bold, 24.0, x + 42.0, q.y + 9.0, if pop >= cap { BAD } else { BONE }, &format!("{pop}/{cap}"));
            if cx.hot(R::new(x, q.y, 130.0, q.h)) {
                cx.tip = Some(Tip { title: "People".into(), body: format!("{pop} of {cap} housed.{} Houses and Palaces make room, up to {POP_LIMIT}.", if hidden > 0 { format!(" {hidden} are behind walls.") } else { String::new() }), cost: None, why: None });
            }
        } else {
            // An army in the field has nothing to count but its men.
            let n = self.w.units.iter().filter(|u| u.owner == self.me).count();
            let q = R::new(12.0, 10.0, 170.0, 50.0);
            cx.panel(q);
            cx.icon(M::Prop(Prop::Swords), R::new(q.x + 10.0, q.y + 4.0, 42.0, 42.0), WHITE);
            cx.text(Font::Bold, 24.0, q.x + 58.0, q.y + 9.0, BONE, &format!("{n} men"));
        }

        if self.w.story.is_none() {
            // Era, and progress toward the next.
            let e = R::new(w / 2.0 - 150.0, 10.0, 300.0, 50.0);
            cx.panel(e);
            cx.icon(M::Prop(Prop::Era(era as u8)), R::new(e.x + 10.0, e.y + 3.0, 44.0, 44.0), WHITE);
            cx.text(Font::Title, 25.0, e.x + 62.0, e.y + 9.0, BONE, era.name());
            let job = self.w.bldgs.iter().filter(|b| b.owner == self.me).flat_map(|b| b.queue.front()).find(|j| matches!(j.what, Work::Era(_)));
            if let Some(j) = job {
                cx.bar(R::new(e.x + 62.0, e.y + 38.0, 224.0, 6.0), 1.0 - j.left as f32 / j.total as f32, OCHRE);
            }
            if let Some((p, at)) = self.w.monument {
                let who = if p == self.me { "Your Great Temple stands. Hold it for".to_string() } else { format!("{} wins in", self.pname(p)) };
                let t = format!("{who} {}", clock(at.saturating_sub(self.w.tick)));
                let tw = cx.ui.width(Font::Bold, 21.0, &t) + 40.0;
                cx.panel(R::new(w / 2.0 - tw / 2.0, 68.0, tw, 38.0));
                cx.center(Font::Bold, 21.0, w / 2.0, 74.0, if p == self.me { GOOD } else { BAD }, &t);
            }
            self.fall_panel(cx, if self.w.monument.is_some() { 112.0 } else { 68.0 });
        }

        let q = R::new(w - 402.0, 10.0, 390.0, 50.0);
        cx.panel(q);
        let t = clock(self.w.tick);
        cx.text(Font::Bold, 23.0, q.x + 16.0, q.y + 10.0, BONE, &t);
        let note = if self.paused { "Paused".to_string() } else if self.speed != 1.0 { format!("{}x", self.speed) } else { String::new() };
        cx.text(Font::Bold, 18.0, q.x + 92.0, q.y + 14.0, OCHRE, &note);
        let b = R::new(q.x + 164.0, q.y + 6.0, 116.0, 38.0);
        if self.held() > 1.5 {
            let t = if self.net.as_ref().is_some_and(|n| n.hosts()) { "Waiting for a player who has fallen behind" } else { "Waiting for the host" };
            let tw = cx.ui.width(Font::Bold, 21.0, t) + 40.0;
            cx.panel(R::new(w / 2.0 - tw / 2.0, 168.0, tw, 38.0));
            cx.center(Font::Bold, 21.0, w / 2.0, 174.0, OCHRE, t);
        }
        let live = idle > 0;
        if cx.button(R::new(q.x + 288.0, q.y + 6.0, 94.0, 38.0), "Menu", false) {
            self.menu = true;
        }
        if !town {
            return;
        }
        cx.spot("Idle", b);
        let hot = cx.hot(b);
        cx.ui.frame(b, if live && hot { CELL_HI } else { CELL }, if live { OCHRE } else { LINE }, 5.0, 1.5);
        cx.icon(M::Unit(UnitKind::Settler), R::new(b.x + 4.0, b.y, 38.0, 38.0), if live { WHITE } else { fade(WHITE, 0.45) });
        cx.text(Font::Bold, 19.0, b.x + 44.0, b.y + 7.0, if live { BONE } else { DIM }, &format!("{idle} idle"));
        if hot {
            cx.tip = Some(Tip { title: "Idle settlers".into(), body: "Click, or press the period key, to visit each in turn.".into(), cost: None, why: None });
            if cx.click {
                cx.click = false;
                self.idle_button(cx);
            }
        }
    }

    /// How far the collapse has gone, and how the player's own people bear it.
    fn fall_panel(&mut self, cx: &mut Cx, y: f32) {
        let Some(f) = self.w.fall.as_ref().filter(|_| self.w.winner.is_none()) else { return };
        let (now, at) = (self.w.tick, f.at);
        let q = R::new(cx.ui.size[0] / 2.0 - 230.0, y, 460.0, if now < at { 38.0 } else { 88.0 });
        cx.panel(q);
        cx.spot("Collapse", q);
        if now < at {
            cx.center(Font::Bold, 20.0, q.x + q.w / 2.0, q.y + 7.0, OCHRE, &format!("Omens. The troubles begin in {}", clock(at - now)));
        } else {
            let left = (at + fall::LENGTH).saturating_sub(now);
            cx.text(Font::Bold, 20.0, q.x + 16.0, q.y + 7.0, BAD, "The collapse");
            cx.right(Font::Bold, 20.0, q.x + q.w - 16.0, q.y + 7.0, BONE, &format!("ends in {}", clock(left)));
            let sky = self.w.sky();
            let list: Vec<&str> = [(sky.drought, "Drought"), (sky.famine, "Famine"), (sky.tin_cut, "No tin")].into_iter().filter(|x| x.0).map(|x| x.1).collect();
            cx.text(Font::Body, 18.0, q.x + 16.0, q.y + 33.0, BONE, &list.join(", "));
            if sky.famine {
                let need = self.w.ration(self.me);
                let c = if self.w.players[self.me as usize].stock[0] < need * 2 { BAD } else { DIM };
                cx.right(Font::Body, 18.0, q.x + q.w - 16.0, q.y + 33.0, c, &format!("{} food a minute eaten", need * 4));
            }
            let u = self.w.players[self.me as usize].unrest as f32 / fall::UNREST_MAX as f32;
            cx.text(Font::Body, 18.0, q.x + 16.0, q.y + 58.0, BONE, "Unrest");
            cx.bar(R::new(q.x + 86.0, q.y + 65.0, q.w - 102.0, 9.0), u, if u < 0.3 { GOOD } else if u < 0.6 { OCHRE } else { BAD });
        }
        if cx.hot(q) {
            let body = "When it ends, the strongest people still standing wins. Granaries make food last, Stone Footings halve earthquake damage, and fish are untouched by drought. Hunger and lost buildings raise unrest, and unrest becomes revolt.";
            cx.tip = Some(Tip { title: "The collapse".into(), body: body.into(), cost: None, why: None });
        }
    }

    fn scores(&mut self, cx: &mut Cx) {
        let [w, _] = cx.ui.size;
        let n = self.w.peoples() as usize;
        let q = R::new(w - 262.0, 70.0, 250.0, 14.0 + 26.0 * n as f32);
        cx.ui.frame(q, fade(PANEL_LO, 0.72), fade(LINE, 0.5), 5.0, 1.0);
        let mut order: Vec<(u32, u8)> = (0..n as u8).map(|p| (self.w.players[p as usize].stats.history.last().map(|h| h.3).unwrap_or_else(|| self.w.score(p)), p)).collect();
        order.sort_by_key(|o| (std::cmp::Reverse(o.0), o.1));
        for (i, (s, p)) in order.into_iter().enumerate() {
            let y = q.y + 7.0 + i as f32 * 26.0;
            let out = self.w.players[p as usize].defeated;
            let row = R::new(q.x + 4.0, y - 1.0, q.w - 8.0, 26.0);
            let deals = p != self.me && !out && !self.w.court.closed && self.outcome.is_none();
            let hot = deals && cx.hot(row);
            if hot || self.envoy == Some(p) {
                cx.ui.frame(row, fade(CELL_HI, 0.8), OCHRE, 4.0, 1.0);
            }
            cx.ui.frame(R::new(q.x + 10.0, y + 6.0, 13.0, 13.0), team(p), INK, 3.0, 1.0);
            let c = if out { fade(DIM, 0.6) } else if p == self.me || hot { BONE } else if self.w.friends(self.me, p) { GOOD } else { DIM };
            let name = self.pname(p);
            let tw = cx.text(if p == self.me { Font::Bold } else { Font::Body }, 17.0, q.x + 31.0, y + 2.0, c, &name);
            // Whom they have sworn to, by colour.
            if let Some(b) = self.w.brother(p).filter(|_| !out) {
                cx.icon(M::Prop(Prop::Tablet), R::new(q.x + 33.0 + tw, y + 1.0, 22.0, 22.0), WHITE);
                cx.ui.frame(R::new(q.x + 55.0 + tw, y + 8.0, 9.0, 9.0), team(b), INK, 2.0, 1.0);
            }
            cx.right(Font::Bold, 17.0, q.x + q.w - 12.0, y + 2.0, c, &if out { "Defeated".into() } else { num(s as i32) });
            if deals {
                cx.spot(&name, row);
                cx.over |= row.has(cx.m);
            }
            if hot {
                cx.tip = Some(Tip { title: name, body: "Click to send envoys: gifts, a treaty, or a ban on their merchants.".into(), cost: None, why: None });
                if cx.click {
                    cx.click = false;
                    cx.au.play(crate::audio::Sfx::Click);
                    self.envoy = if self.envoy == Some(p) { None } else { Some(p) };
                }
            }
        }
        self.envoys(cx, q.y + q.h + 12.0);
    }

    fn map_panel(&mut self, cx: &mut Cx) {
        let h = cx.ui.size[1];
        let q = R::new(12.0, h - 322.0, 310.0, 310.0);
        cx.panel(q);
        cx.spot("Minimap", q);
        let mid = q.mid();
        let yaw = self.cam.yaw;
        cx.ui.minimap(mid, MINI + 8.0, yaw);
        let n = self.w.map.n as f32;
        let (sn, cs) = yaw.sin_cos();
        let to = |x: f32, z: f32| {
            let (u, v) = ((x / n - 0.5) * MINI, (z / n - 0.5) * MINI);
            [mid[0] + u * cs - v * sn, mid[1] + u * sn + v * cs]
        };
        let edge = [to(0.0, 0.0), to(n, 0.0), to(n, n), to(0.0, n)];
        for i in 0..4 {
            cx.ui.line(edge[i], edge[(i + 1) % 4], 2.0, LINE);
        }
        // What the camera can see.
        let [w, hh] = cx.ui.size;
        let v: Vec<[f32; 2]> = [[0.0, 0.0], [w, 0.0], [w, hh], [0.0, hh]].iter().map(|p| {
            let g = self.on_plane(*p);
            to(g.x.clamp(0.0, n), g.z.clamp(0.0, n))
        }).collect();
        for i in 0..4 {
            cx.ui.line(v[i], v[(i + 1) % 4], 1.6, fade(BONE, 0.95));
        }
        for r in &self.w.roads {
            for (x, y) in r.land.into_iter().chain(r.sea) {
                let c = to(x as f32 + 0.5, y as f32 + 0.5);
                cx.icon(res_icon(r.gives), R::new(c[0] - 10.0, c[1] - 10.0, 20.0, 20.0), WHITE);
            }
        }
        if let Some(s) = &self.w.story {
            for p in &s.places {
                let (x, z) = p.at.to_f32();
                let c = to(x, z);
                let r = (p.r as f32 / n * MINI).max(5.0);
                cx.ui.frame(R::new(c[0] - r, c[1] - r, r * 2.0, r * 2.0), fade(OCHRE, 0.10), fade(OCHRE, 0.9), r, 1.6);
            }
            for u in s.cast.iter().filter_map(|c| self.w.units.get(c.0)).filter(|u| self.sees(u)) {
                let (x, z) = u.pos.to_f32();
                let c = to(x, z);
                cx.ui.frame(R::new(c[0] - 5.0, c[1] - 5.0, 10.0, 10.0), livery(&self.w, u.owner), BONE, 5.0, 1.8);
            }
        }
        for (at, t) in &self.pings {
            let age = cx.time - t;
            if age < 6.0 {
                let (x, z) = at.to_f32();
                let p = to(x, z);
                let s = 8.0 + 26.0 * (1.0 - (age * 1.4).fract());
                cx.ui.frame(R::new(p[0] - s / 2.0, p[1] - s / 2.0, s, s), fade(BAD, 0.12), BAD, s / 2.0, 2.0);
            }
        }
        for (at, t, who) in &self.looks {
            let (age, (x, z)) = (cx.time - t, at.to_f32());
            if age < 8.0 {
                let (p, s, c) = (to(x, z), 12.0 + 22.0 * (age * 1.2).fract(), livery(&self.w, *who));
                cx.ui.frame(R::new(p[0] - s / 2.0, p[1] - s / 2.0, s, s), fade(c, 0.15), BONE, s / 2.0, 2.4);
                cx.ui.fill(R::new(p[0] - 4.0, p[1] - 4.0, 8.0, 8.0), c, 4.0);
            }
        }
        let (dx, dy) = (cx.m[0] - mid[0], cx.m[1] - mid[1]);
        let (u, v) = ((dx * cs + dy * sn) / MINI + 0.5, (-dx * sn + dy * cs) / MINI + 0.5);
        let inside = !cx.mute && (0.0..1.0).contains(&u) && (0.0..1.0).contains(&v);
        let at = V2 { x: (u.clamp(0.0, 0.999) * n * ONE as f32) as i32, y: (v.clamp(0.0, 0.999) * n * ONE as f32) as i32 };
        if cx.click && inside && cx.alt && self.net.is_some() {
            cx.click = false;
            self.point(cx, at);
        }
        if cx.click && inside {
            self.mini_drag = true;
        }
        if !cx.held[0] {
            self.mini_drag = false;
        }
        if self.mini_drag || (cx.click && inside) {
            self.look_at(at);
        }
        if cx.rclick && inside && self.outcome.is_none() {
            self.send_to(cx, at);
        }
    }

    fn notices(&mut self, cx: &mut Cx) {
        let mut y = cx.ui.size[1] - 352.0;
        for n in self.notes.iter().rev() {
            let a = ((9.0 - (cx.time - n.born)) / 1.5).clamp(0.0, 1.0);
            let tw = cx.ui.width(Font::Bold, 19.0, &n.text) + 24.0;
            cx.ui.fill(R::new(12.0, y - 3.0, tw, 29.0), fade(PANEL_LO, 0.78 * a), 4.0);
            cx.ui.fill(R::new(12.0, y - 3.0, 4.0, 29.0), fade(n.color, a), 1.0);
            cx.text(Font::Bold, 19.0, 24.0, y, fade(n.color, a), &n.text);
            y -= 33.0;
        }
    }

    /// Bottom centre: what is selected.
    fn chosen(&mut self, cx: &mut Cx) {
        if self.sel.is_empty() && self.bsel.is_none() && self.nsel.is_none() {
            return;
        }
        let [w, h] = cx.ui.size;
        let q = R::new(334.0, h - 206.0, (w - 334.0 - 396.0).min(760.0), 194.0);
        cx.banded(q);
        let (x, y) = (q.x + 18.0, q.y + 26.0);
        if self.sel.len() > 1 {
            self.crowd(cx, R::new(x, y, q.w - 36.0, q.h - 36.0));
            return;
        }
        let big = R::new(x, y, 132.0, 132.0);
        cx.ui.frame(big, CELL, LINE, 6.0, 1.5);
        let tx = x + 152.0;
        if let Some(u) = self.sel.first().and_then(|i| self.w.units.get(*i)).cloned() {
            let d = u.kind.def();
            let civ = civ_of(&self.w, u.owner);
            cx.icon(M::of(u.kind, civ), big.inset(2.0), WHITE);
            let nw = cx.text(Font::Title, 29.0, tx, y - 4.0, BONE, self.w.named(u.id).unwrap_or(d.name));
            if u.owner != self.me && u.owner != GAIA {
                cx.ui.frame(R::new(tx + nw + 16.0, y + 7.0, 14.0, 14.0), livery(&self.w, u.owner), INK, 3.0, 1.0);
                let who = match u.kind {
                    _ if u.owner != self.w.raiders() => self.pname(u.owner),
                    UnitKind::Levy | UnitKind::Slinger => "Rebel".into(),
                    k if k.sea_people() => "Sea Peoples".into(),
                    _ => self.pname(u.owner),
                };
                cx.text(Font::Body, 19.0, tx + nw + 38.0, y + 3.0, DIM, &who);
            }
            let f = u.hp as f32 / u.max_hp as f32;
            cx.bar(R::new(tx, y + 36.0, 220.0, 11.0), f, hp_color(f));
            cx.text(Font::Bold, 18.0, tx + 232.0, y + 29.0, BONE, &format!("{} / {}", u.hp.max(0), u.max_hp));
            if u.owner != GAIA {
                let (a, r) = (self.w.unit_armor(u.owner, u.kind), self.w.unit_range(u.owner, u.kind));
                let does = if u.kind.trades() { "Unarmed".into() } else if u.kind.heals() { format!("Mends {} a second", units::MEND * TPS as i32 / d.reload as i32) } else { format!("Attack {}", self.w.unit_attack(u.owner, u.kind)) };
                let mut s = format!("{does}     Armour {} blade, {} pierce", a[0].max(0), a[1]);
                if d.shot.is_some() {
                    s += &format!("     Reach {:.1}", r as f32 / ONE as f32);
                }
                cx.text(Font::Body, 19.0, tx, y + 58.0, BONE, &s);
            }
            if u.owner == self.me {
                let mut t = Self::task(&u);
                if !u.pending.is_empty() {
                    t += &format!(", then {} more", u.pending.len());
                }
                cx.text(Font::Bold, 19.0, tx, y + 88.0, OCHRE, &t);
                if u.carry > 0 {
                    let much = if u.kind.trades() { u.carry.to_string() } else { format!("{} of {}", u.carry, self.w.carry_cap(self.me, u.kind)) };
                    cx.icon(res_icon(u.carry_res), R::new(tx, y + 110.0, 28.0, 28.0), WHITE);
                    cx.text(Font::Bold, 19.0, tx + 32.0, y + 114.0, BONE, &much);
                } else if d.hold > 0 {
                    let w = cx.text(Font::Bold, 19.0, tx, y + 114.0, BONE, &format!("Aboard: {} of {}", u.aboard(), d.hold));
                    for (i, c) in u.cargo.iter().enumerate() {
                        cx.icon(M::of(c.kind, civ), R::new(tx + w + 14.0 + i as f32 * 36.0, y + 106.0, 34.0, 34.0), WHITE);
                    }
                }
            } else {
                cx.para(18.0, tx, y + 88.0, q.w - 190.0, DIM, civ.map_or(d.desc, |c| u.kind.desc(c)));
            }
        } else if let Some(b) = self.building().cloned() {
            self.one_building(cx, &b, q, big);
        } else if let Some(n) = self.nsel.map(|n| self.w.map.nodes[n as usize].clone()) {
            cx.icon(M::Node(n.kind, 0), big.inset(4.0), WHITE);
            cx.text(Font::Title, 29.0, tx, y - 4.0, BONE, n.kind.name());
            cx.icon(res_icon(n.kind.res()), R::new(tx, y + 38.0, 34.0, 34.0), WHITE);
            cx.text(Font::Bold, 21.0, tx + 40.0, y + 42.0, BONE, &format!("{} {} left", n.amount, n.kind.res().name().to_lowercase()));
        }
    }

    fn one_building(&mut self, cx: &mut Cx, b: &Building, q: R, big: R) {
        let (tx, y) = (big.x + 152.0, big.y);
        let d = b.kind.def();
        let late = self.w.players[b.owner as usize].era >= Era::Late;
        let shields = crate::scene::shield_wall(&self.w, b.kind, b.owner);
        cx.icon(if shields { M::Shields } else { M::Building(b.kind, late) }, big.inset(2.0), WHITE);
        let nw = cx.text(Font::Title, 29.0, tx, y - 4.0, BONE, if shields { "Wall of Shields" } else { d.name });
        if b.owner != self.me {
            cx.ui.frame(R::new(tx + nw + 16.0, y + 7.0, 14.0, 14.0), team(b.owner), INK, 3.0, 1.0);
            cx.text(Font::Body, 19.0, tx + nw + 38.0, y + 3.0, DIM, &self.pname(b.owner));
        }
        let f = b.hp as f32 / b.max_hp as f32;
        cx.bar(R::new(tx, y + 36.0, 220.0, 11.0), f, hp_color(f));
        cx.text(Font::Bold, 18.0, tx + 232.0, y + 29.0, BONE, &format!("{} / {}", b.hp.max(0), b.max_hp));
        if b.owner != self.me {
            return;
        }
        if !b.done {
            cx.text(Font::Bold, 19.0, tx, y + 58.0, OCHRE, &format!("Under construction, {:.0}%", b.progress() * 100.0));
            let c = match b.crew { 0 => "No one is working here. Right-click it with settlers.".to_string(), 1 => "1 builder".into(), n => format!("{n} builders") };
            cx.text(Font::Body, 19.0, tx, y + 84.0, if b.crew == 0 { BAD } else { BONE }, &c);
            return;
        }
        if self.w.can_shelter(self.me, b.id) {
            let n: i32 = self.w.inside(b.id).map(|u| u.kind.def().pop).sum();
            if n > 0 {
                let at = R::new(tx + nw + 18.0, y - 1.0, 230.0, 30.0);
                cx.icon(M::Prop(Prop::People), R::new(at.x, at.y, 30.0, 30.0), WHITE);
                let v = self.w.volley(b);
                cx.text(Font::Bold, 19.0, at.x + 34.0, at.y + 4.0, BONE, &format!("{n} of {} inside", b.kind.shelter()));
                if cx.hot(at) {
                    cx.tip = Some(Tip { title: "Behind the walls".into(), body: format!("Nobody inside can be hurt, and wounds mend. This building now shoots {v} arrow{} at a time.", if v == 1 { "" } else { "s" }), cost: None, why: None });
                }
            }
        }
        if b.queue.is_empty() {
            let t = match b.kind {
                BuildingKind::Field => format!("{} food left in this sowing.", b.food.max(0)),
                BuildingKind::Exchange => {
                    let on = |u: &&units::Unit| u.owner == self.me && u.kind == UnitKind::Caravan;
                    let (here, far) = (self.w.units.iter().filter(on).count(), self.w.abroad.iter().map(|a| &a.1).filter(on).count());
                    let out = if here + far > 0 { format!(" Caravans: {here} on the road, {far} abroad.") } else { String::new() };
                    format!("Giving {}. Choose what to take.{out}", self.sell.name())
                }
                _ => d.desc.to_string(),
            };
            cx.para(19.0, tx, y + 60.0, q.w - 190.0, DIM, &t);
            // Who is inside, by kind.
            let mut kinds: Vec<(UnitKind, i32)> = Vec::new();
            for u in self.w.inside(b.id) {
                match kinds.iter_mut().find(|k| k.0 == u.kind) {
                    Some(k) => k.1 += 1,
                    None => kinds.push((u.kind, 1)),
                }
            }
            for (i, (k, n)) in kinds.into_iter().take(7).enumerate() {
                let x = tx + i as f32 * 76.0;
                cx.icon(self.pic(k), R::new(x, y + 94.0, 40.0, 40.0), WHITE);
                cx.text(Font::Bold, 19.0, x + 40.0, y + 104.0, BONE, &n.to_string());
            }
            return;
        }
        let me = &self.w.players[self.me as usize];
        for (i, j) in b.queue.iter().enumerate() {
            let (icon, name) = match j.what {
                Work::Train(k) => (self.pic(k), k.def().name),
                Work::Tech(t) => (M::Prop(Prop::Tech(t)), t.def().name),
                Work::Era(e) => (M::Prop(Prop::Era(e as u8)), e.name()),
            };
            let c = if i == 0 { R::new(tx, y + 62.0, 70.0, 70.0) } else { R::new(tx + 84.0 + (i - 1) as f32 * 46.0, y + 90.0, 42.0, 42.0) };
            if c.x + c.w > q.x + q.w - 6.0 {
                break;
            }
            cx.spot(&format!("Queue {i}"), c);
            let hot = cx.hot(c);
            cx.ui.frame(c, if hot { CELL_HI } else { CELL }, if hot { BAD } else { LINE }, 4.0, 1.5);
            cx.icon(icon, c.inset(1.0), WHITE);
            if i == 0 {
                let full = matches!(j.what, Work::Train(k) if me.pop + k.def().pop > me.pop_cap);
                let t = if full { "Waiting for housing".to_string() } else { format!("{name}  {}s", j.left.div_ceil(TPS)) };
                cx.text(Font::Bold, 18.0, tx + 84.0, y + 56.0, if full { BAD } else { BONE }, &t);
                cx.bar(R::new(tx + 84.0, y + 79.0, 240.0, 7.0), 1.0 - j.left as f32 / j.total as f32, OCHRE);
            }
            if hot {
                cx.tip = Some(Tip { title: name.into(), body: "Click to cancel for a full refund.".into(), cost: None, why: None });
                if cx.click {
                    cx.click = false;
                    self.cmds.push(Cmd::Cancel { building: b.id, slot: i });
                    cx.au.play(crate::audio::Sfx::Click);
                }
            }
        }
    }

    /// Picture of a unit of our own.
    pub fn pic(&self, k: UnitKind) -> M {
        M::of(k, civ_of(&self.w, self.me))
    }

    fn crowd(&mut self, cx: &mut Cx, q: R) {
        let cols = (q.w / 54.0) as usize;
        let room = cols * 2;
        if self.sel.len() <= room {
            let list: Vec<(Id, UnitKind, f32)> = self.sel.iter().filter_map(|i| self.w.units.get(*i)).map(|u| (u.id, u.kind, u.hp as f32 / u.max_hp as f32)).collect();
            for (i, (id, k, f)) in list.into_iter().enumerate() {
                let c = R::new(q.x + (i % cols) as f32 * 54.0, q.y + (i / cols) as f32 * 72.0, 50.0, 66.0);
                let hot = cx.hot(c);
                cx.ui.frame(c, if hot { CELL_HI } else { CELL }, if hot { OCHRE } else { LINE }, 4.0, 1.5);
                cx.icon(self.pic(k), R::new(c.x + 1.0, c.y + 1.0, 48.0, 48.0), WHITE);
                cx.bar(R::new(c.x + 5.0, c.y + 53.0, 40.0, 7.0), f, hp_color(f));
                if hot && cx.click {
                    cx.click = false;
                    if cx.shift {
                        self.sel.retain(|x| *x != id);
                    } else {
                        self.clear();
                        self.sel = vec![id];
                    }
                    return;
                }
            }
            return;
        }
        // Too many to show singly: one tile per kind.
        let mut kinds: Vec<(UnitKind, i32, i64, i64)> = Vec::new();
        for u in self.sel.iter().filter_map(|i| self.w.units.get(*i)) {
            match kinds.iter_mut().find(|k| k.0 == u.kind) {
                Some(k) => {
                    k.1 += 1;
                    k.2 += u.hp as i64;
                    k.3 += u.max_hp as i64;
                }
                None => kinds.push((u.kind, 1, u.hp as i64, u.max_hp as i64)),
            }
        }
        for (i, (k, n, hp, max)) in kinds.into_iter().enumerate() {
            let c = R::new(q.x + i as f32 * 92.0, q.y + 8.0, 86.0, 118.0);
            let hot = cx.hot(c);
            cx.ui.frame(c, if hot { CELL_HI } else { CELL }, if hot { OCHRE } else { LINE }, 4.0, 1.5);
            cx.icon(self.pic(k), R::new(c.x + 3.0, c.y + 1.0, 80.0, 80.0), WHITE);
            cx.center(Font::Bold, 21.0, c.x + 43.0, c.y + 76.0, BONE, &n.to_string());
            let f = hp as f32 / max as f32;
            cx.bar(R::new(c.x + 7.0, c.y + 104.0, 72.0, 7.0), f, hp_color(f));
            if hot && cx.click {
                cx.click = false;
                let w = &self.w;
                self.sel.retain(|x| w.units.get(*x).is_some_and(|u| u.kind == k));
                return;
            }
        }
    }

    fn grid(&mut self, cx: &mut Cx, go: &mut Vec<Go>) {
        if self.outcome.is_some() {
            return;
        }
        let cells = self.cells();
        if cells.is_empty() {
            return;
        }
        let [w, h] = cx.ui.size;
        let q = R::new(w - 384.0, h - 256.0, 372.0, 244.0);
        cx.banded(q);
        for s in 0..15 {
            cx.ui.frame(R::new(q.x + 11.0 + (s % 5) as f32 * 71.0, q.y + 24.0 + (s / 5) as f32 * 71.0, 66.0, 66.0), fade(INK, 0.45), fade(LINE, 0.25), 5.0, 1.0);
        }
        let have = self.stock();
        let mut fire = None;
        for c in cells {
            let b = R::new(q.x + 11.0 + (c.slot % 5) as f32 * 71.0, q.y + 24.0 + (c.slot / 5) as f32 * 71.0, 66.0, 66.0);
            cx.spot(&c.name, b);
            let hot = cx.hot(b);
            let poor = c.cost.is_some_and(|k| k.iter().zip(have).any(|(a, b)| *a > b));
            let off = c.block.is_some();
            cx.ui.frame(b, if c.on { TERRA } else if hot { CELL_HI } else { CELL }, if c.on || hot { OCHRE } else { LINE }, 5.0, if c.on { 2.5 } else { 1.5 });
            let tint = if off { [0.45, 0.42, 0.40, 0.45] } else if poor { [0.75, 0.55, 0.5, 0.7] } else { WHITE };
            cx.icon(c.icon, b.inset(3.0), tint);
            cx.text(Font::Bold, 15.0, b.x + 5.0, b.y + 2.0, if off { fade(DIM, 0.6) } else { OCHRE }, KEYS[c.slot].1);
            if !c.badge.is_empty() {
                let tw = cx.ui.width(Font::Bold, 16.0, &c.badge) + 10.0;
                cx.ui.fill(R::new(b.x + b.w - tw - 3.0, b.y + b.h - 23.0, tw, 20.0), fade(INK, 0.85), 4.0);
                cx.right(Font::Bold, 16.0, b.x + b.w - 8.0, b.y + b.h - 23.0, BONE, &c.badge);
            }
            if hot {
                cx.tip = Some(Tip { title: c.name.clone(), body: c.desc.clone(), cost: c.cost, why: c.block.clone() });
                if cx.click {
                    cx.click = false;
                    fire = Some(c);
                }
            }
        }
        if let Some(c) = fire {
            self.act(cx, c, go);
        }
    }

    fn tip(&mut self, cx: &mut Cx, t: Tip) {
        let [w, h] = cx.ui.size;
        let lines = cx.ui.wrap(Font::Body, 18.0, 340.0, &t.body);
        let th = 50.0 + lines.len() as f32 * 23.0 + if t.cost.is_some() { 34.0 } else { 0.0 } + if t.why.is_some() { 26.0 } else { 0.0 };
        // Tips for the top bar hang below it; the rest stack on the command grid.
        let q = if cx.m[1] < 70.0 { R::new((cx.m[0] - 60.0).clamp(12.0, w - 384.0), 68.0, 372.0, th) } else { R::new(w - 384.0, h - 264.0 - th, 372.0, th) };
        let over = cx.over;
        cx.panel(q);
        cx.over = over;
        let mut y = q.y + 10.0;
        cx.text(Font::Bold, 21.0, q.x + 16.0, y, OCHRE, &t.title);
        y += 30.0;
        for l in lines {
            cx.text(Font::Body, 18.0, q.x + 16.0, y, BONE, &l);
            y += 23.0;
        }
        if let Some(c) = t.cost {
            cx.cost(q.x + 12.0, y + 7.0, c, self.stock());
            y += 34.0;
        }
        if let Some(b) = t.why {
            cx.text(Font::Bold, 18.0, q.x + 16.0, y, BAD, &b);
        }
    }

    pub fn pause_menu(&mut self, cx: &mut Cx, go: &mut Vec<Go>) {
        let [w, h] = cx.ui.size;
        cx.ui.fill(R::new(0.0, 0.0, w, h), fade(INK, 0.45), 0.0);
        cx.over = true;
        let again = self.w.story.as_ref().map(|s| Go::Tell(s.tale, s.level));
        let hh = if again.is_some() { 732.0 } else { 666.0 };
        let q = R::new(w / 2.0 - 210.0, h / 2.0 - hh / 2.0, 420.0, hh);
        cx.banded(q);
        cx.center(Font::Title, 40.0, w / 2.0, q.y + 30.0, BONE, if self.net.is_some() { "Menu" } else { "Paused" });
        let mut y = q.y + 98.0;
        let live = self.outcome.is_none();
        for (label, on, act) in [
            ("Resume", true, None), ("Save Game", live, Some(Go::Save(Slot::New))), ("Load Game", true, Some(Go::To(Screen::Load))), ("Settings", true, Some(Go::To(Screen::Settings))),
            ("How to Play", true, Some(Go::To(Screen::Help))), ("The Archive", true, Some(Go::To(Screen::Archive))), ("Start Again", again.is_some(), again), ("Resign", live, None), ("Main Menu", true, Some(Go::Leave)),
        ] {
            if !on {
                continue;
            }
            if cx.button(R::new(q.x + 40.0, y, q.w - 80.0, 54.0), label, false) {
                match (label, act) {
                    ("Resume", _) => self.menu = false,
                    ("Resign", _) => {
                        self.cmds.push(Cmd::Resign);
                        self.menu = false;
                        self.paused = false;
                    }
                    (_, Some(a)) => go.push(a),
                    _ => {}
                }
            }
            y += 66.0;
        }
        if cx.key(super::KeyCode::Escape) || cx.key(super::KeyCode::F10) {
            self.menu = false;
        }
    }

    /// Result, totals and how the scores moved.
    pub fn ending(&mut self, cx: &mut Cx, go: &mut Vec<Go>) {
        let [w, h] = cx.ui.size;
        cx.ui.fill(R::new(0.0, 0.0, w, h), fade(INK, 0.5), 0.0);
        cx.over = true;
        let n = self.w.peoples() as usize;
        let rows = n as f32 * 34.0;
        let q = R::new(w / 2.0 - 600.0, h / 2.0 - 345.0 - rows / 2.0, 1200.0, 690.0 + rows);
        cx.banded(q);
        let won = self.outcome == Some(true);
        cx.text(Font::Title, 56.0, q.x + 36.0, q.y + 28.0, if won { OCHRE } else { BONE }, if won { "Victory" } else { "Defeat" });
        let why = match (won, self.w.winner, self.w.how) {
            (true, _, Some(Triumph::Temple)) => "Your Great Temple stood the test. Your name outlives the age.".to_string(),
            (true, _, Some(Triumph::Endured)) => "The old world has fallen, and your people still stand.".into(),
            (true, Some(p), _) if p != self.me || self.w.brother(p).is_some() => "No rival remains to you or to your brother king.".into(),
            (true, ..) => "No rival remains.".into(),
            (false, Some(p), Some(Triumph::Temple)) => format!("{} held a Great Temple to the end.", self.pname(p)),
            (false, Some(p), Some(Triumph::Endured)) => format!("{} came through the collapse stronger than you.", self.pname(p)),
            (false, ..) => "Your people are scattered.".into(),
        };
        cx.text(Font::Body, 21.0, q.x + 38.0, q.y + 98.0, DIM, &format!("{why}  Match time {}.", clock(self.w.tick)));
        let y = q.y + 142.0;
        let cols = [("Score", 420.0), ("Era", 560.0), ("Gathered", 690.0), ("Trained", 800.0), ("Defeated", 920.0), ("Lost", 1010.0), ("Razed", 1120.0)];
        for (t, x) in cols {
            cx.right(Font::Bold, 18.0, q.x + 40.0 + x, y, OCHRE, t);
        }
        for p in 0..n as u8 {
            let yy = y + 30.0 + p as f32 * 34.0;
            let pl = &self.w.players[p as usize];
            let v = [
                num(self.w.score(p) as i32), pl.era.name().trim_end_matches(" Bronze Age").trim_start_matches("Age of ").to_string(), num(pl.stats.gathered.iter().sum::<u32>() as i32),
                pl.stats.trained.to_string(), pl.stats.kills.to_string(), pl.stats.losses.to_string(), pl.stats.razed.to_string(),
            ];
            cx.ui.fill(R::new(q.x + 28.0, yy - 4.0, q.w - 56.0, 32.0), fade(INK, if p % 2 == 0 { 0.35 } else { 0.15 }), 3.0);
            cx.ui.frame(R::new(q.x + 38.0, yy + 5.0, 15.0, 15.0), series(p), INK, 3.0, 1.0);
            cx.text(Font::Bold, 19.0, q.x + 64.0, yy, BONE, &self.pname(p));
            for ((_, x), t) in cols.iter().zip(v) {
                cx.right(Font::Body, 19.0, q.x + 40.0 + x, yy, BONE, &t);
            }
        }
        let top = y + 52.0 + rows;
        self.score_chart(cx, R::new(q.x + 36.0, top, q.w - 72.0, q.y + q.h - 92.0 - top));
        let by = q.y + q.h - 72.0;
        if cx.button(R::new(q.x + q.w - 256.0, by, 220.0, 50.0), "Main Menu", true) {
            go.push(Go::Leave);
        }
        if cx.button(R::new(q.x + q.w - 496.0, by, 228.0, 50.0), "Keep Watching", false) {
            self.watching = true;
        }
        if cx.button(R::new(q.x + q.w - 716.0, by, 208.0, 50.0), "Watch Again", false) {
            go.push(Go::Rewatch);
        }
    }

    fn score_chart(&mut self, cx: &mut Cx, q: R) {
        cx.text(Font::Bold, 18.0, q.x, q.y, OCHRE, "Score over the match");
        let hist: Vec<&Vec<(u32, u16, u16, u32)>> = self.w.players.iter().take(self.w.peoples() as usize).map(|p| &p.stats.history).collect();
        let len = hist.iter().map(|h| h.len()).min().unwrap_or(0);
        if len < 2 {
            cx.text(Font::Body, 18.0, q.x, q.y + 30.0, DIM, "Too short a match to chart.");
            return;
        }
        let end = hist[0][len - 1].0.max(1) as f32;
        let peak = hist.iter().flat_map(|h| h.iter().map(|r| r.3)).max().unwrap_or(1).max(1) as f32;
        let step = [50.0, 100.0, 200.0, 250.0, 500.0, 1000.0, 2000.0, 2500.0, 5000.0].into_iter().find(|s| peak / s <= 4.0).unwrap_or(10_000.0);
        let max = (peak / step).ceil() * step;
        let p = R::new(q.x + 56.0, q.y + 34.0, q.w - 56.0 - 190.0, q.h - 62.0);
        let mut v = 0.0;
        while v <= max + 0.5 {
            let y = p.y + p.h * (1.0 - v / max);
            cx.ui.line([p.x, y], [p.x + p.w, y], 1.0, fade(DIM, if v == 0.0 { 0.5 } else { 0.16 }));
            cx.right(Font::Body, 16.0, p.x - 10.0, y - 10.0, DIM, &num(v as i32));
            v += step;
        }
        let mins = end / TPS as f32 / 60.0;
        let every = [1.0, 2.0, 5.0, 10.0, 15.0, 30.0].into_iter().find(|s| mins / s <= 8.0).unwrap_or(60.0);
        let mut t = 0.0;
        while t <= mins {
            cx.center(Font::Body, 16.0, p.x + p.w * t / mins, p.y + p.h + 6.0, DIM, &if t == 0.0 { "0 min".into() } else { format!("{t:.0}") });
            t += every;
        }
        let at = |i: usize, h: &[(u32, u16, u16, u32)]| [p.x + p.w * h[i].0 as f32 / end, p.y + p.h * (1.0 - h[i].3 as f32 / max)];
        let jump = len.div_ceil(220);
        for (k, h) in hist.iter().enumerate() {
            let mut a = at(0, h);
            for i in (jump..len).step_by(jump).chain([len - 1]) {
                let b = at(i, h);
                cx.ui.line(a, b, 2.0, series(k as u8));
                a = b;
            }
        }
        // Names at the line ends, pushed apart where they would collide.
        let mut ends: Vec<(f32, u8)> = hist.iter().enumerate().map(|(k, h)| (at(len - 1, h)[1], k as u8)).collect();
        ends.sort_by(|a, b| a.0.total_cmp(&b.0));
        for i in 1..ends.len() {
            ends[i].0 = ends[i].0.max(ends[i - 1].0 + 21.0);
        }
        let over = ends.last().map(|e| (e.0 - (p.y + p.h)).max(0.0)).unwrap_or(0.0);
        for (y, k) in ends {
            cx.ui.fill(R::new(p.x + p.w + 12.0, y - over - 5.0, 10.0, 10.0), series(k), 3.0);
            cx.text(Font::Body, 17.0, p.x + p.w + 28.0, y - over - 11.0, BONE, &self.pname(k));
        }
        if R::new(p.x, p.y - 10.0, p.w, p.h + 20.0).has(cx.m) {
            let want = (cx.m[0] - p.x) / p.w * end;
            let i = (0..len).min_by_key(|i| (hist[0][*i].0 as f32 - want).abs() as u32).unwrap_or(0);
            let x = at(i, hist[0])[0];
            cx.ui.line([x, p.y], [x, p.y + p.h], 1.0, fade(BONE, 0.6));
            let mut rows: Vec<(u32, u8)> = hist.iter().enumerate().map(|(k, h)| (h[i].3, k as u8)).collect();
            rows.sort_by_key(|r| std::cmp::Reverse(r.0));
            for (_, k) in &rows {
                let c = at(i, hist[*k as usize]);
                cx.ui.frame(R::new(c[0] - 5.0, c[1] - 5.0, 10.0, 10.0), series(*k), INK, 5.0, 2.0);
            }
            let b = R::new(if x > p.x + p.w / 2.0 { x - 252.0 } else { x + 14.0 }, p.y, 238.0, 36.0 + rows.len() as f32 * 23.0);
            cx.ui.frame(b, PANEL_LO, LINE, 5.0, 1.0);
            cx.text(Font::Bold, 17.0, b.x + 12.0, b.y + 6.0, OCHRE, &clock(hist[0][i].0));
            for (j, (s, k)) in rows.into_iter().enumerate() {
                let y = b.y + 30.0 + j as f32 * 23.0;
                cx.ui.fill(R::new(b.x + 12.0, y + 5.0, 10.0, 10.0), series(k), 3.0);
                cx.text(Font::Body, 17.0, b.x + 30.0, y, BONE, &self.pname(k));
                cx.right(Font::Bold, 17.0, b.x + b.w - 12.0, y, BONE, &num(s as i32));
            }
        }
    }
}

/// F3: where the time goes.
pub fn timings(cx: &mut Cx, r: &World3d, g: &Gpu, ms: &[f32; 120], cpu: f32, game: Option<&Game>) {
    let mut s = *ms;
    s.sort_by(f32::total_cmp);
    let avg = s.iter().sum::<f32>() / 120.0;
    let mut l = vec![
        g.name.clone(),
        format!("{:.0} frames/s   {avg:.2} ms average   {:.2} ms worst of 120", 1000.0 / avg.max(0.001), s[119]),
        format!("processor {cpu:.2} ms   rules {:.2} ms a step", game.map(|g| g.tick_ms).unwrap_or(0.0)),
        format!("graphics {:.2} ms", r.ms.iter().sum::<f32>()),
    ];
    for (n, v) in PASSES.iter().zip(r.ms) {
        l.push(format!("   {n} {v:.2}"));
    }
    l.push(format!("land drawn at {} x {}", r.grain[0], r.grain[1]));
    l.push(format!("{} models   {} units", r.drawn, game.map(|g| g.w.units.len()).unwrap_or(0)));
    let w = l.iter().map(|t| cx.ui.width(Font::Body, 16.0, t)).fold(0.0, f32::max) + 28.0;
    cx.ui.fill(R::new(12.0, 70.0, w, 16.0 + l.len() as f32 * 21.0), fade(INK, 0.82), 4.0);
    for (i, t) in l.iter().enumerate() {
        cx.text(Font::Body, 16.0, 26.0, 78.0 + i as f32 * 21.0, BONE, t);
    }
}
