//! Orders nobody would give, to see that none of them breaks the game.
//!
//! They also come from other machines, so they may hold any number at all.

use cc_sim::*;

/// One order from someone at a table for `seats`.
pub fn order(w: &World, rng: &mut Rng, seats: i32) -> (u8, Cmd) {
    let n = w.map.n;
    let odd = [i32::MIN, i32::MAX, -1, 0, 1, n - 1, n, 1 << 20];
    let mut num = |sane: i32| if rng.below(4) == 0 { odd[rng.below(8) as usize] } else { rng.below(sane) };
    let p = num(seats) as u8;
    let units: Vec<Id> = {
        let have: Vec<Id> = w.units.iter().map(|u| u.id).collect();
        (0..num(12).clamp(0, 30)).map(|_| if have.is_empty() || num(5) == 1 { Id(num(1 << 20) as u32) } else { have[(num(have.len() as i32) as usize) % have.len()] }).collect()
    };
    let blds: Vec<Id> = w.bldgs.iter().map(|b| b.id).collect();
    let b = if blds.is_empty() || num(6) == 1 { Id(num(1 << 24) as u32) } else { blds[num(blds.len() as i32) as usize % blds.len()] };
    let one = units.first().copied().unwrap_or(Id(u32::MAX));
    let to = V2 { x: num(n * ONE), y: num(n * ONE) };
    let (x, y) = (num(n), num(n));
    let kind = BuildingKind::ALL[num(15) as usize % BuildingKind::ALL.len()];
    let unit = UnitKind::ALL[num(30) as usize % UnitKind::ALL.len()];
    let res = |n: i32| Res::ALL[n as usize % 4];
    let queue = num(2) == 1;
    (p, match num(33).rem_euclid(33) {
        0 => Cmd::Move { units, to, attack: queue, queue },
        1 => Cmd::Attack { units, target: units::Target::Unit(one), queue },
        2 => Cmd::Attack { units, target: units::Target::Building(b), queue },
        3 => Cmd::Gather { units, node: num(3000) as u32, queue },
        4 => Cmd::Work { units, building: b, queue },
        5 => Cmd::Stop { units },
        6 => Cmd::Explore { units },
        7 => Cmd::Board { units, ship: one, queue },
        8 => Cmd::Land { units, to, queue },
        9 => Cmd::Place { kind, x, y, units, queue },
        10 => Cmd::Wall { from: (x, y), to: (num(n), num(n)), units },
        11 => Cmd::Train { building: b, kind: unit },
        12 => Cmd::Research { building: b, tech: Tech::ALL[num(12) as usize % Tech::ALL.len()] },
        13 => Cmd::Advance { building: b },
        14 => Cmd::Cancel { building: b, slot: num(5) as usize },
        15 => Cmd::Rally { building: b, to },
        16 => Cmd::Trade { sell: res(num(4)), buy: res(num(4)) },
        17 if num(9) == 1 => Cmd::DeleteUnit { unit: one },
        18 if num(9) == 1 => Cmd::DeleteBuilding { building: b },
        19 => Cmd::Tend { units, who: one, queue },
        20 => Cmd::Venture { units, road: num(5) as u8, queue },
        21 => Cmd::Gift { to: num(seats) as u8, res: res(num(4)), n: num(300) },
        22 => Cmd::Treaty { with: num(seats) as u8 },
        23 => Cmd::Decline { from: num(seats) as u8 },
        24 => Cmd::Renounce { with: num(seats) as u8 },
        25 => Cmd::March { units, to, queue },
        26 => Cmd::Patrol { units, to },
        27 => Cmd::Hold { units },
        28 => Cmd::Shelter { units, building: b, queue },
        29 => Cmd::Alarm,
        30 => Cmd::Embargo { on: num(seats) as u8 },
        31 => Cmd::Unrally { building: b },
        _ => Cmd::AllClear { building: queue.then_some(b) },
    })
}
