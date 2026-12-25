//! Heavy planets pull in gas and can become giants.
//!
//! All the time, gas flows through the disk towards the star, and a wind blows some away. A planet lives on what flows past. The heavier it
//! gets, the more it can catch, until its pull starts to push the gas away from its orbit. In that gap there is less and less to catch. So no
//! limit has to be set: the planet's own gap slows it down, and it stops when the wind takes all that is left (Tanaka, Murase & Tanigawa,
//! arXiv:1907.02627).
use crate::gas_pull::{STIRRING, gap, thickness};
use crate::settings::*;
use crate::sim::Sim;
use crate::vectors::*;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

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

/// How long the gas lasts in reality, in years: the setting `gasTau` for bodies of real size.
const REAL_LIFE: f64 = 3e6;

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
        // What has gone from the disk since the last time. The wind took its part, and the rest was on its way to the star.
        // Growth is sped up, so the gas has a shorter life here, and the wind must be stronger in the same proportion.
        let lost = self.gas.left * (years / s.gas_tau).exp_m1();
        let wind = s.gas_wind * self.star_mass * REAL_LIFE / s.gas_tau * years;
        let mut flow = lost - wind;
        let mut growing: Vec<usize> = (0..self.count())
            .filter(|&i| self.mass[i] - self.matter[i].gas >= s.crit_core && self.has_gas_at(length(self.position[i])))
            .collect();
        if growing.is_empty() || flow <= 0.0 {
            return;
        }
        // The gas comes from far out. So the outermost planet is the first that can catch some.
        growing.sort_by(|&i, &j| length(self.position[j]).total_cmp(&length(self.position[i])));
        if !self.gas.first_core {
            self.gas.first_core = true;
            self.event(format!("First core heavy enough to pull in gas: #{}", self.id[growing[0]]));
        }
        let before = self.energy_and_spin_of(&growing);
        let star_velocity = self.star_velocity();
        let mut gained = [0.0; 3]; // momentum
        for &i in &growing {
            let mass = self.mass[i];
            // At first the gas around the planet must cool before there is room for more. The heavier the planet, the faster that goes.
            let growth_time = s.gas_kh * (mass / s.crit_core).powi(-3);
            let room = mass * (years / growth_time).min(1.0).exp_m1();
            let more = room.min(flow * self.share_caught(mass, length(self.position[i])));
            flow -= more;
            let momentum = self.velocity[i].map(|v| mass * v);
            let gas_velocity = self.gas_velocity(self.position[i], star_velocity);
            self.velocity[i] = along(self.velocity[i], more / (mass + more), subtract(gas_velocity, self.velocity[i]));
            self.mass[i] += more;
            self.matter[i].gas += more;
            self.gas.taken += more;
            gained = along(subtract(gained, momentum), self.mass[i], self.velocity[i]);
            if !self.gas.first_giant && self.matter[i].gas >= 0.5 * self.mass[i] {
                self.gas.first_giant = true;
                self.event(format!("First gas giant: #{} is now mostly gas", self.id[i]));
            }
        }
        self.recentre(gained);
        self.explain_since(before, &growing);
        self.changes += 1;
        self.find_pulls();
    }

    /// Which part of the gas that flows past a planet of this mass ends up in it (formulas 1 to 4 and 25 to 28 of Tanaka et al. 2020).
    /// The planet sweeps some area of the disk clean each year, and by its flow the disk replaces the gas of some area each year.
    /// What counts is how these two compare. How much gas there is makes no difference.
    fn share_caught(&self, mass: f64, distance: f64) -> f64 {
        let ratio = mass / self.star_mass;
        let thickness = thickness(distance);
        // Both areas are in units of distance^2 times the angle that the planet goes round in a year.
        let swept = 0.29 * ratio.powf(4.0 / 3.0) / thickness.powi(2) / gap(ratio, thickness);
        let replaced = 3.0 * PI * STIRRING * thickness.powi(2);
        swept / (swept + replaced)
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
