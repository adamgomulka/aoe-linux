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
    let here = m.comp_at(sx, sy);
    let mut end = None;
    let target = match rq.goal {
        Goal::Touch(r) => r.grow(1),
        Goal::Point(p) => {
            let (mut tx, mut ty) = (p.tx().clamp(0, m.n - 1), p.ty().clamp(0, m.n - 1));
            end = Some(p);
            // Aim for the closest reachable tile when the exact one is not.
            if here != 0 && m.comp_at(tx, ty) != here || !m.passable(tx, ty, rq.who) {
                let c = if here != 0 { Some(here) } else { None };
                match m.nearest_free(tx, ty, c, 40) {
                    Some(t) => (tx, ty) = t,
                    None => return Vec::new(),
                }
                end = Some(V2::tile(tx, ty));
            }
            if los(m, rq.from, end.unwrap(), rq.who) {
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
        let mut best = (hx(sx, sy), start);
        let mut expanded = 0;
        while let Some(Reverse((_, cur))) = s.heap.pop() {
            let cur = cur as usize;
            if s.closed[cur] == st {
                continue;
            }
            s.closed[cur] = st;
            let (x, y) = (cur as i32 % m.n, cur as i32 / m.n);
            let h = hx(x, y);
            if h < best.0 {
                best = (h, cur);
            }
            expanded += 1;
            if h == 0 || expanded > CAP {
                break;
            }
            let free_here = m.passable(x, y, rq.who);
            for (dx, dy, c) in [(1, 0, 10), (-1, 0, 10), (0, 1, 10), (0, -1, 10), (1, 1, 14), (1, -1, 14), (-1, 1, 14), (-1, -1, 14)] {
                let (nx, ny) = (x + dx, y + dy);
                if !m.inside(nx, ny) {
                    continue;
                }
                let ni = m.at(nx, ny);
                // A unit caught inside a new building may walk out through it.
                if !m.passable(nx, ny, rq.who) && (free_here || m.bld_at[ni] == crate::map::NONE) {
                    continue;
                }
                if dx != 0 && dy != 0 && !(m.passable(x + dx, y, rq.who) && m.passable(x, y + dy, rq.who)) {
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
        pull(m, rq.from, &tiles, rq.who)
    })
}

/// Drop waypoints that can be skipped by walking straight.
fn pull(m: &Map, from: V2, pts: &[V2], who: u8) -> Vec<V2> {
    let mut out = Vec::new();
    let mut at = from;
    let mut i = 0;
    while i < pts.len() {
        let mut j = i;
        while j + 1 < pts.len() && j - i < 24 && los(m, at, pts[j + 1], who) {
            j += 1;
        }
        out.push(pts[j]);
        at = pts[j];
        i = j + 1;
    }
    out
}

/// Clear walk for a body with some width.
pub fn los(m: &Map, a: V2, b: V2, who: u8) -> bool {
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
            if !m.passable(q.tx(), q.ty(), who) {
                return false;
            }
        }
    }
    true
}
