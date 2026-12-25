//! Gravity between the bodies. Every body pulls on every other one, so 10,000 bodies make 100 million pulls per step.
//! The graphics card (card.rs) does that much faster; this file does the same on the processor.
use crate::settings::*;
use crate::sim::Sim;
use crate::vectors::*;
use rayon::prelude::*;

/// Numbers that the processor can work on with a single instruction.
const LANES: usize = 8;

impl Sim {
    /// Works out `pull` for all bodies, and which of them are near each other.
    pub fn find_pulls(&mut self) {
        let ranks = Ranks::new(&self.mass, self.settings.pulls_from);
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
        self.mass[i].max(self.mass[j]) >= self.settings.pulls_from
    }

    /// The strong pull between two bodies close together would be too rough as one push per step. close_passes.rs
    /// applies it in small steps instead, so its share is taken out here.
    fn take_out_close_pulls(&mut self) {
        let softening = self.settings.softening;
        let close_pull = |&(i, j): &(usize, usize)| {
            let apart = subtract(self.position[j], self.position[i]);
            let (distance, near) = (length(apart), self.close_distance(i, j));
            if distance >= near || !self.pull_on_each_other(i, j) {
                return None;
            }
            let strength = close_share(distance, near) * G / (distance * distance + softening * softening).powf(1.5);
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

/// All bodies, with those that pull on every other one first and the light ones after them.
pub struct Ranks {
    pub order: Vec<usize>,
    pub heavy: usize, // how many the first kind are
}

impl Ranks {
    fn new(mass: &[f64], pulls_from: f64) -> Ranks {
        let (mut order, light): (Vec<usize>, Vec<usize>) = (0..mass.len()).partition(|&i| mass[i] >= pulls_from);
        let heavy = order.len();
        order.extend(light);
        Ranks { order, heavy }
    }
}

/// Newton's law: the pull is G * mass / distance^2, towards the other body. Heavy bodies feel all others, light ones only the heavy ones.
fn all_pulls(position: &[Vector], mass: &[f64], softening: f64, ranks: &Ranks, pull: &mut [Vector]) {
    // Lists of x, y, z and mass of their own let the processor load 8 at once. Places without mass fill up the last 8 of both kinds.
    let (heavy, light) = ranks.order.split_at(ranks.heavy);
    let mut lists: [Vec<f64>; 4] = Default::default();
    for kind in [heavy, light] {
        for (k, list) in lists.iter_mut().enumerate() {
            list.extend(kind.iter().map(|&i| if k < 3 { position[i][k] } else { mass[i] }));
            list.resize(list.len().next_multiple_of(LANES), 0.0);
        }
    }
    let [x, y, z, masses] = lists;

    // par_iter shares the bodies out over all processor threads.
    let sums = ranks.order.par_iter().enumerate().with_min_len(16).map(|(rank, &i)| {
        let me = position[i];
        let feels = if rank < heavy.len() { x.len() } else { heavy.len().next_multiple_of(LANES) };
        let mut sum = [[0.0; LANES]; 3];
        for start in (0..feels).step_by(LANES) {
            let others = start..start + LANES;
            let (x, y, z, mass) = (&x[others.clone()], &y[others.clone()], &z[others.clone()], &masses[others]);
            for k in 0..LANES {
                let (dx, dy, dz) = (x[k] - me[0], y[k] - me[1], z[k] - me[2]);
                let squared = dx * dx + dy * dy + dz * dz + softening * softening;
                // Dividing by distance^3 instead of distance^2, because (dx, dy, dz) is itself as long as the distance.
                let strength = G * mass[k] / (squared * squared.sqrt());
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
