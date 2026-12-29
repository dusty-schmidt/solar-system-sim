//! The late stage of a system: the gas is gone, and heavy bodies among the rest of the disk decide what happens. In the end the last planets need millions of
//! years to disturb each other's orbits and collide. Two short cuts make that quick to work out, and both start by themselves:
//! - Longer steps. A step has to be short compared with the time in which the innermost planet goes round the star.
//! - Small bodies no longer pull on each other, only on heavy ones. Heavy ones still pull on everything.
//!
//! Before the late stage neither would be right. The gas pulls, and small bodies grow by stirring and calming each other.
//!
//! How soon it comes depends on the disk. With a few thousand bodies in a heavy one, many start out heavier than Mercury, so only the gas is waited for, and planets
//! still have to grow. The short cuts do not change that growth by more than chance does (results/NOTES.md). Waiting until bodies that have *grown* hold
//! half of the solids does not work: far from the star they grow so slowly that some systems never get there.
use crate::settings::*;
use crate::sim::Sim;
use serde::{Deserialize, Serialize};

/// The gas has gone when this part of it is left.
const GAS_GONE: f64 = 1e-4;
/// Bodies at least this heavy (Mercury's mass) are the heavy ones here, and still pull on all others.
const PULLS_FROM: f64 = 0.05 * EARTH;
/// Heavy bodies hold enough once they have this part of the solids. They then do most of the stirring, because that goes as mass times mass.
/// In simulations about when planets hold this much, they start to throw each other onto crossing orbits, because the small bodies cannot keep their orbits round any more (Kenyon & Bromley 2006, arXiv:astro-ph/0503568).
const HELD_BY_HEAVY: f64 = 0.5;
/// How many times longer than before a step may be. The first that suits the innermost planet is taken.
const LONGER: [f64; 4] = [4.0, 3.0, 2.0, 1.0];
/// A planet needs at least this many steps for one round, at the speed that it has where it is closest to the star.
/// Fewer than 16 can make this method go wrong (Wisdom 2015, AJ 150, 127), but how much depends on how hard planets pull on each other. In tests
/// here little changed down to 5, and below that the energy began to drift (results/NOTES.md).
const STEPS_PER_ROUND: f64 = 5.0;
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
        self.late.map_or(self.usual_step(), |late| late.step)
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
        if self.late.is_none() && self.is_late() {
            let before = self.energy_and_spin();
            self.early = false;
            self.late = Some(Late { since: self.time, step: self.settings.dt });
            // Without the pulls between small bodies there is a little less energy. The books must know.
            self.books.explain(before, self.energy_and_spin());
            self.event("The gas is gone and heavy bodies hold half of the solids: the late stage begins".to_string());
        }
        if let Some(late) = self.late {
            let step = self.longest_step(late.step);
            if step != late.step || late.since == self.time {
                self.late = Some(Late { step, ..late });
                self.find_pulls(); // also finds out which bodies may meet in a step of this length
            }
        }
        self.short_steps = self.short_steps_needed();
    }

    fn is_late(&self) -> bool {
        let solids = |i: usize| self.mass[i] - self.matter[i].gas;
        let all: f64 = (0..self.count()).map(solids).sum();
        let heavy: f64 = (0..self.count()).filter(|&i| self.mass[i] >= PULLS_FROM).map(solids).sum();
        self.gas.left <= GAS_GONE * self.settings.gas_disk_mass && all > 0.0 && heavy >= HELD_BY_HEAVY * all
    }

    fn longest_step(&self, now: f64) -> f64 {
        let star_velocity = self.star_velocity();
        // Closer to the star than `inner_edge` it takes short steps (inner.rs), and there the usual ones may be as long as they like.
        let round = |i: usize| {
            let orbit = self.orbit_from(i, star_velocity);
            if orbit.size * (1.0 - orbit.stretch) < self.inner_edge() { f64::INFINITY } else { orbit.shortest_round(self.star_mass) }
        };
        let round = (0..self.count()).filter(|&i| self.mass[i] >= PULLS_FROM).map(round).fold(f64::INFINITY, f64::min);
        let fits = |step: &f64| STEPS_PER_ROUND * step * if *step > now { TO_SPARE } else { 1.0 } <= round;
        LONGER.map(|times| times * self.settings.dt).into_iter().find(fits).unwrap_or(self.settings.dt)
    }
}
