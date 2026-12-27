//! Play every story with a simple general in the player's seat, to see that it can be won.
//!
//! `stories [map]`: with `map`, print the lands instead.

use cc_sim::story::Mark;
use cc_sim::units::Order;
use cc_sim::*;
use rayon::prelude::*;

fn sketch(w: &World) {
    let n = w.map.n;
    for y in (0..n).step_by(2) {
        let row: String = (0..n)
            .map(|x| {
                let i = w.map.at(x, y);
                if let Some(u) = w.units.iter().find(|u| u.pos.tx() == x && (u.pos.ty() == y || u.pos.ty() == y + 1)) {
                    return if u.kind == UnitKind::King { '@' } else { (b'0' + u.owner.min(9)) as char };
                }
                if let Some(b) = w.building_at(x, y) {
                    return match b.kind { BuildingKind::Palisade => '#', BuildingKind::Gate => '=', BuildingKind::Harbour => 'H', BuildingKind::Field => ',', _ => 'B' };
                }
                if w.map.node_at[i] != map::NONE {
                    return match w.map.nodes[w.map.node_at[i] as usize].kind { NodeKind::Tree => 't', NodeKind::Fish => 'f', NodeKind::Vein => 'v', NodeKind::Berry => 'b', NodeKind::ClayPit => 'c', _ => 'n' };
                }
                match w.map.terrain[i] { Terrain::Water => '~', Terrain::Shallow => '-', Terrain::Sand => ':', Terrain::Dirt => '.', Terrain::Grass => ' ', Terrain::Meadow => '`' }
            })
            .collect();
        println!("{row}");
    }
}

/// Keeps the king at home, every idle soldier near home fighting, and an army on the march
/// once it is big enough.
fn general(w: &World, tale: Tale, march: &mut u32) -> Vec<(u8, Cmd)> {
    let mut out = Vec::new();
    if !w.tick.is_multiple_of(20) {
        return out;
    }
    let stage = w.story.as_ref().unwrap().stage;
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
    if let Some(k) = king.filter(|k| k.pos.dist(home) > 6 * ONE && !matches!(k.order, Order::Board { .. })) {
        out.push((0, Cmd::Move { units: vec![k.id], to: home, attack: false, queue: false }));
    }
    if tale == Tale::Ugarit {
        flight(w, &mut out);
        return out;
    }
    let mine: Vec<&units::Unit> = w.units.iter().filter(|u| u.owner == 0 && u.kind.military() && u.kind != UnitKind::King).collect();
    let foes: Vec<&units::Unit> = w.units.iter().filter(|u| w.foes(0, u.owner) && w.visible(0, u.pos)).collect();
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
    let reach = if tale == Tale::Megiddo { 12 * ONE } else { 26 * ONE };
    for id in idle {
        let u = w.units.get(id).unwrap();
        let near = foes.iter().filter(|f| f.kind.sea() == u.kind.sea() && f.pos.dist(home) < reach).min_by_key(|f| f.pos.dist2(u.pos));
        if let Some(f) = near.filter(|f| f.pos.dist(u.pos) < 30 * ONE) {
            out.push((0, Cmd::Move { units: vec![id], to: f.pos, attack: true, queue: false }));
        }
    }
    for b in w.bldgs.iter().filter(|b| b.owner == 0 && b.done && b.queue.is_empty()) {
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

/// Ugarit: fill ships, sail them west, bring them back.
fn flight(w: &World, out: &mut Vec<(u8, Cmd)>) {
    let away = w.story.as_ref().unwrap().places[0].at;
    let Some(port) = w.bldgs.iter().find(|b| b.owner == 0 && b.done && b.kind == BuildingKind::Harbour) else { return };
    let ships: Vec<&units::Unit> = w.units.iter().filter(|u| u.owner == 0 && u.kind == UnitKind::Merchantman).collect();
    if ships.len() + port.queue.len() < 4 {
        out.push((0, Cmd::Train { building: port.id, kind: UnitKind::Merchantman }));
    }
    if w.tick < TPS * 60 {
        return;
    }
    for s in &ships {
        let boarding = w.units.iter().any(|u| matches!(u.order, Order::Board { ship } if ship == s.id));
        if s.room() <= 1 || !s.cargo.is_empty() && !boarding {
            if s.idle() {
                out.push((0, Cmd::Move { units: vec![s.id], to: away, attack: false, queue: false }));
            }
        } else if s.pos.dist(port.rect().center()) > 9 * ONE {
            if s.idle() {
                out.push((0, Cmd::Move { units: vec![s.id], to: port.rect().center(), attack: false, queue: false }));
            }
        } else if !boarding {
            // Enough hands stay behind to feed the town, until it is time.
            let hands = w.units.iter().filter(|u| u.owner == 0 && u.kind == UnitKind::Settler).count();
            if hands < 34 && w.tick < TPS * 560 {
                continue;
            }
            let mut who: Vec<&units::Unit> = w.units.iter().filter(|u| u.owner == 0 && !u.kind.sea() && !u.kind.military() || u.owner == 0 && u.kind == UnitKind::King).filter(|u| !matches!(u.order, Order::Board { .. })).collect();
            who.sort_by_key(|u| (u.kind != UnitKind::King, u.pos.dist2(s.pos)));
            out.push((0, Cmd::Board { units: who.iter().skip((w.tick < TPS * 300) as usize).take(10).map(|u| u.id).collect(), ship: s.id, queue: false }));
            return;
        }
    }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("map") {
        for t in Tale::ALL {
            println!("{}", t.def().name);
            sketch(&World::tell(t, Difficulty::Steady));
        }
        return;
    }
    let runs: Vec<(Tale, Difficulty)> = Tale::ALL.into_iter().flat_map(|t| Difficulty::ALL.map(|d| (t, d))).collect();
    let mut out: Vec<(usize, String)> = runs
        .par_iter()
        .enumerate()
        .map(|(i, (t, d))| {
            let mut w = World::tell(*t, *d);
            let mut march = 0;
            let mut log = format!("{} ({})\n", t.def().name, d.name());
            while w.winner.is_none() && w.tick < TPS * 60 * 40 && !w.players[0].defeated {
                let c = general(&w, *t, &mut march);
                w.step(&c);
                for e in &w.events {
                    match e {
                        Event::Goal { goal, mark } if *mark != Mark::Open => log += &format!("  {:>5}s {:?}: {}\n", w.tick / TPS, mark, t.def().goals[*goal as usize].text),
                        Event::Herald { line } => log += &format!("  {:>5}s {}\n", w.tick / TPS, t.def().lines[*line as usize].who),
                        _ => {}
                    }
                }
                if w.tick.is_multiple_of(TPS * 120) {
                    let n = |p: u8| w.units.iter().filter(|u| u.owner == p && u.kind.military()).count();
                    log += &format!("  {:>5}s soldiers {} against {}, goals {:?}\n", w.tick / TPS, n(0), (1..=w.raiders()).map(n).sum::<usize>(), w.story.as_ref().unwrap().goals.iter().map(|g| (g.have, g.of)).collect::<Vec<_>>());
                }
            }
            log += &format!("  => {} after {}:{:02}\n", if w.winner == Some(0) { "WON" } else { "lost" }, w.tick / TPS / 60, w.tick / TPS % 60);
            (i, log)
        })
        .collect();
    out.sort();
    for (_, l) in out {
        print!("{l}");
    }
}
