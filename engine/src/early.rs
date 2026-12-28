//! The early stage of a system, before any planet is heavy enough to pull in much gas. No body changes the orbits of the others much in one step yet, so
//! the steps can be coarser: twice as long, and near the star half as many short ones for each round (inner.rs). With 50,000 bodies that is 1.6 times faster.
//!
//! It ends for good with the first heavy planet. Giants throw bodies around, and in tests coarse steps then made the largest errors of the energy ten times
//! larger. Before that they stay as small as a few hundred-thousandths (results/NOTES.md).
use crate::settings::*;
use crate::sim::Sim;

const LONGER: f64 = 2.0;
/// The first planet of this mass ends the early stage. From about here on planets pull in gas quickly.
const HEAVY: f64 = 10.0 * EARTH;

impl Sim {
    /// The length in years of a step before the late stage.
    pub fn usual_step(&self) -> f64 {
        if self.early { LONGER * self.settings.dt } else { self.settings.dt }
    }

    pub fn has_heavy_planet(&self) -> bool {
        self.mass.iter().any(|&mass| mass >= HEAVY)
    }

    pub fn look_for_end_of_early_stage(&mut self) {
        // Only in a step in which the light bodies pull on each other: that pull counts for as many steps before it as after it (gravity.rs).
        if self.early && self.steps % self.settings.light_pulls_every == 0 && self.has_heavy_planet() {
            self.early = false;
            self.short_steps = self.short_steps_needed();
        }
    }
}
