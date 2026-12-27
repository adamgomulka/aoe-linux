//! Whole matches and stories with someone in the room who presses every button.
//!
//! `CC_WILD=300` plays that many instead of a few. Best with overflow checks on:
//! `CC_WILD=300 cargo test --release -p cc-sim --test wild --config profile.release.overflow-checks=true`
mod nonsense;

use cc_sim::*;
use rayon::prelude::*;

/// What must hold in any world, whatever was ordered.
fn sound(w: &World) -> Result<(), String> {
    let n = w.map.n;
    for (i, p) in w.players.iter().enumerate() {
        if p.stock.iter().any(|s| !(0..10_000_000).contains(s)) {
            return Err(format!("the stores of {i}: {:?}", p.stock));
        }
        if p.pop > POP_LIMIT + 40 && w.story.is_none() && (i as u8) < w.peoples() {
            return Err(format!("{} people for {i}", p.pop));
        }
    }
    for u in w.units.iter() {
        let (x, y) = (u.pos.tx(), u.pos.ty());
        if !w.map.inside(x, y) {
            return Err(format!("{:?} of {} at {x}, {y}, off the map", u.kind, u.owner));
        }
        if u.hp <= 0 || u.hp > u.max_hp {
            return Err(format!("{:?} of {} with {} of {}", u.kind, u.owner, u.hp, u.max_hp));
        }
        if u.kind.sea() && !w.map.wet(x, y) {
            return Err(format!("{:?} of {} ashore at {x}, {y} doing {:?}", u.kind, u.owner, u.order));
        }
        if u.aboard() > 0 && u.kind.def().hold < u.aboard() {
            return Err(format!("{} aboard a {:?}", u.aboard(), u.kind));
        }
        if u.cargo.iter().any(|c| c.kind.sea() || c.owner != u.owner) {
            return Err(format!("strange passengers on a {:?}", u.kind));
        }
    }
    for b in w.bldgs.iter() {
        if b.hp <= 0 || b.hp > b.max_hp || !(0..n).contains(&b.x) || !(0..n).contains(&b.y) {
            return Err(format!("{:?} of {} at {}, {} with {} of {}", b.kind, b.owner, b.x, b.y, b.hp, b.max_hp));
        }
    }
    Ok(())
}

fn begin(k: u64) -> (String, World) {
    let mut r = Rng(k * 7919);
    if k % 3 == 2 {
        let (t, d) = (Tale::ALL[r.below(Tale::ALL.len() as i32) as usize], Difficulty::ALL[r.below(3) as usize]);
        return (format!("{k}: {t:?} {d:?}"), World::tell(t, d));
    }
    let map = MapKind::ALL[r.below(MapKind::ALL.len() as i32) as usize];
    let people = r.range(2, 5) as usize;
    let mut civs = Civ::ALL.to_vec();
    let seats: Vec<Seat> = (0..people).map(|i| Seat { civ: civs.swap_remove(r.below(civs.len() as i32) as usize), ai: (i > 0 || k.is_multiple_of(2)).then(|| Difficulty::ALL[r.below(3) as usize]) }).collect();
    let size = [96, 128][r.below(2) as usize];
    let mut w = World::new(Config { seed: k, map, size, reveal: r.below(4) == 0, collapse: r.below(3) > 0, seats });
    if people > 2 && r.below(2) == 0 {
        w.ally(0, 1);
    }
    // Some begin with everything there is.
    if r.below(2) == 0 {
        for p in 0..people {
            w.players[p].era = Era::Great;
            w.players[p].stock = [4000; 4];
        }
    }
    (format!("{k}: {map:?} {size} with {people}"), w)
}

fn play(k: u64) -> Result<(), String> {
    let (name, mut w) = begin(k);
    let seats = w.peoples() as i32;
    let mut rng = Rng(k);
    let mut twin: Option<World> = None;
    // Now and then he leaves the room, so that something can grow.
    for t in 0..20 * 60 * TPS {
        let busy = t / (60 * TPS) % 3 == 1;
        let orders: Vec<_> = if busy { (0..rng.below(3)).map(|_| nonsense::order(&w, &mut rng, seats)).filter(|o| !matches!(o.1, Cmd::Resign | Cmd::Regent)).collect() } else { vec![] };
        w.step(&orders);
        if let Some(b) = &mut twin {
            b.step(&orders);
        }
        if t % 40 == 0 {
            sound(&w).map_err(|e| format!("{name} at {}s: {e}", t / TPS))?;
        }
        if t % (90 * TPS) == 0 {
            // A world that was saved and opened again goes the same way.
            if twin.take().is_some_and(|b| b.save() != w.save()) {
                return Err(format!("{name} at {}s: went another way after loading", t / TPS));
            }
            twin = (t % (270 * TPS) == 0).then(|| World::load(&w.save()).unwrap());
        }
        if w.winner.is_some() {
            break;
        }
    }
    Ok(())
}

#[test]
fn nobody_can_break_a_match() {
    let n: u64 = std::env::var("CC_WILD").ok().and_then(|v| v.parse().ok()).unwrap_or(12);
    let bad: Vec<String> = (0..n).into_par_iter().filter_map(|k| {
        std::panic::catch_unwind(|| play(k)).unwrap_or_else(|e| Err(format!("{}: panic: {}", begin(k).0, e.downcast_ref::<String>().cloned().or(e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()))).err()
    }).collect();
    assert!(bad.is_empty(), "{} of {n}\n{}", bad.len(), bad.join("\n"));
}
