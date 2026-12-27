//! Dealings with other kings: letters as they arrive, and the envoys sent in return.

use super::KeyCode;
use super::cx::*;
use super::game::*;
use crate::audio::Sfx;
use crate::render::models::{Id as M, Prop};
use crate::render::ui::*;
use cc_sim::*;

/// How long a letter that needs no answer stays open, in seconds.
const OPEN: f32 = 8.0;

/// Letters in the manner of the time, in the game's own words.
fn wording(l: Letter) -> String {
    match l {
        Letter::Offer => "With me it is well. May it be well with you, with your house, your horses and your chariots. Let there be good brotherhood between us, and let your enemy be my enemy.".into(),
        Letter::Gift(r, n) => format!("I have sent my brother {n} {} as a gift of greeting. Whatever my brother needs, let him write to me.", r.name().to_lowercase()),
        Letter::Decline => "Why do you write to me of brotherhood? Were we born of one mother?".into(),
        Letter::Sworn => "The tablet is sealed. From this day your enemy is my enemy, and my gates stand open to you.".into(),
        Letter::Renounce => "I take back my oath. Call your people home before our armies meet.".into(),
        Letter::Parted => "There is no oath between us now.".into(),
        Letter::Shut => "No merchant of mine shall go to you, and no ship of yours shall pass along my shore. My brother has given his word on it as well.".into(),
        Letter::Opened => "Let the merchants go to and fro between us again.".into(),
    }
}
fn temper(r: i32) -> (&'static str, Rgba) {
    match r {
        ..=-50 => ("Hates you", BAD),
        -49..=-15 => ("Resents you", BAD),
        -14..=14 => ("Indifferent", DIM),
        15..=39 => ("Well disposed", GOOD),
        _ => ("Calls you brother", GOOD),
    }
}

impl Game {
    pub fn hear_letter(&mut self, from: u8, to: u8, what: Letter, au: &mut crate::audio::Audio) {
        let me = self.me;
        if to != me && from != me {
            // The world hears of treaties, not of gifts and refusals.
            match what {
                Letter::Sworn => self.note(format!("{} and {} have sworn a treaty", self.pname(from), self.pname(to)), OCHRE),
                Letter::Renounce => self.note(format!("{} breaks with {}", self.pname(from), self.pname(to)), OCHRE),
                Letter::Shut if self.w.friends(me, from) => self.note(format!("Your brother closes the roads to the {}, and you with him", self.pname(to)), OCHRE),
                Letter::Shut => self.note(format!("{} closes the roads to {}", self.pname(from), self.pname(to)), OCHRE),
                _ => {}
            }
            return;
        }
        let other = if from == me { to } else { from };
        let who = self.pname(other);
        match what {
            Letter::Gift(r, n) if to == me => self.note(format!("{who} send you {n} {}", r.name().to_lowercase()), GOOD),
            Letter::Sworn => self.note(format!("You have a treaty with the {who}"), GOOD),
            Letter::Renounce => self.note(format!("The treaty with the {who} ends in {}", clock(court::NOTICE)), BAD),
            Letter::Parted => self.note(format!("The peace with the {who} is over"), BAD),
            Letter::Shut if to == me => self.note(format!("The {who} close the roads: your merchants bring {}% less", 100 - court::SHUT_OUT), BAD),
            Letter::Shut => self.note(format!("The roads are closed to the {who} for {}", clock(court::EMBARGO)), GOOD),
            Letter::Opened if to == me => self.note("The roads are open to your merchants again", GOOD),
            Letter::Opened => self.note(format!("The roads are open to the {who} again"), OCHRE),
            _ => {}
        }
        au.play(match what {
            Letter::Gift(..) => Sfx::Trade,
            Letter::Offer => Sfx::Ready,
            Letter::Sworn | Letter::Opened => Sfx::Learned,
            Letter::Decline => Sfx::Deny,
            Letter::Renounce | Letter::Parted => Sfx::Alarm,
            Letter::Shut => if to == me { Sfx::Alarm } else { Sfx::Learned },
        });
        // Gifts are too many to read a letter with each; the first from a king says enough.
        let read = match what {
            Letter::Gift(..) => from != me && self.greeted & 1 << from == 0,
            Letter::Sworn => true,
            Letter::Decline | Letter::Renounce | Letter::Shut => from != me,
            Letter::Offer | Letter::Parted | Letter::Opened => false,
        };
        if read {
            self.greeted |= 1 << other;
            self.letters.push((other, what));
        }
    }

    /// The letter on top of the pile. An offer waits for an answer; the rest close by themselves.
    pub fn letter(&mut self, cx: &mut Cx) {
        if self.outcome.is_some() {
            return;
        }
        let offer = self.w.court.offers.iter().find(|o| o.to == self.me).map(|o| (o.from, o.until));
        let Some((from, what)) = offer.map(|o| (o.0, Letter::Offer)).or(self.letters.first().copied()) else { return };
        if self.letter_at.is_none_or(|l| l.0 != (from, what)) {
            self.letter_at = Some(((from, what), cx.time));
        }
        let age = cx.time - self.letter_at.unwrap().1;
        let a = if offer.is_some() { age / 0.25 } else { (age / 0.25).min((OPEN - age) / 0.5) }.clamp(0.0, 1.0);
        let lines = cx.ui.wrap(Font::Body, 20.0, 560.0, &wording(what));
        let hh = (54.0 + lines.len() as f32 * 26.0).max(116.0) + if offer.is_some() { 56.0 } else { 0.0 };
        let top = if self.w.fall.is_some() { 166.0 } else if self.w.monument.is_some() { 116.0 } else { 72.0 };
        let q = R::new(cx.ui.size[0] / 2.0 - 360.0, top - 14.0 * (1.0 - a), 720.0, hh);
        cx.ui.fill(R::new(q.x + 3.0, q.y + 5.0, q.w, q.h), fade(INK, 0.35 * a), 8.0);
        cx.ui.frame(q, fade(PANEL_LO, a), fade(OCHRE, a), 6.0, 1.5);
        cx.over |= q.has(cx.m);
        cx.spot("Letter", q);
        let civ = self.w.players[from as usize].civ;
        cx.ui.frame(R::new(q.x + 10.0, q.y + 10.0, 96.0, 96.0), fade(CELL, a), fade(super::hud::livery(&self.w, from), a), 5.0, 2.0);
        cx.icon(M::of(UnitKind::King, Some(civ)), R::new(q.x + 12.0, q.y + 12.0, 92.0, 92.0), fade(WHITE, a));
        cx.icon(M::Prop(Prop::Tablet), R::new(q.x + q.w - 58.0, q.y + 6.0, 48.0, 48.0), fade(WHITE, a));
        cx.text(Font::Bold, 20.0, q.x + 124.0, q.y + 12.0, fade(OCHRE, a), &format!("From the king of the {}", civ.name()));
        for (k, t) in lines.iter().enumerate() {
            cx.text(Font::Body, 20.0, q.x + 124.0, q.y + 40.0 + k as f32 * 26.0, fade(BONE, a), t);
        }
        if let Some((_, until)) = offer {
            let y = q.y + q.h - 56.0;
            if cx.button(R::new(q.x + 124.0, y, 190.0, 44.0), "Swear a treaty", true) {
                self.cmds.push(Cmd::Treaty { with: from });
            }
            if cx.button(R::new(q.x + 326.0, y, 130.0, 44.0), "Refuse", false) {
                self.cmds.push(Cmd::Decline { from });
            }
            cx.text(Font::Body, 17.0, q.x + 474.0, y + 11.0, DIM, &format!("The envoy waits {}", clock(until.saturating_sub(self.w.tick))));
            return;
        }
        let done = cx.hot(q) && cx.click;
        if done {
            cx.click = false;
        }
        if done || age > OPEN {
            self.letters.remove(0);
            self.letter_at = None;
        }
    }

    /// What can be sent to the king whose name was clicked in the score list, hung below it.
    pub fn envoys(&mut self, cx: &mut Cx, top: f32) {
        let Some(p) = self.envoy.filter(|p| !self.w.players[*p as usize].defeated && self.outcome.is_none()) else {
            self.envoy = None;
            return;
        };
        if cx.key(KeyCode::Escape) {
            self.envoy = None;
            return;
        }
        let me = self.me;
        let q = R::new(cx.ui.size[0] - 372.0, top, 360.0, 300.0);
        cx.panel(q);
        cx.spot("Envoys", q);
        let pl = &self.w.players[p as usize];
        cx.ui.frame(R::new(q.x + 12.0, q.y + 12.0, 80.0, 80.0), CELL, super::hud::livery(&self.w, p), 5.0, 2.0);
        cx.icon(M::of(UnitKind::King, Some(pl.civ)), R::new(q.x + 14.0, q.y + 14.0, 76.0, 76.0), WHITE);
        let x = q.x + 106.0;
        cx.text(Font::Title, 25.0, x, q.y + 10.0, BONE, &self.pname(p));
        let friend = self.w.friends(me, p);
        let brother = self.w.brother(p).filter(|b| *b != me);
        let state = match (friend, brother) {
            (true, _) => match self.w.parting(me, p) {
                Some(at) => format!("Treaty ends in {}", clock(at.saturating_sub(self.w.tick))),
                None => "Bound to you by treaty".into(),
            },
            (_, Some(b)) => format!("Sworn to {}", self.pname(b)),
            _ => pl.era.name().into(),
        };
        cx.text(Font::Body, 18.0, x, q.y + 42.0, if friend { GOOD } else { DIM }, &state);
        let r = self.w.regard(p, me);
        let (word, c) = temper(r);
        cx.text(Font::Bold, 18.0, x, q.y + 67.0, c, word);
        // From hatred on the left to friendship on the right.
        let b = R::new(x + 160.0, q.y + 74.0, 82.0, 9.0);
        cx.ui.frame(b, INK, LINE, 2.0, 1.0);
        let k = (r as f32 / 100.0).clamp(-1.0, 1.0) * (b.w / 2.0 - 1.0);
        cx.ui.fill(R::new(b.x + b.w / 2.0 + k.min(0.0), b.y + 1.0, k.abs().max(2.0), b.h - 2.0), c, 1.0);

        let ready = self.w.can_write(me, p);
        let n = if cx.shift { court::GIFT * 5 } else { court::GIFT };
        cx.text(Font::Bold, 18.0, q.x + 14.0, q.y + 106.0, OCHRE, "Send a gift");
        for res in Res::ALL {
            let i = res as usize;
            let c = R::new(q.x + 14.0 + i as f32 * 84.0, q.y + 132.0, 78.0, 52.0);
            let can = ready.is_ok() && self.stock()[i] >= n;
            cx.spot(&format!("Give {}", res.name().to_lowercase()), c);
            let hot = cx.hot(c);
            cx.ui.frame(c, if hot && can { CELL_HI } else { CELL }, if hot && can { OCHRE } else { LINE }, 5.0, 1.5);
            cx.icon(res_icon(res), R::new(c.x + 2.0, c.y + 8.0, 36.0, 36.0), if can { WHITE } else { fade(WHITE, 0.4) });
            cx.text(Font::Bold, 18.0, c.x + 38.0, c.y + 14.0, if can { BONE } else { DIM }, &n.to_string());
            if hot {
                cx.tip = Some(Tip { title: format!("Send {n} {}", res.name().to_lowercase()), body: "Gifts win a king over, copper most of all. Hold Shift to send five times as much.".into(), cost: None, why: ready.err().map(no_text) });
                if cx.click {
                    cx.click = false;
                    if can {
                        self.cmds.push(Cmd::Gift { to: p, res, n });
                    } else {
                        cx.au.play(Sfx::Deny);
                    }
                }
            }
        }
        let y = q.y + 200.0;
        // Who has a brother already needs no second, but can ask more of the first.
        let sworn = !friend && self.w.brother(me).is_some();
        let ban = self.w.shutting(me).filter(|e| e.to == p);
        let why = match () {
            _ if friend || ban.is_some() => None,
            _ if sworn => self.w.can_shut(me, p).err(),
            _ => self.w.can_swear(me, p).err().or(ready.err()),
        };
        let wide = R::new(q.x + 14.0, y, q.w - 28.0, 46.0);
        if friend && self.w.parting(me, p).is_none() {
            if cx.button(wide, "Call off the treaty", false) {
                self.cmds.push(Cmd::Renounce { with: p });
            }
        } else if friend {
        } else if let Some(e) = ban {
            cx.center(Font::Bold, 19.0, q.x + q.w / 2.0, y + 11.0, OCHRE, &format!("Roads closed to them for {}", clock(e.until.saturating_sub(self.w.tick))));
        } else if sworn {
            if cx.button(wide, "Close the roads to them", why.is_none()) {
                match why {
                    None => self.cmds.push(Cmd::Embargo { on: p }),
                    Some(_) => cx.au.play(Sfx::Deny),
                }
            }
        } else if self.w.offered(me, p) {
            cx.center(Font::Bold, 19.0, q.x + q.w / 2.0, y + 11.0, OCHRE, "Your envoy waits for an answer");
        } else if cx.button(wide, "Offer a treaty", why.is_none()) {
            match why {
                None => self.cmds.push(Cmd::Treaty { with: p }),
                Some(_) => cx.au.play(Sfx::Deny),
            }
        }
        let line = match why {
            Some(w) => no_text(w),
            None if friend => "Brothers share what they see, open their gates and win together. Merchants of both earn more.".into(),
            None if ban.is_some() => format!("Their merchants bring {}% less. Yours and your brother's lose the 15% a treaty adds.", 100 - court::SHUT_OUT),
            None if sworn => format!("Their merchants bring {}% less for {}, but the treaty adds nothing to yours meanwhile.", 100 - court::SHUT_OUT, clock(court::EMBARGO)),
            None => "Brothers do not fight, share what they see and win together. Each king may have one.".into(),
        };
        cx.para(16.0, q.x + 14.0, y + 54.0, q.w - 28.0, if why.is_some() { BAD } else { DIM }, &line);
    }
}
