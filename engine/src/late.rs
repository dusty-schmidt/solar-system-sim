//! The late stage of a system: the gas is gone, and heavy bodies among the rest of the disk decide what happens. In the end the last planets need millions of
//! years to disturb each other's orbits and collide. Two short cuts make that quick to work out, and both start by themselves:
//! - Longer steps. A step has to be short compared with the time in which a planet goes round the star, so more of the planets near it take short ones (inner.rs).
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
/// In simulations about when planets hold this much, they start to throw each other onto crossing orbits, because the small bodies cannot keep
/// their orbits round any more (Kenyon & Bromley 2006, arXiv:astro-ph/0503568).
const HELD_BY_HEAVY: f64 = 0.5;
/// How many times longer steps are than before. The planets that go round too fast for that take short steps (inner.rs).
const LONGER: f64 = 4.0;
/// How often to look, in years.
const LOOK_EVERY: usize = 100;

/// In AU: what `softening` in settings.rs is for bodies that have their real size from the start.
const SOFTENING_AT_REAL_SIZE: f64 = 2e-6;

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Late {
    pub since: f64, // year
    pub step: f64,  // in years
    #[serde(default)]
    pub real_size_since: Option<f64>, // year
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

    /// Now and then: has the late stage come, and are the short steps near the star still short enough?
    pub fn look_for_late_stage(&mut self) {
        if self.steps % (LOOK_EVERY * self.steps_per_year()) != 0 {
            return;
        }
        if self.late.is_none() && self.is_late() {
            let before = self.energy_and_spin();
            self.early = false;
            self.late = Some(Late { since: self.time, step: self.settings.dt, real_size_since: None });
            // Without the pulls between small bodies there is a little less energy. The books must know.
            self.books.explain(before, self.energy_and_spin());
            self.event("The gas is gone and heavy bodies hold half of the solids: the late stage begins".to_string());
        }
        self.shrink_if_due();
        if let Some(late) = self.late {
            let step = LONGER * self.settings.dt;
            if step != late.step {
                self.late = Some(Late { step, ..late });
                self.find_pulls(); // also finds out which bodies may meet in a step of this length
            }
        }
        self.short_steps = self.short_steps_needed();
    }

    /// With the setting `realSizeFrom`, bodies get their real size from that moment on. Growth is no longer sped up then, so nothing else is either.
    /// The setting counts as the clock of the page does (page/js/clock.js): in orbits, rounds of the star at 1 AU.
    fn shrink_if_due(&mut self) {
        let (from, orbits) = (self.settings.real_size_from, self.time * self.settings.star_mass.sqrt());
        let Some(late) = self.late.filter(|late| late.real_size_since.is_none() && from > 0.0 && orbits >= from) else { return };
        let before = self.energy_and_spin();
        self.late = Some(Late { real_size_since: Some(self.time), ..late });
        self.find_pulls();
        // Pulls at very short distances are a little stronger now (`softening`). The books must know.
        self.books.explain(before, self.energy_and_spin());
        self.event("All bodies shrink to their real size, and their growth is not sped up any more".to_string());
    }

    pub fn real_size(&self) -> bool {
        self.late.is_some_and(|late| late.real_size_since.is_some())
    }

    /// How many times faster than in reality planets cool and lose air now: as much as growth is sped up.
    pub fn pace(&self) -> f64 {
        if self.real_size() { 1.0 } else { self.settings.gas_pace() }
    }

    /// How old the system would be in reality, in years.
    pub fn age(&self) -> f64 {
        let shrunk = self.late.and_then(|late| late.real_size_since).unwrap_or(self.time);
        self.settings.gas_pace() * shrunk + (self.time - shrunk)
    }

    /// The pull is weakened at distances below this. It must be less than the size of the bodies.
    pub fn softening(&self) -> f64 {
        let usual = self.settings.softening;
        if self.real_size() { usual.min(SOFTENING_AT_REAL_SIZE) } else { usual }
    }

    fn is_late(&self) -> bool {
        let solids = |i: usize| self.mass[i] - self.matter[i].gas;
        let all: f64 = (0..self.count()).map(solids).sum();
        let heavy: f64 = (0..self.count()).filter(|&i| self.mass[i] >= PULLS_FROM).map(solids).sum();
        self.gas.left <= GAS_GONE * self.settings.gas_disk_mass && all > 0.0 && heavy >= HELD_BY_HEAVY * all
    }
}
