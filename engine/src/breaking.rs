//! Hits so hard that bodies break. The rules come from computer simulations of single collisions (Leinhardt & Stewart 2012, ApJ 745, 79,
//! arXiv:1106.6084), in the short form of Childs & Steffen (2022, arXiv:2201.05714). PHYSICS.md says what is assumed.
//!
//! What counts is the energy of the hit for each kilogram of the two bodies. Gravity pulls the rubble together again, so it takes more to break a heavy
//! body than a light one. At the `threshold` half of the mass flies off for good.
use crate::air::Air;
use crate::collisions::rock_radius;
use crate::history::Break;
use crate::settings::*;
use crate::sim::Sim;
use crate::vectors::*;
use std::f64::consts::PI;

/// Strength of planets in the simulations (c* in the papers).
const STRENGTH: f64 = 1.8;
/// Density that the papers use for this rule, in Suns per cubic AU (1000 kg per cubic metre).
const DENSITY: f64 = 1000.0 * 1.495978707e11 * 1.495978707e11 * 1.495978707e11 / 1.98892e30;
/// The pieces leave this many times faster than they need to.
const LEAVING: f64 = 1.1;

/// Two bodies that hit each other. The radii only matter compared with each other, so it makes no difference that all are too wide.
pub struct Hit {
    pub masses: [f64; 2], // the larger body first
    pub radii: [f64; 2],
    pub off_centre: f64,     // 0 is head-on, 1 only just touches
    pub speed_squared: f64,  // when they touch
    pub escape_squared: f64, // the same for two bodies that fell together from rest
}

impl Hit {
    /// How much of the smaller body is in the way of the larger one, measured along the line between their centres.
    fn overlap(&self) -> f64 {
        ((self.radii[0] + self.radii[1]) * (1.0 - self.off_centre)).min(2.0 * self.radii[1])
    }

    /// The mass of the largest piece, if the two stay together.
    pub fn largest_left(&self) -> f64 {
        let [large, small] = self.masses;
        // Only the part of the small body that meets the large one does damage. The rest flies on.
        let (l, r) = (self.overlap(), self.radii[1]);
        let part = (3.0 * r * l * l - l * l * l) / (4.0 * r * r * r);
        let whole = reduced(large, small) / reduced(large, part * small);
        self.left_after(large, small, whole.powf(1.5))
    }

    /// The mass that the smaller body keeps, if the two fly apart after a grazing hit. Here it is the smaller one that gets hit, by
    /// the part of the larger one that is in its way: a tunnel as wide as their overlap, straight through the larger one.
    pub fn small_one_left(&self) -> f64 {
        let ([large, small], [big_r, r], l) = (self.masses, self.radii, self.overlap());
        let width = r * r * ((r - l) / r).acos() - (r - l) * (2.0 * r * l - l * l).max(0.0).sqrt();
        let long = 2.0 * (big_r * big_r - (big_r - l / 2.0).powi(2)).sqrt();
        let tunnel = large * (width * long / (4.0 / 3.0 * PI * big_r.powi(3))).min(1.0);
        self.left_after(small, tunnel, 1.0).min(small)
    }

    /// Grazing hits slower than this many escape speeds end in a merger after all (Genda et al. 2012, ApJ 744, 137, arXiv:1003.4384).
    pub fn apart_from(&self) -> f64 {
        let [large, small] = self.masses;
        let unequal = ((large - small) / (large + small)).powi(2);
        let steep = (1.0 - self.off_centre).powf(2.5);
        2.43 * unequal * steep - 0.0408 * unequal + 1.86 * steep + 1.08
    }

    /// Mass of the largest piece after `a` and `b` hit each other. `harder` is how many times more energy it takes than for a full hit.
    fn left_after(&self, a: f64, b: f64, harder: f64) -> f64 {
        let mass = a + b;
        let energy = reduced(a, b) * self.speed_squared / (2.0 * mass);
        let radius = (3.0 * mass / (4.0 * PI * DENSITY)).cbrt();
        let threshold = 0.8 * STRENGTH * PI * DENSITY * G * radius * radius * mass * mass / (4.0 * a * b) * harder;
        let hardness = energy / threshold;
        let share = if hardness < 1.8 { 1.0 - hardness / 2.0 } else { 0.1 * (hardness / 1.8).powf(-1.5) };
        // The pieces cannot carry off more energy than the two bodies came with. So after a slow hit everything falls back.
        let most = reduced(a, b) * (self.speed_squared - self.escape_squared) / ((LEAVING * LEAVING - 1.0) * self.escape_squared);
        mass - (mass * (1.0 - share)).min(most)
    }
}

fn reduced(a: f64, b: f64) -> f64 {
    a * b / (a + b)
}

impl Sim {
    /// Body `i` keeps the mass `left`. The rest leaves as pieces of equal mass, evenly spread on a circle around it. The circle
    /// lies in the plane of the hit, which `ways` gives as two directions at right angles. Evenly spread, the pieces take no momentum with them.
    pub fn break_up(&mut self, i: usize, left: f64, ways: [Vector; 2]) {
        let before = self.mass[i];
        let count = ((before - left) / self.lightest).floor().min(self.settings.pieces);
        if count < 1.0 {
            return; // nothing is followed that is lighter than the lightest starting body
        }
        let left = left.max(before / (count + 1.0)); // the largest piece is never the smallest
        let (piece, matter, first) = ((before - left) / count, self.matter[i], self.next_id());
        if self.has_grown(i) {
            self.event(format!("#{} was hit so hard that {count} pieces broke off", self.id[i]));
        }
        self.mass[i] = left;
        let lost = matter.outside(before, before - left);
        self.matter[i] = matter.without(&lost);
        self.keep_turning(i, before, &matter);
        self.moon_follows_mass(i, before);
        let air = self.air[i];
        self.air[i] = air.part(left / before);
        self.climate[i] = None;

        // Far enough out not to touch each other or the body, and with the speed they have there on their way out.
        let distance = 1.1 * (self.radius(left) + self.radius(piece)).max(count * self.radius(piece) / PI);
        let from_afar = (LEAVING * LEAVING - 1.0) * 2.0 * G * before / rock_radius(before);
        let speed = (from_afar + 2.0 * G * left / distance).sqrt();
        for k in 0..count as u32 {
            let angle = 2.0 * PI * (k as f64 + 0.5) / count;
            let way = along(ways[0].map(|x| angle.cos() * x), angle.sin(), ways[1]);
            let (position, velocity) = (along(self.position[i], distance, way), along(self.velocity[i], speed, way));
            self.add_body(position, velocity, piece, lost.part(1.0 / count), first + k);
            *self.heat.last_mut().unwrap() = self.heat[i];
            *self.inner.last_mut().unwrap() = self.inner[i];
            *self.air.last_mut().unwrap() = Air { inside: (1.0 - left / before) / count * air.inside, out: 0.0 }; // the air around it is lost
        }
        let merges = self.history.merges.len();
        self.history.breaks.push(Break { year: self.time, body: self.id[i], before, left, first, count: count as u32, merges });
    }

    fn next_id(&self) -> u32 {
        let h = &self.history;
        let known =
            self.id.iter().copied().chain(h.born.last_key_value().map(|(id, _)| *id)).chain(h.breaks.last().map(|b| b.first + b.count - 1));
        known.max().unwrap_or(0) + 1
    }
}
