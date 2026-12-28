//! Gravity between the bodies. Every body pulls on every other one, so 10,000 bodies make 100 million pulls per step.
//! The graphics card (card.rs) does that much faster; this file does the same on the processor.
//!
//! Not every pull is worked out in every step. How often depends on how much it does:
//! - between two bodies that pass close to each other: in small steps, many per step (close_passes.rs)
//! - of or on a heavy body: in every step
//! - between two light bodies farther apart, by far the most pairs: every 4th step, and then it counts 4 times (setting `lightPullsEvery`).
//!   In four steps of 0.01 years those hardly change. Energy is kept as well as before (the idea is from Saha & Tremaine 1994, AJ 108, 1962).
use crate::settings::*;
use crate::sim::Sim;
use crate::vectors::*;
use rayon::prelude::*;

/// Numbers that the processor can work on with a single instruction.
const LANES: usize = 8;

impl Sim {
    /// Works out `pull` for all bodies, and which of them are near each other.
    pub fn find_pulls(&mut self) {
        if self.trial.no_pulls {
            self.pull.iter_mut().for_each(|p| *p = [0.0; 3]);
            self.nearby.clear();
            return;
        }
        let ranks = Ranks::new(&self.mass, self.heavy_from(), self.pulls_from(), self.light_weight(), &self.trial.every_step);
        let softening = self.settings.softening;
        if let Some(card) = &mut self.card {
            card.start(&self.position, &self.mass, self.star_mass, softening, &ranks);
            self.find_nearby(); // while the card is busy
            self.card.as_mut().unwrap().finish(&ranks, &mut self.pull);
        } else {
            all_pulls(&self.position, &self.mass, softening, &ranks, &mut self.pull);
            self.find_nearby();
            self.take_out_close_pulls();
        }
    }

    /// Every body has gravity, however small. Only the pull between two small ones can be left out, with the setting `pullsFrom`:
    /// there are very many such pairs, and each does very little. Small and large always pull on each other, both ways.
    pub fn pull_on_each_other(&self, i: usize, j: usize) -> bool {
        self.mass[i].max(self.mass[j]) >= self.pulls_from()
    }

    /// A body at least this heavy pulls on all others in every step. At the start that is one in ten; later more, as they grow.
    /// In the late stage steps are longer, so there it is every body that still pulls on all others.
    fn heavy_from(&self) -> f64 {
        if self.late.is_some() { self.pulls_from() } else { self.heavy_mass.max(self.pulls_from()) }
    }

    /// How many times the pull between two light bodies counts in this step.
    fn light_weight(&self) -> f64 {
        let every = self.settings.light_pulls_every;
        if self.steps % every == 0 { every as f64 } else { 0.0 }
    }

    /// The strong pull between two bodies close together would be too rough as one push per step. close_passes.rs
    /// applies it in small steps instead, so its share is taken out here.
    fn take_out_close_pulls(&mut self) {
        let softening = self.settings.softening;
        let (heavy_from, light_weight) = (self.heavy_from(), self.light_weight());
        let close_pull = |&(i, j): &(usize, usize)| {
            let weight = if self.mass[i].max(self.mass[j]) >= heavy_from || self.trial.every_step.get(i) == Some(&true) || self.trial.every_step.get(j) == Some(&true) { 1.0 } else { light_weight };
            let apart = subtract(self.position[j], self.position[i]);
            let (distance, near) = (length(apart), self.close_distance(i, j));
            if weight == 0.0 || distance >= near || !self.pull_on_each_other(i, j) {
                return None;
            }
            let strength = weight * close_share(distance, near) * G / (distance * distance + softening * softening).powf(1.5);
            Some((i, j, along([0.0; 3], strength, apart)))
        };
        let close: Vec<(usize, usize, Vector)> = self.nearby.iter().filter_map(close_pull).collect();
        for (i, j, pull) in close {
            self.pull[i] = along(self.pull[i], -self.mass[j], pull);
            self.pull[j] = along(self.pull[j], self.mass[i], pull);
        }
    }
}

/// The part of a pull that counts as close: 0 at the distance `near`, 1 at a tenth of it, and smooth in between.
/// The formula is the one in Chambers 1999 (MNRAS 304, 793).
pub fn close_share(distance: f64, near: f64) -> f64 {
    let y = (distance - 0.1 * near) / (0.9 * near);
    if y <= 0.0 {
        1.0
    } else if y >= 1.0 {
        0.0
    } else {
        1.0 - y * y / (2.0 * y * y - 2.0 * y + 1.0)
    }
}

/// All bodies in three kinds. First the heavy ones, which feel all others in every step. Then the light ones, and last those that are too
/// light to pull on each other (`pullsFrom`).
pub struct Ranks {
    pub order: Vec<usize>,
    pub heavy: usize,      // how many the first kind are
    pub pulling: usize,    // and the first two kinds together
    pub light_weight: f64, // how many times the pull between two that are not heavy counts now, or 0
}

impl Ranks {
    fn new(mass: &[f64], heavy_from: f64, pulls_from: f64, light_weight: f64, every_step: &[bool]) -> Ranks {
        let (mut order, rest): (Vec<usize>, Vec<usize>) = (0..mass.len()).partition(|&i| mass[i] >= heavy_from || every_step.get(i) == Some(&true));
        let heavy = order.len();
        let (light, lightest): (Vec<usize>, Vec<usize>) = rest.into_iter().partition(|&i| mass[i] >= pulls_from);
        order.extend(light);
        let pulling = order.len();
        order.extend(lightest);
        Ranks { order, heavy, pulling, light_weight }
    }
}

/// Newton's law: the pull is G * mass / distance^2, towards the other body.
fn all_pulls(position: &[Vector], mass: &[f64], softening: f64, ranks: &Ranks, pull: &mut [Vector]) {
    // Lists of x, y, z and mass of their own let the processor load 8 at once. Places without mass fill up the last 8 of each kind.
    let (heavy, rest) = ranks.order.split_at(ranks.heavy);
    let (light, lightest) = rest.split_at(ranks.pulling - ranks.heavy);
    let mut lists: [Vec<f64>; 4] = Default::default();
    let mut ends = [0; 3]; // of each kind in the lists
    for (kind, end) in [heavy, light, lightest].iter().zip(&mut ends) {
        for (k, list) in lists.iter_mut().enumerate() {
            list.extend(kind.iter().map(|&i| if k < 3 { position[i][k] } else { mass[i] }));
            list.resize(list.len().next_multiple_of(LANES), 0.0);
        }
        *end = lists[0].len();
    }
    let [x, y, z, masses] = lists;

    // par_iter shares the bodies out over all processor threads.
    let sums = ranks.order.par_iter().enumerate().with_min_len(16).map(|(rank, &i)| {
        let me = position[i];
        // Up to where in the lists it feels the others, and how many times those that are not heavy count.
        let (feels, weight) = match rank {
            _ if rank < ranks.heavy => (ends[2], 1.0),
            _ if ranks.light_weight == 0.0 => (ends[0], 1.0),
            _ if rank < ranks.pulling => (ends[2], ranks.light_weight),
            _ => (ends[1], ranks.light_weight),
        };
        let mut sum = [[0.0; LANES]; 3];
        for start in (0..feels).step_by(LANES) {
            let others = start..start + LANES;
            let strength_of_mass = if start < ends[0] { G } else { G * weight };
            let (x, y, z, mass) = (&x[others.clone()], &y[others.clone()], &z[others.clone()], &masses[others]);
            for k in 0..LANES {
                let (dx, dy, dz) = (x[k] - me[0], y[k] - me[1], z[k] - me[2]);
                let squared = dx * dx + dy * dy + dz * dz + softening * softening;
                // Dividing by distance^3 instead of distance^2, because (dx, dy, dz) is itself as long as the distance.
                let strength = strength_of_mass * mass[k] / (squared * squared.sqrt());
                sum[0][k] += strength * dx;
                sum[1][k] += strength * dy;
                sum[2][k] += strength * dz;
            }
        }
        sum.map(|lanes| lanes.iter().sum())
    });
    let sums: Vec<Vector> = sums.collect();
    for (&i, sum) in ranks.order.iter().zip(sums) {
        pull[i] = sum;
    }
}
