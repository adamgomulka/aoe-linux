//! A general of little talent, who plays the stories to show that they can be won.

use cc_sim::story::Mark;
use cc_sim::units::Order;
use cc_sim::*;

/// The same story with other dice, and every soldier of the player's a step out of place.
#[allow(dead_code)] // The play-through tests go by the dice they are given.
pub fn luck(mut w: World, k: u32) -> World {
    if k > 0 {
        let mut r = Rng(k as u64);
        w.rng = Rng(r.next());
        let ids: Vec<Id> = w.units.iter().filter(|u| u.owner == 0 && u.kind.military()).map(|u| u.id).collect();
        for id in ids {
            let at = w.units.get(id).unwrap().pos + V2 { x: r.range(-ONE / 2, ONE / 2), y: r.range(-ONE / 2, ONE / 2) };
            if w.map.free(w.units.get(id).unwrap().kind.sea(), at.tx(), at.ty(), 0) {
                w.units.get_mut(id).unwrap().pos = at;
            }
        }
    }
    w
}

/// Keeps the king at home, every idle soldier near home fighting, and an army on the march
/// once it is big enough.
pub fn general(w: &World, tale: Tale, march: &mut u32) -> Vec<(u8, Cmd)> {
    let mut out = Vec::new();
    if !w.tick.is_multiple_of(20) {
        return out;
    }
    let stage = w.story.as_ref().unwrap().stage;
    if tale == Tale::Sinaranu {
        voyage(w, march, &mut out);
        return out;
    }
    if tale == Tale::Pylos {
        coast(w, march, &mut out);
        return out;
    }
    let mut home = V2::tile(w.players[0].start.0, w.players[0].start.1);
    if tale == Tale::Megiddo {
        // Everyone through the narrow road, the king last, then stand by the brook.
        let road = [(48, 75), (56, 64), (74, 51)];
        home = V2::tile(road[2].0, road[2].1);
        if w.tick == TPS * 30 {
            let all = |king: bool| w.units.iter().filter(|u| u.owner == 0 && (u.kind == UnitKind::King) == king).map(|u| u.id).collect::<Vec<_>>();
            for who in [all(false), all(true)] {
                for (i, (x, y)) in road.into_iter().enumerate() {
                    out.push((0, Cmd::Move { units: who.clone(), to: V2::tile(x, y), attack: true, queue: i > 0 }));
                }
            }
        }
        if stage == 0 {
            return out;
        }
        if stage == 3 || stage == 7 {
            let men: Vec<Id> = w.units.iter().filter(|u| u.owner == 0 && u.kind != UnitKind::King && !matches!(u.order, Order::Attack { .. })).map(|u| u.id).collect();
            match w.bldgs.iter().filter(|b| b.owner == 1 && b.kind == BuildingKind::Gate).max_by_key(|b| b.y) {
                Some(g) if w.bldgs.iter().filter(|b| b.owner == 1 && b.kind == BuildingKind::Gate).count() == 2 => out.push((0, Cmd::Attack { units: men, target: units::Target::Building(g.id), queue: false })),
                _ => out.push((0, Cmd::Move { units: men, to: V2::tile(89, 32), attack: false, queue: false })),
            }
            return out;
        }
    }
    let king = w.units.iter().find(|u| u.owner == 0 && u.kind == UnitKind::King);
    // On the mountain he goes with his men, as nobody is left at the camp to guard him.
    let men = |k: UnitKind| w.units.iter().find(|u| u.owner == 0 && u.kind == k).map(|u| u.pos);
    let post = match tale {
        Tale::Kashiari => men(UnitKind::Archer).unwrap_or(home),
        // Before Megiddo he stands behind them, in the mouth of the pass.
        Tale::Megiddo => V2::tile(66, 57),
        _ => home,
    };
    if let Some(k) = king.filter(|k| k.pos.dist(post) > 4 * ONE && !matches!(k.order, Order::Board { .. })) {
        out.push((0, Cmd::Move { units: vec![k.id], to: post, attack: false, queue: false }));
    }
    if tale == Tale::Ugarit {
        flight(w, &mut out);
    }
    let mine: Vec<&units::Unit> = w.units.iter().filter(|u| u.owner == 0 && u.kind.military() && u.kind != UnitKind::King).collect();
    let foes: Vec<&units::Unit> = w.units.iter().filter(|u| w.foes(0, u.owner) && u.kind != UnitKind::OxCart && w.visible(0, u.pos)).collect();
    let idle: Vec<Id> = mine.iter().filter(|u| u.order == Order::Idle).map(|u| u.id).collect();
    let afield = tale == Tale::Kashiari;
    if afield && w.tick >= *march && idle.len() >= if w.tick > TPS * 600 { 12 } else { 22 } && idle.len() * 5 >= mine.len() * 4 {
        *march = w.tick + TPS * 45;
        let mid = mine[0].pos;
        if let Some(b) = w.bldgs.iter().filter(|b| b.owner == 1 && b.kind != BuildingKind::Palisade).min_by_key(|b| b.rect().center().dist2(mid)) {
            out.push((0, Cmd::Move { units: mine.iter().map(|u| u.id).collect(), to: b.rect().center(), attack: true, queue: false }));
            return out;
        }
    }
    let reach = ONE * match tale {
        Tale::Megiddo => 12,
        Tale::Qadesh => 8,
        _ => 26,
    };
    if tale == Tale::Qadesh {
        // Shoulder to shoulder round the tent, or the chariots ride them down one by one.
        let far: Vec<Id> = mine.iter().filter(|u| u.pos.dist(home) > 6 * ONE && !matches!(u.order, Order::Move { .. })).map(|u| u.id).collect();
        if !far.is_empty() {
            out.push((0, Cmd::Move { units: far, to: home, attack: false, queue: false }));
        }
    }
    for id in idle {
        let u = w.units.get(id).unwrap();
        let near = foes.iter().filter(|f| f.kind.sea() == u.kind.sea() && f.pos.dist(home) < reach).min_by_key(|f| f.pos.dist2(u.pos));
        if let Some(f) = near.filter(|f| f.pos.dist(u.pos) < 30 * ONE) {
            out.push((0, Cmd::Move { units: vec![id], to: f.pos, attack: true, queue: false }));
        }
    }
    for b in w.bldgs.iter().filter(|b| b.owner == 0 && b.done && b.queue.is_empty() && tale != Tale::Ugarit) {
        for k in [UnitKind::Galley, UnitKind::RoyalGuard, UnitKind::NubianBowman, UnitKind::Swordsman, UnitKind::Archer, UnitKind::Spearman, UnitKind::Chariot] {
            if k == UnitKind::Galley && mine.iter().filter(|u| u.kind == k).count() > 6 {
                continue;
            }
            if k.def().from == b.kind && w.can_train(0, k).is_ok() && w.afford(0, w.unit_cost(0, k)) {
                out.push((0, Cmd::Train { building: b.id, kind: k }));
                break;
            }
        }
    }
    out
}

/// Sinaranu: warships to the next point of the way first, then the merchants after them, and
/// everyone into the nearest cove when a storm is coming.
fn voyage(w: &World, leg: &mut u32, out: &mut Vec<(u8, Cmd)>) {
    const WAY: [(i32, i32); 11] = [(147, 97), (130, 90), (112, 86), (96, 84), (80, 84), (64, 86), (50, 92), (47, 110), (51, 130), (48, 152), (32, 160)];
    let s = w.story.as_ref().unwrap();
    let fleet = |war: bool| w.units.iter().filter(|u| u.owner == 0 && u.kind.sea() && (u.kind.military()) == war).collect::<Vec<_>>();
    let (war, trade) = (fleet(true), fleet(false));
    let mut go = |who: &[&units::Unit], to: V2, attack: bool| {
        let units: Vec<Id> = who.iter().filter(|u| u.idle() && u.pos.dist(to) > 4 * ONE).map(|u| u.id).collect();
        if !units.is_empty() {
            out.push((0, Cmd::Move { units, to, attack, queue: false }));
        }
    };
    if s.stage < 2 {
        let port = w.bldgs.iter().find(|b| b.owner == 0 && b.kind == BuildingKind::Harbour).unwrap();
        go(&war, s.places[0].at, true);
        go(&trade, s.places[0].at, false);
        if port.queue.is_empty() && w.can_train(0, UnitKind::Galley).is_ok() && w.afford(0, w.unit_cost(0, UnitKind::Galley)) {
            out.push((0, Cmd::Train { building: port.id, kind: UnitKind::Galley }));
        }
        return;
    }
    let Some(lead) = trade.first() else { return };
    if s.stage == 3 || s.stage == 4 {
        // Not into the one below the pirates' huts.
        let cove = s.places.iter().filter(|p| p.name == 2 && p.at.tx() != 69).min_by_key(|p| p.at.dist2(lead.pos)).unwrap().at;
        let late: Vec<Id> = war.iter().chain(&trade).filter(|u| u.pos.dist(cove) > 4 * ONE).map(|u| u.id).collect();
        if (w.tick - s.since).is_multiple_of(200) || w.tick - s.since < 20 {
            out.push((0, Cmd::Move { units: late, to: cove, attack: false, queue: false }));
        }
        return;
    }
    let foe = w.units.iter().filter(|u| w.foes(0, u.owner) && u.kind.sea() && w.visible(0, u.pos)).min_by_key(|u| u.pos.dist2(lead.pos));
    if let Some(f) = foe.filter(|f| f.pos.dist(lead.pos) < 34 * ONE && !war.is_empty()) {
        // Whoever has not found an enemy turns towards this one.
        let free: Vec<Id> = war.iter().filter(|u| u.pose != units::Pose::Fight).map(|u| u.id).collect();
        if w.tick.is_multiple_of(60) && !free.is_empty() {
            out.push((0, Cmd::Move { units: free, to: f.pos, attack: true, queue: false }));
        }
        return;
    }
    let to = WAY.get(*leg as usize).map_or(s.places[1].at, |p| V2::tile(p.0, p.1));
    go(&war, to, true);
    if war.iter().all(|u| u.pos.dist(to) < 9 * ONE) {
        go(&trade, to, false);
        if trade.iter().all(|u| u.pos.dist(to) < 7 * ONE) {
            *leg += 1;
        }
    }
}

/// Pylos: Followers from town to town, a band in the middle that goes wherever sails are seen,
/// and everyone to the ships at the end.
fn coast(w: &World, seen: &mut u32, out: &mut Vec<(u8, Cmd)>) {
    let s = w.story.as_ref().unwrap();
    let at = |name: u8| s.places.iter().find(|p| p.name == name).map(|p| p.at);
    let port = at(0).unwrap();
    let mine: Vec<&units::Unit> = w.units.iter().filter(|u| u.owner == 0).collect();
    let mut go = |who: Vec<Id>, to: V2, attack: bool| {
        if !who.is_empty() {
            out.push((0, Cmd::Move { units: who, to, attack, queue: false }));
        }
    };
    if s.stage >= 2 {
        if s.stage != *seen as u8 {
            *seen = 2;
            go(mine.iter().map(|u| u.id).collect(), port, false);
        } else {
            go(mine.iter().filter(|u| u.idle() && u.pos.dist(port) > 7 * ONE).map(|u| u.id).collect(), port, false);
        }
        return;
    }
    // Each Follower takes the nearest town that still has people to send, and no two the same.
    let mut waiting: Vec<V2> = s.places.iter().filter(|p| p.name == 1 && s.goals[1].mark == Mark::Open || (2..10).contains(&p.name) && s.stage == 1).map(|p| p.at).filter(|p| {
        w.units.iter().any(|u| u.owner == 1 && u.kind == UnitKind::Settler && u.pos.dist(*p) < 7 * ONE && !matches!(u.order, Order::Move { .. }))
    }).collect();
    for f in s.cast.iter().filter(|c| c.1 == 1).filter_map(|c| w.units.get(c.0)) {
        let Some(k) = (0..waiting.len()).min_by_key(|k| waiting[*k].dist2(f.pos)) else { break };
        let to = waiting.remove(k);
        if f.pos.dist(to) > 4 * ONE && f.idle() {
            go(vec![f.id], to, false);
        }
    }
    let foe = |from: V2, far: i32| w.units.iter().filter(|u| w.foes(0, u.owner) && !u.kind.sea() && w.visible(0, u.pos)).map(|u| u.pos).filter(|p| p.dist(from) < far * ONE).min_by_key(|p| p.dist2(from));
    let band: Vec<&&units::Unit> = mine.iter().filter(|u| u.kind == UnitKind::PanoplyBearer || u.kind == UnitKind::Archer && u.pos.dist(port) < 45 * ONE).collect();
    let hall = V2::tile(w.players[0].start.0, w.players[0].start.1);
    let free: Vec<Id> = band.iter().filter(|u| u.idle()).map(|u| u.id).collect();
    match foe(hall, 60).or_else(|| at(10).filter(|p| p.dist(hall) < 60 * ONE && w.tick.is_multiple_of(400))) {
        Some(p) => go(free, p, true),
        None => go(band.iter().filter(|u| u.idle() && u.pos.dist(hall) > 14 * ONE).map(|u| u.id).collect(), hall + V2 { x: 0, y: 7 * ONE }, true),
    }
    for u in mine.iter().filter(|u| u.idle() && matches!(u.kind, UnitKind::Spearman | UnitKind::Archer)) {
        if let Some(p) = foe(u.pos, 16) {
            go(vec![u.id], p, true);
        }
    }
}

/// Ugarit: everyone the Palace can raise leaves by ship, and the king when he is willing.
fn flight(w: &World, out: &mut Vec<(u8, Cmd)>) {
    // With so many to bring away, everything goes into settlers and ships.
    let hard = w.story.as_ref().unwrap().goals[0].of > 40;
    let away = w.story.as_ref().unwrap().places[0].at;
    let Some(port) = w.bldgs.iter().find(|b| b.owner == 0 && b.done && b.kind == BuildingKind::Harbour) else { return };
    let quay = port.rect().center();
    let ships: Vec<&units::Unit> = w.units.iter().filter(|u| u.owner == 0 && u.kind == UnitKind::Merchantman).collect();
    let folk: Vec<&units::Unit> = w.units.iter().filter(|u| u.owner == 0 && u.kind == UnitKind::Settler).collect();
    if port.queue.is_empty() && w.can_train(0, UnitKind::Merchantman).is_ok() {
        let kind = if ships.len() < 3 + hard as usize { UnitKind::Merchantman } else { UnitKind::Galley };
        out.push((0, Cmd::Train { building: port.id, kind }));
    }
    for b in w.bldgs.iter().filter(|b| b.owner == 0 && b.done && b.queue.is_empty()) {
        let kind = match b.kind {
            BuildingKind::Palace => UnitKind::Settler,
            // Soldiers eat what more settlers could be raised on.
            BuildingKind::BowLodge if ships.len() >= 2 && !hard && w.players[0].stock[0] > 150 => UnitKind::Archer,
            _ => continue,
        };
        if w.can_train(0, kind).is_ok() && w.afford(0, w.unit_cost(0, kind)) {
            out.push((0, Cmd::Train { building: b.id, kind }));
        }
    }
    // What lies unused in the stores is worth food at the Exchange.
    for (res, keep) in [(Res::Clay, 0), (Res::Metal, 60)] {
        if hard && w.players[0].stock[0] < 150 && w.players[0].stock[res as usize] >= keep + 100 && w.trade_rate(0, res, Res::Food) >= 35 {
            out.push((0, Cmd::Trade { sell: res, buy: Res::Food }));
            break;
        }
    }
    // The king leaves when half of them have.
    let (g, stage) = w.story.as_ref().map(|s| (&s.goals[0], s.stage)).unwrap();
    let king = w.units.iter().find(|u| u.owner == 0 && u.kind == UnitKind::King && g.have * 2 >= g.of && stage == 2);
    // Some hands stay behind to feed the town, until it is time.
    let stay = if w.tick < TPS * if hard { 460 } else { 560 } { 14 } else { 0 };
    let mut free: Vec<&units::Unit> = folk.iter().copied().filter(|u| !matches!(u.order, Order::Board { .. })).collect();
    free.sort_by_key(|u| (!u.idle(), u.pos.dist2(quay)));
    free.truncate(free.len().saturating_sub(stay));
    // One ship at a time, the fullest first. Nobody waits in a half-empty one while raiders are about.
    let mut ships = ships;
    ships.sort_by_key(|s| std::cmp::Reverse(s.cargo.len()));
    let danger = w.units.iter().any(|u| w.foes(0, u.owner) && u.pos.dist(quay) < 24 * ONE);
    for s in &ships {
        let boarding = w.units.iter().any(|u| matches!(u.order, Order::Board { ship } if ship == s.id));
        let near = s.pos.dist(quay) < 9 * ONE;
        let royal = s.cargo.iter().any(|c| c.kind == UnitKind::King);
        if s.room() <= 1 || royal && !boarding || !s.cargo.is_empty() && !near || danger && !boarding && s.cargo.len() >= 3 {
            if s.idle() {
                out.push((0, Cmd::Move { units: vec![s.id], to: away, attack: false, queue: false }));
            }
        } else if !near {
            if s.idle() {
                out.push((0, Cmd::Move { units: vec![s.id], to: quay, attack: false, queue: false }));
            }
        } else if !boarding {
            let mut who: Vec<Id> = king.iter().filter(|k| !matches!(k.order, Order::Board { .. })).map(|u| u.id).collect();
            let n = free.len().min(s.room() as usize - who.len());
            who.extend(free.drain(..n).map(|u| u.id));
            if !who.is_empty() {
                out.push((0, Cmd::Board { units: who, ship: s.id, queue: false }));
            } else if !s.cargo.is_empty() && s.idle() && w.tick > TPS * 900 {
                out.push((0, Cmd::Move { units: vec![s.id], to: away, attack: false, queue: false }));
            }
            return;
        }
    }
}
