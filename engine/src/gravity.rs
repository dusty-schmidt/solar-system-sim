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
/// From this many bodies near the star on, the graphics card works out their pulls on each other in every short step (inner.rs). With fewer, the trip to
/// the card and back takes longer than the work. Measured on the reference machine (results/BENCH.md).
const CARD_FROM: usize = 600;

impl Sim {
    /// Works out `pull` for all bodies, and which of them are near each other.
    pub fn find_pulls(&mut self) {
        let ranks = Ranks::new(&self.mass, &self.inner, self.heavy_from(), self.pulls_from(), self.light_weight());
        let outer: Vec<usize> = (0..self.count()).filter(|&i| !self.inner[i] || length(self.position[i]) >= self.inner_edge()).collect();
        let years = self.step_length();
        let softening = self.settings.softening;
        if let Some(card) = &mut self.card {
            card.start(&self.position, &self.mass, self.star_mass, softening, &ranks);
            self.nearby = self.find_nearby(&outer, years); // while the card is busy
            let pulls = self.card.as_mut().unwrap().finish(ranks.order.len());
            for (&i, pull) in ranks.order.iter().zip(pulls) {
                self.pull[i] = pull;
            }
        } else {
            all_pulls(&self.position, &self.mass, softening, &ranks, &mut self.pull);
            self.nearby = self.find_nearby(&outer, years);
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
            let every_step = self.mass[i].max(self.mass[j]) >= heavy_from || self.inner[i] || self.inner[j];
            let weight = if every_step { 1.0 } else { light_weight };
            if weight == 0.0 || (self.inner[i] && self.inner[j]) {
                return None;
            }
            Some((i, j, along([0.0; 3], weight, self.close_pull(i, j, softening)?)))
        };
        let close: Vec<(usize, usize, Vector)> = self.nearby.iter().filter_map(close_pull).collect();
        for (i, j, pull) in close {
            self.pull[i] = along(self.pull[i], -self.mass[j], pull);
            self.pull[j] = along(self.pull[j], self.mass[i], pull);
        }
    }
}

impl Sim {
    /// The close part of the pull of `j` on `i`, per mass of `j`. `None` if they are not close.
    fn close_pull(&self, i: usize, j: usize, softening: f64) -> Option<Vector> {
        let apart = subtract(self.position[j], self.position[i]);
        let (distance, near) = (length(apart), self.close_distance(i, j));
        if distance >= near || !self.pull_on_each_other(i, j) {
            return None;
        }
        Some(along([0.0; 3], close_share(distance, near) * G / (distance * distance + softening * softening).powf(1.5), apart))
    }

    /// The part of the pull between two bodies that is not close, for each unit of mass of the other one and of distance.
    pub fn far_pull(&self, i: usize, j: usize) -> f64 {
        let (distance, softening) = (length(subtract(self.position[j], self.position[i])), self.settings.softening);
        (1.0 - close_share(distance, self.close_distance(i, j))) * G / (distance * distance + softening * softening).powf(1.5)
    }

    /// For the short steps near the star: which of these bodies may meet in the next `years`, and how they pull on each other.
    pub fn look_around(&mut self, bodies: &[usize], inside: &[bool], years: f64, light_weight: f64) -> (Vec<(usize, usize)>, Vec<Vector>) {
        let count = bodies.len();
        if self.card.is_none() || count < CARD_FROM || self.pulls_from() > 0.0 {
            let nearby = self.find_nearby_star(bodies, years);
            let pulls = self.pulls_among(bodies, inside, &nearby, light_weight);
            return (nearby, pulls);
        }
        // For so few bodies the card has time for every pull in every short step. So here all of them count as heavy.
        let mut places: Vec<usize> = (0..count).collect();
        places.sort_by_key(|&k| !inside[k]);
        let inner = inside.iter().filter(|&&x| x).count();
        let ranks = Ranks { order: places.iter().map(|&k| bodies[k]).collect(), inner, heavy: count, pulling: count, light_weight: 1.0 };
        let card = self.card.as_mut().unwrap();
        card.start(&self.position, &self.mass, self.star_mass, self.settings.softening, &ranks);
        let nearby = self.find_nearby_star(bodies, years); // while the card is busy
        let mut pulls = vec![[0.0; 3]; count];
        for (k, pull) in places.into_iter().zip(self.card.as_mut().unwrap().finish(count)) {
            pulls[k] = pull;
        }
        (nearby, pulls)
    }

    /// The pulls of these bodies on each other alone, on the processor. Those between two light ones count `light_weight` times, as in `find_pulls`.
    /// `nearby` lists the pairs of them that may be close. The answer is in the order of `bodies`, whose numbers must go up.
    fn pulls_among(&self, bodies: &[usize], inside: &[bool], nearby: &[(usize, usize)], light_weight: f64) -> Vec<Vector> {
        let position: Vec<Vector> = bodies.iter().map(|&i| self.position[i]).collect();
        let mass: Vec<f64> = bodies.iter().map(|&i| self.mass[i]).collect();
        let mut pull = vec![[0.0; 3]; bodies.len()];
        let softening = self.settings.softening;
        let heavy_from = self.heavy_from();
        let ranks = Ranks::new(&mass, inside, heavy_from, self.pulls_from(), light_weight);
        all_pulls(&position, &mass, softening, &ranks, &mut pull);
        let place = |i: usize| bodies.binary_search(&i).unwrap();
        for &(i, j) in nearby {
            let (a, b) = (place(i), place(j));
            let every_step = self.mass[i].max(self.mass[j]) >= heavy_from || inside[a] || inside[b];
            let weight = if every_step { 1.0 } else { light_weight };
            if weight == 0.0 || (inside[a] && inside[b]) {
                continue;
            }
            if let Some(close) = self.close_pull(i, j, softening) {
                let close = along([0.0; 3], weight, close);
                pull[a] = along(pull[a], -mass[b], close);
                pull[b] = along(pull[b], mass[a], close);
            }
        }
        pull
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

/// All bodies in three kinds. First the heavy ones, which feel all others in every step. Those near the star that take short steps (inner.rs) are counted as
/// heavy and come first of all. They do not feel each other here, because that happens in their short steps. Then the light ones, and last those that are too
/// light to pull on each other (`pullsFrom`).
pub struct Ranks {
    pub order: Vec<usize>,
    pub inner: usize,      // how many take short steps
    pub heavy: usize,      // how many the first kind are
    pub pulling: usize,    // and the first two kinds together
    pub light_weight: f64, // how many times the pull between two that are not heavy counts now, or 0
}

impl Ranks {
    fn new(mass: &[f64], inner: &[bool], heavy_from: f64, pulls_from: f64, light_weight: f64) -> Ranks {
        let (mut order, rest): (Vec<usize>, Vec<usize>) = (0..mass.len()).partition(|&i| inner[i]);
        let inner = order.len();
        let (heavy, rest): (Vec<usize>, Vec<usize>) = rest.into_iter().partition(|&i| mass[i] >= heavy_from);
        order.extend(heavy);
        let heavy = order.len();
        let (light, lightest): (Vec<usize>, Vec<usize>) = rest.into_iter().partition(|&i| mass[i] >= pulls_from);
        order.extend(light);
        let pulling = order.len();
        order.extend(lightest);
        Ranks { order, inner, heavy, pulling, light_weight }
    }
}

/// Newton's law: the pull is G * mass / distance^2, towards the other body.
fn all_pulls(position: &[Vector], mass: &[f64], softening: f64, ranks: &Ranks, pull: &mut [Vector]) {
    // Lists of x, y, z and mass of their own let the processor load 8 at once. Places without mass fill up the last 8 of each kind.
    let (inner, rest) = ranks.order.split_at(ranks.inner);
    let (heavy, rest) = rest.split_at(ranks.heavy - ranks.inner);
    let (light, lightest) = rest.split_at(ranks.pulling - ranks.heavy);
    let mut lists: [Vec<f64>; 4] = Default::default();
    let mut ends = [0; 4]; // of each kind in the lists
    for (kind, end) in [inner, heavy, light, lightest].iter().zip(&mut ends) {
        for (k, list) in lists.iter_mut().enumerate() {
            list.extend(kind.iter().map(|&i| if k < 3 { position[i][k] } else { mass[i] }));
            list.resize(list.len().next_multiple_of(LANES), 0.0);
        }
        *end = lists[0].len();
    }
    let [x, y, z, masses] = lists;

    // par_iter shares the bodies out over all processor threads.
    let sums = ranks.order.par_iter().enumerate().with_min_len(64).map(|(rank, &i)| {
        let me = position[i];
        // Up to where in the lists it feels the others, and how many times those that are not heavy count.
        let (feels, weight) = match rank {
            _ if rank < ranks.heavy => (ends[3], 1.0),
            _ if ranks.light_weight == 0.0 => (ends[1], 1.0),
            _ if rank < ranks.pulling => (ends[3], ranks.light_weight),
            _ => (ends[2], ranks.light_weight),
        };
        let mut sum = [[0.0; LANES]; 3];
        let from = if rank < ranks.inner { ends[0] } else { 0 };
        for start in (from..feels).step_by(LANES) {
            let others = start..start + LANES;
            let strength_of_mass = if start < ends[1] { G } else { G * weight };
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
