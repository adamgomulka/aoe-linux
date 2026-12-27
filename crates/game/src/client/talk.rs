//! What players of the same match say to each other.

use super::cx::*;
use super::game::Game;
use super::hud::livery;
use super::KeyCode;
use crate::audio::{Audio, Sfx};
use crate::net::{BREATH, Word, legible};
use crate::render::ui::{Font, R};
use cc_sim::V2;

impl Game {
    fn has_ally(&self) -> bool {
        (0..self.w.peoples()).any(|p| p != self.me && self.w.friends(self.me, p) && self.w.ais[p as usize].is_none())
    }
    /// While someone writes, the letters are not orders.
    pub fn write(&mut self, cx: &mut Cx) {
        if self.net.is_none() || self.menu {
            self.speech = None;
            return;
        }
        let enter = |k: &KeyCode| matches!(k, KeyCode::Enter | KeyCode::NumpadEnter);
        let Some((mut text, mut all)) = self.speech.take() else {
            if cx.keys.iter().any(enter) {
                cx.keys.clear();
                // Between allies it is mostly for the ally.
                self.speech = Some((String::new(), !self.has_ally()));
            }
            return;
        };
        let room = BREATH.saturating_sub(text.chars().count());
        text.extend(cx.typed.chars().filter(|c| legible(*c)).take(room));
        let keep = |k: &KeyCode| matches!(k, KeyCode::F3 | KeyCode::F11 | KeyCode::F12);
        for k in std::mem::take(&mut cx.keys) {
            match k {
                KeyCode::Escape => return,
                KeyCode::Backspace => { text.pop(); }
                KeyCode::Tab => all = !all || !self.has_ally(),
                k if enter(&k) => {
                    let text = text.trim().to_string();
                    if !text.is_empty() {
                        let me = self.me;
                        self.tell(me, &text, all);
                        if let Some(n) = &mut self.net {
                            n.speak(&self.w, Word::Text(text), all);
                        }
                    }
                    return;
                }
                k if keep(&k) => cx.keys.push(k),
                _ => {}
            }
        }
        self.speech = Some((text, all));
    }
    /// The line being written.
    pub fn slate(&self, cx: &mut Cx) {
        let Some((text, all)) = &self.speech else { return };
        let [w, h] = cx.ui.size;
        let to = if *all { "To everyone:" } else { "To your allies:" };
        let (head, body) = (cx.ui.width(Font::Bold, 21.0, to) + 12.0, cx.ui.width(Font::Body, 21.0, text));
        let wide = (head + body + 60.0).max(620.0).min(w - 40.0);
        let r = R::new((w - wide) / 2.0, h - 300.0, wide, 74.0);
        cx.panel(r);
        cx.text(Font::Bold, 21.0, r.x + 18.0, r.y + 11.0, OCHRE, to);
        cx.text(Font::Body, 21.0, r.x + 18.0 + head, r.y + 11.0, BONE, text);
        if cx.time.fract() < 0.6 {
            cx.ui.fill(R::new(r.x + 20.0 + head + body, r.y + 11.0, 2.0, 25.0), BONE, 0.0);
        }
        let hint = if self.has_ally() { "Enter sends it, Tab changes who hears it, Esc lets it be" } else { "Enter sends it, Esc lets it be" };
        cx.text(Font::Body, 16.0, r.x + 18.0, r.y + 43.0, DIM, hint);
    }
    /// Put someone's words with the other notes, for a little longer than those.
    fn tell(&mut self, from: u8, text: &str, all: bool) {
        let who = if from == self.me { "You".to_string() } else { self.pname(from) };
        let color = livery(&self.w, from).map(|c| c * 0.55 + 0.45);
        self.note(format!("{who}{}: {text}", if all { "" } else { " (to allies)" }), color);
        if let Some(n) = self.notes.last_mut() {
            n.born += 8.0;
        }
    }
    /// Word from another player.
    pub fn told(&mut self, from: u8, word: Word, all: bool, au: &mut Audio) {
        match word {
            Word::Text(t) => {
                self.tell(from, &t, all);
                au.play(Sfx::Select);
            }
            Word::Look(at) => {
                self.looks.push((at, self.now, from));
                self.note(format!("{}: look here! Space takes you there.", self.pname(from)), livery(&self.w, from).map(|c| c * 0.55 + 0.45));
                au.play(Sfx::Ready);
            }
        }
    }
    /// Show allies a place.
    pub fn point(&mut self, cx: &mut Cx, at: V2) {
        if !self.has_ally() {
            cx.au.play(Sfx::Deny);
            return self.note("You have no ally here to show it to", BAD);
        }
        // Not a dozen times in a row.
        if self.looks.iter().filter(|l| l.2 == self.me && self.now - l.1 < 2.0).count() >= 2 {
            return;
        }
        self.looks.push((at, self.now, self.me));
        cx.au.play(Sfx::Order);
        if let Some(n) = &mut self.net {
            n.speak(&self.w, Word::Look(at), false);
        }
    }
}
