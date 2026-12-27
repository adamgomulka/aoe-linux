//! Follow one arena match minute by minute: trace <match#> [minutes] [land 0-5]
use cc_sim::*;
fn main() {
    let arg = |i: usize, d: usize| std::env::args().nth(i).and_then(|a| a.parse().ok()).unwrap_or(d);
    let (m, minutes) = (arg(1, 9), arg(2, 30) as u32);
    let lv = |i: usize| if m % 3 == 0 { [Difficulty::Gentle, Difficulty::Fierce][i % 2] } else { Difficulty::Fierce };
    let mut w = World::new(Config {
        seed: 100 + m as u64, map: MapKind::ALL[arg(3, m) % MapKind::ALL.len()], size: 112, reveal: false, collapse: true,
        seats: (0..2).map(|i| Seat { civ: Civ::ALL[(m + i * (1 + m / 6 % 3)) % 8], ai: Some(lv(i)) }).collect(),
    });
    let mut worst = (0f64, 0);
    while w.tick < minutes * 60 * TPS && w.winner.is_none() {
        let t = std::time::Instant::now();
        w.step(&[]);
        let d = t.elapsed().as_secs_f64() * 1e3;
        if d > worst.0 {
            worst = (d, w.tick);
        }
        if w.tick.is_multiple_of(60 * TPS) {
            for p in 0..2u8 {
                let pl = &w.players[p as usize];
                let us: Vec<_> = w.units.iter().filter(|u| u.owner == p).collect();
                let on = |f: &dyn Fn(&units::Unit) -> bool| us.iter().filter(|u| u.kind == UnitKind::Settler && f(u)).count();
                use units::Order::*;
                print!("{}{:>3}m p{p} {:?} {:?} pop {}/{} stock {:?} | set {} idle {} farm {} f/t/c/m {:?} build {} | army {}", if p == 0 { "" } else { "      " }, w.tick / 1200, pl.era, lv(p as usize), pl.pop, pl.pop_cap, pl.stock,
                    on(&|_| true), on(&|u| u.idle()), on(&|u| matches!(u.order, Farm { .. })),
                    Res::ALL.map(|r| on(&|u| matches!(u.order, Gather { kind, .. } if kind.res() == r))), on(&|u| matches!(u.order, Build { .. })), us.iter().filter(|u| u.kind.military()).count());
                let mut k: Vec<String> = BuildingKind::ALL.iter().filter_map(|k| { let n = w.bldgs.iter().filter(|b| b.owner == p && b.kind == *k).count(); (n > 0).then(|| format!("{:?}{n}", k)) }).collect();
                k.sort();
                let open: Vec<String> = w.bldgs.iter().filter(|b| b.owner == p && !b.done).map(|b| format!("{:?}@{},{}", b.kind, b.x, b.y)).collect();
                println!(" | {} | open {}", k.join(" "), open.join(" "));
            }
        }
    }
    println!("longest step {:.1} ms at {}", worst.0, worst.1);
}
