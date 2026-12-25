//! Bodies that leave for good. A close pass by a giant can throw a body so hard that the star cannot hold it any more.
use crate::sim::Sim;
use crate::vectors::*;

/// A body that is this many times farther out than the edge of the disk, and too fast to come back, is taken off the lists.
const GONE: f64 = 20.0;

impl Sim {
    /// Once a year, because it takes a body hundreds of years to get that far.
    pub fn let_go(&mut self) {
        if self.steps % self.steps_per_year() != 0 {
            return;
        }
        let far = GONE * self.settings.r_out;
        for i in (0..self.count()).rev() {
            if length(self.position[i]) < far || dot(self.position[i], self.velocity[i]) < 0.0 || self.orbit(i).size > 0.0 {
                continue;
            }
            let before = self.energy_and_spin_of(&[i]);
            if self.has_grown(i) {
                self.event(format!("#{} was flung out of the system", self.id[i]));
            }
            self.history.flung.push((self.time, self.id[i]));
            let taken_along = self.velocity[i].map(|v| -self.mass[i] * v);
            let mut gone = vec![false; self.count()];
            gone[i] = true;
            self.remove(&gone);
            self.recentre(taken_along);
            self.changes += 1;
            self.explain_since(before, &[]);
        }
    }
}
