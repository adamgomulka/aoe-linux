//! Immediate-mode widgets in the game's own style: fired clay, painted bands, bone text.

use super::Screen;
use super::store::Slot;
use crate::audio::{Audio, Sfx};
use crate::render::{gpu::Gpu, models, ui::*};
use cc_sim::*;
use std::path::PathBuf;
use winit::keyboard::KeyCode;

pub const INK: Rgba = rgb(0x1a100c);
pub const PANEL: Rgba = fade(rgb(0x2b1a13), 0.95);
pub const PANEL_LO: Rgba = fade(rgb(0x1e120d), 0.96);
pub const CELL: Rgba = rgb(0x3a241a);
pub const CELL_HI: Rgba = rgb(0x573524);
pub const LINE: Rgba = rgb(0x8f4a2d);
pub const TERRA: Rgba = rgb(0xb65a35);
pub const BONE: Rgba = rgb(0xf1e4c8);
pub const DIM: Rgba = rgb(0xb8a184);
pub const OCHRE: Rgba = rgb(0xe6b450);
pub const BAD: Rgba = rgb(0xf07355);
pub const GOOD: Rgba = rgb(0x9cc07a);
pub const WHITE: Rgba = [1.0; 4];

/// Screen changes and other requests a widget can make.
#[derive(Clone, PartialEq, Debug)]
pub enum Go {
    To(Screen),
    /// Open the Archive at this page.
    LookUp(super::archive::Entry),
    Back,
    Begin,
    /// Play a story.
    Tell(Tale, Difficulty),
    /// Leave for the page of stories, with this one open.
    Choose(Tale),
    /// Remember that a story was won.
    Won(Tale, Difficulty),
    Leave,
    Quit,
    Apply,
    Save(Slot),
    Load(PathBuf),
    LoadQuick,
    Forget(PathBuf),
    /// Put the match that has just ended with those that can be watched again.
    Shelve,
    /// Watch the match that has just ended, or one from the shelf.
    Rewatch,
    Watch(PathBuf),
}

pub struct Tip {
    pub title: String,
    pub body: String,
    pub cost: Option<Cost>,
    pub why: Option<String>,
}

pub struct Cx<'a> {
    pub g: &'a Gpu,
    pub ui: &'a mut Ui,
    pub au: &'a mut Audio,
    pub spots: &'a mut Vec<(String, R)>,
    pub m: [f32; 2],
    pub click: bool,
    pub rclick: bool,
    pub up: bool,
    pub held: [bool; 3],
    pub wheel: f32,
    pub keys: Vec<KeyCode>,
    /// Letters typed, as the keyboard's own layout has them.
    pub typed: String,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    /// Pointer is on a panel, so the world ignores it.
    pub over: bool,
    /// Widgets draw but do not react (something modal is on top).
    pub mute: bool,
    pub tip: Option<Tip>,
    pub time: f32,
}

impl Cx<'_> {
    pub fn key(&mut self, k: KeyCode) -> bool {
        if self.mute {
            return false;
        }
        match self.keys.iter().position(|x| *x == k) {
            Some(i) => {
                self.keys.remove(i);
                true
            }
            None => false,
        }
    }
    pub fn text(&mut self, f: Font, size: f32, x: f32, y: f32, c: Rgba, t: &str) -> f32 {
        self.ui.text(self.g, f, size, x, y, c, t)
    }
    pub fn center(&mut self, f: Font, size: f32, x: f32, y: f32, c: Rgba, t: &str) {
        self.ui.center(self.g, f, size, x, y, c, t);
    }
    pub fn right(&mut self, f: Font, size: f32, x: f32, y: f32, c: Rgba, t: &str) {
        self.ui.right(self.g, f, size, x, y, c, t);
    }
    pub fn para(&mut self, size: f32, x: f32, y: f32, w: f32, c: Rgba, t: &str) -> f32 {
        let mut y = y;
        for l in self.ui.wrap(Font::Body, size, w, t) {
            self.text(Font::Body, size, x, y, c, &l);
            y += size * 1.28;
        }
        y
    }
    pub fn hot(&self, r: R) -> bool {
        !self.mute && r.has(self.m)
    }
    pub fn panel(&mut self, r: R) {
        self.over |= r.has(self.m);
        self.ui.fill(R::new(r.x + 3.0, r.y + 5.0, r.w, r.h), fade(INK, 0.35), 8.0);
        self.ui.frame(r, PANEL, LINE, 6.0, 2.0);
        self.ui.gradient(r.inset(3.0), fade(CELL_HI, 0.18), fade(INK, 0.30));
    }
    /// Panel with a painted band along its top edge.
    pub fn banded(&mut self, r: R) {
        self.panel(r);
        self.ui.band(R::new(r.x + 3.0, r.y + 3.0, r.w - 6.0, 12.0), TERRA, INK);
    }
    /// Remember a widget so tests can find it by name.
    pub fn spot(&mut self, name: &str, r: R) {
        if !self.mute {
            self.spots.push((name.to_string(), r));
        }
    }
    pub fn button(&mut self, r: R, label: &str, on: bool) -> bool {
        self.spot(label, r);
        let hot = self.hot(r);
        self.over |= r.has(self.m);
        let (bg, edge) = if on { (TERRA, OCHRE) } else if hot { (CELL_HI, OCHRE) } else { (CELL, LINE) };
        self.ui.frame(r, bg, edge, 5.0, 1.5);
        let size = (r.h * 0.46).min(24.0);
        self.center(Font::Bold, size, r.x + r.w / 2.0, r.y + (r.h - size * 1.22) / 2.0, if on || hot { WHITE } else { BONE }, label);
        let hit = hot && self.click;
        if hit {
            self.au.play(Sfx::Click);
            self.click = false;
        }
        hit
    }
    /// Horizontal 0..1 slider; returns true when changed.
    pub fn slider(&mut self, r: R, name: &str, v: &mut f32) -> bool {
        self.spot(name, r);
        self.ui.frame(R::new(r.x, r.y + r.h / 2.0 - 4.0, r.w, 8.0), INK, LINE, 4.0, 1.0);
        self.ui.fill(R::new(r.x, r.y + r.h / 2.0 - 4.0, r.w * *v, 8.0), TERRA, 4.0);
        let k = R::new(r.x + r.w * *v - 9.0, r.y + r.h / 2.0 - 11.0, 18.0, 22.0);
        self.ui.frame(k, if self.hot(r) { OCHRE } else { BONE }, INK, 5.0, 1.5);
        if self.hot(r) && self.held[0] {
            let n = ((self.m[0] - r.x) / r.w).clamp(0.0, 1.0);
            let n = (n * 20.0).round() / 20.0;
            if n != *v {
                *v = n;
                return true;
            }
        }
        false
    }
    pub fn bar(&mut self, r: R, v: f32, c: Rgba) {
        self.ui.frame(r, INK, fade(INK, 0.9), 2.0, 0.0);
        let i = r.inset(1.0);
        self.ui.fill(R::new(i.x, i.y, i.w * v.clamp(0.0, 1.0), i.h), c, 1.5);
    }
    pub fn icon(&mut self, id: models::Id, r: R, tint: Rgba) {
        self.ui.icon(id, r, tint);
    }
    /// Cost as icon-number pairs. Returns the width used.
    pub fn cost(&mut self, x: f32, y: f32, c: Cost, have: Cost) -> f32 {
        let mut cx = x;
        for r in Res::ALL {
            let n = c[r as usize];
            if n > 0 {
                self.icon(res_icon(r), R::new(cx, y - 3.0, 26.0, 26.0), WHITE);
                cx += 27.0;
                cx += self.text(Font::Bold, 18.0, cx, y, if have[r as usize] >= n { BONE } else { BAD }, &n.to_string()) + 12.0;
            }
        }
        cx - x
    }
}

pub fn res_icon(r: Res) -> models::Id {
    models::Id::Prop([models::Prop::Food, models::Prop::Timber, models::Prop::Clay, models::Prop::Metal][r as usize])
}
pub fn hp_color(f: f32) -> Rgba {
    if f > 0.6 { rgb(0x86b85e) } else if f > 0.3 { rgb(0xe2ab3e) } else { rgb(0xe05a3c) }
}
pub fn clock(ticks: u32) -> String {
    let s = ticks / TPS;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}
pub fn no_text(n: No) -> String {
    match n {
        No::Era(e) => format!("Needs the {}", e.name()),
        No::People => "Belongs to another people".into(),
        No::Inland => "A Harbour needs a shore with open water beside it".into(),
        No::Blocked => "Something is in the way".into(),
        No::Unexplored => "Explore this ground first".into(),
        No::Housing => "Build more Houses".into(),
        No::Known => "Already known".into(),
        No::Needs(t) => format!("Needs {}", t.def().name),
        No::Buildings => "Needs more kinds of building from this era".into(),
        No::Busy => "Already under way".into(),
        No::Last => "The final era has been reached".into(),
        No::Roads => "No road leads abroad from this land".into(),
        No::Envoys => "No envoys go there".into(),
        No::Quarter => "Envoys travel with merchants. Build a Merchants' Quarter".into(),
        No::Sworn => "You already have a treaty, and nobody keeps two".into(),
        No::Taken => "They are sworn to another".into(),
        No::Brother => "That takes two: swear a treaty with somebody first".into(),
        No::Shut => "One ban at a time: wait until the last is lifted".into(),
        No::Alone => "Nobody else is left to stand against".into(),
    }
}
