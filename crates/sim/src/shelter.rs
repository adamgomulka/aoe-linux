//! Taking cover: people inside Palaces and Watchtowers, and the alarm that sends them there.
//!
//! Whoever is inside cannot be hurt and mends slowly, and those with a bow shoot from the walls.
//! An alarm sends settlers to the nearest door; when it is over they go back to what they were
//! doing.

use crate::defs::*;
use crate::math::*;
use crate::path::Goal;
use crate::pool::Id;
use crate::story::Tale;
use crate::units::*;
use crate::world::*;

/// From this far away settlers come running when the alarm sounds, in tiles.
const CALL: i32 = 28;
/// No building shoots more than this many arrows at a time.
const VOLLEY: usize = 8;

impl BuildingKind {
    /// How many people fit inside.
    pub fn shelter(self) -> i32 {
        match self {
            BuildingKind::Palace => 20,
            BuildingKind::Watchtower => 6,
            _ => 0,
        }
    }
}
impl UnitKind {
    /// Fits through a door. Kings do not hide.
    pub fn shelters(self) -> bool {
        self != UnitKind::King && matches!(self.def().class, Class::Worker | Class::Infantry | Class::Spear | Class::Archer) && !self.sea()
    }
}

impl World {
    pub fn inside(&self, b: Id) -> impl Iterator<Item = &Unit> {
        self.within.iter().filter(move |w| w.0 == b).map(|w| &w.1)
    }
    /// Everyone who is out of sight but still counts: merchants abroad, and people indoors.
    pub fn unseen(&self) -> impl Iterator<Item = &Unit> {
        self.abroad.iter().map(|a| &a.1).chain(self.within.iter().map(|w| &w.1))
    }
    fn space(&self, b: &Building) -> i32 {
        b.kind.shelter() - self.inside(b.id).map(|u| u.kind.def().pop).sum::<i32>()
    }
    /// Stories have parts for everyone, and nobody may leave the stage. Only the lesson, which
    /// teaches this, lets people indoors.
    pub fn doors_open(&self) -> bool {
        self.story.as_ref().is_none_or(|s| s.tale == Tale::LESSON)
    }
    fn door(&self, p: u8, b: Id) -> Option<&Building> {
        self.bldgs.get(b).filter(|b| b.owner == p && b.done && b.hp > 0 && b.kind.shelter() > 0 && self.doors_open())
    }
    pub fn can_shelter(&self, p: u8, b: Id) -> bool {
        self.door(p, b).is_some()
    }

    pub(crate) fn take_cover(&mut self, p: u8, units: &[Id], b: Id, queue: bool) {
        let Some(r) = self.door(p, b).map(|b| b.rect()) else { return };
        for id in units {
            let Some(u) = self.units.get(*id).filter(|u| u.owner == p) else { continue };
            let o = if u.kind.shelters() { Order::Shelter { b } } else { Order::Move { to: r.center() } };
            self.give(*id, o, queue);
        }
    }
    /// Send every settler and merchant close by to the nearest door that still has room.
    pub(crate) fn sound_alarm(&mut self, p: u8) {
        let mut doors: Vec<(Id, Rect, i32)> = self.bldgs.iter().filter(|b| self.door(p, b.id).is_some()).map(|b| (b.id, b.rect(), self.space(b))).collect();
        let mut runners = Vec::new();
        for u in self.units.iter().filter(|u| u.owner == p && matches!(u.kind, UnitKind::Settler | UnitKind::Caravan)) {
            if let Order::Shelter { b } = u.order {
                doors.iter_mut().filter(|d| d.0 == b).for_each(|d| d.2 -= 1);
            } else if let Some(d) = doors.iter().map(|d| d.1.dist(u.pos)).min().filter(|d| *d < CALL * ONE) {
                runners.push((d, u.id));
            }
        }
        // Whoever is closest gets in first.
        runners.sort();
        for (_, id) in runners {
            let u = self.units.get(id).unwrap();
            let Some(d) = doors.iter_mut().filter(|d| d.2 > 0).min_by_key(|d| (d.1.dist(u.pos), d.0)) else { return };
            d.2 -= 1;
            let b = d.0;
            let u = self.units.get_mut(id).unwrap();
            let was = u.order;
            if !matches!(was, Order::Idle | Order::Attack { .. }) {
                u.pending.push_front(was);
            }
            // Half a load is not lost on the way.
            u.order = Order::Shelter { b };
            u.halt();
        }
    }
    /// All clear: everyone out of one building, or of all of them, and back to work.
    pub(crate) fn come_out(&mut self, p: u8, only: Option<Id>) {
        let on_way: Vec<Id> = self.units.iter().filter(|u| u.owner == p && matches!(u.order, Order::Shelter { b } if only.is_none_or(|o| o == b))).map(|u| u.id).collect();
        for id in on_way {
            self.units.get_mut(id).unwrap().done();
        }
        let doors: Vec<Id> = self.bldgs.iter().filter(|b| b.owner == p && only.is_none_or(|o| o == b.id)).map(|b| b.id).collect();
        for b in doors {
            self.empty(b);
        }
    }
    pub(crate) fn empty(&mut self, b: Id) {
        if !self.within.iter().any(|w| w.0 == b) {
            return;
        }
        let Some(h) = self.bldgs.get(b) else { return };
        let at = self.exit_tile(h, false).unwrap_or(h.rect().center());
        let (gone, stay) = std::mem::take(&mut self.within).into_iter().partition(|w| w.0 == b);
        self.within = stay;
        let gone: Vec<(Id, Unit)> = gone;
        for (k, (_, mut u)) in gone.into_iter().enumerate() {
            // A step apart, so that they do not all stand in one spot.
            let k = k as i32;
            let to = at + V2::new((k % 5 - 2) * 300, (k / 5 % 4) * 300);
            u.pos = if self.map.passable(to.tx(), to.ty(), u.owner) { to } else { at };
            u.was = u.pos;
            let hp = self.unit_hp(u.owner, u.kind);
            u.hp += hp - u.max_hp;
            u.max_hp = hp;
            u.done();
            self.units.put(u.id.idx(), u);
        }
    }

    pub(crate) fn shelter(&mut self, u: &mut Unit, b: Id) {
        let pop = u.kind.def().pop;
        let Some(r) = self.door(u.owner, b).filter(|b| self.space(b) >= pop).map(|b| b.rect()) else { return u.done() };
        if r.dist(u.pos) <= REACH {
            u.halt();
            self.entering.push((u.id, b));
            return;
        }
        if u.nav == Nav::There {
            return u.done();
        }
        u.head(Goal::Touch(r));
    }
    pub(crate) fn step_shelter(&mut self) {
        for (id, b) in std::mem::take(&mut self.entering) {
            let Some((p, pop)) = self.units.get(id).filter(|u| u.hp > 0).map(|u| (u.owner, u.kind.def().pop)) else { continue };
            if self.door(p, b).is_none_or(|b| self.space(b) < pop) {
                continue;
            }
            let mut u = self.units.take(id.idx()).unwrap();
            u.halt();
            u.pose = Pose::Stand;
            u.resume = None;
            u.order = Order::Idle;
            self.events.push(Event::Boarded { owner: p, at: u.pos });
            self.within.push((b, u));
        }
        if self.tick.is_multiple_of(20) {
            for (_, u) in &mut self.within {
                u.hp = (u.hp + 1).min(u.max_hp);
            }
        }
    }
    /// Arrows a building looses at once: one of its own, one for each archer inside, and one for
    /// every four others who can throw something.
    pub fn volley(&self, b: &Building) -> usize {
        let (mut bows, mut hands) = (0, 0);
        for u in self.inside(b.id) {
            if u.kind.def().shot.is_some() { bows += 1 } else { hands += 1 }
        }
        (1 + bows + hands / 4).min(VOLLEY)
    }
}
