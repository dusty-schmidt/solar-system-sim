//! The late stage of a system: a few dozen planets among what is left of the disk. From then on the last planets need millions of years to
//! disturb each other's orbits and collide. Two short cuts make that quick to work out, and both start by themselves:
//! - Longer steps. A step has to be short compared with the time in which the innermost planet goes round the star.
//! - Small bodies no longer pull on each other, only on planets. Planets still pull on everything.
//!
//! Before the late stage neither would be right. The gas pulls, and small bodies grow by stirring and calming each other.
use crate::settings::*;
use crate::sim::Sim;
use serde::{Deserialize, Serialize};

/// The gas has gone when this part of it is left.
const GAS_GONE: f64 = 1e-4;
/// Planets hold enough once they have this part of the solids. In simulations about then they start to throw each other onto crossing
/// orbits, because the small bodies cannot keep their orbits round any more (Kenyon & Bromley 2006, arXiv:astro-ph/0503568).
const HELD_BY_PLANETS: f64 = 0.5;
/// Bodies at least this heavy still pull on all others.
const PULLS_FROM: f64 = 0.05 * EARTH;
/// How many times longer than before a step may be. The first that suits the innermost planet is taken.
const LONGER: [f64; 4] = [4.0, 3.0, 2.0, 1.0];
/// A planet needs at least this many steps for one round, at the speed that it has where it is closest to the star.
/// About 20 is usual for this method (Wisdom & Holman 1991, AJ 102, 1528).
const STEPS_PER_ROUND: f64 = 18.0;
/// Every change of the step adds a small error. So look only this often, in years, and lengthen the step only with some room to spare.
const LOOK_EVERY: usize = 100;
const TO_SPARE: f64 = 1.1;

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Late {
    pub since: f64, // year
    pub step: f64,  // in years
}

impl Sim {
    /// The length of a step in years.
    pub fn step_length(&self) -> f64 {
        self.late.map_or(self.settings.dt, |late| late.step)
    }

    /// Two bodies that are both lighter than this do not pull on each other.
    pub fn pulls_from(&self) -> f64 {
        if self.late.is_some() { self.settings.pulls_from.max(PULLS_FROM) } else { self.settings.pulls_from }
    }

    /// Now and then: has the late stage come, and does the step still fit?
    pub fn look_for_late_stage(&mut self) {
        if self.steps % (LOOK_EVERY * self.steps_per_year()) != 0 {
            return;
        }
        if self.late.is_none() && self.is_grown_up() {
            let before = self.energy_and_spin();
            self.late = Some(Late { since: self.time, step: self.settings.dt });
            // Without the pulls between small bodies there is a little less energy. The books must know.
            self.books.explain(before, self.energy_and_spin());
            self.event("The gas is gone and planets hold half of the solids: the late stage begins".to_string());
        }
        let Some(late) = self.late else { return };
        let step = self.longest_step(late.step);
        if step != late.step || late.since == self.time {
            self.late = Some(Late { step, ..late });
            self.find_pulls(); // also finds out which bodies may meet in a step of this length
        }
    }

    fn is_grown_up(&self) -> bool {
        let least = self.settings.planet_mass();
        let solids = |i: usize| self.mass[i] - self.matter[i].gas;
        let all: f64 = (0..self.count()).map(solids).sum();
        let planets: f64 = (0..self.count()).filter(|&i| self.mass[i] >= least).map(solids).sum();
        self.gas.left <= GAS_GONE * self.settings.gas_disk_mass && all > 0.0 && planets >= HELD_BY_PLANETS * all
    }

    fn longest_step(&self, now: f64) -> f64 {
        let closest = |i: usize| {
            let orbit = self.orbit(i);
            orbit.size * (1.0 - orbit.stretch) // also right for a body that flies away: then both are negative
        };
        let nearest = (0..self.count()).filter(|&i| self.mass[i] >= PULLS_FROM).map(closest).fold(f64::INFINITY, f64::min);
        let round = (nearest.powi(3) / self.star_mass).sqrt(); // years; the third law of Kepler
        let fits = |step: &f64| STEPS_PER_ROUND * step * if *step > now { TO_SPARE } else { 1.0 } <= round;
        LONGER.map(|times| times * self.settings.dt).into_iter().find(fits).unwrap_or(self.settings.dt)
    }
}
