//! Gravity between the bodies. Every body pulls on every other one, so 10,000 bodies make 100 million pulls per step.
//! The graphics card (card.rs) does that much faster; this file does the same on the processor.
use crate::pairs::find_pairs;
use crate::particles::close_factor;
use crate::settings::*;
use crate::sim::Sim;
use crate::vectors::*;
use rayon::prelude::*;

/// Numbers that the processor can work on with a single instruction.
const LANES: usize = 8;

impl Sim {
    /// Works out `pull` for all bodies and light particles.
    pub fn find_pulls(&mut self) {
        if let Some(card) = &mut self.card {
            card.find_pulls(&self.position, &self.mass, self.star_mass, self.settings.softening, &mut self.pull, &mut self.particles);
        } else {
            all_pulls(&self.position, &self.mass, self.settings.softening, &mut self.pull);
            self.take_out_close_pulls();
            self.pull_particles();
        }
    }

    /// Every body pulls on every light particle. The close share is left out right away.
    fn pull_particles(&mut self) {
        let from_star: Vec<f64> = self.position.iter().map(|p| length(*p)).collect();
        let factor: Vec<f64> = self.mass.iter().map(|m| close_factor(*m, self.star_mass)).collect();
        let softening = self.settings.softening;
        let p = &mut self.particles;
        p.pull.par_iter_mut().zip(&p.position).for_each(|(pull, me)| {
            let my_distance = length(*me);
            *pull = [0.0; 3];
            for j in 0..self.position.len() {
                let apart = subtract(self.position[j], *me);
                let squared = dot(apart, apart);
                let softened = squared + softening * softening;
                let mut strength = G * self.mass[j] / (softened * softened.sqrt());
                let near = factor[j] * (my_distance + from_star[j]);
                if squared < near * near {
                    strength *= 1.0 - close_share(squared.sqrt(), near);
                }
                *pull = along(*pull, strength, apart);
            }
        });
    }

    /// The strong pull between two bodies close together would be too rough as one push per step. close_passes.rs
    /// applies it in small steps instead, so its share is taken out here.
    fn take_out_close_pulls(&mut self) {
        let mut order = std::mem::take(&mut self.orders.split);
        let boxes = self.reach_boxes(1.0, 0.0);
        let softening = self.settings.softening;
        let close = find_pairs(&boxes, &mut order, |i, j| {
            let apart = subtract(self.position[j], self.position[i]);
            let (distance, near) = (length(apart), self.close_distance(i, j));
            if distance >= near {
                return None;
            }
            let strength = close_share(distance, near) * G / (distance * distance + softening * softening).powf(1.5);
            Some(along([0.0; 3], strength, apart))
        });
        self.orders.split = order;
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

/// Newton's law for all pairs: the pull is G * mass / distance^2, towards the other body.
fn all_pulls(position: &[Vector], mass: &[f64], softening: f64, pull: &mut [Vector]) {
    // Lists of x, y and z of their own let the processor load 8 at once. Bodies without mass fill up the last 8.
    let padding = || std::iter::repeat_n(0.0, LANES);
    let axis = |k: usize| -> Vec<f64> { position.iter().map(|p| p[k]).chain(padding()).collect() };
    let (x, y, z) = (axis(0), axis(1), axis(2));
    let mass: Vec<f64> = mass.iter().copied().chain(padding()).collect();

    // par_iter_mut shares the bodies out over all processor threads.
    pull.par_iter_mut().zip(position).with_min_len(16).for_each(|(pull, me)| {
        let mut sum = [[0.0; LANES]; 3];
        for start in (0..position.len()).step_by(LANES) {
            let others = start..start + LANES;
            let (x, y, z, mass) = (&x[others.clone()], &y[others.clone()], &z[others.clone()], &mass[others]);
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
        *pull = sum.map(|lanes| lanes.iter().sum());
    });
}
