//! The books: energy and spin (angular momentum). In nature neither disappears, so if they drift here, something is wrong.
use crate::settings::*;
use crate::sim::{BATCH, Books, Sim};
use crate::vectors::*;
use rayon::prelude::*;

/// Numbers that are added up side by side.
const LANES: usize = 8;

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
        let (mut energy, mut spin, mut momentum) = (self.gas_energy(), [0.0; 3], [0.0; 3]);
        // Threads add up a batch each. The batches are always the same, and so is the order in which they are put together, so the result is too.
        let of_batch = |start: usize| {
            let (mut energy, mut spin, mut momentum) = (0.0, [0.0; 3], [0.0; 3]);
            for i in start..(start + BATCH).min(self.count()) {
                let (position, velocity, mass) = (self.position[i], self.velocity[i], self.mass[i]);
                energy += 0.5 * mass * dot(velocity, velocity) - G * self.star_mass * mass / length(position);
                spin = along(spin, mass, cross(position, velocity));
                momentum = along(momentum, mass, velocity);
            }
            (energy, spin, momentum)
        };
        let batches: Vec<(f64, Vector, Vector)> = (0..self.count()).into_par_iter().step_by(BATCH).with_min_len(4).map(of_batch).collect();
        for (part, part_of_spin, part_of_momentum) in batches {
            energy += part;
            spin = along(spin, 1.0, part_of_spin);
            momentum = along(momentum, 1.0, part_of_momentum);
        }
        energy += dot(momentum, momentum) / (2.0 * self.star_mass); // that of the star itself

        [energy - self.pulls_of(list), spin[0], spin[1], spin[2]]
    }

    /// The part of it that hits change. They change neither the momentum of everything together, and so the speed of the star, nor any body that is not on the
    /// list, so that all others only matter for the pulls. Those are most of the work, and `moved` lists the bodies for which they change: a body that only bounced is where it was.
    pub fn energy_and_spin_in_hits(&self, list: &[usize], moved: &[usize]) -> [f64; 4] {
        let mut energy = -self.pulls_of(moved);
        let mut spin = [0.0; 3];
        for &i in list {
            let (position, velocity, mass) = (self.position[i], self.velocity[i], self.mass[i]);
            energy += 0.5 * mass * dot(velocity, velocity) - G * self.star_mass * mass / length(position);
            spin = along(spin, mass, cross(position, velocity));
        }
        [energy, spin[0], spin[1], spin[2]]
    }

    /// The energy in the pulls between bodies on the list, and between them and all others.
    fn pulls_of(&self, list: &[usize]) -> f64 {
        if list.is_empty() {
            return 0.0;
        }
        // A pair with both on the list must count once: for the one that comes first.
        let mut place = vec![usize::MAX; self.count()];
        for (k, &i) in list.iter().enumerate() {
            place[i] = k;
        }
        let softening = self.settings.softening;
        let pulls = |(k, &i): (usize, &usize)| -> f64 {
            let lightest = if self.mass[i] >= self.pulls_from() { 0.0 } else { self.pulls_from() };
            let me = self.position[i];
            // No jumps in this loop, so that the processor can work on several bodies at once: those that do not count, count 0 times.
            let mut sums = [0.0; LANES];
            let lists = self.position.chunks(LANES).zip(self.mass.chunks(LANES)).zip(place.chunks(LANES));
            for ((positions, masses), places) in lists {
                for (lane, ((p, &mass), &place)) in positions.iter().zip(masses).zip(places).enumerate() {
                    let counts = if (place > k) & (mass >= lightest) { mass } else { 0.0 };
                    let (x, y, z) = (p[0] - me[0], p[1] - me[1], p[2] - me[2]);
                    sums[lane] += counts / (x * x + y * y + z * z + softening * softening).sqrt();
                }
            }
            G * self.mass[i] * sums.iter().sum::<f64>()
        };
        let pulls: Vec<f64> = list.par_iter().enumerate().map(pulls).collect();
        pulls.iter().sum()
    }

    /// A copy with only what `unexplained` needs, so that another thread can work it out while the run goes on (check.rs).
    pub fn copy_for_books(&self) -> Sim {
        Sim {
            position: self.position.clone(),
            velocity: self.velocity.clone(),
            mass: self.mass.clone(),
            star_mass: self.star_mass,
            gas: self.gas.clone(),
            late: self.late,
            books: self.books.clone(),
            ..Sim::empty(self.settings.clone(), None)
        }
    }

    /// Energy and spin that changed without a reason, as a share of what there was at the start.
    pub fn unexplained(&self) -> (f64, f64) {
        let (now, start, explained) = (self.energy_and_spin(), self.books.start, self.books.explained);
        let lost = |k: usize| now[k] - start[k] - explained[k];
        (lost(0) / start[0].abs(), length([lost(1), lost(2), lost(3)]) / length([start[1], start[2], start[3]]))
    }
}
