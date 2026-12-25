//! The gas around a young star. It goes round slightly slower than the bodies, so they have a constant headwind.
//! A planet that pulls in gas has a small disk of its own, in which the gas goes round the planet (moons.rs).
//! Heavy bodies also feel the waves they make in the gas (gas_pull.rs). PHYSICS.md says what is assumed.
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
        let moon_disks = self.moon_disks();
        let slowed = |i: usize| {
            // Heavy bodies are slowed down less, and there is less gas far from the star.
            let s = &self.settings;
            let moon_disk = moon_disks.iter().find(|disk| disk.holds(self, i));
            let (thinner, gas_velocity) = match moon_disk {
                Some(disk) => (disk.thinner(self, i), disk.gas_velocity(self, i)),
                None => (length(self.position[i]).powf(s.gas_power), self.gas_velocity(self.position[i], star_velocity)),
            };
            let stopping_time = s.stop_time0 / s.drag_strength * (self.mass[i] / self.average_mass).cbrt() * thinner / gas_left;
            // Share of the difference that disappears in this step: 1 - exp(-years / stopping_time), without rounding.
            let share = -(-years / stopping_time).exp_m1();
            let velocity = along(self.velocity[i], share, subtract(gas_velocity, self.velocity[i]));
            if moon_disk.is_some() { velocity } else { self.after_waves(i, velocity, star_velocity, years) }
        };
        let velocity: Vec<Vector> = (0..self.count()).into_par_iter().with_min_len(BATCH).map(slowed).collect();
        self.velocity = velocity;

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
