//! A* over tiles with string pulling. Every solve is a pure function of the map, so a
//! tick's requests can be spread across cores without affecting the outcome.

use crate::map::Map;
use crate::math::*;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

#[derive(Copy, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Goal {
    Point(V2),
    /// Any tile touching the rectangle.
    Touch(Rect),
}

#[derive(Copy, Clone, Debug)]
pub struct Request {
    pub unit: usize,
    pub from: V2,
    pub goal: Goal,
    pub who: u8,
    /// Sails rather than walks.
    pub sea: bool,
}

#[derive(Default)]
struct Scratch {
    stamp: u32,
    seen: Vec<u32>,
    closed: Vec<u32>,
    g: Vec<u32>,
    prev: Vec<u32>,
    heap: BinaryHeap<Reverse<(u32, u32)>>,
}
thread_local!(static SCRATCH: RefCell<Scratch> = RefCell::default());

const CAP: usize = 14_000;

fn octile(dx: i32, dy: i32) -> u32 {
    let (a, b) = (dx.unsigned_abs(), dy.unsigned_abs());
    10 * a.max(b) + 4 * a.min(b)
}

/// Waypoints from `from` to the goal, or as near as can be walked.
pub fn solve(m: &Map, rq: &Request) -> Vec<V2> {
    let (sx, sy) = (rq.from.tx().clamp(0, m.n - 1), rq.from.ty().clamp(0, m.n - 1));
    let here = m.region(rq.sea, sx, sy);
    let mut end = None;
    let target = match rq.goal {
        Goal::Touch(r) => r.grow(1),
        Goal::Point(p) => {
            let (mut tx, mut ty) = (p.tx().clamp(0, m.n - 1), p.ty().clamp(0, m.n - 1));
            end = Some(p);
            // Aim for the closest reachable tile when the exact one is not.
            if here != 0 && m.region(rq.sea, tx, ty) != here || !m.free(rq.sea, tx, ty, rq.who) {
                let c = if here != 0 { Some(here) } else { None };
                match m.nearest(rq.sea, tx, ty, c, if rq.sea { m.n } else { 40 }) {
                    Some(t) => (tx, ty) = t,
                    None => return Vec::new(),
                }
                end = Some(V2::tile(tx, ty));
            }
            if los(m, rq.sea, rq.from, end.unwrap(), rq.who) {
                return vec![end.unwrap()];
            }
            Rect { x0: tx, y0: ty, x1: tx, y1: ty }
        }
    };
    let touch = matches!(rq.goal, Goal::Touch(_));
    let hx = |x: i32, y: i32| {
        octile((target.x0 - x).max(x - target.x1).max(0), (target.y0 - y).max(y - target.y1).max(0))
    };
    SCRATCH.with_borrow_mut(|s| {
        let nn = (m.n * m.n) as usize;
        if s.seen.len() != nn {
            *s = Scratch { seen: vec![0; nn], closed: vec![0; nn], g: vec![0; nn], prev: vec![0; nn], ..Default::default() };
        }
        s.stamp += 1;
        s.heap.clear();
        let st = s.stamp;
        let start = m.at(sx, sy);
        s.seen[start] = st;
        s.g[start] = 0;
        s.prev[start] = start as u32;
        s.heap.push(Reverse((hx(sx, sy), start as u32)));
        // Someone caught in a new footprint touches it already, but still has to step out.
        let caught = touch && !m.free(rq.sea, sx, sy, rq.who);
        let mut best = (if caught { u32::MAX } else { hx(sx, sy) }, start);
        let mut expanded = 0;
        while let Some(Reverse((_, cur))) = s.heap.pop() {
            let cur = cur as usize;
            if s.closed[cur] == st {
                continue;
            }
            s.closed[cur] = st;
            let (x, y) = (cur as i32 % m.n, cur as i32 / m.n);
            let h = hx(x, y);
            let free_here = m.free(rq.sea, x, y, rq.who);
            if h < best.0 && (free_here || !caught) {
                best = (h, cur);
            }
            expanded += 1;
            if best.0 == 0 || expanded > CAP {
                break;
            }
            for (dx, dy, c) in [(1, 0, 10), (-1, 0, 10), (0, 1, 10), (0, -1, 10), (1, 1, 14), (1, -1, 14), (-1, 1, 14), (-1, -1, 14)] {
                let (nx, ny) = (x + dx, y + dy);
                if !m.inside(nx, ny) {
                    continue;
                }
                let ni = m.at(nx, ny);
                // A unit caught inside a new building may walk out through it.
                if !m.free(rq.sea, nx, ny, rq.who) && (free_here || m.bld_at[ni] == crate::map::NONE) {
                    continue;
                }
                if dx != 0 && dy != 0 && !(m.free(rq.sea, x + dx, y, rq.who) && m.free(rq.sea, x, y + dy, rq.who)) {
                    continue;
                }
                let ng = s.g[cur] + c;
                if s.seen[ni] != st || ng < s.g[ni] {
                    s.seen[ni] = st;
                    s.g[ni] = ng;
                    s.prev[ni] = cur as u32;
                    s.heap.push(Reverse((ng + hx(nx, ny), ni as u32)));
                }
            }
        }
        let mut tiles = vec![];
        let mut c = best.1;
        while c != start {
            tiles.push(V2::tile(c as i32 % m.n, c as i32 / m.n));
            c = s.prev[c] as usize;
        }
        tiles.reverse();
        if best.0 == 0 && !touch && let (Some(e), Some(l)) = (end, tiles.last_mut()) {
            *l = e;
        }
        pull(rq.from, &tiles, |a, b| los(m, rq.sea, a, b, rq.who))
    })
}

/// Drop waypoints that can be skipped by walking straight.
fn pull(from: V2, pts: &[V2], clear: impl Fn(V2, V2) -> bool) -> Vec<V2> {
    let mut out = Vec::new();
    let mut at = from;
    let mut i = 0;
    while i < pts.len() {
        let mut j = i;
        while j + 1 < pts.len() && j - i < 24 && clear(at, pts[j + 1]) {
            j += 1;
        }
        out.push(pts[j]);
        at = pts[j];
        i = j + 1;
    }
    out
}

/// Clear walk for a body with some width.
pub fn los(m: &Map, sea: bool, a: V2, b: V2, who: u8) -> bool {
    let d = b - a;
    let l = d.len();
    if l == 0 {
        return true;
    }
    if l > 40 * ONE {
        return false;
    }
    let side = V2::new(-d.y, d.x).with_len(ONE * 3 / 10);
    let steps = l / (ONE / 3) + 1;
    for s in 0..=steps {
        let p = V2::new(
            a.x + (d.x as i64 * s as i64 / steps as i64) as i32,
            a.y + (d.y as i64 * s as i64 / steps as i64) as i32,
        );
        for q in [p + side, p - side] {
            if !m.free(sea, q.tx(), q.ty(), who) {
                return false;
            }
        }
    }
    true
}

/// What an explorer needs to know to pick its next leg.
pub struct Survey<'a> {
    pub sight: &'a [u8],
    pub who: u8,
    pub sea: bool,
    pub from: V2,
    pub home: V2,
    /// Tiles seen in each direction on arrival.
    pub eye: i32,
    /// Places to stay out of: centre and radius.
    pub danger: &'a [(V2, i32)],
    /// Where other explorers are already headed.
    pub taken: &'a [V2],
}

/// How much unexplored ground would be seen from this tile, in samples.
pub fn unseen(m: &Map, sight: &[u8], eye: i32, x: i32, y: i32) -> i32 {
    let s = eye * 6 / 10;
    let mut n = 0;
    for dy in [-s, -s / 2, 0, s / 2, s] {
        for dx in [-s, -s / 2, 0, s / 2, s] {
            n += (m.inside(x + dx, y + dy) && sight[m.at(x + dx, y + dy)] == 0) as i32;
        }
    }
    n
}

/// Route to the most worthwhile unexplored edge that can be reached across known, safe
/// ground. `Err(true)` when only danger bars the way, `Err(false)` when all is seen.
pub fn explore(m: &Map, q: &Survey) -> Result<Vec<V2>, bool> {
    let nn = (m.n * m.n) as usize;
    if !q.sight.contains(&0) {
        return Err(false);
    }
    let (sx, sy) = (q.from.tx().clamp(0, m.n - 1), q.from.ty().clamp(0, m.n - 1));
    // How deep inside the worst danger a place lies; 0 is safe.
    let depth = |p: V2| q.danger.iter().map(|(c, r)| (r - p.dist(*c)).max(0)).max().unwrap_or(0);
    // The same for every tile, marked once rather than measured at each step of the search.
    let mut deep = vec![0i32; nn];
    for (c, r) in q.danger {
        let k = r / ONE + 1;
        for (x, y) in (Rect { x0: c.tx() - k, y0: c.ty() - k, x1: c.tx() + k, y1: c.ty() + k }).tiles().filter(|(x, y)| m.inside(*x, *y)) {
            let d = &mut deep[m.at(x, y)];
            *d = (*d).max(r - V2::tile(x, y).dist(*c));
        }
    }
    let mut prev = vec![u32::MAX; nn];
    let mut far = vec![0i32; nn];
    let start = m.at(sx, sy);
    prev[start] = start as u32;
    let mut line = std::collections::VecDeque::from([start]);
    let mut best: Option<(i32, usize)> = None;
    let mut barred = false;
    while let Some(c) = line.pop_front() {
        let (x, y) = (c as i32 % m.n, c as i32 / m.n);
        let at = V2::tile(x, y);
        // A coarse lattice of candidates is plenty at these sight ranges.
        if x % 3 == 1 && y % 3 == 1 {
            let gain = unseen(m, q.sight, q.eye, x, y);
            if gain > 0 {
                let shared = q.taken.iter().filter(|t| t.dist2(at) < (16 * ONE as i64).pow(2)).count() as i32;
                let cost = far[c] * 2 + at.dist(q.home) / ONE - gain * 2 + shared * 60;
                if best.is_none_or(|b| cost < b.0) {
                    best = Some((cost, c));
                }
            }
        }
        // Nothing further on can beat a saving of every sample at once.
        if best.is_some_and(|b| far[c] * 2 - 50 > b.0) {
            break;
        }
        let fear = deep[c];
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let (nx, ny) = (x + dx, y + dy);
            if !m.free(q.sea, nx, ny, q.who) {
                continue;
            }
            let i = m.at(nx, ny);
            // Only ground already seen can be planned across.
            if prev[i] != u32::MAX || q.sight[i] == 0 {
                continue;
            }
            if dx != 0 && dy != 0 && !(m.free(q.sea, x + dx, y, q.who) && m.free(q.sea, x, y + dy, q.who)) {
                continue;
            }
            // Leaving danger is allowed; walking into it, or deeper into it, is not.
            if deep[i] > (fear - 1).max(0) {
                barred = true;
                continue;
            }
            prev[i] = c as u32;
            far[i] = far[c] + 1;
            line.push_back(i);
        }
    }
    if best.is_none() {
        // Narrow ways can slip between the candidates: look at every tile before giving up.
        for c in (0..nn).filter(|c| prev[*c] != u32::MAX) {
            let (x, y) = (c as i32 % m.n, c as i32 / m.n);
            if unseen(m, q.sight, q.eye, x, y) > 0 && best.is_none_or(|b| far[c] < b.0) {
                best = Some((far[c], c));
            }
        }
    }
    let Some((_, mut c)) = best else { return Err(barred) };
    let mut tiles = vec![V2::tile(c as i32 % m.n, c as i32 / m.n)];
    while c != start {
        c = prev[c] as usize;
        tiles.push(V2::tile(c as i32 % m.n, c as i32 / m.n));
    }
    tiles.reverse();
    let clear = |a: V2, b: V2| {
        los(m, q.sea, a, b, q.who) && {
            let steps = a.dist(b) / ONE + 1;
            let worst = depth(a);
            (1..=steps).all(|s| depth(a + V2::new((b.x - a.x) / steps * s, (b.y - a.y) / steps * s)) <= worst)
        }
    };
    Ok(pull(q.from, &tiles[1.min(tiles.len() - 1)..], clear))
}
