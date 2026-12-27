//! Computer opponent. It plays through the same commands as a person, pays the same
//! costs, and only knows what its own people have seen.

use crate::cmd::{Cmd, ring};
use crate::court;
use crate::defs::*;
use crate::map::NodeKind;
use crate::math::*;
use crate::pool::Id;
use crate::units::*;
use crate::world::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Ai {
    me: u8,
    level: Difficulty,
    /// Soldiers currently sent out to attack.
    wave: Vec<Id>,
    wave_no: i32,
    next_wave: u32,
    /// Earliest tick for the next look around, by land and by sea.
    scout_next: [u32; 2],
    aim: Option<V2>,
    crossing: Option<Crossing>,
    /// Last shore judged fit for a harbour, and when to look again.
    haven: Option<(i32, i32)>,
    haven_next: u32,
    sortie_next: u32,
}

/// An army being carried over the water.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Crossing {
    ships: Vec<Id>,
    troops: Vec<Id>,
    sailing: bool,
    since: u32,
    to: V2,
}

const KINDS: usize = BuildingKind::ALL.len();

struct View {
    settlers: Vec<Id>,
    idle: Vec<Id>,
    on: [i32; 4],
    army: Vec<Id>,
    scouts: Vec<Id>,
    netters: Vec<Id>,
    ferries: Vec<Id>,
    traders: Vec<Id>,
    fleet: Vec<Id>,
    count: [i32; KINDS],
    done: [i32; KINDS],
}

impl Ai {
    pub fn new(me: u8, level: Difficulty) -> Ai {
        Ai { me, level, wave: Vec::new(), wave_no: 0, next_wave: 0, scout_next: [0; 2], aim: None, crossing: None, haven: None, haven_next: 0, sortie_next: 0 }
    }

    fn settler_goal(&self, era: Era) -> i32 {
        let by_era = match self.level {
            Difficulty::Gentle => [14, 20, 26, 28],
            Difficulty::Steady => [20, 34, 48, 54],
            Difficulty::Fierce => [24, 46, 68, 78],
        };
        by_era[era as usize]
    }

    fn survey(&self, w: &World) -> View {
        let mut v = View {
            settlers: vec![], idle: vec![], on: [0; 4], army: vec![], scouts: vec![], netters: vec![], ferries: vec![], traders: vec![], fleet: vec![],
            count: [0; KINDS], done: [0; KINDS],
        };
        for u in w.units.iter().filter(|u| u.owner == self.me) {
            match u.kind {
                UnitKind::Settler => {
                    v.settlers.push(u.id);
                    match u.order {
                        Order::Idle => v.idle.push(u.id),
                        Order::Gather { kind, .. } => v.on[kind.res() as usize] += 1,
                        Order::Farm { .. } => v.on[0] += 1,
                        Order::Attack { .. } => v.on[0] += 1,
                        _ => {}
                    }
                }
                UnitKind::Outrunner => v.scouts.push(u.id),
                UnitKind::FishingBoat => {
                    v.netters.push(u.id);
                    v.on[0] += 1;
                }
                UnitKind::Caravan => v.traders.push(u.id),
                k if k.trades() => if matches!(u.order, Order::Venture { .. }) { v.traders.push(u.id) } else { v.ferries.push(u.id) },
                k if k.sea() => v.fleet.push(u.id),
                _ => v.army.push(u.id),
            }
        }
        for b in w.bldgs.iter().filter(|b| b.owner == self.me) {
            v.count[b.kind as usize] += 1;
            v.done[b.kind as usize] += b.done as i32;
        }
        v
    }

    pub fn think(&mut self, w: &mut World) -> Vec<Cmd> {
        let pace = [50, 24, 12][self.level as usize];
        if !(w.tick + self.me as u32 * 7).is_multiple_of(pace) {
            return Vec::new();
        }
        let v = self.survey(w);
        let hopeless = v.army.is_empty() && v.settlers.len() < 4 && w.tick > 6000
            && self.halls(w).next().is_none()
            && !w.afford(self.me, w.building_cost(self.me, BuildingKind::Palace));
        if hopeless {
            return vec![Cmd::Resign];
        }
        let mut out = Vec::new();
        self.grow(w, &v, &mut out);
        self.build(w, &v, &mut out);
        self.work(w, &v, &mut out);
        self.fight(w, &v, &mut out);
        self.sail(w, &v, &mut out);
        self.scout(w, &v, &mut out);
        self.trade(w, &v, &mut out);
        // Letters are few: a look at them every half minute, and an answer sooner.
        let beat = (w.tick + self.me as u32 * 7) / pace;
        self.court(w, beat.is_multiple_of(600 / pace), &mut out);
        out
    }

    /// How much this king would like that one for a brother. Kings draw together against
    /// whoever hurts them both, and against the strong.
    pub fn leaning(&self, w: &World, p: u8) -> i32 {
        let me = self.me;
        let mine = w.score(me);
        let third: Vec<u8> = (0..w.peoples()).filter(|o| *o != me && *o != p && !w.players[*o as usize].defeated).collect();
        let shared = third.iter().any(|o| w.regard(me, *o) <= -8 && w.regard(p, *o) <= -8);
        let top = third.iter().map(|o| w.score(*o)).max().unwrap_or(0);
        let fear = if top > mine * 7 / 5 { 20 } else if top > mine * 6 / 5 { 12 } else { 0 };
        let first = third.iter().chain([&p]).all(|o| mine > w.score(*o) * 7 / 5);
        w.regard(me, p) + if shared { 20 } else { 0 } + fear - if first { 30 } else { 0 }
    }
    fn court(&self, w: &World, beat: bool, out: &mut Vec<Cmd>) {
        let me = self.me;
        let enough = [10, 20, 30][self.level as usize];
        for o in w.court.offers.iter().filter(|o| o.to == me && o.until < w.tick + court::OFFER - 5 * crate::TPS) {
            out.push(if self.leaning(w, o.from) >= enough { Cmd::Treaty { with: o.from } } else { Cmd::Decline { from: o.from } });
        }
        let pl = &w.players[me as usize];
        if !beat || pl.era < Era::Middle {
            return;
        }
        if let Some(b) = w.brother(me) {
            // Grain for a brother whose people starve.
            if w.players[b as usize].stock[0] < 100 && pl.stock[0] > 600 {
                out.push(Cmd::Gift { to: b, res: Res::Food, n: 200 });
            }
            // Close the roads to a rival, while there is little trade of their own to lose by it.
            let ours = |o: u8| o == me || o == b;
            let trade = w.units.iter().chain(w.abroad.iter().map(|a| &a.1)).filter(|u| ours(u.owner) && matches!(u.order, Order::Venture { .. })).count();
            let rival = |o: &u8| w.can_shut(me, *o).is_ok() && (w.regard(me, *o) <= -10 || w.score(*o) > w.score(me) * 6 / 5);
            if self.level != Difficulty::Gentle && trade <= 3 && let Some(on) = (0..w.peoples()).filter(rival).max_by_key(|o| (w.score(*o), *o)) {
                out.push(Cmd::Embargo { on });
            }
            return;
        }
        // Two computers do not gang up on the last one standing outside.
        let left = (0..w.peoples()).filter(|p| !w.players[*p as usize].defeated).count();
        let open = |p: &u8| w.can_swear(me, *p).is_ok() && w.can_write(me, *p).is_ok() && (left > 3 || w.ais[*p as usize].is_none());
        let home = V2::tile(pl.start.0, pl.start.1);
        let far = |p: u8| V2::tile(w.players[p as usize].start.0, w.players[p as usize].start.1).dist(home);
        let Some(p) = (0..w.peoples()).filter(open).max_by_key(|p| (self.leaning(w, *p), far(*p), *p)) else { return };
        let like = self.leaning(w, p);
        // A king who has been turned away sulks for a while before he asks again.
        if like >= enough && w.regard(me, p) > -5 {
            out.push(Cmd::Treaty { with: p });
        } else if like > 0 && w.regard(p, me) < 60 && let Some(r) = Res::ALL.into_iter().max_by_key(|r| (pl.stock[*r as usize], *r as u8)).filter(|r| pl.stock[*r as usize] > 700) {
            out.push(Cmd::Gift { to: p, res: r, n: court::GIFT });
        }
    }

    /// Merchants on the roads or beyond them.
    fn abroad(&self, w: &World, here: &[Id], sea: bool) -> i32 {
        let here = here.iter().filter(|i| w.units.get(**i).is_some_and(|u| u.kind.sea() == sea)).count();
        (here + w.abroad.iter().filter(|a| a.1.owner == self.me && a.1.kind.sea() == sea).count()) as i32
    }

    /// Send merchants where the goods are that the stores lack, and spare ships with them.
    fn trade(&mut self, w: &World, v: &View, out: &mut Vec<Cmd>) {
        let pl = &w.players[self.me as usize];
        let mut on = [0; 4];
        for u in w.units.iter().chain(w.abroad.iter().map(|a| &a.1)).filter(|u| u.owner == self.me) {
            if let Order::Venture { road } = u.order && let Some(r) = w.roads.get(road as usize) {
                on[r.gives as usize] += 1;
            }
        }
        let lift = if self.overseas(w) { (v.army.len() / 9 + 1).min([1, 3, 5][self.level as usize]) } else { 0 };
        let spare = v.ferries.iter().skip(lift).copied().filter(|i| self.crossing.as_ref().is_none_or(|c| !c.ships.contains(i)));
        for i in v.traders.iter().copied().chain(spare) {
            let Some(u) = w.units.get(i).filter(|u| u.idle() && u.cargo.is_empty()) else { continue };
            if w.market(self.me, u.kind.sea(), u.pos, w.region_of(u)).is_none() {
                continue;
            }
            let need = |r: Res| pl.stock[r as usize] + on[r as usize] * 150 - if r == Res::Metal { 300 } else { 0 };
            // A road past somebody else's door had better be worth it.
            let home = V2::tile(pl.start.0, pl.start.1);
            let bold = |at: V2| (0..w.peoples()).filter(|p| w.foes(self.me, *p) && !w.players[*p as usize].defeated).any(|p| {
                let s = w.players[p as usize].start;
                at.dist(V2::tile(s.0, s.1)) < at.dist(home)
            });
            let best = (0..w.roads.len()).filter_map(|k| w.roads[k].end(u.kind.sea()).map(|e| (k, e))).min_by_key(|(k, e)| (need(w.roads[*k].gives) + if bold(*e) { 9000 } else { 0 }, *k)).map(|(k, _)| k);
            if let Some(k) = best {
                on[w.roads[k].gives as usize] += 1;
                out.push(Cmd::Venture { units: vec![i], road: k as u8, queue: false });
            }
        }
    }

    fn halls<'a>(&self, w: &'a World) -> impl Iterator<Item = &'a Building> {
        let me = self.me;
        w.bldgs.iter().filter(move |b| b.owner == me && b.done && b.kind == BuildingKind::Palace)
    }

    /// Land region around a player's first hall.
    fn ground(w: &World, p: u8) -> u16 {
        let s = w.players[p as usize].start;
        w.map.nearest_free(s.0, s.1, None, 8).map_or(0, |(x, y)| w.map.comp_at(x, y))
    }

    /// No living rival can be reached on foot.
    fn overseas(&self, w: &World) -> bool {
        let home = Self::ground(w, self.me);
        (0..w.peoples()).all(|p| w.friends(p, self.me) || w.players[p as usize].defeated || Self::ground(w, p) != home)
    }

    /// Has anyone else been seen afloat?
    fn sea_foe(&self, w: &World) -> bool {
        w.bldgs.iter().any(|b| w.foes(self.me, b.owner) && b.kind == BuildingKind::Harbour && w.seen_building(self.me, b))
            || w.units.iter().any(|u| w.foes(self.me, u.owner) && u.kind.sea() && w.visible(self.me, u.pos))
    }

    /// Known fish that boats from a harbour here could work.
    fn fish_near(&self, w: &World, at: V2, r: i32) -> i32 {
        self.shoals(w).filter(|s| s.dist(at) < r * ONE).count() as i32
    }
    fn shoals(&self, w: &World) -> impl Iterator<Item = V2> {
        w.map.nodes.iter().filter(|n| n.kind == NodeKind::Fish && n.amount > 0 && w.explored(self.me, n.x, n.y)).map(|n| n.pos())
    }

    /// The best known stretch of shore for a harbour, looked for now and then.
    fn find_haven(&mut self, w: &World, overseas: bool) -> Option<(i32, i32)> {
        if let Some((x, y)) = self.haven
            && w.can_place(self.me, BuildingKind::Harbour, x, y).is_ok()
        {
            return self.haven;
        }
        if w.tick < self.haven_next {
            return None;
        }
        self.haven_next = w.tick + 300;
        let (sx, sy) = w.players[self.me as usize].start;
        let home = Self::ground(w, self.me);
        let widest = w.map.sea_size.iter().copied().max().unwrap_or(0);
        let shoals: Vec<V2> = self.shoals(w).collect();
        let mut best: Option<(i32, (i32, i32))> = None;
        for d in 3..40 {
            for (x, y) in ring(sx, sy, d) {
                let (x, y) = (x - 1, y - 1);
                let r = Rect::sized(x, y, BuildingKind::Harbour.def().size);
                if !w.map.fits(BuildingKind::Harbour, r) || w.can_place(self.me, BuildingKind::Harbour, x, y).is_err() {
                    continue;
                }
                let sea = r.grow(1).tiles().map(|(a, b)| w.map.sea_size_at(a, b)).max().unwrap_or(0);
                if !w.map.touches(r, home) || overseas && sea * 2 < widest {
                    continue;
                }
                let score = d - 2 * (shoals.iter().filter(|s| s.dist(r.center()) < 14 * ONE).count() as i32).min(8);
                if best.is_none_or(|b| score < b.0) {
                    best = Some((score, (x, y)));
                }
            }
        }
        self.haven = best.map(|b| b.1);
        self.haven
    }

    /// Settlers, eras, technologies and soldiers.
    fn grow(&mut self, w: &World, v: &View, out: &mut Vec<Cmd>) {
        let me = self.me;
        let pl = &w.players[me as usize];
        let n = v.settlers.len() as i32;
        let goal = self.settler_goal(pl.era);
        let mut stock = pl.stock;
        // Never eat the seed corn while the famine lasts.
        if w.fall.is_some() {
            stock[0] -= w.ration(me) * 3;
        }
        let mut spend = |c: Cost, keep: Cost| {
            let ok = (0..4).all(|i| stock[i] - keep[i] >= c[i]);
            if ok {
                for i in 0..4 {
                    stock[i] -= c[i];
                }
            }
            ok
        };
        // Save for the next era once the economy can carry it.
        let ready = match self.level {
            Difficulty::Gentle => [13, 19, 25],
            Difficulty::Steady => [17, 30, 42],
            Difficulty::Fierce => [19, 36, 54],
        };
        let mut hold = [0; 4];
        if let Some(e) = pl.era.next() && n >= ready[pl.era as usize] && let Ok(_) = w.can_advance(me) {
            let cost = e.advance().0;
            if let Some(h) = self.halls(w).min_by_key(|h| h.queue.len()) {
                if spend(cost, [0; 4]) {
                    out.push(Cmd::Advance { building: h.id });
                } else {
                    hold = cost;
                }
            }
        }
        for h in self.halls(w) {
            if h.queue.len() < 2 && n + (h.queue.len() as i32) < goal && spend([50, 0, 0, 0], if n >= ready[pl.era.min(Era::Late) as usize] { hold } else { [0; 4] }) {
                out.push(Cmd::Train { building: h.id, kind: UnitKind::Settler });
            }
        }
        let wants: &[Tech] = &[
            Tech::OxCarts, Tech::SharpAxes, Tech::Irrigation, Tech::ForgedBlades, Tech::KilnWorks, Tech::ReedArrows, Tech::HideArmour,
            Tech::DeepShafts, Tech::TinBronze, Tech::ScaleArmour, Tech::SeedStores, Tech::CompositeBows, Tech::HorseBreeding, Tech::StoneFootings, Tech::DragNets, Tech::CedarHulls, Tech::BrailedSails,
        ];
        let mut started = 0;
        for t in wants {
            if self.level == Difficulty::Gentle && pl.techs.count_ones() >= 5 || started > 0 {
                break;
            }
            let idle_craft = match t {
                Tech::DragNets => v.netters.len() < 3,
                Tech::CedarHulls | Tech::BrailedSails => v.fleet.len() < 3,
                _ => false,
            };
            if !idle_craft
                && w.can_research(me, *t).is_ok()
                && let Some(b) = w.bldgs.iter().find(|b| b.owner == me && b.done && b.kind == t.def().at && b.queue.is_empty())
                && spend(w.tech_cost(me, *t), [hold[0] + 60, hold[1] + 40, hold[2], hold[3]])
            {
                out.push(Cmd::Research { building: b.id, tech: *t });
                started += 1;
            }
        }
        let lv = self.level as usize;
        let overseas = self.overseas(w);
        for h in w.bldgs.iter().filter(|b| b.owner == me && b.done && b.kind == BuildingKind::Harbour && b.queue.len() < 2) {
            let coming = |k: UnitKind| {
                w.bldgs.iter().filter(|b| b.owner == me && b.kind == BuildingKind::Harbour).flat_map(|b| &b.queue).filter(|j| j.what == Work::Train(k)).count() as i32
            };
            let boats = v.netters.len() as i32 + coming(UnitKind::FishingBoat);
            // Boats sent out under enemy bows are timber thrown away: arm first.
            let raided = w.units.iter().any(|u| w.foes(me, u.owner) && u.kind.sea() && u.kind.military() && w.visible(me, u.pos) && h.rect().dist(u.pos) < 16 * ONE);
            let nets = if raided { 0 } else { self.fish_near(w, h.rect().center(), 30).min([3, 6, 9][lv]).min(n / 3) };
            let lift = if !overseas || pl.era < Era::Middle { 0 } else { (v.army.len() as i32 / 9 + 1).min([1, 3, 5][lv]) };
            let ships = v.fleet.len() as i32 + [UnitKind::Galley, UnitKind::BoardingShip].into_iter().map(coming).sum::<i32>();
            let freighter = if pl.civ == Civ::Cyprus { UnitKind::IngotShip } else { UnitKind::Merchantman };
            // Ships that will trade abroad, once the harbour is safe.
            let voyages = if raided || pl.era < Era::Middle || !w.road_for(freighter) { 0 } else { [1, 3, 6][lv] * (pl.era as i32 + 1) / 4 - self.abroad(w, &v.traders, true) };
            let navy = match (overseas, self.sea_foe(w)) {
                (true, _) => [2, 6, 12][lv],
                (false, true) => [1, 3, 6][lv],
                _ => 0,
            };
            let navy = if raided { navy } else if pl.era <= Era::Middle { (navy + 1) / 3 } else { navy };
            let pick = if boats < nets {
                UnitKind::FishingBoat
            } else if (v.ferries.len() as i32) + coming(freighter) < lift + voyages.min(1) {
                freighter
            } else if ships < navy {
                let able: Vec<UnitKind> = [UnitKind::Galley, UnitKind::BoardingShip, UnitKind::Galley].into_iter().filter(|k| w.can_train(me, *k).is_ok()).collect();
                if able.is_empty() {
                    continue;
                }
                able[ships as usize % able.len()]
            } else {
                continue;
            };
            let keep = if pick == UnitKind::FishingBoat { [0, 35, 0, 0] } else { [hold[0], hold[1] + 60, hold[2], hold[3]] };
            if spend(w.unit_cost(me, pick), keep) {
                out.push(Cmd::Train { building: h.id, kind: pick });
            }
        }
        let cap = match self.level {
            Difficulty::Gentle => 24,
            Difficulty::Steady => 60,
            Difficulty::Fierce => 110,
        };
        // Before the Bronze Era keep only a guard, so growth comes first.
        let cap = if pl.era <= Era::Middle { cap / 4 } else { cap };
        if v.army.len() as i32 >= cap {
            return;
        }
        // Caravans keep copper coming after the veins give out.
        let sent = self.abroad(w, &v.traders, false);
        let caravans = if n < 22 || !w.road_for(UnitKind::Caravan) { 0 } else { [2, 6, 12][lv] * (pl.era as i32 + 1) / 4 };
        for b in w.bldgs.iter().filter(|b| b.owner == me && b.done && b.kind == BuildingKind::Exchange && b.queue.is_empty()) {
            if sent < caravans && spend(w.unit_cost(me, UnitKind::Caravan), [hold[0] + 40, hold[1] + 40, hold[2], hold[3]]) {
                out.push(Cmd::Train { building: b.id, kind: UnitKind::Caravan });
            }
        }
        let healers = v.army.iter().filter(|i| w.units.get(**i).is_some_and(|u| u.kind.heals())).count();
        for b in w.bldgs.iter().filter(|b| b.owner == me && b.done && b.queue.len() < 2) {
            if matches!(b.kind, BuildingKind::Palace | BuildingKind::Harbour) {
                continue;
            }
            let mut picks: Vec<UnitKind> = b.kind.trains().filter(|k| w.can_train(me, *k).is_ok() && k.military() && *k != UnitKind::Outrunner && (!k.heals() || healers * 9 < v.army.len())).collect();
            if picks.is_empty() {
                continue;
            }
            // Favour later units; vary with the clock so the mix stays broad.
            picks.sort_by_key(|k| (k.def().era, k.def().cost.iter().sum::<i32>()));
            let span = picks.len().min(3);
            let k = picks.iter().copied().find(|k| k.heals()).unwrap_or(picks[picks.len() - 1 - (w.tick as usize / 97 + b.id.idx()) % span]);
            if k.def().class == Class::Siege && v.army.iter().filter(|i| w.units.get(**i).is_some_and(|u| u.kind.def().class == Class::Siege)).count() >= 5 {
                continue;
            }
            let c = w.unit_cost(me, k);
            if spend(c, [hold[0] + 50, hold[1] + 60, hold[2], hold[3]]) {
                out.push(Cmd::Train { building: b.id, kind: k });
            }
        }
        // Barter away a glut.
        if v.done[BuildingKind::Exchange as usize] > 0 {
            // What is being saved for the next era is not for sale, nor is copper wanted before bronze.
            let spare = |r: &Res| stock[*r as usize] - hold[*r as usize];
            let hi = Res::ALL.into_iter().max_by_key(spare).unwrap();
            let lo = Res::ALL.into_iter().filter(|r| *r != Res::Metal || pl.era >= Era::Late).min_by_key(spare).unwrap();
            if spare(&hi) > 250 && spare(&lo) < 120 && w.trade_rate(me, hi, lo) >= 50 {
                out.push(Cmd::Trade { sell: hi, buy: lo });
            }
        }
    }

    /// Choose the next building, find a site, and send hands.
    fn build(&mut self, w: &mut World, v: &View, out: &mut Vec<Cmd>) {
        let me = self.me;
        let pl = &w.players[me as usize];
        let (era, start) = (pl.era, V2::tile(pl.start.0, pl.start.1));
        let n = v.settlers.len() as i32;
        let sites = w.bldgs.iter().filter(|b| b.owner == me && !b.done).count() as i32;
        // Someone must be working on every open site.
        let ground = Self::ground(w, me);
        for b in w.bldgs.iter().filter(|b| b.owner == me && !b.done) {
            if !w.map.touches(b.rect(), ground) && !v.settlers.iter().any(|s| w.units.get(*s).is_some_and(|u| w.map.touches(b.rect(), w.region_of(u)))) {
                // Cut off since it was planned: take the materials back.
                out.push(Cmd::DeleteBuilding { building: b.id });
                continue;
            }
            let staffed = v.settlers.iter().any(|s| w.units.get(*s).is_some_and(|u| u.order == Order::Build { b: b.id }));
            if !staffed && let Some(h) = self.hand(w, v, b.rect().center()) {
                out.push(Cmd::Work { units: vec![h], building: b.id, queue: false });
            }
        }
        // Mend what war and earthquakes have cracked, the worst first.
        let worst = w.bldgs.iter().filter(|b| b.owner == me && b.done && b.hp * 4 < b.max_hp * 3 && w.tick > b.hurt_at + 120).min_by_key(|b| (b.hp as i64 * 1000 / b.max_hp as i64, b.id));
        if let Some(b) = worst
            && v.settlers.iter().filter(|s| w.units.get(**s).is_some_and(|u| u.order == Order::Build { b: b.id })).count() < 2
            && let Some(h) = self.hand(w, v, b.rect().center())
        {
            out.push(Cmd::Work { units: vec![h], building: b.id, queue: false });
        }
        if sites > n / 14 {
            return;
        }
        use BuildingKind::*;
        let cnt = |k: BuildingKind| v.count[k as usize];
        let room = w.players[me as usize].pop_cap - w.players[me as usize].pop;
        let pending = w.bldgs.iter().filter(|b| b.owner == me && !b.done).map(|b| b.kind.def().pop).sum::<i32>();
        let margin = 3 + n / 9 + if era >= Era::Late { 6 } else { 0 };
        let mut want: Vec<(BuildingKind, V2)> = Vec::new();
        if self.halls(w).next().is_none() && cnt(Palace) == 0 {
            want.push((Palace, start));
        }
        if room + pending < margin && w.players[me as usize].pop_cap < POP_LIMIT {
            want.push((Dwelling, start));
        }
        let near = |k: NodeKind, r: i32| {
            let c = w.map.comp_at(w.units.get(*v.settlers.first()?)?.pos.tx(), w.units.get(*v.settlers.first()?)?.pos.ty());
            w.nearest_node(k, start, c, r, 0).map(|i| w.map.nodes[i as usize].pos())
        };
        let served = |at: V2, bit: u8, r: i32| w.bldgs.iter().any(|b| b.owner == me && b.kind.def().drop & bit != 0 && b.rect().dist(at) < r * ONE);
        // Drop-offs follow the resources.
        for (k, b, bit, min) in [(NodeKind::Berry, Granary, 1u8, 6), (NodeKind::Tree, Storehouse, 2, 7), (NodeKind::ClayPit, Storehouse, 4, 14), (NodeKind::Vein, Storehouse, 8, 20)] {
            let depots = cnt(Granary) + cnt(Storehouse);
            if n >= min && depots < 2 + n / 9 && let Some(at) = near(k, 34) && !served(at, bit, 7) && w.explored(me, at.tx(), at.ty()) {
                want.push((b, at));
            }
        }
        if cnt(Granary) == 0 && n >= 9 {
            want.push((Granary, start));
        }
        let overseas = self.overseas(w);
        let berths = if overseas && era >= Era::Late && self.level != Difficulty::Gentle { 2 } else { 1 };
        if cnt(Harbour) < berths
            && n >= if cnt(Harbour) > 0 { 40 } else if overseas { 10 } else { 13 }
            && (overseas || self.sea_foe(w) || self.fish_near(w, start, 34) >= 3)
            && let Some((x, y)) = self.find_haven(w, overseas)
        {
            want.push((Harbour, V2::tile(x, y)));
        }
        if n >= 13 && cnt(MusterYard) == 0 {
            want.push((MusterYard, start));
        }
        if n >= 15 && cnt(Storehouse) == 0 {
            want.push((Storehouse, start));
        }
        if era >= Era::Middle {
            for (k, min) in [(BowLodge, 20), (Smithy, 24), (Stables, 28), (Exchange, 32)] {
                if n >= min.min(self.settler_goal(era) - 4) && cnt(k) == 0 {
                    want.push((k, start));
                }
            }
            if self.level != Difficulty::Gentle && cnt(Watchtower) < 1 + n / 24 && n > 26 {
                want.push((Watchtower, start));
            }
        }
        let berries = near(NodeKind::Berry, 12).is_some();
        let fields_goal = if berries && n < 18 { 0 } else { n * 42 / 100 };
        let (fields_goal, larder) = if w.fall.is_some() { (fields_goal * 4 / 3, 1500) } else { (fields_goal, 500) };
        if cnt(Field) < fields_goal && w.players[me as usize].stock[0] < larder {
            let hub = w.bldgs.iter().filter(|b| b.owner == me && b.kind.def().drop & 1 != 0).map(|b| {
                let c = b.rect().center();
                let crowd = w.bldgs.iter().filter(|f| f.kind == Field && f.rect().dist(c) < 6 * ONE).count();
                (crowd > 7, b.id, c)
            });
            if let Some((_, _, c)) = hub.min_by_key(|h| (h.0, h.1)) {
                want.push((Field, c));
            }
        }
        if era >= Era::Late {
            let extra = if self.level == Difficulty::Fierce { 3 } else if self.level == Difficulty::Steady { 2 } else { 1 };
            for (k, c) in [(SiegeYard, 1), (MusterYard, extra), (BowLodge, extra), (Stables, extra)] {
                if cnt(k) < c {
                    want.push((k, start));
                }
            }
            if self.level != Difficulty::Gentle && cnt(Palace) < 2 && n > 40 {
                want.push((Palace, start));
            }
        }
        if era == Era::Great && self.level == Difficulty::Fierce && cnt(Monument) == 0 {
            want.push((Monument, start));
        }
        let Some((k, at)) = want.first().copied() else { return };
        // Later wishes may be cheap enough to start while saving for the first.
        let pick = if w.afford(me, w.building_cost(me, k)) {
            Some((k, at))
        } else {
            want.iter().skip(1).copied().find(|(o, _)| {
                let (a, b, s) = (w.building_cost(me, *o), w.building_cost(me, k), w.players[me as usize].stock);
                k != Dwelling && (0..4).all(|i| s[i] >= a[i] + if a[i] > 0 { b[i] } else { 0 })
            })
        };
        let Some((k, at)) = pick else { return };
        let spot = if k == Harbour { Some((at.tx(), at.ty())) } else { self.site(w, k, at) };
        let Some((x, y)) = spot else { return };
        let c = V2::tile(x, y);
        let crew = match k {
            Palace | Monument => 6,
            Dwelling | Field => 1,
            _ => 2,
        };
        let mut units = Vec::new();
        for _ in 0..crew {
            let mut free = View { settlers: v.settlers.clone(), idle: v.idle.clone(), on: v.on, army: vec![], scouts: vec![], netters: vec![], ferries: vec![], traders: vec![], fleet: vec![], count: v.count, done: v.done };
            free.settlers.retain(|s| !units.contains(s));
            free.idle.retain(|s| !units.contains(s));
            if let Some(h) = self.hand(w, &free, c) {
                units.push(h);
            }
        }
        if !units.is_empty() {
            out.push(Cmd::Place { kind: k, x, y, units, queue: false });
        }
    }

    /// Closest settler who can be spared.
    fn hand(&self, w: &World, v: &View, at: V2) -> Option<Id> {
        v.settlers
            .iter()
            .filter_map(|s| w.units.get(*s))
            .filter(|u| matches!(u.order, Order::Idle | Order::Gather { .. }))
            .min_by_key(|u| (u.pos.dist(at) + u.carry * ONE / 3 - if u.idle() { 6 * ONE } else { 0 }, u.id))
            .map(|u| u.id)
    }

    /// Nearest spot that fits with a walkway around it.
    fn site(&self, w: &World, k: BuildingKind, at: V2) -> Option<(i32, i32)> {
        let s = k.def().size;
        let (gap, first) = match k {
            BuildingKind::Field => (0, 2),
            BuildingKind::Granary | BuildingKind::Storehouse => (1, 1),
            BuildingKind::Watchtower => (1, 7),
            BuildingKind::Palace => (2, 6),
            _ => (1, 4),
        };
        let ground = Self::ground(w, self.me);
        for r in first..26 {
            let mut spots: Vec<(i32, i32)> = ring(at.tx(), at.ty(), r).map(|(x, y)| (x - s / 2, y - s / 2)).collect();
            // Not always the same corner first.
            let turn = (self.me as usize * 5 + w.bldgs.len() * 3) % spots.len();
            spots.rotate_left(turn);
            for (x, y) in spots {
                if !w.map.fits(k, Rect::sized(x, y, s)) || w.can_place(self.me, k, x, y).is_err() || !w.map.touches(Rect::sized(x, y, s), ground) {
                    continue;
                }
                let clear = Rect::sized(x, y, s).grow(gap).tiles().all(|(a, b)| {
                    w.map.inside(a, b) && {
                        let i = w.map.at(a, b);
                        w.map.bld_at[i] == crate::map::NONE && (w.map.block[i] == 0 || k == BuildingKind::Storehouse || k == BuildingKind::Granary)
                    }
                });
                let hall_ok = k != BuildingKind::Palace || w.bldgs.iter().all(|b| b.kind != BuildingKind::Palace || b.rect().dist(V2::tile(x, y)) > 14 * ONE);
                if clear && hall_ok {
                    return Some((x, y));
                }
            }
        }
        None
    }

    /// Put idle hands to work and rebalance toward what is short.
    fn work(&mut self, w: &World, v: &View, out: &mut Vec<Cmd>) {
        let pl = &w.players[self.me as usize];
        let n = v.settlers.len() as i32;
        let share: [i32; 4] = match pl.era {
            Era::Early if n < 8 => [70, 30, 0, 0],
            Era::Early => [62, 34, 4, 0],
            Era::Middle => [46, 40, 10, 4],
            Era::Late => [42, 30, 8, 20],
            Era::Great => [40, 24, 10, 26],
        };
        // More hands to what runs dry, fewer to what lies in heaps.
        let press: [i32; 4] = std::array::from_fn(|r| share[r] * match pl.stock[r] { ..80 => 16, 80..200 => 13, 200..500 => 10, 500..900 => 6, _ => 2 });
        let all = press.iter().sum::<i32>().max(1);
        let share = press.map(|s| s * 100 / all);
        let mut on = v.on;
        // What was looked for around the town and not found there.
        let mut gone: Vec<(NodeKind, u16)> = Vec::new();
        let mut assign = |u: Id, on: &mut [i32; 4], out: &mut Vec<Cmd>| {
            let Some(unit) = w.units.get(u) else { return };
            let mut order: Vec<usize> = (0..4).collect();
            // Most under-served first, leaning toward an empty store.
            order.sort_by_key(|r| {
                let lack = share[*r] * n / 100 - on[*r];
                let dry = if share[*r] > 0 && pl.stock[*r] < 60 { 2 } else { 0 };
                let rich = if pl.stock[*r] > 900 { 4 } else { 0 };
                (-(lack + dry - rich), *r)
            });
            let c = w.map.comp_at(unit.pos.tx(), unit.pos.ty());
            let home = V2::tile(pl.start.0, pl.start.1);
            for r in order {
                let kinds: &[NodeKind] = [&[NodeKind::Carcass, NodeKind::Berry][..], &[NodeKind::Tree], &[NodeKind::ClayPit], &[NodeKind::Vein]][r];
                if r == 0 {
                    if let Some(f) = w.free_field(self.me, unit.pos, u) && on[0] > 6 {
                        on[0] += 1;
                        out.push(Cmd::Work { units: vec![u], building: f, queue: false });
                        return;
                    }
                    let herd = w.units.iter().filter(|e| e.owner == GAIA && w.visible(self.me, e.pos) && e.pos.dist(home) < 16 * ONE).min_by_key(|e| (e.pos.dist(unit.pos), e.id));
                    if let Some(e) = herd && on[0] > 3 && on[0] < 9 {
                        on[0] += 1;
                        out.push(Cmd::Attack { units: vec![u], target: Target::Unit(e.id), queue: false });
                        return;
                    }
                }
                for k in kinds {
                    let from = if w.nearest_node(*k, unit.pos, c, 6, 0).is_some() { unit.pos } else { home };
                    if from == home && gone.contains(&(*k, c)) {
                        continue;
                    }
                    let found = w.nearest_node(*k, from, c, 38, u.idx() as i32 % 3);
                    if found.is_none() {
                        gone.push((*k, c));
                    }
                    if let Some(i) = found {
                        let nd = &w.map.nodes[i as usize];
                        if w.explored(self.me, nd.x, nd.y) {
                            on[r] += 1;
                            out.push(Cmd::Gather { units: vec![u], node: i, queue: false });
                            return;
                        }
                    }
                }
                if r == 0 && let Some(f) = w.free_field(self.me, unit.pos, u) {
                    on[0] += 1;
                    out.push(Cmd::Work { units: vec![u], building: f, queue: false });
                    return;
                }
            }
        };
        for u in &v.idle {
            assign(*u, &mut on, out);
        }
        for u in v.netters.iter().filter_map(|i| w.units.get(*i)).filter(|u| u.idle()) {
            if let Some(i) = w.nearest_node(NodeKind::Fish, u.pos, w.region_of(u), 40, u.id.idx() as i32 % 3)
                && w.explored(self.me, w.map.nodes[i as usize].x, w.map.nodes[i as usize].y)
            {
                out.push(Cmd::Gather { units: vec![u.id], node: i, queue: false });
            }
        }
        // Move one or two workers from the fattest job to the leanest.
        if v.idle.is_empty() && w.tick % 120 < 24 && n > 6 {
            let gap = |r: usize| on[r] - share[r] * n / 100;
            let over = (0..4).max_by_key(|r| (gap(*r), *r)).unwrap();
            let under = (0..4).min_by_key(|r| (gap(*r), *r)).unwrap();
            if gap(over) >= 3 && gap(under) <= -2 {
                let who = v.settlers.iter().filter_map(|s| w.units.get(*s)).find(|u| {
                    u.carry == 0
                        && match u.order {
                            Order::Gather { kind, .. } => kind.res() as usize == over,
                            Order::Farm { .. } => over == 0 && pl.stock[0] > 700,
                            _ => false,
                        }
                });
                if let Some(u) = who {
                    on[over] -= 1;
                    assign(u.id, &mut on, out);
                }
            }
        }
    }

    fn fight(&mut self, w: &World, v: &View, out: &mut Vec<Cmd>) {
        let me = self.me;
        let home = V2::tile(w.players[me as usize].start.0, w.players[me as usize].start.1);
        let ground = Self::ground(w, me);
        let overseas = self.overseas(w);
        self.wave.retain(|i| w.units.get(*i).is_some());
        // Whoever stands on a foreign shore is part of the attack.
        let crossing = |i: &Id| self.crossing.as_ref().is_some_and(|c| c.troops.contains(i));
        let ashore: Vec<Id> = v.army.iter().copied().filter(|i| !self.wave.contains(i) && !crossing(i) && w.units.get(*i).is_some_and(|u| overseas && w.region_of(u) != ground && w.region_of(u) != 0)).collect();
        let waiting: Vec<Id> = v.army.iter().copied().filter(crossing).collect();
        self.wave.extend(ashore);
        // Defence comes first: everyone at home answers a raid.
        let mut threat: Option<(i32, V2, bool)> = None;
        let town: Vec<Rect> = w.bldgs.iter().filter(|b| b.owner == me).map(|b| b.rect()).collect();
        let land = town.iter().copied().reduce(Rect::join).map(|r| r.grow(9));
        for u in w.units.iter().filter(|u| land.is_some_and(|l| l.has(u.pos.tx(), u.pos.ty())) && w.foes(me, u.owner) && w.visible(me, u.pos)) {
            let near = town.iter().map(|b| b.dist(u.pos)).min().unwrap_or(i32::MAX);
            let far = if u.kind.military() { 9 } else { 4 };
            if near < far * ONE && threat.is_none_or(|t| near < t.0) {
                threat = Some((near, u.pos, u.kind.sea()));
            }
        }
        if self.level != Difficulty::Gentle {
            self.take_shelter(w, v, home, out);
        }
        let guard: Vec<Id> = v.army.iter().copied().filter(|i| !self.wave.contains(i) && !waiting.contains(i)).collect();
        if let Some((_, at, afloat)) = threat {
            let free: Vec<Id> = guard.iter().copied().filter(|i| w.units.get(*i).is_some_and(|u| matches!(u.order, Order::Idle | Order::Move { .. }) && (!afloat || u.kind.def().shot.is_some()))).collect();
            if !free.is_empty() {
                out.push(Cmd::Move { units: free, to: at, attack: true, queue: false });
            }
            // A town with no soldiers defends itself with tools.
            if guard.is_empty() && v.army.is_empty() && !afloat {
                let mob: Vec<Id> = v.settlers.iter().copied().filter(|s| w.units.get(*s).is_some_and(|u| u.pos.dist(at) < 7 * ONE && !matches!(u.order, Order::Attack { .. }))).take(8).collect();
                let foe = w.units.iter().filter(|u| w.foes(me, u.owner) && w.visible(me, u.pos)).min_by_key(|u| (u.pos.dist(at), u.id));
                if let Some(f) = foe && !mob.is_empty() {
                    out.push(Cmd::Attack { units: mob, target: Target::Unit(f.id), queue: false });
                }
            }
        } else {
            // Gather at a muster point in front of town.
            let mid = V2::new(w.map.n * ONE / 2, w.map.n * ONE / 2);
            let post = home + (mid - home).with_len(9 * ONE);
            let stray: Vec<Id> = guard.iter().copied().filter(|i| w.units.get(*i).is_some_and(|u| u.idle() && u.pos.dist(post) > 7 * ONE)).collect();
            if !stray.is_empty() {
                out.push(Cmd::Move { units: stray, to: post, attack: true, queue: false });
            }
        }
        let (base, step, wait) = match self.level {
            Difficulty::Gentle => (8, 3, 4200),
            Difficulty::Steady => (14, 7, 2600),
            Difficulty::Fierce => (18, 10, 1500),
        };
        let need = (base + step * self.wave_no).min(match self.level {
            Difficulty::Gentle => 18,
            Difficulty::Steady => 42,
            Difficulty::Fierce => 75,
        });
        let calm = threat.is_none();
        let urgent = w.monument.is_some_and(|(p, _)| p != me);
        if overseas {
            self.cross(w, v, &guard, need, calm || urgent, wait, out);
            return;
        }
        if self.wave.is_empty() && (calm || urgent) && w.tick >= self.next_wave && (guard.len() as i32 >= need || (urgent && guard.len() >= 6)) {
            self.aim = self.pick_aim(w, home, None);
            if self.aim.is_some() {
                self.wave = guard;
                self.wave_no += 1;
                self.next_wave = w.tick + wait;
            }
        }
        if !self.wave.is_empty() {
            // Press on to the next target as each falls.
            let idle: Vec<Id> = self.wave.iter().copied().filter(|i| w.units.get(*i).is_some_and(|u| u.idle())).collect();
            if idle.len() * 2 >= self.wave.len() {
                self.aim = self.pick_aim(w, self.center(w).unwrap_or(home), None);
            }
            match self.aim {
                Some(at) if !idle.is_empty() => out.push(Cmd::March { units: idle, to: at, queue: false }),
                None => self.wave.clear(),
                _ => {}
            }
        }
    }

    /// Bring the settlers in when more foes are at the gates than there are men to meet them.
    fn take_shelter(&self, w: &World, v: &View, home: V2, out: &mut Vec<Cmd>) {
        let near = |u: &&Unit| u.pos.dist(home) < 16 * ONE && u.kind.military() && !u.kind.sea();
        let foes = w.units.iter().filter(|u| w.foes(self.me, u.owner) && w.visible(self.me, u.pos)).filter(near).count();
        let men = v.army.iter().filter_map(|i| w.units.get(*i)).filter(near).count();
        let hiding = w.within.iter().any(|x| x.1.owner == self.me);
        if foes >= 4 && foes * 2 > men * 3 {
            if !hiding {
                out.push(Cmd::Alarm);
            }
        } else if hiding && foes <= men {
            out.push(Cmd::AllClear { building: None });
        }
    }

    /// Attack a rival on another island: load, sail, land, and fight on from there.
    #[allow(clippy::too_many_arguments)]
    fn cross(&mut self, w: &World, v: &View, guard: &[Id], need: i32, clear: bool, wait: u32, out: &mut Vec<Cmd>) {
        // Those already over there press on toward whatever they can walk to.
        let idle: Vec<Id> = self.wave.iter().copied().filter(|i| w.units.get(*i).is_some_and(|u| u.idle())).collect();
        let mut stuck = Vec::new();
        if idle.len() * 2 >= self.wave.len() && let Some(u) = idle.first().and_then(|i| w.units.get(*i)) {
            let c = w.region_of(u);
            let (here, other): (Vec<Id>, Vec<Id>) = idle.iter().partition(|i| w.units.get(**i).is_some_and(|o| w.region_of(o) == c));
            match self.pick_aim(w, u.pos, Some(c)) {
                Some(at) => out.push(Cmd::March { units: here, to: at, queue: false }),
                None => stuck = here,
            }
            self.wave.retain(|i| !other.contains(i));
        }
        if let Some(mut c) = self.crossing.take() {
            c.ships.retain(|i| w.units.get(*i).is_some());
            c.troops.retain(|i| w.units.held(*i));
            let aboard: i32 = c.ships.iter().filter_map(|i| w.units.get(*i)).map(|s| s.cargo.len() as i32).sum();
            let waiting: Vec<Id> = c.troops.iter().copied().filter(|i| w.units.get(*i).is_some()).collect();
            if !c.sailing {
                let late = w.tick > c.since + 1500;
                if c.ships.is_empty() || late && aboard == 0 {
                    return;
                }
                if waiting.is_empty() || late {
                    c.sailing = true;
                    c.since = w.tick;
                    c.troops.retain(|i| !waiting.contains(i));
                    out.push(Cmd::Land { units: c.ships.clone(), to: c.to, queue: false });
                    if let Some((at, _)) = w.landing_for(c.ships[0], c.to) {
                        let escort: Vec<Id> = v.fleet.iter().copied().filter(|i| w.units.get(*i).is_some_and(|u| u.order != Order::Explore)).collect();
                        if !escort.is_empty() {
                            out.push(Cmd::Move { units: escort, to: at, attack: true, queue: false });
                        }
                    }
                } else if (w.tick - c.since) % 200 < 12 {
                    let slack: Vec<Id> = waiting.into_iter().filter(|i| w.units.get(*i).is_some_and(|u| !matches!(u.order, Order::Board { .. }))).collect();
                    if let Some(s) = c.ships.iter().filter_map(|i| w.units.get(*i)).max_by_key(|s| (s.room(), s.id))
                        && !slack.is_empty()
                    {
                        out.push(Cmd::Board { units: slack, ship: s.id, queue: false });
                    }
                }
            } else if aboard == 0 {
                // Everyone is down (or drowned): bring the ships back for the next load.
                if let Some(h) = w.bldgs.iter().find(|b| b.owner == self.me && b.kind == BuildingKind::Harbour) {
                    out.push(Cmd::Move { units: c.ships, to: h.rect().center(), attack: false, queue: false });
                }
                return;
            } else {
                let slack: Vec<Id> = c.ships.iter().copied().filter(|i| w.units.get(*i).is_some_and(|s| s.idle() && !s.cargo.is_empty())).collect();
                if !slack.is_empty() {
                    out.push(Cmd::Land { units: slack, to: c.to, queue: false });
                }
            }
            self.crossing = Some(c);
            return;
        }
        let ships: Vec<&Unit> = v.ferries.iter().filter_map(|i| w.units.get(*i)).collect();
        let room: i32 = ships.iter().map(|s| s.room()).sum();
        let (mut troops, from) = if !stuck.is_empty() {
            (stuck, self.center(w))
        } else if clear && w.tick >= self.next_wave && guard.len() as i32 >= need.min(room.max(8)) {
            (guard.to_vec(), None)
        } else {
            return;
        };
        let Some(first) = ships.iter().max_by_key(|s| (s.room(), s.id)).filter(|_| room > 0) else { return };
        let near = from.unwrap_or(first.pos);
        let Some(aim) = self.pick_aim(w, near, None) else { return };
        let Some(to) = self.beach(w, first.id, aim) else { return };
        troops.sort_by_key(|i| (w.units.get(*i).map(|u| u.pos.dist(first.pos)), *i));
        let mut left = room;
        troops.retain(|i| {
            left -= w.units.get(*i).map_or(99, |u| u.kind.def().pop);
            left >= 0
        });
        if from.is_none() {
            self.wave_no += 1;
            self.next_wave = w.tick + wait;
        }
        self.wave.retain(|i| !troops.contains(i));
        out.push(Cmd::Board { units: troops.clone(), ship: first.id, queue: false });
        self.aim = Some(aim);
        self.crossing = Some(Crossing { ships: ships.iter().map(|s| s.id).collect(), troops, sailing: false, since: w.tick, to });
    }

    /// A landing place within reach of the target, out of range of known towers if possible.
    fn beach(&self, w: &World, ship: Id, aim: V2) -> Option<V2> {
        let (ax, ay) = w.map.nearest_free(aim.tx(), aim.ty(), None, 8)?;
        let (c, s) = (w.map.comp_at(ax, ay), w.units.get(ship)?);
        let mut spots = vec![aim];
        for d in [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)] {
            spots.push(aim + V2::new(d.0 * ONE, d.1 * ONE).with_len(13 * ONE));
        }
        spots
            .into_iter()
            .filter_map(|p| w.map.landing(w.region_of(s), c, p))
            .map(|(at, to)| {
                let (at, to) = (V2::tile(at.0, at.1), V2::tile(to.0, to.1));
                let guns = w.bldgs.iter().filter(|b| w.foes(self.me, b.owner) && b.kind.def().atk > 0 && w.seen_building(self.me, b) && b.rect().dist(at) < b.kind.def().range + 2 * ONE).count() as i32;
                (guns * 40 + (at.dist(aim) + at.dist(s.pos) / 2) / ONE, to)
            })
            .min_by_key(|b| (b.0, b.1.x, b.1.y))
            .map(|b| b.1)
    }

    /// Warships guard the boats and the harbour, and raid the enemy's shores.
    fn sail(&mut self, w: &World, v: &View, out: &mut Vec<Cmd>) {
        let free: Vec<Id> = v.fleet.iter().copied().filter(|i| w.units.get(*i).is_some_and(|u| matches!(u.order, Order::Idle | Order::Move { .. }))).collect();
        let Some(lead) = free.first().and_then(|i| w.units.get(*i)) else { return };
        let sea = w.region_of(lead);
        let me = self.me;
        let mine: Vec<V2> = w.units.iter().filter(|u| u.owner == me && u.kind.sea() && !u.kind.military()).map(|u| u.pos)
            .chain(w.bldgs.iter().filter(|b| b.owner == me).map(|b| b.rect().center())).collect();
        let waters = mine.iter().map(|p| Rect::sized(p.tx(), p.ty(), 1)).reduce(Rect::join).map(|r| r.grow(10));
        let foe = w.units.iter()
            .filter(|u| waters.is_some_and(|l| l.has(u.pos.tx(), u.pos.ty())) && w.foes(me, u.owner) && w.visible(me, u.pos))
            .filter_map(|u| mine.iter().map(|m| m.dist(u.pos)).min().map(|d| (d, u.id, u.pos)))
            .filter(|f| f.0 < 10 * ONE && w.engages(lead, Rect::sized(f.2.tx(), f.2.ty(), 1)))
            .min_by_key(|f| (f.0, f.1));
        if let Some((_, _, at)) = foe {
            out.push(Cmd::Move { units: free, to: at, attack: true, queue: false });
            return;
        }
        let ready = [3, 4, 5][self.level as usize];
        if w.tick < self.sortie_next || free.len() < ready || self.crossing.as_ref().is_some_and(|c| !c.sailing) {
            return;
        }
        self.sortie_next = w.tick + [4000, 2400, 1500][self.level as usize];
        let shore = w.bldgs.iter()
            .filter(|b| w.foes(me, b.owner) && w.seen_building(me, b) && b.kind != BuildingKind::Palisade && w.engages(lead, b.rect()))
            .min_by_key(|b| (b.rect().dist(lead.pos), b.id))
            .map(|b| b.rect().center());
        let to = shore.or_else(|| {
            w.map.starts.iter().filter(|s| !w.explored(me, s.0, s.1))
                .filter_map(|s| w.map.nearest(true, s.0, s.1, Some(sea), 30))
                .map(|(x, y)| V2::tile(x, y))
                .min_by_key(|p| p.dist(lead.pos))
        });
        if let Some(at) = to {
            out.push(Cmd::Move { units: free, to: at, attack: true, queue: false });
        }
    }

    fn center(&self, w: &World) -> Option<V2> {
        let us: Vec<V2> = self.wave.iter().filter_map(|i| w.units.get(*i)).map(|u| u.pos).collect();
        let n = us.len() as i64;
        (n > 0).then(|| V2::new((us.iter().map(|p| p.x as i64).sum::<i64>() / n) as i32, (us.iter().map(|p| p.y as i64).sum::<i64>() / n) as i32))
    }

    /// Nearest known enemy building, else an unexplored likely start. With `only`, just
    /// what can be walked to from that region.
    fn pick_aim(&self, w: &World, from: V2, only: Option<u16>) -> Option<V2> {
        let near = |r: Rect| only.is_none_or(|c| w.map.touches(r, c));
        if let Some((p, _)) = w.monument && w.foes(self.me, p)
            && let Some(b) = w.bldgs.iter().find(|b| b.kind == BuildingKind::Monument && b.owner == p && near(b.rect()))
        {
            return Some(b.rect().center());
        }
        let known = w
            .bldgs
            .iter()
            .filter(|b| w.foes(self.me, b.owner) && w.seen_building(self.me, b) && b.kind != BuildingKind::Palisade && near(b.rect()))
            .min_by_key(|b| (b.rect().dist(from) + w.regard(self.me, b.owner) * ONE / 5, b.id))
            .map(|b| b.rect().center());
        known.or_else(|| {
            let c = w.map.comp_at(from.tx(), from.ty());
            let start = w.map.starts.iter().filter(|s| !w.explored(self.me, s.0, s.1) && near(Rect::sized(s.0, s.1, 1).grow(2))).map(|s| V2::tile(s.0, s.1)).min_by_key(|s| s.dist(from));
            start.or_else(|| {
                // Sweep the dark corners for survivors.
                let n = w.map.n;
                (0..(n / 6) * (n / 6))
                    .map(|i| ((i % (n / 6)) * 6 + 3, (i / (n / 6)) * 6 + 3))
                    .filter(|(x, y)| !w.explored(self.me, *x, *y) && w.map.comp_at(*x, *y) == c)
                    .map(|(x, y)| V2::tile(x, y))
                    .min_by_key(|p| p.dist(from))
            })
        })
        .or_else(|| {
            let c = w.map.comp_at(from.tx(), from.ty());
            let mut dice = Rng(w.tick as u64 ^ (self.me as u64) << 40);
            (0..40)
                .map(|_| (dice.range(2, w.map.n - 3), dice.range(2, w.map.n - 3)))
                .find(|(x, y)| w.map.comp_at(*x, *y) == c && !w.visible(self.me, V2::tile(*x, *y)))
                .map(|(x, y)| V2::tile(x, y))
        })
    }

    /// Idle scouts look around by themselves; a warship does the same where land ends.
    fn scout(&mut self, w: &World, v: &View, out: &mut Vec<Cmd>) {
        let free = |ids: &[Id], k: UnitKind| ids.iter().copied().filter(|i| w.units.get(*i).is_some_and(|u| u.idle() && u.kind == k)).collect::<Vec<_>>();
        let land = free(&v.scouts, UnitKind::Outrunner);
        if !land.is_empty() && w.tick >= self.scout_next[0] {
            self.scout_next[0] = w.tick + 4800;
            out.push(Cmd::Explore { units: land });
        }
        let busy = v.fleet.iter().any(|i| w.units.get(*i).is_some_and(|u| u.order == Order::Explore));
        if !busy && w.tick >= self.scout_next[1] && self.overseas(w)
            && let Some(s) = free(&v.fleet, UnitKind::Galley).first()
        {
            self.scout_next[1] = w.tick + 3000;
            out.push(Cmd::Explore { units: vec![*s] });
        }
    }
}
