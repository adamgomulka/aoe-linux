//! The first lesson's helping hand: one line that says what to press next, and a pointer to it.
//!
//! What is asked for comes from the story. How to do it depends on what the player has selected
//! and which page is open, so it is worked out afresh every frame.

use super::cx::*;
use super::game::*;
use crate::render::models::Id as M;
use crate::render::world::World3d;
use crate::render::ui::*;
use crate::scene::ground;
use cc_sim::story::{Mark, tapigga as t};
use cc_sim::units::{Order, Unit};
use cc_sim::*;
use glam::{Vec2, vec2, vec3};

/// Something worth pointing at.
#[derive(Clone, PartialEq, Debug)]
pub enum Aim {
    /// A button, by name.
    Key(String),
    /// A place on the land, and how high above it to point.
    Land(V2, f32),
}
pub type Hint = (String, Option<Aim>);

impl Game {
    fn hint(&self, r: &World3d) -> Option<Hint> {
        let s = self.w.story.as_ref().filter(|s| s.tale == Tale::LESSON && self.outcome.is_none())?;
        let open = |g: usize| s.goals[g].mark == Mark::Open;
        let hall = self.w.bldgs.iter().find(|b| b.owner == self.me && b.kind == BuildingKind::Palace)?;
        let over = |b: &Building| Aim::Land(b.rect().center(), r.height_of(M::Building(b.kind, false)) + 0.3);
        let home = hall.rect().center();
        let hands = !self.settlers().is_empty();
        let node = |k: NodeKind| self.w.map.nodes.iter().filter(|n| n.kind == k && n.amount > 0).min_by_key(|n| n.pos().dist2(home)).map(|n| Aim::Land(n.pos(), if k == NodeKind::Tree { 2.6 } else { 1.0 }));
        // Someone with nothing better to do, or whoever is closest to the Palace.
        let folk = || {
            let all = self.w.units.iter().filter(|u| u.owner == self.me && u.kind == UnitKind::Settler);
            all.min_by_key(|u| (!u.idle(), u.pos.dist2(home))).map(|u| Aim::Land(u.pos, 1.5))
        };
        let training = |b: &Building, k: UnitKind| b.queue.iter().filter(|j| j.what == Work::Train(k)).count();

        if open(t::BERRIES) {
            if !hands && self.w.tick < 12 * TPS && self.goal.at.distance(vec3(home.to_f32().0, 0.0, home.to_f32().1)) < 1.5 {
                return Some(("Look around first. The arrow keys move the view, and so does pushing the pointer against the edge of the screen. The wheel zooms.".into(), None));
            }
            return Some(if hands {
                ("Now right-click the berry bushes. The settlers will pick them and carry the food to the Palace by themselves.".into(), node(NodeKind::Berry))
            } else {
                ("Hold the left button and drag a box around your settlers.".into(), folk())
            });
        }
        if open(t::SETTLERS) || open(t::TREES) {
            let chosen = self.bsel == Some(hall.id);
            let missing = {
                let g = &s.goals[t::SETTLERS];
                (g.of.max(3) - g.have) as usize
            };
            if open(t::SETTLERS) && training(hall, UnitKind::Settler) < missing {
                return Some(if chosen {
                    let k = missing - training(hall, UnitKind::Settler);
                    (format!("Press Q {} to train settlers. Each costs 50 food.", times(k)), Some(Aim::Key("Settler".into())))
                } else {
                    ("Click your Palace.".into(), Some(over(hall)))
                });
            }
            let wood = hall.rally.is_some_and(|r| self.w.map.nodes.get(r.1 as usize).is_some_and(|n| n.kind == NodeKind::Tree));
            if open(t::TREES) {
                return Some(if chosen && !wood {
                    ("With the Palace still selected, right-click a tree. New settlers will walk there and start cutting.".into(), node(NodeKind::Tree))
                } else if hands {
                    ("Right-click a tree to send these settlers cutting.".into(), node(NodeKind::Tree))
                } else if wood && open(t::SETTLERS) {
                    ("They are on their way: a settler takes twenty seconds. The top left shows your stores, and how many people your houses hold.".into(), None)
                } else {
                    ("Select some settlers and right-click a tree. The period key finds anyone standing idle.".into(), folk())
                });
            }
            return Some(("A settler takes twenty seconds to train. The top left shows your stores, and how many people your houses hold.".into(), None));
        }
        for (goal, kind) in [(t::HOUSE, BuildingKind::Dwelling), (t::GRANARY, BuildingKind::Granary), (t::FIELD, BuildingKind::Field), (t::YARD, BuildingKind::MusterYard), (t::TOWER, BuildingKind::Watchtower)] {
            if open(goal) {
                return Some(self.how_to_build(kind, folk, over));
            }
        }
        if open(t::SPY) {
            let scout = self.w.units.iter().find(|u| u.owner == self.me && u.kind == UnitKind::Outrunner)?;
            return Some(if self.sel.contains(&scout.id) {
                ("Press D to have Pipitahi explore without further orders, keeping clear of danger. A right click is for going to one place.".into(), Some(Aim::Key("Explore".into())))
            } else {
                ("Click Pipitahi, your scout on horseback.".into(), Some(Aim::Land(scout.pos, 2.0)))
            });
        }
        if open(t::LEVY) || open(t::ERA) {
            let aging = hall.queue.iter().any(|j| matches!(j.what, Work::Era(_)));
            if let Some(yard) = self.w.bldgs.iter().find(|b| b.owner == self.me && b.done && b.kind == BuildingKind::MusterYard).filter(|_| open(t::LEVY)) {
                let missing = (5 - s.goals[t::LEVY].have).max(0) as usize;
                if training(yard, UnitKind::Levy) < missing {
                    return Some(if self.bsel == Some(yard.id) {
                        ("Hold Shift and press Q to call up five Levies at once.".into(), Some(Aim::Key("Levy".into())))
                    } else {
                        ("Click the Muster Yard.".into(), Some(over(yard)))
                    });
                }
            }
            if open(t::ERA) && !aging {
                return Some(if self.bsel != Some(hall.id) {
                    ("Two different buildings are up, a Granary and a Muster Yard, so a new era is open to you. Click your Palace, or press H.".into(), Some(over(hall)))
                } else {
                    let cost = Era::Middle.advance().0[0];
                    if self.stock()[0] < cost {
                        (format!("A new era costs {cost} food. More settlers on berries and Fields will bring it in."), None)
                    } else {
                        ("Press Z to enter the Middle Bronze Age. It opens new buildings, soldiers and crafts.".into(), Some(Aim::Key(format!("Enter the {}", Era::Middle.name()))))
                    }
                });
            }
            return Some(("That takes a while. Put idle settlers to work, build another House, or right-click with the Muster Yard selected to choose where its men gather.".into(), None));
        }
        if open(t::ALARM) && !self.alarmed() {
            return Some(("Press B to sound the alarm. Settlers nearby run for the Palace and the Watchtower, and help to shoot from inside.".into(), None));
        }
        if open(t::RAID) {
            let armed = self.w.units.iter().filter(|u| u.owner == self.me && u.kind == UnitKind::Levy).collect::<Vec<_>>();
            let foe = s.band.iter().filter_map(|i| self.w.units.get(*i)).find(|u| self.w.visible(self.me, u.pos)).map(|u| Aim::Land(u.pos, 1.6));
            let ready = armed.iter().any(|u| self.sel.contains(&u.id));
            return Some(if self.mode == Mode::Attack {
                ("Now click the ground north-west of the Palace, where the Kaska come from.".into(), foe)
            } else if ready {
                ("Press A, then click where they should go. On an attack-move soldiers fight whatever they meet. After a plain right click they only walk.".into(), Some(Aim::Key("Attack-move".into())))
            } else if armed.is_empty() {
                ("The Palace and the Watchtower shoot by themselves. Call up more Levies at the Muster Yard.".into(), foe)
            } else if foe.is_some() {
                ("Drag a box around your Levies, and right-click a raider to attack him.".into(), foe)
            } else {
                ("They are on their way. Drag a box around your Levies: soldiers are chosen before settlers.".into(), armed.first().map(|u| Aim::Land(u.pos, 1.6)))
            });
        }
        if open(t::CAMPED) {
            if self.alarmed() {
                return Some(("The danger is over. Press B again, and everyone goes back to work.".into(), None));
            }
            let camp = s.places.first().map(|p| Aim::Land(p.at, 1.0));
            let army = |u: &&Unit| u.owner == self.me && u.kind.military() && u.kind != UnitKind::Outrunner;
            let all = self.w.units.iter().filter(army).count();
            let sent = self.w.units.iter().filter(army).filter(|u| !matches!(u.order, Order::Idle)).count();
            let chosen = self.mine().iter().filter_map(|i| self.w.units.get(*i)).filter(army).count();
            let rest = self.w.units.iter().filter(army).find(|u| !self.sel.contains(&u.id)).map(|u| Aim::Land(u.pos, 1.8));
            return Some(if self.mode == Mode::Attack {
                ("Click the Kaska camp, in the hills to the north-west. A click on the map in the corner works too.".into(), camp)
            } else if sent * 2 > all {
                ("They march as one body, no faster than the slowest. Pulling down the huts takes a while.".into(), camp)
            } else if chosen * 2 > all {
                ("Press A for an attack-move, then click the Kaska camp.".into(), Some(Aim::Key("Attack-move".into())))
            } else if chosen > 0 {
                ("Hold Shift and drag a box around the rest of your soldiers as well.".into(), rest)
            } else {
                let men = self.w.units.iter().find(|u| u.owner == self.me && u.kind == UnitKind::Chariot).map(|u| Aim::Land(u.pos, 2.0));
                (format!("The king's chariots are here. Drag a box around them and your Levies. {} and a number makes them a group you can call back.", super::keys::CTRL), men)
            });
        }
        None
    }

    fn how_to_build(&self, kind: BuildingKind, folk: impl Fn() -> Option<Aim>, over: impl Fn(&Building) -> Aim) -> Hint {
        let name = kind.def().name;
        if let Some(b) = self.w.bldgs.iter().find(|b| b.owner == self.me && b.kind == kind && !b.done) {
            let busy = self.w.units.iter().any(|u| u.owner == self.me && u.order == Order::Build { b: b.id });
            return if busy {
                (format!("The {name} is going up. More hands make it faster: right-click it with other settlers selected."), Some(over(b)))
            } else {
                (format!("Nobody is working on the {name}. Select a settler and right-click it."), Some(over(b)))
            };
        }
        if let Some(b) = self.w.bldgs.iter().find(|b| b.owner == self.me && b.kind == kind && b.done && kind == BuildingKind::Field) {
            return ("A field needs a farmer. Select a settler and right-click it.".into(), Some(over(b)));
        }
        if self.settlers().is_empty() {
            return ("Click a settler. Hold Shift and click to add another.".into(), folk());
        }
        if self.mode == Mode::Place(kind) {
            return ("Click open ground near the Palace. The building shows red where it cannot stand, and Esc puts it away.".into(), None);
        }
        let war = matches!(kind, BuildingKind::MusterYard | BuildingKind::Watchtower);
        let (page, key, title) = if war { (Page::War, "W", "War buildings") } else { (Page::Village, "Q", "Village buildings") };
        if self.page == page {
            let cell = self.cells().into_iter().find(|c| c.name == name);
            let key = cell.map_or("", |c| KEYS[c.slot].1);
            return (format!("Press {key} for a {name}."), Some(Aim::Key(name.into())));
        }
        if self.page != Page::Root {
            return ("Press V to go back a page.".into(), Some(Aim::Key("Back".into())));
        }
        (format!("Press {key} for {}.", title.to_lowercase()), Some(Aim::Key(title.into())))
    }

    /// Draw the line, and point.
    pub fn coach(&mut self, cx: &mut Cx, r: &World3d) {
        self.advice = self.hint(r);
        let Some((text, aim)) = self.advice.clone() else { return };
        let [w, h] = cx.ui.size;
        let lines = cx.ui.wrap(Font::Bold, 21.0, 640.0, &text);
        let tw = lines.iter().map(|l| cx.ui.width(Font::Bold, 21.0, l)).fold(0.0, f32::max);
        let hh = 22.0 + lines.len() as f32 * 27.0;
        // Above whatever is selected, between the map and the buttons.
        let q = R::new((334.0 + w - 396.0) / 2.0 - tw / 2.0 - 24.0, h - 222.0 - hh, tw + 48.0, hh);
        cx.over |= q.has(cx.m);
        cx.spot("Hint", q);
        cx.ui.fill(R::new(q.x + 3.0, q.y + 5.0, q.w, q.h), fade(INK, 0.35), 8.0);
        cx.ui.frame(q, PANEL_LO, OCHRE, 6.0, 2.0);
        for (i, l) in lines.iter().enumerate() {
            cx.text(Font::Bold, 21.0, q.x + 24.0, q.y + 10.0 + i as f32 * 27.0, BONE, l);
        }
        let beat = (cx.time * 4.0).sin() * 0.5 + 0.5;
        match aim {
            Some(Aim::Key(name)) => {
                if let Some(b) = cx.spots.iter().rev().find(|s| s.0 == name).map(|s| s.1) {
                    let b = b.inset(-3.0 - 3.0 * beat);
                    cx.ui.frame(b, fade(OCHRE, 0.0), OCHRE, 8.0, 3.5);
                }
            }
            Some(Aim::Land(at, up)) => {
                let (x, z) = at.to_f32();
                let Some(p) = self.project(vec3(x, ground(&self.w.map, x, z) + up, z)) else { return };
                let low = vec2(40.0, 120.0);
                let high = vec2(w - 40.0, h - 40.0);
                let seen = p.cmpge(low).all() && p.cmple(high).all();
                if seen {
                    arrow(cx, p - vec2(0.0, 6.0 + 12.0 * beat), vec2(0.0, 1.0));
                } else {
                    // Off the screen: point the way from its edge.
                    let mid = vec2(w, h) / 2.0;
                    let way = (p - mid).normalize_or_zero();
                    let room = (high - vec2(60.0, 330.0) - mid).min(mid - low - vec2(320.0, 60.0));
                    let k = (room.x / way.x.abs().max(1e-3)).min(room.y / way.y.abs().max(1e-3));
                    arrow(cx, mid + way * (k + 12.0 * beat), way);
                }
            }
            None => {}
        }
    }
}

fn times(n: usize) -> &'static str {
    ["once", "once", "twice", "three times"][n.min(3)]
}

/// An arrow with its head at `tip`.
fn arrow(cx: &mut Cx, tip: Vec2, way: Vec2) {
    let side = vec2(-way.y, way.x);
    for (wide, c) in [(13.0, INK), (7.0, OCHRE)] {
        for s in [-1.0, 1.0] {
            let b = tip - way * 20.0 + side * 17.0 * s;
            cx.ui.line(b.to_array(), tip.to_array(), wide, c);
        }
        cx.ui.line((tip - way * 44.0).to_array(), (tip - way * 6.0).to_array(), wide, c);
    }
}
