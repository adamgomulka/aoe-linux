//! Play computer-only matches in parallel and report pacing, balance and tick cost.
//! arena [matches] [minutes] [players]
use cc_sim::*;
use rayon::prelude::*;
use std::time::Instant;

fn main() {
    let arg = |i: usize, d: u32| std::env::args().nth(i).and_then(|a| a.parse().ok()).unwrap_or(d);
    let (matches, minutes, players) = (arg(1, 12), arg(2, 45), arg(3, 2) as usize);
    let rows: Vec<String> = (0..matches as usize).into_par_iter().map(|m| {
        let lv = |i: usize| if players == 2 && m % 3 == 0 { [Difficulty::Gentle, Difficulty::Fierce][i % 2] } else { Difficulty::Fierce };
        let cfg = Config {
            seed: 100 + m as u64, map: MapKind::ALL[m % 4], size: if players > 2 { 160 } else { 112 }, reveal: false,
            seats: (0..players).map(|i| Seat { civ: Civ::ALL[(m + i * (1 + m / 4 % 3)) % 4], ai: Some(lv(i)) }).collect(),
        };
        let mut w = World::new(cfg.clone());
        let mut eras = vec![String::new(); players];
        let (mut total, mut worst) = (0f64, 0f64);
        while w.winner.is_none() && w.tick < minutes * 60 * TPS {
            let t = Instant::now();
            w.step(&[]);
            let d = t.elapsed().as_secs_f64() * 1e3;
            total += d;
            worst = worst.max(d);
            for e in &w.events {
                if let Event::NewEra { owner, .. } = e {
                    eras[*owner as usize] += &format!(" {:.0}", w.tick as f32 / 1200.0);
                }
            }
        }
        let mut s = format!("#{m} {:?} {:.0}min winner {:?} | tick avg {:.2}ms worst {:.1}ms", cfg.map, w.tick as f32 / 1200.0, w.winner, total / w.tick as f64, worst);
        for (i, p) in w.players.iter().enumerate() {
            let peak = p.stats.history.iter().map(|h| h.1 + h.2).max().unwrap_or(0);
            let last = p.stats.history.iter().rev().find(|h| h.1 + h.2 > 0).copied().unwrap_or_default();
            s += &format!("\n     {} {:?} {:?} eras@{} peak {peak} last {}s/{}m got {:?} kills {} lost {} razed {} idle {}", i, p.civ, cfg.seats[i].ai.unwrap(), eras[i], last.1, last.2,
                p.stats.gathered, p.stats.kills, p.stats.losses, p.stats.razed, w.units.iter().filter(|u| u.owner as usize == i && u.kind == UnitKind::Settler && u.idle()).count());
        }
        s
    }).collect();
    println!("{}", rows.join("\n"));
}
