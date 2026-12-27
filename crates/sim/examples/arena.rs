//! Play computer-only matches in parallel and report pacing, balance and tick cost.
//! arena [matches] [minutes] [players] [land 0-5, or "all" in turn] [first match]
//! With several matches at once, the worst step may include part of another match, since they share
//! their threads. To time one, play it alone.
use cc_sim::*;
use rayon::prelude::*;
use std::time::Instant;

fn main() {
    let arg = |i: usize, d: u32| std::env::args().nth(i).and_then(|a| a.parse().ok()).unwrap_or(d);
    let (matches, minutes, players) = (arg(1, 12), arg(2, 45), arg(3, 2) as usize);
    let land = std::env::args().nth(4).and_then(|a| a.parse::<usize>().ok());
    let first = arg(5, 0) as usize;
    let rows: Vec<String> = (first..first + matches as usize).into_par_iter().map(|m| {
        let lv = |i: usize| if players == 2 && m % 3 == 0 { [Difficulty::Gentle, Difficulty::Fierce][i % 2] } else { Difficulty::Fierce };
        let cfg = Config {
            seed: 100 + m as u64, map: MapKind::ALL[land.unwrap_or(m) % MapKind::ALL.len()], size: if players > 2 { 160 } else { 112 }, reveal: false, collapse: true,
            seats: (0..players).map(|i| Seat { civ: Civ::ALL[(m + i * (1 + m / 6 % 3)) % 8], ai: Some(lv(i)) }).collect(),
        };
        let mut w = World::new(cfg.clone());
        let mut eras = vec![String::new(); players];
        let (mut total, mut worst) = (0f64, 0f64);
        // Ships launched (boats, ferries, warships), people landed, explorers done, seen by the end.
        let mut sea = vec![[0u32; 5]; players + 1];
        // Hungry meals, earthquakes and revolts.
        let mut woes = vec![[0u32; 3]; players];
        // Caravans and trading ships launched, trips by land and by sea, goods brought home, goods taken from others.
        let mut trade = vec![[0i32; 5]; players + 1];
        while w.winner.is_none() && w.tick < minutes * 60 * TPS {
            let t = Instant::now();
            w.step(&[]);
            let d = t.elapsed().as_secs_f64() * 1e3;
            total += d;
            worst = worst.max(d);
            for e in &w.events {
                match e {
                    Event::NewEra { owner, .. } => eras[*owner as usize] += &format!(" {:.0}", w.tick as f32 / 1200.0),
                    Event::Trained { kind: UnitKind::FishingBoat, owner, .. } => sea[*owner as usize][0] += 1,
                    Event::Trained { kind, owner, .. } if kind.trades() && kind.sea() => sea[*owner as usize][1] += 1,
                    Event::Trained { kind: UnitKind::Caravan, owner, .. } => trade[*owner as usize][0] += 1,
                    Event::Sold { owner, at, n, .. } => {
                        let i = if w.map.wet(at.tx(), at.ty()) { 2 } else { 1 };
                        trade[*owner as usize][i] += 1;
                        trade[*owner as usize][3] += n;
                    }
                    Event::Robbed { by, n, .. } => trade[*by as usize][4] += n,
                    Event::Trained { kind, owner, .. } if kind.sea() => sea[*owner as usize][2] += 1,
                    Event::Landed { owner, .. } => sea[*owner as usize][3] += 1,
                    Event::Woe { woe: Woe::Hunger, owner, .. } => woes[*owner as usize][0] += 1,
                    Event::Woe { woe: Woe::Quake, owner, .. } => woes[*owner as usize][1] += 1,
                    Event::Woe { woe: Woe::Revolt, owner, .. } => woes[*owner as usize][2] += 1,
                    Event::Explored { owner, .. } => sea[*owner as usize][4] += 1,
                    _ => {}
                }
            }
        }
        let mut s = format!("#{m} {:?} {:.0}min winner {:?} {:?} fall@{:.0} raiders killed {} razed {} | tick avg {:.2}ms worst {:.1}ms", cfg.map, w.tick as f32 / 1200.0, w.winner.map(|p| cfg.seats[p as usize].civ), w.how, w.fall.as_ref().map_or(0.0, |f| f.at as f32 / 1200.0), w.players[players].stats.kills, w.players[players].stats.razed, total / w.tick as f64, worst);
        for (i, p) in w.players.iter().take(cfg.seats.len()).enumerate() {
            let peak = p.stats.history.iter().map(|h| h.1 + h.2).max().unwrap_or(0);
            let last = p.stats.history.iter().rev().find(|h| h.1 + h.2 > 0).copied().unwrap_or_default();
            s += &format!("\n     {} {:?} {:?} eras@{} sea {:?} trade {:?} woes {:?} seen {}% peak {peak} last {}s/{}m got {:?} kills {} lost {} razed {} idle {}", i, p.civ, cfg.seats[i].ai.unwrap(), eras[i], sea[i], trade[i], woes[i], p.sight.iter().filter(|s| **s > 0).count() * 100 / p.sight.len(), last.1, last.2,
                p.stats.gathered, p.stats.kills, p.stats.losses, p.stats.razed, w.units.iter().filter(|u| u.owner as usize == i && u.kind == UnitKind::Settler && u.idle()).count());
        }
        s
    }).collect();
    println!("{}", rows.join("\n"));
}
