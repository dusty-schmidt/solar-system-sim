//! The books: energy and spin (angular momentum). In nature neither disappears, so if they drift here, something is wrong.
use crate::settings::*;
use crate::sim::{Books, Sim};
use crate::vectors::*;
use rayon::prelude::*;

impl Books {
    /// Something happened that is allowed to change the totals, such as a collision that turned motion into heat.
    pub fn explain(&mut self, before: [f64; 4], after: [f64; 4]) {
        for k in 0..4 {
            self.explained[k] += after[k] - before[k];
        }
    }
}

impl Sim {
    /// Books what changed since `before`, which came from `energy_and_spin_of` with the same bodies.
    pub fn explain_since(&mut self, before: [f64; 4], involved: &[usize]) {
        let after = self.energy_and_spin_of(involved);
        self.books.explain(before, after);
    }

    /// Energy, and spin around x, y and z, of everything together.
    pub fn energy_and_spin(&self) -> [f64; 4] {
        let everyone: Vec<usize> = (0..self.count()).collect();
        self.energy_and_spin_of(&everyone)
    }

    /// The same, but pulls between two bodies that are both not on the list are left out. Comparing before and after a
    /// change to the bodies on the list gives the same difference, with far fewer pairs to work out.
    pub fn energy_and_spin_of(&self, list: &[usize]) -> [f64; 4] {
        let momentum = self.momentum();
        let mut energy = dot(momentum, momentum) / (2.0 * self.star_mass) + self.gas_energy(); // the first part is that of the star itself
        let mut spin = [0.0; 3];
        for i in 0..self.count() {
            let (position, velocity, mass) = (self.position[i], self.velocity[i], self.mass[i]);
            energy += 0.5 * mass * dot(velocity, velocity) - G * self.star_mass * mass / length(position);
            spin = along(spin, mass, cross(position, velocity));
        }

        // A pair with both on the list must count once: for the one that comes first.
        let mut place = vec![usize::MAX; self.count()];
        for (k, &i) in list.iter().enumerate() {
            place[i] = k;
        }
        let softening = self.settings.softening;
        let pulls = |(k, &i): (usize, &usize)| -> f64 {
            let others = (0..self.count()).filter(|&j| place[j] > k && self.pull_on_each_other(i, j));
            let one = |j: usize| {
                let apart = subtract(self.position[i], self.position[j]);
                G * self.mass[i] * self.mass[j] / (dot(apart, apart) + softening * softening).sqrt()
            };
            others.map(one).sum()
        };
        let pulls: Vec<f64> = list.par_iter().enumerate().map(pulls).collect();
        energy -= pulls.iter().sum::<f64>();
        [energy, spin[0], spin[1], spin[2]]
    }

    /// Energy and spin that changed without a reason, as a share of what there was at the start.
    pub fn unexplained(&self) -> (f64, f64) {
        let (now, start, explained) = (self.energy_and_spin(), self.books.start, self.books.explained);
        let lost = |k: usize| now[k] - start[k] - explained[k];
        (lost(0) / start[0].abs(), length([lost(1), lost(2), lost(3)]) / length([start[1], start[2], start[3]]))
    }
}
