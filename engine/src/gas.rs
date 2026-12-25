//! Heavy planets pull in gas and can become giants. It is a simple rule, not a real model: PHYSICS.md says what is assumed.
use crate::settings::*;
use crate::sim::Sim;
use crate::vectors::*;
use serde::{Deserialize, Serialize};

/// The gas of the disk.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Gas {
    pub left: f64,
    pub taken: f64,
    #[serde(rename = "core")]
    pub first_core: bool, // whether these two events have happened
    #[serde(rename = "giant")]
    pub first_giant: bool,
}

/// A planet can only empty the ring it can reach, 2 sqrt(3) Hill radii to each side. This is the mass of a planet that has all
/// the gas in that ring. It grows with distance, so giants need room far from the star.
pub fn most_gas(distance: f64, left: f64, star_mass: f64, extent: f64) -> f64 {
    if extent == 0.0 {
        return f64::INFINITY;
    }
    (left / extent * 4.0 * 3f64.sqrt() * distance).powf(1.5) / (3.0 * star_mass).sqrt()
}

impl Sim {
    pub fn gas(&mut self, years: f64) {
        // With less gas to pull on the bodies, they are held less tightly. The books must know.
        let fades = (-years / self.settings.gas_tau).exp_m1();
        self.books.explained[0] += fades * self.gas_energy();
        self.gas.left *= 1.0 + fades;
        let steps = self.steps_per_year();
        if self.settings.gas_accretion && self.steps % steps == 0 {
            self.grow_giants(steps as f64 * years);
        }
    }

    fn grow_giants(&mut self, years: f64) {
        let s = self.settings.clone();
        let limit = |i: usize| s.max_planet.min(most_gas(length(self.position[i]), self.gas.left, self.star_mass, s.gas_extent));
        let growing: Vec<(usize, f64)> = (0..self.count())
            .filter(|&i| self.mass[i] - self.matter[i].gas >= s.crit_core)
            .map(|i| (i, limit(i)))
            .filter(|&(i, limit)| self.mass[i] < limit)
            .collect();
        if growing.is_empty() || self.gas.left <= 1e-9 {
            return;
        }
        if !self.gas.first_core {
            self.gas.first_core = true;
            self.event(format!("First core heavy enough to pull in gas: #{}", self.id[growing[0].0]));
        }
        let involved: Vec<usize> = growing.iter().map(|g| g.0).collect();
        let before = self.energy_and_spin_of(&involved);
        let star_velocity = self.star_velocity();
        let mut gained = [0.0; 3]; // momentum
        for (i, limit) in growing {
            let mass = self.mass[i];
            // The heavier the planet, the faster it grows.
            let growth_time = s.gas_kh * (mass / s.crit_core).powi(-3);
            let more = self.gas.left.min(limit - mass).min(mass * -(-years / growth_time).exp_m1());
            let momentum = self.velocity[i].map(|v| mass * v);
            let gas_velocity = self.gas_velocity(self.position[i], star_velocity);
            self.velocity[i] = along(self.velocity[i], more / (mass + more), subtract(gas_velocity, self.velocity[i]));
            self.mass[i] += more;
            self.matter[i].gas += more;
            self.gas.left -= more;
            self.gas.taken += more;
            gained = along(subtract(gained, momentum), self.mass[i], self.velocity[i]);
            if !self.gas.first_giant && self.matter[i].gas >= 0.5 * self.mass[i] {
                self.gas.first_giant = true;
                self.event(format!("First gas giant: #{} is now mostly gas", self.id[i]));
            }
        }
        self.recentre(gained);
        self.explain_since(before, &involved);
        self.changes += 1;
        self.find_pulls();
    }

    /// Of the gas that goes round the star.
    pub fn gas_velocity(&self, position: Vector, star_velocity: Vector) -> Vector {
        along(star_velocity, 1.0, self.gas_around(position, self.mass_inside(length(position))))
    }

    /// The gas goes round slightly slower than a body would, because its own pressure carries part of its weight.
    /// `position` and the result are as seen from the middle, where the star or the planet is that holds the gas.
    pub fn gas_around(&self, position: Vector, mass: f64) -> Vector {
        let [x, y, _] = position;
        let from_axis = (x * x + y * y).sqrt().max(1e-9);
        let speed = (1.0 - self.settings.eta) * (G * mass / from_axis).sqrt();
        [-y, x, 0.0].map(|way| speed / from_axis * way)
    }
}
