//! The gas around a young star. It goes round slightly slower than the bodies, so they have a constant headwind.
//! js/core/processes/drag.js is the original; PHYSICS.md says what is assumed.
use crate::settings::*;
use crate::sim::{BATCH, Sim};
use crate::vectors::*;
use rayon::prelude::*;

impl Sim {
    pub fn drag(&mut self, years: f64) {
        let gas_left = (-self.time / GAS_LIFETIME).exp();
        if gas_left < 1e-8 {
            return;
        }
        let momentum = self.momentum();
        let before = self.velocity.clone();
        let (star_mass, starting_mass) = (self.star_mass, self.starting_mass);
        let star_velocity = momentum.map(|p| -p / star_mass);

        let bodies = self.velocity.par_iter_mut().zip(&self.position).zip(&self.mass);
        bodies.with_min_len(BATCH).for_each(|((velocity, position), mass)| {
            let [x, y, _] = *position;
            let from_axis = (x * x + y * y).sqrt();
            let gas_speed = (1.0 - GAS_LAG) * (G * star_mass / from_axis).sqrt();
            let gas_velocity = along(star_velocity, gas_speed / from_axis, [-y, x, 0.0]); // round the star, anticlockwise
            // Heavy bodies are slowed down less, and there is less gas far from the star.
            let stopping_time = GAS_STOPPING_TIME * (mass / starting_mass).cbrt() * length(*position).powf(1.5) / gas_left;
            // Share of the difference that disappears in this step: 1 - exp(-years / stopping_time), without rounding.
            let share = -(-years / stopping_time).exp_m1();
            *velocity = along(*velocity, share, subtract(gas_velocity, *velocity));
        });

        // The gas has taken some momentum. Measure all velocities from the new centre of mass.
        let (mut taken, mut total) = ([0.0; 3], star_mass);
        for i in 0..self.count() {
            taken = along(taken, self.mass[i], subtract(self.velocity[i], before[i]));
            total += self.mass[i];
        }
        for velocity in &mut self.velocity {
            *velocity = along(*velocity, -1.0 / total, taken);
        }

        // Book the change. Adding up the small differences is more exact than subtracting two large totals.
        let momentum_now = self.momentum();
        let mut change = [(dot(momentum_now, momentum_now) - dot(momentum, momentum)) / (2.0 * star_mass), 0.0, 0.0, 0.0];
        for i in 0..self.count() {
            let difference = subtract(self.velocity[i], before[i]);
            change[0] += 0.5 * self.mass[i] * dot(difference, along(self.velocity[i], 1.0, before[i]));
            let spin = cross(self.position[i], difference);
            for k in 0..3 {
                change[1 + k] += self.mass[i] * spin[k];
            }
        }
        self.books.explain([0.0; 4], change);
    }
}
