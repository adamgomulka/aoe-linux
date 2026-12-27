//! Computer opponent. It plays through the same commands as a person, pays the same
//! costs, and only knows what its own people have seen.

use crate::cmd::{Cmd, ring};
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
    scout_leg: u32,
    aim: Option<V2>,
}

struct View {
    settlers: Vec<Id>,
    idle: Vec<Id>,
    on: [i32; 4],
    army: Vec<Id>,
    scouts: Vec<Id>,
    count: [i32; 15],
    done: [i32; 15],
}

impl Ai {
    pub fn new(me: u8, level: Difficulty) -> Ai {
        Ai { me, level, wave: Vec::new(), wave_no: 0, next_wave: 0, scout_leg: 0, aim: None }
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
            settlers: vec![], idle: vec![], on: [0; 4], army: vec![], scouts: vec![], count: [0; 15], done: [0; 15],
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
        let pace = match self.level {
            Difficulty::Gentle => 50,
            Difficulty::Steady => 24,
            Difficulty::Fierce => 12,
        };
        if !(w.tick + self.me as u32 * 7).is_multiple_of(pace) {
            return Vec::new();
        }
        let v = self.survey(w);
        let hopeless = v.army.is_empty() && v.settlers.len() < 4 && w.tick > 6000
            && self.halls(w).next().is_none()
            && !w.afford(self.me, BuildingKind::Hearthhall.def().cost);
        if hopeless {
            return vec![Cmd::Resign];
        }
        let mut out = Vec::new();
        self.grow(w, &v, &mut out);
        self.build(w, &v, &mut out);
        self.work(w, &v, &mut out);
        self.fight(w, &v, &mut out);
        self.scout(w, &v, &mut out);
        out
    }

    fn halls<'a>(&self, w: &'a World) -> impl Iterator<Item = &'a Building> {
        let me = self.me;
        w.bldgs.iter().filter(move |b| b.owner == me && b.done && b.kind == BuildingKind::Hearthhall)
    }

    /// Settlers, eras, technologies and soldiers.
    fn grow(&mut self, w: &World, v: &View, out: &mut Vec<Cmd>) {
        let me = self.me;
        let pl = &w.players[me as usize];
        let n = v.settlers.len() as i32;
        let goal = self.settler_goal(pl.era);
        let mut stock = pl.stock;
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
            if h.queue.len() < 2 && n + (h.queue.len() as i32) < goal && spend([50, 0, 0, 0], if n >= ready[pl.era.min(Era::Bronze) as usize] { hold } else { [0; 4] }) {
                out.push(Cmd::Train { building: h.id, kind: UnitKind::Settler });
            }
        }
        let wants: &[Tech] = &[
            Tech::Handcarts, Tech::SharpAxes, Tech::Irrigation, Tech::ForgedBlades, Tech::KilnWorks, Tech::TrueFletching, Tech::HideArmour,
            Tech::DeepShafts, Tech::TemperedBlades, Tech::ScaleArmour, Tech::SeedStores, Tech::LongLimbs, Tech::HorseBreeding, Tech::FiredBrick,
        ];
        let mut started = 0;
        for t in wants {
            if self.level == Difficulty::Gentle && pl.techs.count_ones() >= 5 || started > 0 {
                break;
            }
            if w.can_research(me, *t).is_ok()
                && let Some(b) = w.bldgs.iter().find(|b| b.owner == me && b.done && b.kind == t.def().at && b.queue.is_empty())
                && spend(t.def().cost, [hold[0] + 60, hold[1] + 40, hold[2], hold[3]])
            {
                out.push(Cmd::Research { building: b.id, tech: *t });
                started += 1;
            }
        }
        let cap = match self.level {
            Difficulty::Gentle => 24,
            Difficulty::Steady => 60,
            Difficulty::Fierce => 110,
        };
        // Before the Bronze Era keep only a guard, so growth comes first.
        let cap = if pl.era <= Era::Clay { cap / 4 } else { cap };
        if v.army.len() as i32 >= cap {
            return;
        }
        for b in w.bldgs.iter().filter(|b| b.owner == me && b.done && b.queue.len() < 2) {
            if b.kind == BuildingKind::Hearthhall {
                continue;
            }
            let mut picks: Vec<UnitKind> = b.kind.trains().filter(|k| w.can_train(me, *k).is_ok() && *k != UnitKind::Outrunner).collect();
            if picks.is_empty() {
                continue;
            }
            // Favour later units; vary with the clock so the mix stays broad.
            picks.sort_by_key(|k| (k.def().era, k.def().cost.iter().sum::<i32>()));
            let span = picks.len().min(3);
            let k = picks[picks.len() - 1 - (w.tick as usize / 97 + b.id.idx()) % span];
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
            let hi = Res::ALL.into_iter().max_by_key(|r| stock[*r as usize]).unwrap();
            let lo = Res::ALL.into_iter().min_by_key(|r| stock[*r as usize]).unwrap();
            if stock[hi as usize] > 700 && stock[lo as usize] < 120 {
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
        for b in w.bldgs.iter().filter(|b| b.owner == me && !b.done) {
            let staffed = v.settlers.iter().any(|s| w.units.get(*s).is_some_and(|u| u.order == Order::Build { b: b.id }));
            if !staffed && let Some(h) = self.hand(w, v, b.rect().center()) {
                out.push(Cmd::Work { units: vec![h], building: b.id, queue: false });
            }
        }
        if sites > n / 14 {
            return;
        }
        use BuildingKind::*;
        let cnt = |k: BuildingKind| v.count[k as usize];
        let room = w.players[me as usize].pop_cap - w.players[me as usize].pop;
        let pending = w.bldgs.iter().filter(|b| b.owner == me && !b.done).map(|b| b.kind.def().pop).sum::<i32>();
        let margin = 3 + n / 9 + if era >= Era::Bronze { 6 } else { 0 };
        let mut want: Vec<(BuildingKind, V2)> = Vec::new();
        if self.halls(w).next().is_none() && cnt(Hearthhall) == 0 {
            want.push((Hearthhall, start));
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
        if n >= 13 && cnt(MusterYard) == 0 {
            want.push((MusterYard, start));
        }
        if n >= 15 && cnt(Storehouse) == 0 {
            want.push((Storehouse, start));
        }
        if era >= Era::Clay {
            for (k, min) in [(BowLodge, 20), (Smithy, 24), (HorsePens, 28), (Exchange, 32)] {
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
        if cnt(Field) < fields_goal && w.players[me as usize].stock[0] < 500 {
            let hub = w.bldgs.iter().filter(|b| b.owner == me && b.kind.def().drop & 1 != 0).map(|b| {
                let c = b.rect().center();
                let crowd = w.bldgs.iter().filter(|f| f.kind == Field && f.rect().dist(c) < 6 * ONE).count();
                (crowd > 7, b.id, c)
            });
            if let Some((_, _, c)) = hub.min_by_key(|h| (h.0, h.1)) {
                want.push((Field, c));
            }
        }
        if era >= Era::Bronze {
            let extra = if self.level == Difficulty::Fierce { 3 } else if self.level == Difficulty::Steady { 2 } else { 1 };
            for (k, c) in [(EngineWorks, 1), (MusterYard, extra), (BowLodge, extra), (HorsePens, extra)] {
                if cnt(k) < c {
                    want.push((k, start));
                }
            }
            if self.level != Difficulty::Gentle && cnt(Hearthhall) < 2 && n > 40 {
                want.push((Hearthhall, start));
            }
        }
        if era == Era::Crown && self.level == Difficulty::Fierce && cnt(Monument) == 0 {
            want.push((Monument, start));
        }
        let Some((k, at)) = want.first().copied() else { return };
        // Later wishes may be cheap enough to start while saving for the first.
        let pick = if w.afford(me, k.def().cost) {
            Some((k, at))
        } else {
            want.iter().skip(1).copied().find(|(o, _)| {
                let (a, b, s) = (o.def().cost, k.def().cost, w.players[me as usize].stock);
                k != Dwelling && (0..4).all(|i| s[i] >= a[i] + if a[i] > 0 { b[i] } else { 0 })
            })
        };
        let Some((k, at)) = pick else { return };
        let Some((x, y)) = self.site(w, k, at) else { return };
        let c = V2::tile(x, y);
        let crew = match k {
            Hearthhall | Monument => 6,
            Dwelling | Field => 1,
            _ => 2,
        };
        let mut units = Vec::new();
        for _ in 0..crew {
            let mut free = View { settlers: v.settlers.clone(), idle: v.idle.clone(), on: v.on, army: vec![], scouts: vec![], count: v.count, done: v.done };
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
            BuildingKind::Hearthhall => (2, 6),
            _ => (1, 4),
        };
        for r in first..26 {
            let mut spots: Vec<(i32, i32)> = ring(at.tx(), at.ty(), r).map(|(x, y)| (x - s / 2, y - s / 2)).collect();
            // Not always the same corner first.
            let turn = (self.me as usize * 5 + w.bldgs.len() * 3) % spots.len();
            spots.rotate_left(turn);
            for (x, y) in spots {
                if w.can_place(self.me, k, x, y).is_err() {
                    continue;
                }
                let clear = Rect::sized(x, y, s).grow(gap).tiles().all(|(a, b)| {
                    w.map.inside(a, b) && {
                        let i = w.map.at(a, b);
                        w.map.bld_at[i] == crate::map::NONE && (w.map.block[i] == 0 || k == BuildingKind::Storehouse || k == BuildingKind::Granary)
                    }
                });
                let hall_ok = k != BuildingKind::Hearthhall || w.bldgs.iter().all(|b| b.kind != BuildingKind::Hearthhall || b.rect().dist(V2::tile(x, y)) > 14 * ONE);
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
            Era::Hearth if n < 8 => [70, 30, 0, 0],
            Era::Hearth => [62, 34, 4, 0],
            Era::Clay => [48, 32, 14, 6],
            Era::Bronze => [44, 24, 8, 24],
            Era::Crown => [40, 24, 10, 26],
        };
        let mut on = v.on;
        let assign = |u: Id, on: &mut [i32; 4], out: &mut Vec<Cmd>| {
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
                    let elk = w.units.iter().filter(|e| e.owner == GAIA && w.visible(self.me, e.pos) && e.pos.dist(home) < 16 * ONE).min_by_key(|e| (e.pos.dist(unit.pos), e.id));
                    if let Some(e) = elk && on[0] > 3 && on[0] < 9 {
                        on[0] += 1;
                        out.push(Cmd::Attack { units: vec![u], target: Target::Unit(e.id), queue: false });
                        return;
                    }
                }
                for k in kinds {
                    let from = if w.nearest_node(*k, unit.pos, c, 6, 0).is_some() { unit.pos } else { home };
                    if let Some(i) = w.nearest_node(*k, from, c, 38, u.idx() as i32 % 3) {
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
        self.wave.retain(|i| w.units.get(*i).is_some());
        // Defence comes first: everyone at home answers a raid.
        let mut threat: Option<(i32, V2)> = None;
        for u in w.units.iter().filter(|u| u.owner != me && u.owner != GAIA && w.visible(me, u.pos)) {
            let near = w.bldgs.iter().filter(|b| b.owner == me).map(|b| b.rect().dist(u.pos)).min().unwrap_or(i32::MAX);
            let far = if u.kind.military() { 9 } else { 4 };
            if near < far * ONE && threat.is_none_or(|t| near < t.0) {
                threat = Some((near, u.pos));
            }
        }
        let guard: Vec<Id> = v.army.iter().copied().filter(|i| !self.wave.contains(i)).collect();
        if let Some((_, at)) = threat {
            let free: Vec<Id> = guard.iter().copied().filter(|i| w.units.get(*i).is_some_and(|u| matches!(u.order, Order::Idle | Order::Move { .. }))).collect();
            if !free.is_empty() {
                out.push(Cmd::Move { units: free, to: at, attack: true, queue: false });
            }
            // A town with no soldiers defends itself with tools.
            if guard.is_empty() && v.army.is_empty() {
                let mob: Vec<Id> = v.settlers.iter().copied().filter(|s| w.units.get(*s).is_some_and(|u| u.pos.dist(at) < 7 * ONE && !matches!(u.order, Order::Attack { .. }))).take(8).collect();
                let foe = w.units.iter().filter(|u| u.owner != me && u.owner != GAIA && w.visible(me, u.pos)).min_by_key(|u| (u.pos.dist(at), u.id));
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
        if self.wave.is_empty() && (calm || urgent) && w.tick >= self.next_wave && (guard.len() as i32 >= need || (urgent && guard.len() >= 6)) {
            self.aim = self.pick_aim(w, home);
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
                self.aim = self.pick_aim(w, self.center(w).unwrap_or(home));
            }
            match self.aim {
                Some(at) if !idle.is_empty() => out.push(Cmd::Move { units: idle, to: at, attack: true, queue: false }),
                None => self.wave.clear(),
                _ => {}
            }
        }
    }

    fn center(&self, w: &World) -> Option<V2> {
        let us: Vec<V2> = self.wave.iter().filter_map(|i| w.units.get(*i)).map(|u| u.pos).collect();
        let n = us.len() as i64;
        (n > 0).then(|| V2::new((us.iter().map(|p| p.x as i64).sum::<i64>() / n) as i32, (us.iter().map(|p| p.y as i64).sum::<i64>() / n) as i32))
    }

    /// Nearest known enemy building, else an unexplored likely start.
    fn pick_aim(&self, w: &World, from: V2) -> Option<V2> {
        if let Some((p, _)) = w.monument && p != self.me
            && let Some(b) = w.bldgs.iter().find(|b| b.kind == BuildingKind::Monument && b.owner == p)
        {
            return Some(b.rect().center());
        }
        let known = w
            .bldgs
            .iter()
            .filter(|b| b.owner != self.me && w.seen_building(self.me, b) && b.kind != BuildingKind::Palisade)
            .min_by_key(|b| (b.rect().dist(from), b.id))
            .map(|b| b.rect().center());
        known.or_else(|| {
            let c = w.map.comp_at(from.tx(), from.ty());
            let start = w.map.starts.iter().filter(|s| !w.explored(self.me, s.0, s.1)).map(|s| V2::tile(s.0, s.1)).min_by_key(|s| s.dist(from));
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

    fn scout(&mut self, w: &World, v: &View, out: &mut Vec<Cmd>) {
        for s in &v.scouts {
            let Some(u) = w.units.get(*s).filter(|u| u.idle()) else { continue };
            let home = V2::tile(w.players[self.me as usize].start.0, w.players[self.me as usize].start.1);
            let c = w.map.comp_at(u.pos.tx(), u.pos.ty());
            let n = w.map.n;
            // Widening rings around home first, then the nearest unseen ground.
            self.scout_leg += 1;
            let to = if self.scout_leg <= 8 {
                let d = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)][self.scout_leg as usize % 8];
                Some(home + V2::new(d.0 * 15 * ONE, d.1 * 15 * ONE))
            } else {
                (0..(n / 5) * (n / 5))
                    .map(|i| ((i % (n / 5)) * 5 + 2, (i / (n / 5)) * 5 + 2))
                    .filter(|(x, y)| !w.explored(self.me, *x, *y) && w.map.comp_at(*x, *y) == c)
                    .map(|(x, y)| V2::tile(x, y))
                    .min_by_key(|p| p.dist(u.pos) + p.dist(home) / 2)
            };
            if let Some(t) = to {
                let t = V2::new(t.x.clamp(ONE, (n - 1) * ONE), t.y.clamp(ONE, (n - 1) * ONE));
                out.push(Cmd::Move { units: vec![*s], to: t, attack: false, queue: false });
            }
        }
    }
}
