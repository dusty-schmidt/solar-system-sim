//! Bodies close to the star. At 0.055 AU, where many disks begin, one round takes 4.7 days, and a usual step is 3.7. That would go wrong. Shorter steps for everything
//! would make the whole simulation many times slower, for a few bodies in a hundred. So only those near the star take short steps, 8 or so in every usual one.
//!
//! In its short steps the inner group is a small system of its own, with the same rules as the large one. What it and the rest do to each other changes little
//! in one usual step, so that comes in usual steps (gravity.rs, and `star_moves_by` below). Steps of different length for different
//! forces are an old idea (Duncan, Levison & Lee 1998, AJ 116, 2067).
use crate::close_passes::STRETCHED;
use crate::settings::G;
use crate::sim::{BATCH, Sim};
use crate::vectors::*;
use rayon::prelude::*;
use std::time::Instant;

/// A body belongs to the inner group where one round on a circle takes fewer usual steps than this: within 0.36 AU of a Sun, and 0.57 in the early stage.
const FEW_STEPS: f64 = 22.0;
/// In the late stage steps are longer, so the group reaches farther out, to where a round takes this many of those: 0.61 AU with the longest ones. With 5 or 6 steps
/// for a round, as before version 1.32.2, the energy drifts (results/NOTES.md).
const FEW_LONG_STEPS: f64 = 12.0;
/// The innermost body gets at least this many short steps for one round, at the speed that it has where it is closest to the star. In the early stage half as
/// many do (early.rs). Bodies on long orbits do not count: they are there only for a moment, and close_passes.rs looks after the heavy ones.
const STEPS_PER_ROUND: f64 = 10.0;
/// Not more than this many in one usual step, however close to the star a body is thrown.
const MOST: usize = 64;

/// A body leaves the inner group only when it is this many times farther out than where it would join.
const STAYS: f64 = 1.2;

impl Sim {
    /// The distance from the star at which one round on a circle takes this long: the third law of Kepler.
    pub fn distance_of_round(&self, years: f64) -> f64 {
        (years * years * self.star_mass).cbrt()
    }

    /// Everything closer to the star than this is in the inner group.
    pub fn inner_edge(&self) -> f64 {
        let round = self.late.map_or(0.0, |late| FEW_LONG_STEPS * late.step).max(FEW_STEPS * self.usual_step());
        self.distance_of_round(round).max(self.settings.accrete_radius)
    }

    /// How many short steps the innermost body needs now. Always a power of two, so that it does not change all the time.
    pub fn short_steps_needed(&self) -> usize {
        let star_velocity = self.star_velocity();
        let orbits = (0..self.count()).filter(|&i| length(self.position[i]) < self.inner_edge()).map(|i| self.orbit_from(i, star_velocity));
        let rounds = orbits.filter(|orbit| orbit.stretch < STRETCHED).map(|orbit| orbit.shortest_round(self.star_mass));
        let round = rounds.fold(f64::INFINITY, f64::min);
        let steps = if self.early { STEPS_PER_ROUND / 2.0 } else { STEPS_PER_ROUND };
        ((steps * self.step_length() / round).ceil() as usize).clamp(1, MOST).next_power_of_two()
    }

    /// For a run that has just begun.
    pub fn start_inner(&mut self) {
        self.short_steps = self.short_steps_needed();
        self.inner = self.position.iter().map(|&p| length(p) < self.inner_edge()).collect();
    }

    /// How much closer to the star or farther from it a body may get in this time, and how far from there it reaches. Near the star, bodies go so far round it
    /// in one step that only the distance from the star is certain.
    pub fn radial_reach(&self, i: usize, distance: f64, years: f64) -> f64 {
        let (position, velocity) = (self.position[i], self.velocity[i]);
        let outwards = dot(position, velocity) / distance;
        let bend = (dot(velocity, velocity) - outwards * outwards) / distance - G * self.star_mass / distance.powi(2);
        (outwards.abs() + bend.abs() * years / 2.0) * years + self.reach(i)
    }

    /// Decides who takes short steps in the next step: all bodies that are near the star or get there, and all that may pass close to one of those, because
    /// a close pass must be followed as a whole.
    pub fn choose_inner(&mut self) {
        let (edge, years) = (self.inner_edge(), self.step_length());
        let distance: Vec<f64> = self.position.iter().map(|&p| length(p)).collect();
        let reach: Vec<f64> = distance.par_iter().enumerate().with_min_len(BATCH).map(|(i, &d)| self.radial_reach(i, d, years)).collect();
        // Every change of the group costs a little energy. So it is harder to leave than to join. Otherwise a body right at the edge would go in and out on each round.
        let stays = |i: usize| if self.inner[i] { STAYS } else { 1.0 };
        let farthest = (0..self.count()).filter(|&i| distance[i] < stays(i) * edge).map(|i| distance[i] + reach[i]).fold(edge, f64::max);
        let mut inner: Vec<bool> =
            (0..self.count()).map(|i| distance[i] < stays(i) * farthest || distance[i] - reach[i] < farthest).collect();
        // `nearby` takes paths to be straight, and so lists pairs near the star that cannot meet: their distances from the star stay too different.
        let may_meet = |&&(i, j): &&(usize, usize)| (distance[i] - distance[j]).abs() < stays(i).max(stays(j)) * (reach[i] + reach[j]);
        let nearby: Vec<(usize, usize)> = self.nearby.iter().filter(may_meet).copied().collect();
        loop {
            let mut changed = false;
            for &(i, j) in &nearby {
                if inner[i] != inner[j] {
                    (inner[i], inner[j], changed) = (true, true, true);
                }
            }
            if !changed {
                break;
            }
        }
        if inner == self.inner {
            return;
        }
        self.count_changed_pulls(&inner);
        self.inner = inner;
    }

    /// `pull` leaves out what two bodies of the inner group do to each other. When some join or leave, that changes only for the pairs with one of those:
    /// pulls inside the old group must come back, and those inside the new one must go.
    fn count_changed_pulls(&mut self, inner: &[bool]) {
        let mut done = vec![false; self.count()]; // so that a pair counts once if both have changed
        for i in (0..self.count()).filter(|&i| inner[i] != self.inner[i]) {
            done[i] = true;
            for j in 0..self.count() {
                let (before, after) = (self.inner[i] && self.inner[j], inner[i] && inner[j]);
                if before == after || done[j] || !self.pull_on_each_other(i, j) {
                    continue;
                }
                let pull = if before { self.far_pull(i, j) } else { -self.far_pull(i, j) };
                let apart = subtract(self.position[j], self.position[i]);
                self.pull[i] = along(self.pull[i], pull * self.mass[j], apart);
                self.pull[j] = along(self.pull[j], -pull * self.mass[i], apart);
            }
        }
    }

    fn inner_bodies(&self) -> Vec<usize> {
        (0..self.count()).filter(|&i| self.inner[i]).collect()
    }

    /// Positions are measured from the star. When others move it this far, these bodies shift the other way.
    pub fn star_moved(&mut self, bodies: &[usize], distance: Vector) {
        if distance != [0.0; 3] {
            bodies.iter().for_each(|&i| self.position[i] = subtract(self.position[i], distance));
        }
    }

    /// How far these bodies move the star in this time, if they keep their speed.
    pub fn moves_star(&self, bodies: &[usize], years: f64) -> Vector {
        along([0.0; 3], -years / self.star_mass, self.momentum_of(bodies))
    }

    /// Moves the inner group in short steps, `years` in all. Each is the same as a step in sim.rs, only without gas.
    /// `outside` is the momentum of all others, which move the star too.
    /// Returns how far the inner group moved the star. That is added up in short steps: a giant planet that swings round the star turns within one usual step.
    pub fn move_inner(&mut self, years: f64, outside: Vector) -> Vector {
        let bodies = self.inner_bodies();
        if bodies.is_empty() {
            return [0.0; 3];
        }
        // All of it on one thread of the pool, which hands out parts to the others. Calling them from outside takes longer than the work for a few planets.
        rayon::scope(|_| self.take_short_steps(bodies, years / self.short_steps as f64, outside))
    }

    fn take_short_steps(&mut self, mut bodies: Vec<usize>, short: f64, outside: Vector) -> Vector {
        // Two light bodies pull on each other in every 4th short step, and then 4 times as much, as everywhere (gravity.rs). Rounded to a power of two, so that
        // it fits into the number of short steps. The graphics card does not need this short cut.
        let every = (1 << self.settings.light_pulls_every.ilog2()).min(self.short_steps);
        let light_weight = |step: usize| if step % every == 0 { every as f64 } else { 0.0 };
        let clock = Instant::now();
        let (mut nearby, mut pulls) = self.look_around(&bodies, short, light_weight(0));
        self.seconds.gravity += clock.elapsed().as_secs_f64();
        let mut star = [0.0; 3];
        for step in 1..=self.short_steps {
            self.push_inner(&bodies, &pulls, short / 2.0);
            bodies.iter().for_each(|&i| self.previous[i] = self.position[i]);
            star = along(star, 0.5, self.moves_star(&bodies, short));
            self.move_all(short, &bodies, &nearby, outside);
            star = along(star, 0.5, self.moves_star(&bodies, short));

            let clock = Instant::now();
            self.collide(&nearby);
            self.fall_into_star(short);
            self.seconds.collisions += clock.elapsed().as_secs_f64();

            bodies = self.inner_bodies();
            let clock = Instant::now();
            (nearby, pulls) = self.look_around(&bodies, short, light_weight(step));
            self.seconds.gravity += clock.elapsed().as_secs_f64();
            self.push_inner(&bodies, &pulls, short / 2.0);
        }
        star
    }

    fn push_inner(&mut self, bodies: &[usize], pulls: &[Vector], years: f64) {
        for (&i, &pull) in bodies.iter().zip(pulls) {
            self.velocity[i] = along(self.velocity[i], years, pull);
        }
    }
}
