//! The gas around a young star. It goes round slightly slower than the bodies, so they have a constant headwind.
//! PHYSICS.md says what is assumed.
use crate::sim::{BATCH, Sim};
use crate::vectors::*;
use rayon::prelude::*;

impl Sim {
    pub fn drag(&mut self, years: f64) {
        let gas_left = (-self.time / self.settings.gas_tau).exp();
        if !self.settings.drag || gas_left < 1e-8 {
            return;
        }
        let momentum = self.momentum();
        let before = self.velocity.clone();
        let star_velocity = self.star_velocity();
        let slowed = |position: &Vector, velocity: &Vector, mass: f64| {
            // Heavy bodies are slowed down less, and there is less gas far from the star.
            let s = &self.settings;
            let stopping_time = s.stop_time0 * (mass / self.average_mass).cbrt() * length(*position).powf(s.gas_power) / gas_left;
            // Share of the difference that disappears in this step: 1 - exp(-years / stopping_time), without rounding.
            let share = -(-years / stopping_time).exp_m1();
            along(*velocity, share, subtract(self.gas_velocity(*position, star_velocity), *velocity))
        };
        let bodies = (0..self.count()).into_par_iter().with_min_len(BATCH);
        let velocity: Vec<Vector> = bodies.map(|i| slowed(&self.position[i], &self.velocity[i], self.mass[i])).collect();
        let p = &self.particles;
        let particles = (0..p.count()).into_par_iter().with_min_len(BATCH);
        let with_mass = |i: usize| if p.mass[i] > 0.0 { slowed(&p.position[i], &p.velocity[i], p.mass[i]) } else { p.velocity[i] };
        let particle_velocity: Vec<Vector> = particles.map(with_mass).collect();
        self.velocity = velocity;
        self.particles.velocity = particle_velocity;

        // The gas has taken some momentum.
        let mut taken = [0.0; 3];
        for i in 0..self.count() {
            taken = along(taken, self.mass[i], subtract(self.velocity[i], before[i]));
        }
        self.recentre(taken);

        // Book the change. Adding up the small differences is more exact than subtracting two large totals.
        let momentum_now = self.momentum();
        let mut change = [(dot(momentum_now, momentum_now) - dot(momentum, momentum)) / (2.0 * self.star_mass), 0.0, 0.0, 0.0];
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
