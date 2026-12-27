//! Kings and their envoys: gifts, treaties and grudges.
//!
//! Every people keeps a regard for every other, from -100 to 100. Gifts raise it, blood lowers
//! it, and time wears it away. Two peoples may swear a treaty: they stop fighting, open their
//! gates, share what they see and win together. Nobody has more than one such brother, and two
//! who are alone in the world cannot swear at all, for then there would be nobody left to beat.

use crate::TPS;
use crate::defs::*;
use crate::world::*;
use serde::{Deserialize, Serialize};

/// How long an offer stands.
pub const OFFER: u32 = 60 * TPS;
/// How long peace lasts once a treaty has been called off.
pub const NOTICE: u32 = 45 * TPS;
/// How long two brothers keep a rival's merchants out, and what is left of their trade in percent.
pub const EMBARGO: u32 = 240 * TPS;
pub const SHUT_OUT: i32 = 70;
/// The usual gift.
pub const GIFT: i32 = 100;

/// An envoy's errand that ends at a certain tick.
#[derive(Copy, Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Errand {
    pub from: u8,
    pub to: u8,
    pub until: u32,
}
impl Errand {
    fn joins(&self, a: u8, b: u8) -> bool {
        (self.from, self.to) == (a, b) || (self.from, self.to) == (b, a)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Court {
    /// What each people thinks of each other, row by row. Empty until anyone thinks anything.
    regard: Vec<i16>,
    pub offers: Vec<Errand>,
    /// Treaties called off, which hold a little longer.
    pub ending: Vec<Errand>,
    /// No envoys in this match.
    pub closed: bool,
}

/// What a letter from one king to another says.
#[derive(Copy, Clone, PartialEq, Debug)]
pub enum Letter {
    Gift(Res, i32),
    Offer,
    Decline,
    Sworn,
    Renounce,
    /// The treaty is over, and so is the peace.
    Parted,
    /// The roads are closed to your merchants, and are open again.
    Shut,
    Opened,
}

impl World {
    pub fn regard(&self, of: u8, about: u8) -> i32 {
        self.court.regard.get(of as usize * self.peoples() as usize + about as usize).map_or(0, |r| *r as i32)
    }
    pub(crate) fn feel(&mut self, who: u8, about: u8, by: i32) {
        let n = self.peoples();
        if who >= n || about >= n || who == about || self.story.is_some() {
            return;
        }
        self.court.regard.resize(n as usize * n as usize, 0);
        let r = &mut self.court.regard[who as usize * n as usize + about as usize];
        *r = (*r as i32 + by).clamp(-100, 100) as i16;
    }
    fn alive(&self, p: u8) -> bool {
        p < self.peoples() && !self.players[p as usize].defeated
    }
    /// The people this one has a treaty with.
    pub fn brother(&self, p: u8) -> Option<u8> {
        (0..self.peoples()).find(|o| *o != p && self.alive(*o) && self.friends(p, *o))
    }
    /// Has either side called the treaty off, and when does it end?
    pub fn parting(&self, a: u8, b: u8) -> Option<u32> {
        self.court.ending.iter().find(|e| e.joins(a, b)).map(|e| e.until)
    }
    pub fn offered(&self, from: u8, to: u8) -> bool {
        self.court.offers.iter().any(|o| (o.from, o.to) == (from, to))
    }
    /// May envoys go from one king to another? They travel with the merchants.
    pub fn can_write(&self, p: u8, to: u8) -> Result<(), No> {
        if self.court.closed || self.story.is_some() || p == to || !self.alive(p) || !self.alive(to) {
            return Err(No::Envoys);
        }
        let quarter = self.bldgs.iter().any(|b| b.owner == p && b.kind == BuildingKind::Exchange && b.done && b.hp > 0);
        if quarter { Ok(()) } else { Err(No::Quarter) }
    }
    /// Could these two be brothers, whoever writes first?
    pub fn can_swear(&self, p: u8, to: u8) -> Result<(), No> {
        if self.court.closed || self.story.is_some() || p == to || !self.alive(p) || !self.alive(to) {
            Err(No::Envoys)
        } else if self.brother(p).is_some() {
            Err(No::Sworn)
        } else if self.brother(to).is_some() {
            Err(No::Taken)
        } else if !(0..self.peoples()).any(|o| o != p && o != to && self.alive(o)) {
            Err(No::Alone)
        } else {
            Ok(())
        }
    }

    /// The ban that keeps this people's merchants out, if there is one.
    pub fn shut_out(&self, p: u8) -> Option<Errand> {
        self.embargo.iter().find(|e| e.to == p).copied()
    }
    /// The ban this people upholds, its own or its brother's.
    pub fn shutting(&self, p: u8) -> Option<Errand> {
        self.embargo.iter().find(|e| e.from == p || self.friends(e.from, p)).copied()
    }
    /// May this king close the roads to that one? It takes two who trust each other.
    pub fn can_shut(&self, p: u8, on: u8) -> Result<(), No> {
        self.can_write(p, on)?;
        match self.brother(p) {
            _ if self.friends(p, on) => Err(No::Envoys),
            Some(b) if self.parting(p, b).is_none() => if self.shutting(p).is_some() || self.shut_out(on).is_some() { Err(No::Shut) } else { Ok(()) },
            _ => Err(No::Brother),
        }
    }

    fn post(&mut self, from: u8, to: u8, what: Letter) {
        self.events.push(Event::Letter { from, to, what });
    }
    pub(crate) fn send_gift(&mut self, p: u8, to: u8, res: Res, n: i32) {
        let n = n.min(self.players[p as usize].stock[res as usize]);
        if n <= 0 || self.can_write(p, to).is_err() {
            return;
        }
        self.players[p as usize].stock[res as usize] -= n;
        self.players[to as usize].stock[res as usize] += n;
        self.feel(to, p, if res == Res::Metal { n * 3 / 20 } else { n / 10 });
        self.post(p, to, Letter::Gift(res, n));
    }
    /// Offer a treaty, or take up the one that has been offered.
    pub(crate) fn swear(&mut self, p: u8, to: u8) {
        if self.can_swear(p, to).is_err() || self.offered(p, to) {
            return;
        }
        if self.offered(to, p) {
            self.ally(p, to);
            self.court.offers.retain(|o| ![o.from, o.to].iter().any(|s| [p, to].contains(s)));
            // Whatever lay between them is forgiven.
            for (a, b) in [(p, to), (to, p)] {
                let r = self.regard(a, b);
                self.feel(a, b, (40 - r).max(0));
            }
            self.post(p, to, Letter::Sworn);
        } else if self.can_write(p, to).is_ok() {
            self.court.offers.push(Errand { from: p, to, until: self.tick + OFFER });
            self.post(p, to, Letter::Offer);
        }
    }
    pub(crate) fn decline(&mut self, p: u8, from: u8) {
        if self.offered(from, p) {
            self.court.offers.retain(|o| (o.from, o.to) != (from, p));
            self.feel(from, p, -15);
            self.post(p, from, Letter::Decline);
        }
    }
    /// Call a treaty off. Everyone hears of it, and thinks the less of whoever broke his word.
    pub(crate) fn renounce(&mut self, p: u8, to: u8) {
        if self.court.closed || self.story.is_some() || self.brother(p) != Some(to) || self.parting(p, to).is_some() {
            return;
        }
        self.court.ending.push(Errand { from: p, to, until: self.tick + NOTICE });
        for o in 0..self.peoples() {
            self.feel(o, p, if o == to { -80 } else { -20 });
        }
        self.post(p, to, Letter::Renounce);
    }

    /// "No merchant of yours is to go to him." Both brothers give up what their treaty adds meanwhile.
    pub(crate) fn shut(&mut self, p: u8, on: u8) {
        if self.can_shut(p, on).is_err() {
            return;
        }
        self.embargo.push(Errand { from: p, to: on, until: self.tick + EMBARGO });
        self.feel(on, p, -25);
        if let Some(b) = self.brother(p) {
            self.feel(on, b, -10);
        }
        self.post(p, on, Letter::Shut);
    }

    pub(crate) fn step_court(&mut self) {
        if self.story.is_some() {
            return;
        }
        let now = self.tick;
        for o in self.court.offers.clone() {
            if self.can_swear(o.from, o.to).is_err() {
                self.court.offers.retain(|x| *x != o);
            } else if now >= o.until {
                self.decline(o.to, o.from);
            }
        }
        for e in self.court.ending.clone() {
            if now >= e.until {
                self.court.ending.retain(|x| *x != e);
                self.part(e.from, e.to);
                self.post(e.from, e.to, Letter::Parted);
            }
        }
        // The dead bind nobody.
        for p in 0..self.peoples() {
            if self.pacts[p as usize] != 0 && self.players[p as usize].defeated {
                for o in 0..self.peoples() {
                    self.part(p, o);
                }
                self.court.ending.retain(|e| e.from != p && e.to != p);
            }
        }
        for e in self.embargo.clone() {
            // A brother who has gone takes his half of the wall with him.
            if now >= e.until || !self.alive(e.to) || !self.alive(e.from) || self.brother(e.from).is_none() {
                self.embargo.retain(|x| *x != e);
                self.post(e.from, e.to, Letter::Opened);
            }
        }
        if now.is_multiple_of(15 * TPS) {
            for r in &mut self.court.regard {
                *r -= r.signum();
            }
        }
    }
}
