//! One step of the simulator, as in js/core/sim.js: Wisdom-Holman in 64 bits, spread over the processor's cores.
//! Left out of the trial, because they cost next to nothing at the start of a run: gas growth of heavy cores, light
//! particles, materials and formation history.
//! Results do not depend on the number of threads: every body, group or chunk is worked out alone, and sums are added up in a fixed order.
use crate::gpu::Card;
use rayon::prelude::*;
use std::time::Instant;

pub type V3 = [f64; 3];
pub const G: f64 = 4.0 * std::f64::consts::PI * std::f64::consts::PI;
const EARTH: f64 = 1.0 / 332946.0;
// Default settings, js/core/params.js
const DT: f64 = 0.01;
const SOFTENING: f64 = 1e-4;
const INFLATION: f64 = 50.0;
const ACCRETE_RADIUS: f64 = 0.1;
const ETA: f64 = 0.002;
const STOP_TIME: f64 = 2000.0;
const GAS_TAU: f64 = 3000.0;
const HIT_RUN_SPEED: f64 = 1.2;
const RESTITUTION: f64 = 0.5;
const CHUNK: usize = 256; // bodies handed to a thread at a time

pub enum Gravity { Processor, Card(Card) }

pub const PHASES: [&str; 6] = ["close passes", "orbits", "collisions", "gravity", "drag", "rest"];

pub struct Sim {
    pub x: Vec<V3>, // from the star
    pub v: Vec<V3>, // barycentric
    pub m: Vec<f64>,
    pub id: Vec<f64>,
    pub a: Vec<V3>,
    before: Vec<V3>, // where the bodies were at the start of the step
    pub star: f64,
    m0: f64,
    pub t: f64,
    pub mergers: usize,
    pub hit_runs: usize,
    pub accreted: usize,
    booked: [f64; 4], // energy and angular momentum taken away by drag, collisions and the star
    initial: [f64; 4],
    gravity: Gravity,
    drift_order: Vec<u32>,
    split_order: Vec<u32>,
    collide_order: Vec<u32>,
    pub spent: [f64; 6], // seconds per phase
}

pub fn sub(a: V3, b: V3) -> V3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
pub fn dot(a: V3, b: V3) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
pub fn len(a: V3) -> f64 { dot(a, a).sqrt() }
fn radius(m: f64) -> f64 {
    let density = 3000.0 * 1.495978707e11f64.powi(3) / 1.98892e30;
    INFLATION * (3.0 * m / (4.0 * std::f64::consts::PI * density)).cbrt()
}
fn changeover(r: f64, rc: f64) -> f64 {
    let y = (r - 0.1 * rc) / (0.9 * rc);
    if y <= 0.0 { 0.0 } else if y >= 1.0 { 1.0 } else { y * y / (2.0 * y * y - 2.0 * y + 1.0) }
}

impl Sim {
    /// `state`: number of bodies, star mass, average starting mass, time; then x, y, z, vx, vy, vz, m, id of each body.
    pub fn new(state: &[f64], gravity: Gravity) -> Self {
        let n = state[0] as usize;
        let b: Vec<&[f64]> = state[4..].chunks_exact(8).collect();
        assert_eq!(b.len(), n, "damaged state file");
        let x: Vec<V3> = b.iter().map(|q| [q[0], q[1], q[2]]).collect();
        let mut s = Sim {
            before: x.clone(), x, v: b.iter().map(|q| [q[3], q[4], q[5]]).collect(), m: b.iter().map(|q| q[6]).collect(),
            id: b.iter().map(|q| q[7]).collect(), a: vec![[0.0; 3]; n], star: state[1], m0: state[2], t: state[3],
            mergers: 0, hit_runs: 0, accreted: 0, booked: [0.0; 4], initial: [0.0; 4], gravity,
            drift_order: vec![], split_order: vec![], collide_order: vec![], spent: [0.0; 6],
        };
        assert!(s.m.iter().all(|&m| m < 10.0 * EARTH), "gas growth is not part of the trial");
        s.forces();
        s.initial = s.totals(None);
        s
    }
    pub fn state(&self) -> Vec<f64> {
        let mut out = vec![self.x.len() as f64, self.star, self.m0, self.t];
        for i in 0..self.x.len() { out.extend(self.x[i]); out.extend(self.v[i]); out.extend([self.m[i], self.id[i]]); }
        out
    }
    fn momentum(&self) -> V3 {
        let mut p = [0.0; 3];
        for (v, &m) in self.v.iter().zip(&self.m) { for k in 0..3 { p[k] += m * v[k]; } }
        p
    }
    /// Energy and angular momentum. With `only`, pulls between two bodies count only if one of them is on that list.
    fn totals(&self, only: Option<&[usize]>) -> [f64; 4] {
        let (n, p, e2) = (self.x.len(), self.momentum(), SOFTENING * SOFTENING);
        let mut out = [dot(p, p) / (2.0 * self.star), 0.0, 0.0, 0.0];
        for i in 0..n {
            let (x, v, m) = (self.x[i], self.v[i], self.m[i]);
            out[0] += 0.5 * m * dot(v, v) - G * self.star * m / len(x);
            for k in 0..3 { out[k + 1] += m * (x[(k + 1) % 3] * v[(k + 2) % 3] - x[(k + 2) % 3] * v[(k + 1) % 3]); }
        }
        let pull = |i: usize, j: usize| { let d = sub(self.x[i], self.x[j]); G * self.m[i] * self.m[j] / (dot(d, d) + e2).sqrt() };
        let pulls: Vec<f64> = match only {
            None => (0..n).into_par_iter().map(|i| (i + 1..n).map(|j| pull(i, j)).sum()).collect(),
            Some(list) => {
                let mut rank = vec![usize::MAX; n];
                for (r, &i) in list.iter().enumerate() { rank[i] = r; }
                list.par_iter().enumerate().map(|(r, &i)| (0..n).filter(|&j| rank[j] > r).map(|j| pull(i, j)).sum()).collect()
            }
        };
        out[0] -= pulls.iter().sum::<f64>();
        out
    }
    /// Energy and angular momentum that got lost without a reason, relative to the start.
    pub fn error(&self) -> (f64, f64) {
        let now = self.totals(None);
        let r: Vec<f64> = (0..4).map(|k| now[k] - self.initial[k] - self.booked[k]).collect();
        (r[0] / self.initial[0].abs(), len([r[1], r[2], r[3]]) / len([self.initial[1], self.initial[2], self.initial[3]]))
    }
    fn book(&mut self, before: [f64; 4], after: [f64; 4]) { for k in 0..4 { self.booked[k] += after[k] - before[k]; } }

    pub fn step(&mut self) {
        let mut clock = Instant::now();
        let mut lap = |s: &mut Self, phase: usize| { let now = Instant::now(); s.spent[phase] += (now - clock).as_secs_f64(); clock = now; };
        self.before.clone_from(&self.x);
        self.kick(DT / 2.0);
        self.jump(DT / 2.0);
        lap(self, 5);
        let alone = self.close_passes(DT);
        lap(self, 0);
        self.orbits(DT, &alone);
        lap(self, 1);
        self.jump(DT / 2.0);
        self.t += DT;
        lap(self, 5);
        let hits = self.touching();
        if !hits.is_empty() { self.collide(&hits); }
        self.fall_into_star();
        lap(self, 2);
        self.forces();
        lap(self, 3);
        self.kick(DT / 2.0);
        lap(self, 5);
        self.drag(DT);
        lap(self, 4);
    }
    fn kick(&mut self, h: f64) { for (v, a) in self.v.iter_mut().zip(&self.a) { for k in 0..3 { v[k] += h * a[k]; } } }
    fn jump(&mut self, h: f64) {
        let (p, k) = (self.momentum(), h / self.star);
        for x in &mut self.x { for c in 0..3 { x[c] += k * p[c]; } }
    }

    // ---- gravity between bodies ----
    fn forces(&mut self) {
        if let Gravity::Card(card) = &mut self.gravity { return card.accelerations(&self.x, &self.m, self.star, SOFTENING, &mut self.a); }
        direct(&self.x, &self.m, &mut self.a);
        // The close share of the pull belongs to the drift.
        let mut order = std::mem::take(&mut self.split_order);
        let near = self.near_pairs(1.0, 0.0, &mut order, |i, j| {
            let d = sub(self.x[j], self.x[i]);
            let (r, rc) = (len(d), self.rcrit(i, j));
            (r < rc).then(|| { let k = (1.0 - changeover(r, rc)) * G / (r * r + SOFTENING * SOFTENING).powf(1.5); [k * d[0], k * d[1], k * d[2]] })
        });
        self.split_order = order;
        for (i, j, f) in near {
            let (i, j) = (i as usize, j as usize);
            for k in 0..3 { self.a[i][k] -= self.m[j] * f[k]; self.a[j][k] += self.m[i] * f[k]; }
        }
    }

    // ---- close passes, js/core/encounter.js ----
    fn rcrit(&self, i: usize, j: usize) -> f64 {
        3.0 * ((self.m[i] + self.m[j]) / (3.0 * self.star)).cbrt() * (len(self.x[i]) + len(self.x[j])) / 2.0
    }
    /// Every pair that may come within scale * rcrit in the next h years and for which `keep` returns something, in a fixed order.
    fn near_pairs<T: Send>(&self, scale: f64, h: f64, order: &mut Vec<u32>, keep: impl Fn(usize, usize) -> Option<T> + Sync) -> Vec<(u32, u32, T)> {
        let top = self.m.iter().cloned().fold(0.0, f64::max);
        let q = scale * 3.0 * (top / (3.0 * self.star)).cbrt();
        let boxes = |i: usize| {
            let (x, v) = (self.x[i], self.v[i]);
            let pad = if q < 0.9 { (1.0 + 1e-9) * (scale * 3.0 * (self.m[i] / (3.0 * self.star)).cbrt() * len(x) + q * h * len(v)) / (1.0 - q) } else { 1e300 };
            let (x1, y1) = (x[0] + h * v[0], x[1] + h * v[1]);
            [x[0].min(x1) - pad, x[0].max(x1) + pad, x[1].min(y1) - pad, x[1].max(y1) + pad]
        };
        sweep(self.x.len(), boxes, order, keep)
    }
    /// Integrates bodies about to pass close to each other, group by group. Returns which bodies are not in any group.
    fn close_passes(&mut self, h: f64) -> Vec<bool> {
        let n = self.x.len();
        let mut order = std::mem::take(&mut self.drift_order);
        let links = self.near_pairs(1.2, h, &mut order, |i, j| {
            let (d, u) = (sub(self.x[j], self.x[i]), sub(self.v[j], self.v[i]));
            let u2 = dot(u, u);
            let t = if u2 > 0.0 { (-dot(d, u) / u2).clamp(0.0, h) } else { 0.0 };
            let rc = self.rcrit(i, j);
            (len([d[0] + t * u[0], d[1] + t * u[1], d[2] + t * u[2]]) < 1.2 * rc).then_some(rc)
        });
        self.drift_order = order;
        let mut alone = vec![true; n];
        if links.is_empty() { return alone; }
        let mut parent: Vec<u32> = (0..n as u32).collect();
        fn root(parent: &mut [u32], mut i: u32) -> u32 {
            while parent[i as usize] != i { parent[i as usize] = parent[parent[i as usize] as usize]; i = parent[i as usize]; }
            i
        }
        for &(i, j, _) in &links {
            alone[i as usize] = false; alone[j as usize] = false;
            let (a, b) = (root(&mut parent, i), root(&mut parent, j));
            parent[a as usize] = b;
        }
        #[derive(Default)]
        struct Group { bodies: Vec<usize>, pairs: Vec<(usize, usize, f64, f64, f64)> }
        let (mut groups, mut number, mut slot) = (Vec::<Group>::new(), vec![usize::MAX; n], vec![0; n]);
        for i in 0..n {
            if alone[i] { continue; }
            let r = root(&mut parent, i as u32) as usize;
            if number[r] == usize::MAX { number[r] = groups.len(); groups.push(Group::default()); }
            let g = &mut groups[number[r]];
            slot[i] = 6 * g.bodies.len();
            g.bodies.push(i);
        }
        for (i, j, rc) in links {
            let g = number[root(&mut parent, i) as usize];
            let (i, j) = (i as usize, j as usize);
            groups[g].pairs.push((slot[i], slot[j], self.m[i], self.m[j], rc));
        }
        groups.sort_by_key(|g| std::cmp::Reverse(g.pairs.len())); // the longest jobs first
        let mu = G * self.star;
        let moved: Vec<Vec<f64>> = groups.par_iter().with_max_len(8).map(|g| {
            let y = g.bodies.iter().flat_map(|&i| [self.x[i][0], self.x[i][1], self.x[i][2], self.v[i][0], self.v[i][1], self.v[i][2]]).collect();
            integrate(y, h, |y, d| {
                for (y, d) in y.chunks_exact(6).zip(d.chunks_exact_mut(6)) {
                    let r2 = y[0] * y[0] + y[1] * y[1] + y[2] * y[2];
                    let k = -mu / (r2 * r2.sqrt());
                    for c in 0..3 { d[c] = y[3 + c]; d[3 + c] = k * y[c]; }
                }
                for &(p, q, ma, mb, rc) in &g.pairs {
                    let e = [y[q] - y[p], y[q + 1] - y[p + 1], y[q + 2] - y[p + 2]];
                    let d2 = dot(e, e);
                    if d2 >= rc * rc { continue; }
                    let r2 = d2 + SOFTENING * SOFTENING;
                    let k = (1.0 - changeover(d2.sqrt(), rc)) * G / (r2 * r2.sqrt());
                    for c in 0..3 { d[p + 3 + c] += k * mb * e[c]; d[q + 3 + c] -= k * ma * e[c]; }
                }
            })
        }).collect();
        for (g, y) in groups.iter().zip(&moved) {
            for (&i, w) in g.bodies.iter().zip(y.chunks_exact(6)) { self.x[i] = [w[0], w[1], w[2]]; self.v[i] = [w[3], w[4], w[5]]; }
        }
        alone
    }
    fn orbits(&mut self, h: f64, alone: &[bool]) {
        let mu = G * self.star;
        self.x.par_iter_mut().zip(&mut self.v).zip(alone).with_min_len(CHUNK).for_each(|((x, v), &go)| if go { kepler(x, v, mu, h) });
    }

    // ---- collisions, js/core/processes/collisions.js and collisions.js ----
    fn touching(&mut self) -> Vec<(u32, u32, ())> {
        let mut order = std::mem::take(&mut self.collide_order);
        let rad: Vec<f64> = self.m.par_iter().with_min_len(4 * CHUNK).map(|&m| radius(m)).collect();
        let (x, p) = (&self.x, &self.before);
        let side = |i: usize, c: usize| (x[i][c].min(p[i][c]) - rad[i], x[i][c].max(p[i][c]) + rad[i]);
        let hits = sweep(x.len(), |i| { let (a, b) = (side(i, 0), side(i, 1)); [a.0, a.1, b.0, b.1] }, &mut order, |i, j| {
            let a = sub(p[j], p[i]);
            let b = sub(sub(x[j], x[i]), a);
            let bb = dot(b, b);
            let t = if bb > 0.0 { (-dot(a, b) / bb).clamp(0.0, 1.0) } else { 0.0 };
            let d = [a[0] + t * b[0], a[1] + t * b[1], a[2] + t * b[2]];
            (dot(d, d) < (rad[i] + rad[j]).powi(2)).then_some(())
        });
        self.collide_order = order;
        hits
    }
    fn collide(&mut self, hits: &[(u32, u32, ())]) {
        let n = self.x.len();
        let mut listed = vec![false; n];
        let mut touched = vec![];
        for &(i, j, _) in hits { for k in [i as usize, j as usize] { if !listed[k] { listed[k] = true; touched.push(k); } } }
        let before = self.totals(Some(&touched));
        let mut dead = vec![false; n];
        for &(a, b, _) in hits {
            let (a, b) = (a as usize, b as usize);
            if dead[a] || dead[b] { continue; }
            match self.outcome(a, b) {
                Outcome::None => {}
                Outcome::Merge => {
                    let (i, j) = if self.m[a] >= self.m[b] { (a, b) } else { (b, a) };
                    let sum = self.m[i] + self.m[j];
                    let (wi, wj) = (self.m[i] / sum, self.m[j] / sum);
                    for k in 0..3 { self.x[i][k] = wi * self.x[i][k] + wj * self.x[j][k]; self.v[i][k] = wi * self.v[i][k] + wj * self.v[j][k]; }
                    self.m[i] = sum; dead[j] = true; self.mergers += 1;
                }
                Outcome::Bounce(push) => {
                    self.hit_runs += 1;
                    let sum = self.m[a] + self.m[b];
                    for k in 0..3 { self.v[a][k] += self.m[b] / sum * push[k]; self.v[b][k] -= self.m[a] / sum * push[k]; }
                }
            }
        }
        self.remove(&dead);
        let mut left: Vec<usize> = vec![];
        let mut w = 0;
        for i in 0..n { if !dead[i] { if listed[i] { left.push(w); } w += 1; } }
        self.book(before, self.totals(Some(&left)));
    }
    fn outcome(&self, i: usize, j: usize) -> Outcome {
        let (r, r0) = (sub(self.x[j], self.x[i]), sub(self.before[j], self.before[i]));
        let chord = sub(r, r0);
        if dot(r0, chord) >= 0.0 { return Outcome::None; }
        let v = sub(self.v[j], self.v[i]);
        let (d, l) = (len(r).max(1e-300), len(chord));
        let u = chord.map(|q| q / l);
        let (ri, rj, sum) = (radius(self.m[i]), radius(self.m[j]), self.m[i] + self.m[j]);
        let along = dot(r0, u);
        let b = (len([r0[0] - along * u[0], r0[1] - along * u[1], r0[2] - along * u[2]]) / (ri + rj)).min(1.0);
        let v_inf2 = (dot(v, v) - 2.0 * G * sum / d).max(0.0);
        let v_esc2 = 2.0 * G * sum * INFLATION / (ri + rj);
        if !(b > ri.max(rj) / (ri + rj) && (1.0 + v_inf2 / v_esc2).sqrt() > HIT_RUN_SPEED) { return Outcome::Merge; }
        let vn = -dot(v, r) / d;
        Outcome::Bounce(if vn > 0.0 { r.map(|q| -q / d * (1.0 + RESTITUTION) * vn) } else { [0.0; 3] })
    }
    fn fall_into_star(&mut self) {
        for i in (0..self.x.len()).rev() {
            if len(self.x[i]) >= ACCRETE_RADIUS { continue; }
            let before = self.totals(Some(&[i]));
            let f = self.m[i] / (self.star + self.m[i]);
            let q = self.x[i].map(|c| f * c);
            self.star += self.m[i]; self.accreted += 1;
            let mut dead = vec![false; self.x.len()];
            dead[i] = true;
            self.remove(&dead);
            for x in &mut self.x { *x = sub(*x, q); }
            self.book(before, self.totals(Some(&[])));
        }
    }
    fn remove(&mut self, dead: &[bool]) {
        fn cut<T>(list: &mut Vec<T>, dead: &[bool]) { let mut i = 0; list.retain(|_| { i += 1; !dead[i - 1] }); }
        for list in [&mut self.x, &mut self.v, &mut self.a, &mut self.before] { cut(list, dead); }
        cut(&mut self.m, dead); cut(&mut self.id, dead);
    }

    // ---- gas drag, js/core/processes/drag.js ----
    fn drag(&mut self, h: f64) {
        let left = (-self.t / GAS_TAU).exp();
        if left < 1e-8 { return; }
        let (p, star, m0) = (self.momentum(), self.star, self.m0);
        let s = p.map(|q| -q / star);
        let old = self.v.clone();
        self.v.par_iter_mut().zip(&self.x).zip(&self.m).with_min_len(CHUNK).for_each(|((v, x), &m)| {
            let flat = (x[0] * x[0] + x[1] * x[1]).sqrt().max(1e-300);
            let gas = (1.0 - ETA) * (G * star / flat).sqrt();
            let r = len(*x);
            let f = -(-h / (STOP_TIME * (m / m0).cbrt() * (r * r.sqrt()) / left)).exp_m1();
            v[0] += f * (-gas * x[1] / flat - (v[0] - s[0]));
            v[1] += f * (gas * x[0] / flat - (v[1] - s[1]));
            v[2] += f * -(v[2] - s[2]);
        });
        let (mut lost, mut total) = ([0.0; 3], star);
        for ((v, o), &m) in self.v.iter().zip(&old).zip(&self.m) { for k in 0..3 { lost[k] += m * (v[k] - o[k]); } total += m; }
        for v in &mut self.v { for k in 0..3 { v[k] -= lost[k] / total; } }
        let q = self.momentum();
        let mut d = [(dot(q, q) - dot(p, p)) / (2.0 * star), 0.0, 0.0, 0.0];
        for i in 0..self.x.len() {
            let (m, x, v, o) = (self.m[i], self.x[i], self.v[i], old[i]);
            let u = sub(v, o);
            d[0] += 0.5 * m * (u[0] * (v[0] + o[0]) + u[1] * (v[1] + o[1]) + u[2] * (v[2] + o[2]));
            for k in 0..3 { d[k + 1] += m * (x[(k + 1) % 3] * u[(k + 2) % 3] - x[(k + 2) % 3] * u[(k + 1) % 3]); }
        }
        self.book([0.0; 4], d);
    }
}
enum Outcome { None, Merge, Bounce(V3) }

/// Pulls between all bodies, worked out on the processor, 8 at a time so that the compiler can use wide instructions.
fn direct(x: &[V3], m: &[f64], a: &mut [V3]) {
    const W: usize = 8;
    let n = x.len();
    let line = |c: usize| -> Vec<f64> { x.iter().map(|p| p[c]).chain(std::iter::repeat_n(0.0, W)).collect() };
    let (px, py, pz) = (line(0), line(1), line(2));
    let gm: Vec<f64> = m.iter().map(|q| G * q).chain(std::iter::repeat_n(0.0, W)).collect(); // the padding pulls on nothing
    a.par_iter_mut().zip(x).with_min_len(16).for_each(|(a, p)| {
        let mut s = [[0.0f64; W]; 3];
        for b in (0..n).step_by(W) {
            let (qx, qy, qz, gm): (&[f64; W], &[f64; W], &[f64; W], &[f64; W]) =
                (px[b..b + W].try_into().unwrap(), py[b..b + W].try_into().unwrap(), pz[b..b + W].try_into().unwrap(), gm[b..b + W].try_into().unwrap());
            for l in 0..W {
                let (dx, dy, dz) = (qx[l] - p[0], qy[l] - p[1], qz[l] - p[2]);
                let r2 = dx * dx + dy * dy + dz * dz + SOFTENING * SOFTENING;
                let k = gm[l] / (r2 * r2.sqrt());
                s[0][l] += k * dx; s[1][l] += k * dy; s[2][l] += k * dz;
            }
        }
        *a = s.map(|c| c.iter().sum());
    });
}

/// Sorted sweep along x over the boxes [x from, x to, y from, y to] of n bodies. Returns the pairs i < j whose boxes overlap and
/// for which `keep` returns something, sorted. `order` keeps the sorted order from one step to the next.
fn sweep<T: Send>(n: usize, boxes: impl Fn(usize) -> [f64; 4] + Sync + Send, order: &mut Vec<u32>, keep: impl Fn(usize, usize) -> Option<T> + Sync) -> Vec<(u32, u32, T)> {
    let by_body: Vec<[f64; 4]> = (0..n).into_par_iter().with_min_len(CHUNK).map(boxes).collect();
    sort(order, n, |i| by_body[i as usize][0]);
    let b: Vec<([f64; 4], u32)> = order.iter().map(|&i| (by_body[i as usize], i)).collect();
    let mut found: Vec<(u32, u32, T)> = (0..n).into_par_iter().with_min_len(64).flat_map_iter(|a| {
        let ([_, end, y0, y1], p) = b[a];
        let (y0, y1, end) = (y0, y1, end);
        b[a + 1..].iter().take_while(move |(o, _)| o[0] <= end).filter(move |(o, _)| o[2] <= y1 && o[3] >= y0)
            .filter_map(|&(_, o)| { let (i, j) = (p.min(o), p.max(o)); keep(i as usize, j as usize).map(|t| (i, j, t)) }).collect::<Vec<_>>()
    }).collect();
    found.sort_unstable_by_key(|&(i, j, _)| (i, j));
    found
}
/// Bodies move little in a step, so the old order is almost right and an insertion sort fixes it.
fn sort(order: &mut Vec<u32>, n: usize, key: impl Fn(u32) -> f64 + Sync) {
    let less = |a: u32, b: u32| { let (p, q) = (key(a), key(b)); p < q || (p == q && a < b) };
    let full = |o: &mut Vec<u32>| o.par_sort_unstable_by(|&a, &b| key(a).total_cmp(&key(b)).then(a.cmp(&b)));
    if order.len() != n { *order = (0..n as u32).collect(); return full(order); }
    let mut budget = 8 * n as isize;
    for a in 1..n {
        let v = order[a];
        let mut b = a;
        while b > 0 && less(v, order[b - 1]) { order[b] = order[b - 1]; b -= 1; }
        order[b] = v;
        budget -= (a - b) as isize;
        if budget < 0 { return full(order); }
    }
}

/// Moves a body along its orbit around the star, js/core/kepler.js.
fn kepler(p: &mut V3, v: &mut V3, mu: f64, dt: f64) {
    fn stumpff(z: f64) -> (f64, f64) {
        if z > 1e-3 { let q = z.sqrt(); let (s, c) = q.sin_cos(); ((1.0 - c) / z, (q - s) / (q * z)) }
        else if z < -1e-3 { let q = (-z).sqrt(); ((1.0 - q.cosh()) / z, (q.sinh() - q) / (q * -z)) }
        else { (0.5 - z / 24.0 + z * z / 720.0, 1.0 / 6.0 - z / 120.0 + z * z / 5040.0) }
    }
    let (r0, sm) = (len(*p), mu.sqrt());
    let rv = dot(*p, *v) / sm;
    let alpha = 2.0 / r0 - dot(*v, *v) / mu;
    let mut x = sm * dt / r0;
    let mut ok = false;
    for _ in 0..60 {
        let z = alpha * x * x;
        let (c, s) = stumpff(z);
        let f = rv * x * x * c + (1.0 - alpha * r0) * x * x * x * s + r0 * x - sm * dt;
        let df = rv * x * (1.0 - z * s) + (1.0 - alpha * r0) * x * x * c + r0;
        let ddf = rv * (1.0 - z * c) + (1.0 - alpha * r0) * x * (1.0 - z * s);
        let root = (16.0 * df * df - 20.0 * f * ddf).abs().sqrt();
        let d = 5.0 * f / (df + if df < 0.0 { -root } else { root });
        x -= d;
        if d.abs() < 1e-13 * (1.0 + x.abs()) { ok = true; break; }
    }
    assert!(ok && x.is_finite(), "Kepler solver did not converge");
    let (c, s) = stumpff(alpha * x * x);
    let (f, g) = (1.0 - x * x * c / r0, dt - x * x * x * s / sm);
    let q = [f * p[0] + g * v[0], f * p[1] + g * v[1], f * p[2] + g * v[2]];
    let r = len(q);
    let (fd, gd) = (sm / (r * r0) * x * (alpha * x * x * s - 1.0), 1.0 - x * x * c / r);
    *v = [fd * p[0] + gd * v[0], fd * p[1] + gd * v[1], fd * p[2] + gd * v[2]];
    *p = q;
}

/// Runge-Kutta-Fehlberg 4(5) with its own step size, js/core/encounter.js.
fn integrate(mut y: Vec<f64>, h: f64, deriv: impl Fn(&[f64], &mut [f64])) -> Vec<f64> {
    const A: [[f64; 5]; 6] = [[0.0; 5], [1.0 / 4.0, 0.0, 0.0, 0.0, 0.0], [3.0 / 32.0, 9.0 / 32.0, 0.0, 0.0, 0.0],
        [1932.0 / 2197.0, -7200.0 / 2197.0, 7296.0 / 2197.0, 0.0, 0.0], [439.0 / 216.0, -8.0, 3680.0 / 513.0, -845.0 / 4104.0, 0.0],
        [-8.0 / 27.0, 2.0, -3544.0 / 2565.0, 1859.0 / 4104.0, -11.0 / 40.0]];
    const B5: [f64; 6] = [16.0 / 135.0, 0.0, 6656.0 / 12825.0, 28561.0 / 56430.0, -9.0 / 50.0, 2.0 / 55.0];
    const B4: [f64; 6] = [25.0 / 216.0, 0.0, 1408.0 / 2565.0, 2197.0 / 4104.0, -1.0 / 5.0, 0.0];
    const TOL: f64 = 1e-10;
    let n = y.len();
    let (mut k, mut tmp, mut next) = (vec![vec![0.0; n]; 6], vec![0.0; n], vec![0.0; n]);
    let (mut t, mut dt) = (0.0, h / 4.0);
    let mut it = 0;
    while t < h * (1.0 - 1e-12) {
        assert!(it <= 20000, "Close-encounter integrator did not converge");
        it += 1;
        dt = f64::min(dt, h - t);
        deriv(&y, &mut k[0]);
        for a in 1..6 {
            for q in 0..n { let mut v = 0.0; for c in 0..a { v += A[a][c] * k[c][q]; } tmp[q] = y[q] + dt * v; }
            deriv(&tmp, &mut k[a]);
        }
        let mut err: f64 = 0.0;
        for q in 0..n {
            let (mut d5, mut d4) = (0.0, 0.0);
            for a in 0..6 { d5 += B5[a] * k[a][q]; d4 += B4[a] * k[a][q]; }
            next[q] = y[q] + dt * d5;
            err = err.max((dt * (d5 - d4)).abs() / (1.0 + next[q].abs()));
        }
        if err <= TOL || dt < h * 1e-6 { t += dt; y.copy_from_slice(&next); }
        dt *= (0.9 * (TOL / if err == 0.0 { 1e-30 } else { err }).powf(0.2)).clamp(0.1, 4.0);
    }
    y
}
