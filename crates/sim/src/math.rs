use serde::{Deserialize, Serialize};
use std::ops::{Add, AddAssign, Neg, Sub};

/// Fixed-point length of one tile.
pub const ONE: i32 = 1024;

#[derive(Copy, Clone, PartialEq, Eq, Hash, Default, Debug, Serialize, Deserialize)]
pub struct V2 {
    pub x: i32,
    pub y: i32,
}

impl V2 {
    pub const fn new(x: i32, y: i32) -> Self {
        V2 { x, y }
    }
    /// Centre of a tile.
    pub const fn tile(tx: i32, ty: i32) -> Self {
        V2 { x: tx * ONE + ONE / 2, y: ty * ONE + ONE / 2 }
    }
    pub fn tx(self) -> i32 {
        self.x.div_euclid(ONE)
    }
    pub fn ty(self) -> i32 {
        self.y.div_euclid(ONE)
    }
    pub fn len2(self) -> i64 {
        self.x as i64 * self.x as i64 + self.y as i64 * self.y as i64
    }
    pub fn len(self) -> i32 {
        (self.len2() as u64).isqrt() as i32
    }
    pub fn dist(self, o: V2) -> i32 {
        (self - o).len()
    }
    pub fn dist2(self, o: V2) -> i64 {
        (self - o).len2()
    }
    /// Same direction, given length. Zero stays zero.
    pub fn with_len(self, l: i32) -> V2 {
        let n = self.len();
        if n == 0 {
            return V2::default();
        }
        V2 {
            x: (self.x as i64 * l as i64 / n as i64) as i32,
            y: (self.y as i64 * l as i64 / n as i64) as i32,
        }
    }
    pub fn toward(self, to: V2, step: i32) -> V2 {
        let d = to - self;
        if d.len2() <= step as i64 * step as i64 { to } else { self + d.with_len(step) }
    }
    pub fn to_f32(self) -> (f32, f32) {
        (self.x as f32 / ONE as f32, self.y as f32 / ONE as f32)
    }
}

impl Add for V2 {
    type Output = V2;
    fn add(self, o: V2) -> V2 {
        V2::new(self.x + o.x, self.y + o.y)
    }
}
impl AddAssign for V2 {
    fn add_assign(&mut self, o: V2) {
        *self = *self + o;
    }
}
impl Sub for V2 {
    type Output = V2;
    fn sub(self, o: V2) -> V2 {
        V2::new(self.x - o.x, self.y - o.y)
    }
}
impl Neg for V2 {
    type Output = V2;
    fn neg(self) -> V2 {
        V2::new(-self.x, -self.y)
    }
}

/// Inclusive tile rectangle.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Rect {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl Rect {
    pub fn sized(x: i32, y: i32, s: i32) -> Rect {
        Rect { x0: x, y0: y, x1: x + s - 1, y1: y + s - 1 }
    }
    pub fn grow(self, n: i32) -> Rect {
        Rect { x0: self.x0 - n, y0: self.y0 - n, x1: self.x1 + n, y1: self.y1 + n }
    }
    /// The smallest rectangle around both.
    pub fn join(self, o: Rect) -> Rect {
        Rect { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) }
    }
    pub fn has(self, x: i32, y: i32) -> bool {
        x >= self.x0 && x <= self.x1 && y >= self.y0 && y <= self.y1
    }
    pub fn overlaps(self, o: Rect) -> bool {
        self.x0 <= o.x1 && o.x0 <= self.x1 && self.y0 <= o.y1 && o.y0 <= self.y1
    }
    pub fn center(self) -> V2 {
        V2::new((self.x0 + self.x1 + 1) * ONE / 2, (self.y0 + self.y1 + 1) * ONE / 2)
    }
    pub fn tiles(self) -> impl Iterator<Item = (i32, i32)> {
        (self.y0..=self.y1).flat_map(move |y| (self.x0..=self.x1).map(move |x| (x, y)))
    }
    /// Closest point of the rectangle's edge or interior to `p`.
    pub fn clamp(self, p: V2) -> V2 {
        V2::new(
            p.x.clamp(self.x0 * ONE, (self.x1 + 1) * ONE),
            p.y.clamp(self.y0 * ONE, (self.y1 + 1) * ONE),
        )
    }
    pub fn dist(self, p: V2) -> i32 {
        self.clamp(p).dist(p)
    }
}

/// Sine and cosine for drawing lands. The usual ones come from the operating system and may
/// differ in the last digit from one to the next, enough to move a tree or a shore. These are
/// only sums, products and quotients, which every machine rounds alike.
pub fn sin(x: f32) -> f32 {
    wave(x, 0)
}
pub fn cos(x: f32) -> f32 {
    wave(x, 1)
}
/// The sine, so many quarter turns further on.
fn wave(x: f32, ahead: i64) -> f32 {
    use std::f64::consts::{FRAC_2_PI, FRAC_PI_2};
    let quarters = (x as f64 * FRAC_2_PI + 0.5).floor();
    let r = x as f64 - quarters * FRAC_PI_2;
    let q = quarters as i64 + ahead;
    let odd = q & 1;
    // Taylor's series from the inside out: 1 - r²/(2·3) (1 - r²/(4·5) (...)) times r for the
    // sine, and 1 - r²/(1·2) (1 - r²/(3·4) (...)) for the cosine.
    let s = (1..=8).rev().fold(1.0, |s, k| {
        let n = (2 * k - odd) as f64;
        1.0 - r * r / (n * (n + 1.0)) * s
    });
    let v = if odd == 0 { r * s } else { s };
    (if q & 2 == 0 { v } else { -v }) as f32
}

/// SplitMix64.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub fn below(&mut self, n: i32) -> i32 {
        if n <= 0 { 0 } else { ((self.next() >> 33) % n as u64) as i32 }
    }
    /// Inclusive on both ends.
    pub fn range(&mut self, a: i32, b: i32) -> i32 {
        a + self.below(b - a + 1)
    }
    pub fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
}
