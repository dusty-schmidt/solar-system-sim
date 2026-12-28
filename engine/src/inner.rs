//! Bodies close to the star. At 0.055 AU, where many disks begin, one round takes 4.7 days, and a usual step is 3.7. That would go wrong. Shorter steps for everything
//! would make the whole simulation many times slower, for a few bodies in a hundred. So only those near the star take short steps, 8 or so in every usual one.
//!
//! In its short steps the inner group is a small system of its own, with the same rules as the large one. What it and the rest do to each other changes little
//! in one usual step, so that comes in usual steps (gravity.rs, and `star_moves_by` below). Steps of different length for different
//! forces are an old idea (Duncan, Levison & Lee 1998, AJ 116, 2067).
use crate::close_passes::STRETCHED;
use crate::gravity::close_share;
use crate::probe;
use crate::settings::G;
use crate::sim::Sim;
use crate::vectors::*;
use std::time::Instant;

/// A body belongs to the inner group where one round on a circle takes fewer usual steps than this: within 0.36 AU of a Sun.
const FEW_STEPS: f64 = 22.0;
/// The innermost body gets at least this many short steps for one round, at the speed that it has where it is closest to the star. In the late stage half as
/// many do, as for all planets then (late.rs). Bodies on long orbits do not count: they are there only for a moment, and close_passes.rs looks after the heavy ones.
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
        self.distance_of_round(FEW_STEPS * self.settings.dt).max(self.settings.accrete_radius)
    }

    /// How many short steps the innermost body needs now. Always a power of two, so that it does not change all the time.
    pub fn short_steps_needed(&self) -> usize {
        let star_velocity = self.star_velocity();
        let orbits = (0..self.count()).filter(|&i| length(self.position[i]) < self.inner_edge()).map(|i| self.orbit_from(i, star_velocity));
        let rounds = orbits.filter(|orbit| orbit.stretch < STRETCHED).map(|orbit| orbit.shortest_round(self.star_mass));
        let round = rounds.fold(f64::INFINITY, f64::min);
        let steps = if self.late.is_some() { STEPS_PER_ROUND / 2.0 } else { STEPS_PER_ROUND };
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
        let reach = |i: usize| self.radial_reach(i, distance[i], years);
        // Every change of the group costs a little energy. So it is harder to leave than to join. Otherwise a body right at the edge would go in and out on each round.
        let stays = |i: usize| if self.inner[i] { STAYS } else { 1.0 };
        let farthest = (0..self.count()).filter(|&i| distance[i] < stays(i) * edge).map(|i| distance[i] + reach(i)).fold(edge, f64::max);
        let mut inner: Vec<bool> =
            (0..self.count()).map(|i| distance[i] < stays(i) * farthest || distance[i] - reach(i) < farthest).collect();
        // `nearby` takes paths to be straight, and so lists pairs near the star that cannot meet: their distances from the star stay too different.
        let may_meet = |&&(i, j): &&(usize, usize)| (distance[i] - distance[j]).abs() < stays(i).max(stays(j)) * (reach(i) + reach(j));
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
        let changed: Vec<usize> = (0..self.count()).filter(|&i| inner[i] != self.inner[i]).collect();
        probe::add("choose inner: changed (count/1000)", changed.len() as f64 / 1e3);
        probe::time("choose inner: pulls", || self.count_inner_pulls(&changed, &inner));
        self.inner = inner;
    }

    /// `pull` leaves out what two bodies of the inner group do to each other. When a few bodies join or leave, only the pairs with one of those change:
    /// what is no longer inside the group must come back, and what is now inside it must go.
    fn count_inner_pulls(&mut self, changed: &[usize], inner: &[bool]) {
        for (k, &i) in changed.iter().enumerate() {
            for j in 0..self.count() {
                let (before, after) = (self.inner[i] && self.inner[j], inner[i] && inner[j]);
                let counted = changed[..=k].contains(&j); // with both changed, or the body itself
                if before == after || counted || !self.pull_on_each_other(i, j) {
                    continue;
                }
                let apart = subtract(self.position[j], self.position[i]);
                let (distance, softening) = (length(apart), self.settings.softening);
                let share = 1.0 - close_share(distance, self.close_distance(i, j));
                let pull = share * G / (distance * distance + softening * softening).powf(1.5);
                let times = if before { pull } else { -pull };
                self.pull[i] = along(self.pull[i], times * self.mass[j], apart);
                self.pull[j] = along(self.pull[j], -times * self.mass[i], apart);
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
        // it fits into the number of short steps.
        let every = (1 << self.settings.light_pulls_every.ilog2()).min(self.short_steps);
        let light_weight = |step: usize| if step % every == 0 { every as f64 } else { 0.0 };
        let (mut nearby, mut pulls) = self.look_around(&bodies, short, light_weight(0));
        let mut star = [0.0; 3];
        for step in 1..=self.short_steps {
            self.push_inner(&bodies, &pulls, short / 2.0);
            bodies.iter().for_each(|&i| self.previous[i] = self.position[i]);
            star = along(star, 0.5, self.moves_star(&bodies, short));
            probe::time("inner move", || self.move_all(short, &bodies, &nearby, outside));
            probe::add("short steps (count/1000)", 1e-3);
            star = along(star, 0.5, self.moves_star(&bodies, short));

            let clock = Instant::now();
            probe::time("inner collide", || self.collide(&nearby));
            probe::add("inner bodies (count/step/1000)", bodies.len() as f64 / self.short_steps as f64 / 1e3);
            probe::time("inner fall", || self.fall_into_star(short));
            self.seconds.collisions += clock.elapsed().as_secs_f64();

            bodies = self.inner_bodies();
            (nearby, pulls) = self.look_around(&bodies, short, light_weight(step));
            self.push_inner(&bodies, &pulls, short / 2.0);
        }
        star
    }

    /// Which of these bodies may meet in the next `years`, and how they pull on each other.
    fn look_around(&mut self, bodies: &[usize], years: f64, light_weight: f64) -> (Vec<(usize, usize)>, Vec<Vector>) {
        let clock = Instant::now();
        let (nearby, pulls) = self.nearby_and_pulls(bodies, years, light_weight);
        self.seconds.gravity += clock.elapsed().as_secs_f64();
        (nearby, pulls)
    }

    fn push_inner(&mut self, bodies: &[usize], pulls: &[Vector], years: f64) {
        for (&i, &pull) in bodies.iter().zip(pulls) {
            self.velocity[i] = along(self.velocity[i], years, pull);
        }
    }
}
