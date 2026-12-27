//! Sound. Every effect and all music is synthesised here; nothing is sampled.
//!
//! Output goes through libasound, opened at run time so building needs no headers and a
//! machine without audio simply stays silent.

use cc_sim::Rng;
use std::ffi::{CString, c_char, c_int, c_long, c_uint, c_ulong, c_void};
use std::sync::{Arc, Mutex};

const RATE: usize = 48_000;
const BLOCK: usize = 1024;

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Sfx {
    Click,
    Deny,
    Select,
    SelectArms,
    Order,
    OrderArms,
    Place,
    Chop,
    Dig,
    Hammer,
    Clash,
    Thud,
    Loose,
    Stick,
    Heave,
    Splash,
    Collapse,
    Fall,
    Ready,
    Built,
    Learned,
    Alarm,
    Era,
    Win,
    Lose,
    Quake,
    Omen,
    Trade,
    Thunder,
}
const ALL: [Sfx; 29] = [
    Sfx::Click, Sfx::Deny, Sfx::Select, Sfx::SelectArms, Sfx::Order, Sfx::OrderArms, Sfx::Place, Sfx::Chop, Sfx::Dig, Sfx::Hammer,
    Sfx::Clash, Sfx::Thud, Sfx::Loose, Sfx::Stick, Sfx::Heave, Sfx::Splash, Sfx::Collapse, Sfx::Fall, Sfx::Ready, Sfx::Built,
    Sfx::Learned, Sfx::Alarm, Sfx::Era, Sfx::Win, Sfx::Lose, Sfx::Quake, Sfx::Omen, Sfx::Trade, Sfx::Thunder,
];

struct Buf {
    d: Vec<f32>,
    rng: Rng,
}
impl Buf {
    fn new(sec: f32, seed: u64) -> Buf {
        Buf { d: vec![0.0; (sec * RATE as f32) as usize], rng: Rng(seed) }
    }
    /// Filtered noise burst: start, decay, low and high cut in Hz.
    fn noise(&mut self, at: f32, decay: f32, lo: f32, hi: f32, amp: f32) -> &mut Self {
        let k = |f: f32| 1.0 - (-std::f32::consts::TAU * f / RATE as f32).exp();
        let (kh, kl) = (k(hi), k(lo));
        let (mut a, mut b) = (0.0f32, 0.0f32);
        let s = (at * RATE as f32) as usize;
        for i in s..self.d.len() {
            let t = (i - s) as f32 / RATE as f32;
            let e = (-t / decay).exp() * (t * 900.0).min(1.0);
            if e < 1e-4 && t > decay {
                break;
            }
            a += (self.rng.unit() * 2.0 - 1.0 - a) * kh;
            b += (a - b) * kl;
            self.d[i] += (a - b) * e * amp * 2.2;
        }
        self
    }
    /// Decaying partials around a gliding pitch.
    fn tone(&mut self, at: f32, f0: f32, f1: f32, decay: f32, parts: &[(f32, f32)], amp: f32) -> &mut Self {
        let s = (at * RATE as f32) as usize;
        let mut ph = vec![0f32; parts.len()];
        for i in s..self.d.len() {
            let t = (i - s) as f32 / RATE as f32;
            let e = (-t / decay).exp() * (t * 500.0).min(1.0);
            if e < 1e-4 && t > decay {
                break;
            }
            let f = f1 + (f0 - f1) * (-t / (decay * 0.5)).exp();
            for (p, (m, a)) in ph.iter_mut().zip(parts) {
                *p = (*p + f * m / RATE as f32).fract();
                self.d[i] += (*p * std::f32::consts::TAU).sin() * a * e * (-t * (m - 1.0).max(0.0) * 1.2).exp() * amp;
            }
        }
        self
    }
    /// Plucked string.
    fn pluck(&mut self, at: f32, f: f32, amp: f32, bright: f32) -> &mut Self {
        let mut st = Pluck::new(f, amp, bright, &mut self.rng);
        for i in (at * RATE as f32) as usize..self.d.len() {
            self.d[i] += st.next();
        }
        self
    }
    /// Reedy horn note.
    fn horn(&mut self, at: f32, f: f32, len: f32, amp: f32) -> &mut Self {
        let s = (at * RATE as f32) as usize;
        let n = ((len + 0.25) * RATE as f32) as usize;
        let mut ph = 0f32;
        let mut lp = 0f32;
        for i in s..(s + n).min(self.d.len()) {
            let t = (i - s) as f32 / RATE as f32;
            let e = (t * 14.0).min(1.0) * ((len + 0.25 - t) * 5.0).clamp(0.0, 1.0);
            let vib = 1.0 + 0.004 * (t * 33.0).sin() * (t * 2.0).min(1.0);
            ph = (ph + f * vib / RATE as f32).fract();
            let saw = ph * 2.0 - 1.0;
            lp += (saw - lp) * (0.05 + 0.10 * e);
            self.d[i] += lp * e * amp;
        }
        self
    }
    fn done(&mut self) -> Vec<f32> {
        let n = self.d.len();
        for i in 0..n.min(400) {
            self.d[n - 1 - i] *= i as f32 / 400.0;
        }
        for v in &mut self.d {
            *v = v.tanh();
        }
        std::mem::take(&mut self.d)
    }
}

struct Pluck {
    line: Vec<f32>,
    i: usize,
    damp: f32,
}
impl Pluck {
    fn new(f: f32, amp: f32, bright: f32, rng: &mut Rng) -> Pluck {
        let n = (RATE as f32 / f).max(8.0) as usize;
        let mut line: Vec<f32> = (0..n).map(|_| (rng.unit() * 2.0 - 1.0) * amp).collect();
        // Soften the initial snap.
        let mut p = 0.0;
        for v in &mut line {
            p += (*v - p) * bright;
            *v = p;
        }
        Pluck { line, i: 0, damp: 0.4985 - 0.35 / f }
    }
    fn next(&mut self) -> f32 {
        let n = self.line.len();
        let (a, b) = (self.line[self.i], self.line[(self.i + 1) % n]);
        self.line[self.i] = (a + b) * self.damp;
        self.i = (self.i + 1) % n;
        a
    }
}

const BELL: [(f32, f32); 4] = [(1.0, 0.6), (2.76, 0.35), (5.4, 0.2), (8.9, 0.1)];
const WOODY: [(f32, f32); 3] = [(1.0, 0.8), (2.4, 0.3), (4.1, 0.12)];
const DRUM: [(f32, f32); 2] = [(1.0, 1.0), (1.59, 0.35)];

fn make(s: Sfx) -> Vec<f32> {
    let mut b = Buf::new(match s { Sfx::Era | Sfx::Win | Sfx::Lose | Sfx::Quake | Sfx::Omen | Sfx::Thunder => 4.5, Sfx::Collapse | Sfx::Alarm => 2.2, Sfx::Learned | Sfx::Built | Sfx::Ready | Sfx::Splash => 1.4, _ => 0.6 }, s as u64 * 77 + 5);
    match s {
        Sfx::Click => b.tone(0.0, 900.0, 700.0, 0.018, &WOODY, 0.4),
        Sfx::Deny => b.tone(0.0, 190.0, 150.0, 0.09, &WOODY, 0.6).tone(0.12, 160.0, 120.0, 0.10, &WOODY, 0.6),
        Sfx::Select => b.pluck(0.0, 392.0, 0.45, 0.5),
        Sfx::SelectArms => b.tone(0.0, 1320.0, 1300.0, 0.10, &BELL, 0.16).tone(0.0, 210.0, 170.0, 0.05, &WOODY, 0.35),
        Sfx::Order => b.pluck(0.0, 330.0, 0.4, 0.5).pluck(0.07, 494.0, 0.4, 0.5),
        Sfx::OrderArms => b.tone(0.0, 150.0, 95.0, 0.09, &DRUM, 0.7).tone(0.11, 170.0, 105.0, 0.09, &DRUM, 0.6),
        Sfx::Place => b.tone(0.0, 130.0, 80.0, 0.10, &DRUM, 0.8).noise(0.0, 0.05, 300.0, 2500.0, 0.3),
        Sfx::Chop => b.tone(0.0, 260.0, 190.0, 0.045, &WOODY, 0.7).noise(0.0, 0.02, 900.0, 5000.0, 0.55),
        Sfx::Dig => b.noise(0.0, 0.06, 500.0, 3200.0, 0.5).tone(0.0, 420.0, 360.0, 0.03, &BELL, 0.18),
        Sfx::Hammer => b.tone(0.0, 340.0, 290.0, 0.035, &WOODY, 0.6).noise(0.0, 0.012, 1200.0, 6000.0, 0.45),
        Sfx::Clash => b.tone(0.0, 1650.0, 1580.0, 0.11, &BELL, 0.30).noise(0.0, 0.02, 2500.0, 9000.0, 0.45),
        Sfx::Thud => b.tone(0.0, 140.0, 70.0, 0.06, &DRUM, 0.7).noise(0.0, 0.03, 200.0, 1500.0, 0.4),
        Sfx::Loose => b.noise(0.0, 0.07, 900.0, 4200.0, 0.30).tone(0.0, 210.0, 150.0, 0.05, &WOODY, 0.28),
        Sfx::Stick => b.tone(0.0, 380.0, 250.0, 0.025, &WOODY, 0.4).noise(0.0, 0.015, 800.0, 4000.0, 0.3),
        Sfx::Heave => b.tone(0.0, 120.0, 60.0, 0.16, &DRUM, 0.7).noise(0.02, 0.18, 250.0, 1400.0, 0.4),
        Sfx::Splash => b.noise(0.0, 0.10, 300.0, 3800.0, 0.55).noise(0.08, 0.45, 180.0, 1700.0, 0.50).tone(0.0, 120.0, 60.0, 0.12, &DRUM, 0.4),
        Sfx::Collapse => {
            for i in 0..9 {
                let t = i as f32 * 0.13 + 0.02 * (i % 3) as f32;
                b.noise(t, 0.16, 90.0, 2200.0, 0.55).tone(t, 110.0 - i as f32 * 5.0, 45.0, 0.12, &DRUM, 0.45);
            }
            &mut b
        }
        Sfx::Fall => b.tone(0.0, 210.0, 90.0, 0.10, &DRUM, 0.45).noise(0.05, 0.07, 150.0, 1100.0, 0.4),
        // Metal set down on a scale.
        Sfx::Trade => b.tone(0.0, 1480.0, 1470.0, 0.10, &BELL, 0.20).tone(0.09, 1980.0, 1965.0, 0.13, &BELL, 0.16).noise(0.0, 0.015, 1500.0, 6000.0, 0.15),
        Sfx::Ready => b.pluck(0.0, 294.0, 0.4, 0.6).pluck(0.09, 440.0, 0.4, 0.6),
        Sfx::Built => b.pluck(0.0, 294.0, 0.4, 0.6).pluck(0.10, 370.0, 0.4, 0.6).pluck(0.20, 440.0, 0.45, 0.6).tone(0.0, 110.0, 80.0, 0.12, &DRUM, 0.4),
        Sfx::Learned => b.tone(0.0, 587.0, 587.0, 0.5, &BELL, 0.22).tone(0.14, 880.0, 880.0, 0.6, &BELL, 0.22),
        Sfx::Alarm => b.horn(0.0, 220.0, 0.35, 0.9).horn(0.42, 220.0, 0.25, 0.9).horn(0.72, 294.0, 0.9, 1.0),
        Sfx::Era => {
            for (i, f) in [196.0, 294.0, 392.0, 440.0].into_iter().enumerate() {
                b.horn(i as f32 * 0.34, f, if i == 3 { 1.9 } else { 0.32 }, 0.75);
                b.tone(i as f32 * 0.34, 100.0, 60.0, 0.22, &DRUM, 0.6);
            }
            b.horn(1.02, 220.0, 1.9, 0.5).horn(1.02, 330.0, 1.9, 0.45)
        }
        Sfx::Win => {
            for (i, f) in [294.0, 370.0, 440.0, 587.0, 440.0, 587.0].into_iter().enumerate() {
                b.pluck(i as f32 * 0.2, f, 0.6, 0.8).horn(i as f32 * 0.2, f / 2.0, 0.2, 0.4);
            }
            b.horn(1.25, 294.0, 2.4, 0.7).horn(1.25, 440.0, 2.4, 0.5).tone(1.25, 100.0, 55.0, 0.4, &DRUM, 0.8)
        }
        Sfx::Quake => {
            for i in 0..26 {
                let t = i as f32 * 0.11 + 0.03 * (i % 4) as f32;
                let v = (t * 2.2).min(1.0) * (1.0 - t / 3.4).max(0.0);
                b.noise(t, 0.30, 30.0, 420.0, 0.75 * v).tone(t, 58.0 - (i % 5) as f32 * 4.0, 34.0, 0.26, &DRUM, 0.65 * v);
            }
            &mut b
        }
        Sfx::Thunder => {
            b.noise(0.0, 0.10, 300.0, 3200.0, 0.5).noise(0.02, 0.5, 40.0, 700.0, 0.8);
            for i in 0..14 {
                let t = 0.12 + i as f32 * 0.17 + 0.05 * (i % 3) as f32;
                b.noise(t, 0.42, 25.0, 260.0, 0.7 * (1.0 - t / 3.2).max(0.0) * if i % 4 == 1 { 1.3 } else { 0.8 });
            }
            &mut b
        }
        Sfx::Omen => b.horn(0.0, 110.0, 1.5, 0.7).horn(0.9, 131.0, 1.4, 0.6).horn(1.8, 104.0, 2.2, 0.7).tone(0.0, 70.0, 40.0, 0.8, &DRUM, 0.8).tone(1.8, 64.0, 36.0, 1.0, &DRUM, 0.8),
        Sfx::Lose => {
            for (i, f) in [294.0, 262.0, 220.0, 175.0].into_iter().enumerate() {
                b.horn(i as f32 * 0.55, f / 2.0, if i == 3 { 1.8 } else { 0.5 }, 0.8);
            }
            b.tone(1.65, 80.0, 40.0, 0.7, &DRUM, 0.9)
        }
    }
    .done()
}

struct Voice {
    buf: Arc<Vec<f32>>,
    pos: f32,
    rate: f32,
    l: f32,
    r: f32,
}

/// Endless plucked music: a short phrase is invented, varied, then replaced.
struct Music {
    rng: Rng,
    strings: Vec<(Pluck, f32, u32)>,
    phrase: Vec<Option<i32>>,
    step: usize,
    rounds: u32,
    wait: usize,
    drone: [f32; 3],
    lp: f32,
    drum: f32,
    drum_ph: f32,
    echo: Vec<[f32; 2]>,
    e: usize,
    root: f32,
    /// 0 calm .. 1 fighting.
    heat: f32,
}
/// A minor-leaning five-note ladder with an added sixth step.
const LADDER: [f32; 6] = [1.0, 6.0 / 5.0, 4.0 / 3.0, 3.0 / 2.0, 5.0 / 3.0, 9.0 / 5.0];

impl Music {
    fn new(seed: u64) -> Music {
        let mut m = Music {
            rng: Rng(seed), strings: Vec::new(), phrase: Vec::new(), step: 0, rounds: 0, wait: 0, drone: [0.0; 3], lp: 0.0, drum: 0.0,
            drum_ph: 0.0, echo: vec![[0.0; 2]; RATE * 37 / 100], e: 0, root: 146.83, heat: 0.0,
        };
        m.invent();
        m
    }
    fn invent(&mut self) {
        let mut at = self.rng.range(2, 6);
        self.phrase = (0..16).map(|i| {
            let strong = i % 4 == 0;
            let play = if strong { self.rng.below(10) < 9 } else { self.rng.below(10) < if i % 2 == 0 { 5 } else { 2 } };
            at = (at + self.rng.range(-2, 2)).clamp(0, 11);
            play.then_some(at)
        }).collect();
        // Phrases come to rest near home.
        self.phrase[12] = Some([0, 3, 6][self.rng.below(3) as usize]);
        self.phrase[13] = None;
        self.phrase[14] = None;
        self.phrase[15] = None;
        self.root = [146.83, 130.81, 164.81][self.rng.below(3) as usize];
    }
    fn freq(&self, n: i32) -> f32 {
        self.root * LADDER[n.rem_euclid(6) as usize] * 2f32.powi(n.div_euclid(6))
    }
    fn tick(&mut self) {
        let beat = self.step % 16;
        if let Some(n) = self.phrase[beat] {
            let f = self.freq(n);
            let a = 0.17 + 0.06 * (beat % 4 == 0) as i32 as f32;
            let pan = 0.35 + 0.3 * self.rng.unit();
            let p = Pluck::new(f, a, 0.35, &mut self.rng);
            self.strings.push((p, pan, 0));
            if self.rng.below(5) == 0 {
                let p = Pluck::new(self.freq(n + 3), a * 0.6, 0.3, &mut self.rng);
                self.strings.push((p, 1.0 - pan, 0));
            }
        }
        if beat % 8 == 0 {
            let p = Pluck::new(self.root / 2.0, 0.20, 0.18, &mut self.rng);
            self.strings.push((p, 0.5, 0));
        }
        let busy = self.heat > 0.4;
        if beat % 8 == 0 || busy && matches!(beat, 3 | 6 | 11 | 14) {
            self.drum = if beat % 8 == 0 { 0.16 + 0.22 * self.heat } else { 0.20 * self.heat };
            self.drum_ph = 0.0;
        }
        self.step += 1;
        if self.step % 16 == 0 {
            self.rounds += 1;
            // Vary a note or two, then move on after four rounds.
            if self.rounds % 4 == 0 {
                self.invent();
            } else {
                let i = self.rng.below(12) as usize;
                if let Some(n) = &mut self.phrase[i] {
                    *n = (*n + self.rng.range(-1, 2)).clamp(0, 11);
                }
            }
        }
        if self.strings.len() > 14 {
            self.strings.remove(0);
        }
        self.wait = (RATE as f32 * (0.235 - 0.045 * self.heat)) as usize;
    }
    fn next(&mut self) -> [f32; 2] {
        if self.wait == 0 {
            self.tick();
        }
        self.wait -= 1;
        let mut o = [0.0f32; 2];
        for (p, pan, age) in &mut self.strings {
            let v = p.next();
            *age += 1;
            o[0] += v * (1.0 - *pan);
            o[1] += v * *pan;
        }
        self.strings.retain(|s| s.2 < RATE as u32 * 5);
        let mut d = 0.0;
        for (i, ph) in self.drone.iter_mut().enumerate() {
            *ph = (*ph + self.root / 2.0 * [1.0, 1.5, 1.003][i] / RATE as f32).fract();
            d += (*ph * 2.0 - 1.0) * [0.05, 0.028, 0.04][i];
        }
        self.lp += (d - self.lp) * 0.018;
        self.drum *= 0.99985;
        self.drum_ph += (70.0 + 60.0 * self.drum * 4.0) / RATE as f32;
        let k = (self.drum_ph * std::f32::consts::TAU).sin() * self.drum;
        o[0] += self.lp + k;
        o[1] += self.lp + k;
        let w = self.echo[self.e];
        self.echo[self.e] = [o[1] * 0.42 + w[1] * 0.36, o[0] * 0.42 + w[0] * 0.36];
        self.e = (self.e + 1) % self.echo.len();
        [o[0] + w[0] * 0.55, o[1] + w[1] * 0.55]
    }
}

struct Mix {
    voices: Vec<Voice>,
    music: Music,
    sfx: f32,
    song: f32,
    stop: bool,
    wind: Wind,
}

/// Wind and rain, as loud as the storm.
struct Wind {
    want: f32,
    now: f32,
    t: f32,
    rng: Rng,
    low: [f32; 2],
    hiss: [f32; 2],
}
impl Wind {
    fn new() -> Wind {
        Wind { want: 0.0, now: 0.0, t: 0.0, rng: Rng(77), low: [0.0; 2], hiss: [0.0; 2] }
    }
    fn next(&mut self) -> [f32; 2] {
        self.now += (self.want - self.now) * 0.00003;
        if self.now < 0.002 {
            return [0.0; 2];
        }
        self.t += 1.0 / RATE as f32;
        // Gusts come and go, first on one side and then on the other.
        let gust = [0.0, 1.3].map(|p| 0.62 + 0.25 * (self.t * 0.9 + p).sin() + 0.13 * (self.t * 2.3 + p).sin());
        std::array::from_fn(|i| {
            let n = self.rng.unit() * 2.0 - 1.0;
            self.low[i] += (n - self.low[i]) * (0.012 + 0.03 * gust[i]);
            self.hiss[i] += (n - self.hiss[i]) * 0.35;
            (self.low[i] * 1.5 * gust[i] + (n - self.hiss[i]) * 0.045) * self.now
        })
    }
}
impl Mix {
    fn fill(&mut self, out: &mut [i16]) {
        for f in out.chunks_exact_mut(2) {
            let m = if self.song > 0.0 { self.music.next() } else { [0.0; 2] };
            let (mut l, mut r) = (m[0] * self.song, m[1] * self.song);
            let gale = self.wind.next();
            l += gale[0] * self.sfx;
            r += gale[1] * self.sfx;
            for v in &mut self.voices {
                let i = v.pos as usize;
                if i + 1 < v.buf.len() {
                    let t = v.pos - i as f32;
                    let s = (v.buf[i] * (1.0 - t) + v.buf[i + 1] * t) * self.sfx;
                    l += s * v.l;
                    r += s * v.r;
                }
                v.pos += v.rate;
            }
            // Soft knee instead of clipping when a battle gets loud.
            let lim = |x: f32| if x.abs() < 0.7 { x } else { x.signum() * (0.7 + 0.3 * ((x.abs() - 0.7) / 0.3).tanh()) };
            f[0] = (lim(l) * 32000.0) as i16;
            f[1] = (lim(r) * 32000.0) as i16;
        }
        self.voices.retain(|v| (v.pos as usize) + 1 < v.buf.len());
    }
}

pub struct Audio {
    mix: Arc<Mutex<Mix>>,
    bank: Vec<Arc<Vec<f32>>>,
    rng: Rng,
    pub live: bool,
}

impl Audio {
    /// `silent` still mixes nothing but keeps the interface usable.
    pub fn new(silent: bool) -> Audio {
        use rayon::prelude::*;
        let bank = if silent { Vec::new() } else { ALL.par_iter().map(|s| Arc::new(make(*s))).collect() };
        let mix = Arc::new(Mutex::new(Mix { voices: Vec::new(), music: Music::new(0xD00D), sfx: 0.7, song: 0.5, stop: false, wind: Wind::new() }));
        let live = !silent && match Pcm::open() {
            Ok(p) => {
                let m = mix.clone();
                std::thread::Builder::new().name("audio".into()).spawn(move || p.run(m)).is_ok()
            }
            Err(e) => {
                eprintln!("sound disabled: {e}");
                false
            }
        };
        Audio { mix, bank, rng: Rng(9), live }
    }
    pub fn volume(&self, sfx: f32, song: f32) {
        let mut m = self.mix.lock().unwrap();
        m.sfx = sfx;
        m.song = song;
    }
    pub fn heat(&self, h: f32) {
        let mut m = self.mix.lock().unwrap();
        m.music.heat += (h - m.music.heat) * 0.02;
    }
    /// 0 to 1: how hard it storms.
    pub fn weather(&self, storm: f32) {
        self.mix.lock().unwrap().wind.want = storm;
    }
    pub fn play(&mut self, s: Sfx) {
        self.play_at(s, 0.5, 1.0);
    }
    /// `pan` 0 left .. 1 right.
    pub fn play_at(&mut self, s: Sfx, pan: f32, vol: f32) {
        if !self.live || vol < 0.02 {
            return;
        }
        let wild = !matches!(s, Sfx::Era | Sfx::Win | Sfx::Lose | Sfx::Alarm | Sfx::Learned | Sfx::Quake | Sfx::Omen | Sfx::Thunder);
        let rate = if wild { 0.92 + 0.16 * self.rng.unit() } else { 1.0 };
        let mut m = self.mix.lock().unwrap();
        // A crowd of identical blows is one roar, not forty.
        let same = m.voices.iter().filter(|v| Arc::ptr_eq(&v.buf, &self.bank[s as usize])).count();
        if m.voices.len() < 40 && same < 5 {
            m.voices.push(Voice { buf: self.bank[s as usize].clone(), pos: 0.0, rate, l: vol * (1.0 - pan).sqrt(), r: vol * pan.sqrt() });
        }
    }
    /// Offline mix of every effect followed by music, for checking by ear or tool.
    pub fn demo(sec: f32) -> Vec<i16> {
        let mut m = Mix { voices: Vec::new(), music: Music::new(0xD00D), sfx: 0.7, song: 0.0, stop: false, wind: Wind::new() };
        let mut out = Vec::new();
        let mut buf = vec![0i16; BLOCK * 2];
        for s in ALL {
            m.voices.push(Voice { buf: Arc::new(make(s)), pos: 0.0, rate: 1.0, l: 0.7, r: 0.7 });
            while !m.voices.is_empty() {
                m.fill(&mut buf);
                out.extend(&buf);
            }
        }
        m.wind.want = 1.0;
        for _ in 0..8 * RATE / BLOCK {
            m.fill(&mut buf);
            out.extend(&buf);
        }
        m.wind = Wind::new();
        m.song = 0.5;
        for i in 0..(sec * RATE as f32 / BLOCK as f32) as usize {
            m.music.heat = if i as f32 * BLOCK as f32 / RATE as f32 > sec * 0.6 { 1.0 } else { 0.0 };
            m.fill(&mut buf);
            out.extend(&buf);
        }
        out
    }
}
impl Drop for Audio {
    fn drop(&mut self) {
        self.mix.lock().unwrap().stop = true;
    }
}

type WriteFn = unsafe extern "C" fn(*mut c_void, *const c_void, c_ulong) -> c_long;
type RecoverFn = unsafe extern "C" fn(*mut c_void, c_int, c_int) -> c_int;
struct Pcm {
    _lib: libloading::Library,
    h: *mut c_void,
    write: WriteFn,
    recover: RecoverFn,
}
// SAFETY: the handle is used by exactly one thread after construction.
unsafe impl Send for Pcm {}

impl Pcm {
    fn open() -> Result<Pcm, String> {
        // SAFETY: signatures match alsa-lib's stable C ABI (pcm.h), and the library is
        // kept loaded for as long as its function pointers are used.
        unsafe {
            let lib = libloading::Library::new("libasound.so.2").map_err(|e| e.to_string())?;
            let open: libloading::Symbol<unsafe extern "C" fn(*mut *mut c_void, *const c_char, c_int, c_int) -> c_int> = lib.get(b"snd_pcm_open").map_err(|e| e.to_string())?;
            let set: libloading::Symbol<unsafe extern "C" fn(*mut c_void, c_int, c_int, c_uint, c_uint, c_int, c_uint) -> c_int> = lib.get(b"snd_pcm_set_params").map_err(|e| e.to_string())?;
            let write: WriteFn = *lib.get(b"snd_pcm_writei").map_err(|e| e.to_string())?;
            let recover: RecoverFn = *lib.get(b"snd_pcm_recover").map_err(|e| e.to_string())?;
            let mut h = std::ptr::null_mut();
            let name = CString::new("default").unwrap();
            let r = open(&mut h, name.as_ptr(), 0, 0);
            if r < 0 {
                return Err(format!("no output device (alsa {r})"));
            }
            // S16_LE, interleaved, stereo, resampling allowed, 60 ms of buffer.
            let r = set(h, 2, 3, 2, RATE as c_uint, 1, 60_000);
            if r < 0 {
                return Err(format!("output format refused (alsa {r})"));
            }
            Ok(Pcm { _lib: lib, h, write, recover })
        }
    }
    fn run(self, mix: Arc<Mutex<Mix>>) {
        let mut buf = vec![0i16; BLOCK * 2];
        loop {
            {
                let mut m = mix.lock().unwrap();
                if m.stop {
                    return;
                }
                m.fill(&mut buf);
            }
            let mut at = 0;
            while at < BLOCK {
                // SAFETY: `buf` holds BLOCK stereo frames and `at` < BLOCK.
                let n = unsafe { (self.write)(self.h, buf.as_ptr().add(at * 2).cast(), (BLOCK - at) as c_ulong) };
                if n < 0 {
                    // SAFETY: valid handle; `n` is the error writei just returned.
                    if unsafe { (self.recover)(self.h, n as c_int, 1) } < 0 {
                        eprintln!("sound stopped (alsa {n})");
                        return;
                    }
                } else {
                    at += n as usize;
                }
            }
        }
    }
}

pub fn wav(samples: &[i16]) -> Vec<u8> {
    let n = samples.len() as u32 * 2;
    let mut v = b"RIFF".to_vec();
    v.extend((36 + n).to_le_bytes());
    v.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
    v.extend((RATE as u32).to_le_bytes());
    v.extend((RATE as u32 * 4).to_le_bytes());
    v.extend(b"\x04\0\x10\0data");
    v.extend(n.to_le_bytes());
    v.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
    v
}
