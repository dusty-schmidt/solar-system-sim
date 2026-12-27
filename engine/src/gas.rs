//! Heavy planets pull in gas and can become giants.
//!
//! All the time, gas flows through the disk towards the star, and a wind blows some away. A planet lives on what flows past. The heavier it
//! gets, the more it can catch, until its pull starts to push the gas away from its orbit. In that gap there is less and less to catch. So no
//! limit has to be set: the planet's own gap slows it down, and it stops when the wind takes all that is left (Tanaka, Murase & Tanigawa,
//! arXiv:1907.02627).
use crate::gas_pull::{STIRRING, gap, headwind, thickness};
use crate::heat::FALLING_GAS;
use crate::settings::*;
use crate::sim::Sim;
use crate::vectors::*;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// How fast the gas around a core cools, which makes room for more: a core of one Earth mass becomes 2.7 times as heavy in this many years, and heavier
/// ones much faster (Ikoma, Nakazawa & Emori 2000, ApJ 537, 1013). ASSUMPTION: as much dust in that gas as between the stars.
const COOLING: f64 = 1e8;
/// The pressure of the gas goes as distance^-2.75. It thins out as 1 / distance per area, gets thicker as distance^(5/4), and cools as distance^(-1/2).
const PRESSURE_FALLS: f64 = 2.75;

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

impl Sim {
    pub fn gas(&mut self, years: f64) {
        // With less gas to pull on the bodies, they are held less tightly. The books must know.
        let fades = (-years / self.settings.gas_tau).exp_m1();
        self.books.explained[0] += fades * self.gas_energy();
        self.gas.left *= 1.0 + fades;
        let steps = self.steps_per_year();
        if self.steps % steps == 0 {
            self.grow_giants(steps as f64 * years);
        }
    }

    fn grow_giants(&mut self, years: f64) {
        let growing = self.inflows(years);
        if growing.is_empty() {
            return;
        }
        if !self.gas.first_core {
            self.gas.first_core = true;
            self.event(format!("First core heavy enough to pull in gas: #{}", self.id[growing[0].0]));
        }
        let planets: Vec<usize> = growing.iter().map(|&(i, _)| i).collect();
        let before = self.energy_and_spin_of(&planets);
        let star_velocity = self.star_velocity();
        let mut gained = [0.0; 3]; // momentum
        for &(i, more) in &growing {
            let mass = self.mass[i];
            let momentum = self.velocity[i].map(|v| mass * v);
            let gas_velocity = self.gas_velocity(self.position[i], star_velocity);
            self.velocity[i] = along(self.velocity[i], more / (mass + more), subtract(gas_velocity, self.velocity[i]));
            self.mass[i] += more;
            self.matter[i].gas += more;
            self.mix_heat(i, more / (mass + more), FALLING_GAS);
            self.gas.taken += more;
            gained = along(subtract(gained, momentum), self.mass[i], self.velocity[i]);
            if !self.gas.first_giant && self.matter[i].gas >= 0.5 * self.mass[i] {
                self.gas.first_giant = true;
                self.event(format!("First gas giant: #{} is now mostly gas", self.id[i]));
            }
        }
        self.recentre(gained);
        self.explain_since(before, &planets);
        self.changes += 1;
        self.find_pulls();
    }

    /// The gas that has gone from the disk in the last years, without what the wind took: that was on its way to the star.
    /// Growth is sped up, so the gas has a shorter life here, and the wind must be stronger in the same proportion.
    fn gas_flow(&self, years: f64) -> f64 {
        let s = &self.settings;
        self.gas.left * (years / s.gas_tau).exp_m1() - s.gas_wind * self.star_mass * s.gas_pace() * years
    }

    /// Whether planets can still pull in gas. The wind takes all of it in the end.
    pub fn gas_flows(&self) -> bool {
        self.gas_flow(1.0) > 0.0
    }

    /// The planets that pull in gas, the outermost first, and how much each gets in this many years.
    pub fn inflows(&self, years: f64) -> Vec<(usize, f64)> {
        let s = &self.settings;
        if !s.gas_accretion {
            return Vec::new();
        }
        let mut flow = self.gas_flow(years);
        let mut growing: Vec<usize> = (0..self.count())
            .filter(|&i| self.mass[i] - self.matter[i].gas >= s.crit_core && self.has_gas_at(length(self.position[i])))
            .collect();
        if growing.is_empty() || flow <= 0.0 {
            return Vec::new();
        }
        // The gas comes from far out. So the outermost planet is the first that can catch some.
        growing.sort_by(|&i, &j| length(self.position[j]).total_cmp(&length(self.position[i])));
        let caught = |i: usize| {
            let mass = self.mass[i];
            // At first the gas around the planet must cool before there is room for more. The heavier the planet, the faster that goes.
            let growth_time = COOLING * (mass / EARTH).powf(-2.5) / s.gas_pace();
            let room = mass * (years / growth_time).min(1.0).exp_m1();
            let more = room.min(flow * self.share_caught(mass, length(self.position[i])));
            flow -= more;
            (i, more)
        };
        growing.into_iter().map(caught).collect()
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
        along(
            star_velocity,
            1.0,
            gas_around(position, self.mass_inside(length(position)), headwind(thickness(length(position)), PRESSURE_FALLS)),
        )
    }
}

/// The velocity of gas that goes round a star or a planet of this mass. `position` and the result are as seen from there. `headwind` is how much
/// slower than a body it is. Hot gas around a light planet may not go round at all: its pressure carries all of its weight.
pub fn gas_around(position: Vector, mass: f64, headwind: f64) -> Vector {
    let [x, y, _] = position;
    let from_axis = (x * x + y * y).sqrt().max(1e-9);
    let speed = ((1.0 - 2.0 * headwind).max(0.0) * G * mass / from_axis).sqrt();
    [-y, x, 0.0].map(|way| speed / from_axis * way)
}
