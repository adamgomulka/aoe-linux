//! Tiny modelling kit: solids with per-face colour, material and body part.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, vec3};
use std::f32::consts::TAU;

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable, Debug)]
pub struct Vertex {
    pub pos: [f32; 3],
    /// xyz normal, w body part.
    pub nrm: [i8; 4],
    /// rgb colour, a material.
    pub col: [u8; 4],
}

/// Material codes, shared with model.wgsl.
pub const PLAIN: u8 = 0;
pub const TEAM: u8 = 1;
pub const METAL: u8 = 2;
pub const GLOW: u8 = 3;
pub const LEAF: u8 = 4;

#[derive(Copy, Clone, Debug)]
pub struct Paint(pub u32, pub u8);

/// Body parts, shared with model.wgsl.
pub mod part {
    pub const BODY: i8 = 0;
    pub const LEG_L: i8 = 1;
    pub const LEG_R: i8 = 2;
    pub const ARM_L: i8 = 3;
    pub const ARM_R: i8 = 4;
    pub const HEAD: i8 = 5;
    pub const HOOF_FL: i8 = 6;
    pub const HOOF_FR: i8 = 7;
    pub const HOOF_BL: i8 = 8;
    pub const HOOF_BR: i8 = 9;
    pub const AXLE_B: i8 = 10;
    pub const AXLE_F: i8 = 11;
    pub const LEAF: i8 = 12;
    pub const CLOTH: i8 = 13;
    pub const LOG: i8 = 15;
}

#[derive(Clone)]
pub struct Model {
    pub verts: Vec<Vertex>,
    pub index: Vec<u32>,
    pub pivots: [[f32; 4]; 16],
    pub kind: u32,
    /// Hide beyond this camera distance; 0 never.
    pub max_dist: f32,
    part: i8,
    xf: Mat4,
}

impl Default for Model {
    fn default() -> Self {
        Model { verts: vec![], index: vec![], pivots: [[0.0; 4]; 16], kind: 0, max_dist: 0.0, part: 0, xf: Mat4::IDENTITY }
    }
}

impl Model {
    pub fn part(&mut self, p: i8) -> &mut Self {
        self.part = p;
        self
    }
    pub fn pivot(&mut self, p: i8, at: Vec3) -> &mut Self {
        // Joints move with whatever they are part of.
        let at = self.xf.transform_point3(at);
        self.pivots[p as usize] = [at.x, at.y, at.z, 0.0];
        self.part = p;
        self
    }
    /// Run `f` with an extra transform applied.
    pub fn with(&mut self, m: Mat4, f: impl FnOnce(&mut Self)) -> &mut Self {
        let old = self.xf;
        self.xf = old * m;
        f(self);
        self.xf = old;
        self
    }
    pub fn at(&mut self, p: Vec3, f: impl FnOnce(&mut Self)) -> &mut Self {
        self.with(Mat4::from_translation(p), f)
    }
    pub fn turned(&mut self, p: Vec3, yaw: f32, f: impl FnOnce(&mut Self)) -> &mut Self {
        self.with(Mat4::from_translation(p) * Mat4::from_rotation_y(yaw), f)
    }

    fn vert(&mut self, p: Vec3, n: Vec3, c: Paint) -> u32 {
        let p = self.xf.transform_point3(p);
        let n = (self.xf.inverse().transpose().transform_vector3(n)).normalize_or(Vec3::Y);
        let q = (n * 127.0).round();
        self.verts.push(Vertex {
            pos: p.to_array(),
            nrm: [q.x as i8, q.y as i8, q.z as i8, self.part],
            col: [(c.0 >> 16) as u8, (c.0 >> 8) as u8, c.0 as u8, c.1],
        });
        self.verts.len() as u32 - 1
    }
    /// Flat polygon, counter-clockwise seen from outside.
    pub fn face(&mut self, pts: &[Vec3], c: Paint) {
        let n = (pts[1] - pts[0]).cross(pts[2] - pts[0]);
        let n = if n.length_squared() < 1e-12 && pts.len() > 3 { (pts[2] - pts[0]).cross(pts[3] - pts[0]) } else { n };
        let b: Vec<u32> = pts.iter().map(|p| self.vert(*p, n, c)).collect();
        for i in 1..pts.len() - 1 {
            self.index.extend([b[0], b[i], b[i + 1]]);
        }
    }
    /// Box whose top may be a different size: centre of base, base half-size, top half-size.
    pub fn taper(&mut self, base: Vec3, b: (f32, f32), t: (f32, f32), h: f32, c: Paint) -> &mut Self {
        let p = |sx: f32, sz: f32, top: bool| {
            let (e, y) = if top { (t, h) } else { (b, 0.0) };
            base + vec3(sx * e.0, y, sz * e.1)
        };
        let q = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        for i in 0..4 {
            let (a, d) = (q[i], q[(i + 1) % 4]);
            self.face(&[p(a.0, a.1, false), p(a.0, a.1, true), p(d.0, d.1, true), p(d.0, d.1, false)], c);
        }
        self.face(&[p(-1., -1., true), p(-1., 1., true), p(1., 1., true), p(1., -1., true)], c);
        self.face(&[p(-1., -1., false), p(1., -1., false), p(1., 1., false), p(-1., 1., false)], c);
        self
    }
    pub fn cube(&mut self, base: Vec3, sx: f32, h: f32, sz: f32, c: Paint) -> &mut Self {
        self.taper(base, (sx / 2.0, sz / 2.0), (sx / 2.0, sz / 2.0), h, c)
    }
    /// Round solid of revolution from (radius, height) rings, smooth shaded around.
    pub fn lathe(&mut self, base: Vec3, rings: &[(f32, f32)], sides: usize, c: Paint) -> &mut Self {
        for w in rings.windows(2) {
            let ((r0, y0), (r1, y1)) = (w[0], w[1]);
            let slope = vec3(y1 - y0, r0 - r1, 0.0);
            let mut ids = Vec::with_capacity(sides * 2 + 2);
            for i in 0..=sides {
                let a = i as f32 / sides as f32 * TAU;
                let (s, k) = a.sin_cos();
                let n = vec3(k * slope.x, slope.y, s * slope.x);
                ids.push(self.vert(base + vec3(k * r0, y0, s * r0), n, c));
                ids.push(self.vert(base + vec3(k * r1, y1, s * r1), n, c));
            }
            for i in 0..sides {
                let k = i * 2;
                self.index.extend([ids[k], ids[k + 1], ids[k + 3], ids[k], ids[k + 3], ids[k + 2]]);
            }
        }
        let cap = |m: &mut Self, (r, y): (f32, f32), up: bool| {
            if r > 0.001 {
                let mut p: Vec<Vec3> = (0..sides).map(|i| {
                    let (s, k) = (i as f32 / sides as f32 * TAU).sin_cos();
                    base + vec3(k * r, y, s * r)
                }).collect();
                if up {
                    p.reverse();
                }
                m.face(&p, c);
            }
        };
        cap(self, rings[0], false);
        cap(self, rings[rings.len() - 1], true);
        self
    }
    pub fn post(&mut self, base: Vec3, r: f32, h: f32, c: Paint) -> &mut Self {
        self.lathe(base, &[(r, 0.0), (r * 0.9, h)], 7, c)
    }
    /// Rod between two points.
    pub fn rod(&mut self, a: Vec3, b: Vec3, r: f32, c: Paint) -> &mut Self {
        self.spike(a, b, r, r, c)
    }
    pub fn spike(&mut self, a: Vec3, b: Vec3, r0: f32, r1: f32, c: Paint) -> &mut Self {
        let d = b - a;
        let q = glam::Quat::from_rotation_arc(Vec3::Y, d.normalize_or(Vec3::Y));
        self.with(Mat4::from_rotation_translation(q, a), |m| {
            m.lathe(Vec3::ZERO, &[(r0, 0.0), (r1, d.length())], 6, c);
        })
    }
    /// Squashed ball.
    pub fn ball(&mut self, c: Vec3, r: Vec3, sides: usize, p: Paint) -> &mut Self {
        let n = (sides / 2).max(3);
        let rings: Vec<(f32, f32)> = (0..=n).map(|i| {
            let a = i as f32 / n as f32 * std::f32::consts::PI;
            (a.sin(), -a.cos())
        }).collect();
        self.with(Mat4::from_scale_rotation_translation(r, glam::Quat::IDENTITY, c), |m| {
            m.lathe(Vec3::ZERO, &rings, sides, p);
        })
    }
    /// Lumpy ball for foliage and rock.
    pub fn blob(&mut self, c: Vec3, r: Vec3, sides: usize, seed: u32, rough: f32, p: Paint) -> &mut Self {
        let from = self.verts.len();
        self.ball(c, r, sides, p);
        let mid = self.xf.transform_point3(c);
        for v in &mut self.verts[from..] {
            let q = Vec3::from(v.pos);
            let k = [(q.x * 50.0).round() as i32, (q.y * 50.0).round() as i32, (q.z * 50.0).round() as i32];
            let mut h = seed.wrapping_mul(0x9E37_79B9);
            for x in k {
                h = (h ^ x as u32).wrapping_mul(0x85EB_CA6B);
                h ^= h >> 13;
            }
            let f = 1.0 + ((h & 0xffff) as f32 / 65535.0 - 0.5) * 2.0 * rough;
            v.pos = (mid + (q - mid) * f).to_array();
        }
        self
    }
    /// Gabled roof running along z.
    pub fn gable(&mut self, base: Vec3, hx: f32, hz: f32, h: f32, over: f32, thick: f32, roof: Paint, wall: Paint) -> &mut Self {
        let top = base + vec3(0.0, h, 0.0);
        for z in [-1.0f32, 1.0] {
            let mut p = [base + vec3(-hx, 0.0, z * hz), base + vec3(hx, 0.0, z * hz), top + vec3(0.0, 0.0, z * hz)];
            if z < 0.0 {
                p.swap(0, 1);
            }
            self.face(&p, wall);
        }
        let (ex, ez) = (hx + over, hz + over);
        let drop = -h * over / hx;
        for s in [-1.0f32, 1.0] {
            let lo = |z: f32, t: f32| base + vec3(s * ex, drop + t, z * ez);
            let hi = |z: f32, t: f32| top + vec3(0.0, t, z * ez);
            let mut quads = vec![
                vec![lo(-1., thick), hi(-1., thick), hi(1., thick), lo(1., thick)],
                vec![lo(-1., 0.), lo(1., 0.), hi(1., 0.), hi(-1., 0.)],
                vec![lo(-1., 0.), lo(-1., thick), lo(1., thick), lo(1., 0.)],
                vec![lo(1., 0.), lo(1., thick), hi(1., thick), hi(1., 0.)],
                vec![lo(-1., 0.), hi(-1., 0.), hi(-1., thick), lo(-1., thick)],
            ];
            for q in &mut quads {
                if s < 0.0 {
                    q.reverse();
                }
                self.face(&q.clone(), roof);
            }
        }
        self
    }
    /// Repeat something around a circle.
    pub fn around(&mut self, n: usize, r: f32, phase: f32, mut f: impl FnMut(&mut Self, usize)) -> &mut Self {
        for i in 0..n {
            let a = phase + i as f32 / n as f32 * TAU;
            self.with(Mat4::from_rotation_y(a) * Mat4::from_translation(vec3(0.0, 0.0, r)), |m| f(m, i));
        }
        self
    }
    pub fn banner(&mut self, foot: Vec3, h: f32, w: f32, pole: Paint) -> &mut Self {
        self.part = part::BODY;
        self.rod(foot, foot + vec3(0.0, h, 0.0), 0.028, pole);
        self.ball(foot + vec3(0.0, h, 0.0), Vec3::splat(0.05), 6, Paint(0xd8a648, METAL));
        self.part = part::CLOTH;
        // Team cloth ignores its own colour, so red carries how freely each point flies.
        let from = self.verts.len();
        for i in 0..4 {
            let (x0, x1) = (i as f32 / 4.0 * w, (i + 1) as f32 / 4.0 * w);
            let (y1, y0) = (h * 0.96, h * 0.96 - w * 0.62);
            let cut = |x: f32| w * 0.12 * (1.0 - (x / w * 2.0 - 1.0).abs());
            let q = [
                foot + vec3(x0, y0 + cut(x0), 0.0), foot + vec3(x1, y0 + cut(x1), 0.0),
                foot + vec3(x1, y1 - cut(x1) * 0.5, 0.0), foot + vec3(x0, y1 - cut(x0) * 0.5, 0.0),
            ];
            self.face(&q, Paint(0xffffff, TEAM));
            self.face(&[q[3], q[2], q[1], q[0]], Paint(0xffffff, TEAM));
        }
        let hold = self.xf.transform_point3(foot);
        for v in &mut self.verts[from..] {
            let d = (Vec3::from(v.pos) - hold) * vec3(1.0, 0.0, 1.0);
            v.col[0] = (d.length() / w * 255.0).min(255.0) as u8;
        }
        self.part = part::BODY;
        self
    }
    pub fn bounds(&self) -> (f32, f32) {
        let mut r = 0.0f32;
        let mut h = 0.0f32;
        for v in &self.verts {
            h = h.max(v.pos[1]);
        }
        for v in &self.verts {
            r = r.max((Vec3::from(v.pos) - vec3(0.0, h / 2.0, 0.0)).length());
        }
        (r, h)
    }
}
