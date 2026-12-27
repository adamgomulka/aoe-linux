//! Play every story with a simple general in the player's seat, to see that it can be won.
//!
//! `stories map [name]` prints the lands instead, and `stories 24 [name]` counts how often he wins
//! from so many different starts, and how the lost ones stood at the end.

#[path = "../tests/general/mod.rs"]
mod general;

use cc_sim::story::Mark;
use cc_sim::*;
use general::general;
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

/// All of them, or those with the given word in their name.
fn tales() -> impl Iterator<Item = Tale> {
    let only = std::env::args().nth(2).unwrap_or_default();
    Tale::ALL.into_iter().filter(move |t| t.def().name.contains(only.as_str()))
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("map") {
        for t in tales() {
            println!("{}", t.def().name);
            sketch(&World::tell(t, Difficulty::Steady));
        }
        return;
    }
    // How often a general of little talent wins, with other luck each time.
    if let Some(n) = std::env::args().nth(1).and_then(|a| a.parse::<u32>().ok()) {
        for t in tales().filter(|t| *t != Tale::LESSON) {
            let rate = Difficulty::ALL.map(|d| {
                let mut ends: Vec<(bool, u32, Vec<i32>)> = (0..n)
                    .into_par_iter()
                    .map(|k| {
                        let mut w = general::luck(World::tell(t, d), k);
                        let mut march = 0;
                        while w.winner.is_none() && w.tick < TPS * 60 * 40 && !w.players[0].defeated {
                            let c = if w.tick < k * 9 { vec![] } else { general(&w, t, &mut march) };
                            w.step(&c);
                        }
                        (w.winner != Some(0), w.tick / TPS, w.story.iter().flat_map(|s| &s.goals).map(|g| g.have).collect())
                    })
                    .collect();
                ends.sort();
                let won = ends.iter().filter(|e| !e.0).count();
                let lost = &ends[won..];
                let mid = lost.get(lost.len() / 2).map(|e| format!(", half are lost by {}:{:02} with {:?}", e.1 / 60, e.1 % 60, e.2));
                format!("  {} {won}/{n}{}", d.name(), mid.unwrap_or_default())
            });
            println!("{}:\n{}", t.def().name, rate.join("\n"));
        }
        return;
    }
    let runs: Vec<(Tale, Difficulty)> = Tale::ALL.into_iter().filter(|t| *t != Tale::LESSON).flat_map(|t| Difficulty::ALL.map(|d| (t, d))).collect();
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
