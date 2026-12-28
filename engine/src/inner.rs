//! Bodies close to the star. At 0.055 AU, where many disks begin, one round takes 4.7 days, and a usual step is 3.7. That would go wrong. Shorter steps for everything
//! would make the whole simulation many times slower, for a few bodies in a hundred. So only those near the star take short steps, 8 or so in every usual one.
//!
//! In its short steps the inner group is a small system of its own, with the same rules as the large one. What it and the rest do to each other changes little
//! in one usual step, so that comes in usual steps (gravity.rs, and `star_moves_by` below). Steps of different length for different
//! forces are an old idea (Duncan, Levison & Lee 1998, AJ 116, 2067).
use crate::close_passes::STRETCHED;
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

/// A ring takes twice as many steps as the one around it where one round takes fewer steps of that than this.
const ROUND_IN_RING: f64 = 12.0;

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
        let everyone: Vec<usize> = (0..self.count()).collect();
        let now = self.choose_ring(&everyone, &self.inner, &self.nearby, self.inner_edge(), self.step_length());
        let mut pull = std::mem::take(&mut self.pull);
        self.count_changed_pulls(&everyone, &self.inner, &now, &mut pull);
        self.pull = pull;
        self.inner = now;
    }

    /// Which of `bodies` take shorter steps than the `years` of the next one, because they are within `edge` or get there. `was` says who did until now.
    fn choose_ring(&self, bodies: &[usize], was: &[bool], nearby: &[(usize, usize)], edge: f64, years: f64) -> Vec<bool> {
        let distance: Vec<f64> = bodies.iter().map(|&i| length(self.position[i])).collect();
        let reach: Vec<f64> = bodies.iter().zip(&distance).map(|(&i, &d)| self.radial_reach(i, d, years)).collect();
        // Every change of the group costs a little energy. So it is harder to leave than to join. Otherwise a body right at the edge would go in and out on each round.
        let stays = |k: usize| if was[k] { STAYS } else { 1.0 };
        let all = 0..bodies.len();
        let farthest = all.clone().filter(|&k| distance[k] < stays(k) * edge).map(|k| distance[k] + reach[k]).fold(edge, f64::max);
        let mut inner: Vec<bool> = all.map(|k| distance[k] < stays(k) * farthest || distance[k] - reach[k] < farthest).collect();
        // `nearby` takes paths to be straight, and so lists pairs near the star that cannot meet: their distances from the star stay too different.
        let place = |i: usize| if bodies.len() == self.count() { i } else { bodies.binary_search(&i).unwrap() };
        let may_meet = |&(a, b): &(usize, usize)| (distance[a] - distance[b]).abs() < stays(a).max(stays(b)) * (reach[a] + reach[b]);
        let nearby: Vec<(usize, usize)> = nearby.iter().map(|&(i, j)| (place(i), place(j))).filter(may_meet).collect();
        loop {
            let mut changed = false;
            for &(a, b) in &nearby {
                if inner[a] != inner[b] {
                    (inner[a], inner[b], changed) = (true, true, true);
                }
            }
            if !changed {
                return inner;
            }
        }
    }

    /// `pulls` leaves out what two bodies of the inner group do to each other. When some join or leave, that changes only for the pairs with one of those:
    /// pulls inside the old group must come back, and those inside the new one must go.
    fn count_changed_pulls(&self, bodies: &[usize], was: &[bool], now: &[bool], pulls: &mut [Vector]) {
        let mut done = vec![false; bodies.len()]; // so that a pair counts once if both have changed
        for a in (0..bodies.len()).filter(|&a| now[a] != was[a]) {
            done[a] = true;
            for b in 0..bodies.len() {
                let (before, after, i, j) = (was[a] && was[b], now[a] && now[b], bodies[a], bodies[b]);
                if before == after || done[b] || !self.pull_on_each_other(i, j) {
                    continue;
                }
                let pull = if before { self.far_pull(i, j) } else { -self.far_pull(i, j) };
                let apart = subtract(self.position[j], self.position[i]);
                pulls[a] = along(pulls[a], pull * self.mass[j], apart);
                pulls[b] = along(pulls[b], -pull * self.mass[i], apart);
            }
        }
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
        for i in 0..self.count() {
            self.ring[i] = if self.inner[i] { self.ring[i].max(1) } else { 0 };
        }
        // All of it on one thread of the pool, which hands out parts to the others. Calling them from outside takes longer than the work for a few planets.
        rayon::scope(|_| self.move_ring(1, years, self.short_steps, outside))
    }

    fn from_ring(&self, ring: u8) -> Vec<usize> {
        (0..self.count()).filter(|&i| self.ring[i] >= ring).collect()
    }

    /// Two steps for this ring and those inside it, but for each of its own steps the next ring takes two, and so on until `finest` steps make up the `years`.
    fn move_ring(&mut self, ring: u8, years: f64, finest: usize, outside: Vector) -> Vector {
        let mut bodies = self.from_ring(ring);
        if bodies.is_empty() {
            return [0.0; 3];
        }
        let steps = if self.rings { finest.min(2) } else { finest };
        let (short, finer) = (years / steps as f64, finest / steps);
        let edge = if finer > 1 { self.distance_of_round(ROUND_IN_RING * short) } else { 0.0 };
        // Two light bodies pull on each other in every 4th short step, and then 4 times as much, as everywhere (gravity.rs). Rounded to a power of two, so that
        // it fits into the number of short steps. The graphics card does not need this short cut.
        let every = (1 << self.settings.light_pulls_every.ilog2()).min(steps);
        let light_weight = |step: usize| if step % every == 0 { every as f64 } else { 0.0 };
        let deeper = |sim: &Sim, bodies: &[usize]| -> Vec<bool> { bodies.iter().map(|&i| edge > 0.0 && sim.ring[i] > ring).collect() };
        let mut inside = deeper(self, &bodies);
        let clock = Instant::now();
        let (mut nearby, mut pulls) = self.look_around(&bodies, &inside, short, light_weight(0));
        self.seconds.gravity += clock.elapsed().as_secs_f64();
        let mut star = [0.0; 3];
        for step in 1..=steps {
            if edge > 0.0 {
                let now = self.choose_ring(&bodies, &inside, &nearby, edge, short);
                self.count_changed_pulls(&bodies, &inside, &now, &mut pulls);
                for (&i, &now) in bodies.iter().zip(&now) {
                    self.ring[i] = if now { self.ring[i].max(ring + 1) } else { ring };
                }
            } else {
                bodies.iter().for_each(|&i| self.ring[i] = ring);
            }
            self.push_inner(&bodies, &pulls, short / 2.0);
            let (own, inner): (Vec<usize>, Vec<usize>) = bodies.iter().partition(|&&i| self.ring[i] == ring);
            nearby.retain(|&(i, j)| self.ring[i] == ring && self.ring[j] == ring);
            own.iter().for_each(|&i| self.previous[i] = self.position[i]);
            let first_half = self.moves_star(&inner, short / 2.0);
            self.star_moved(&own, first_half);
            let before = self.momentum_of(&own);
            star = along(star, 0.5, self.moves_star(&own, short));
            self.move_all(short, &own, &nearby, outside);
            star = along(star, 0.5, self.moves_star(&own, short));
            let average = along(before, 0.5, subtract(self.momentum_of(&own), before));

            let clock = Instant::now();
            self.collide(&nearby);
            self.fall_into_star(ring, short);
            self.seconds.collisions += clock.elapsed().as_secs_f64();
            if edge > 0.0 {
                let by_inner = self.move_ring(ring + 1, short, finer, along(outside, 1.0, average));
                let own: Vec<usize> = (0..self.count()).filter(|&i| self.ring[i] == ring).collect();
                self.star_moved(&own, subtract(by_inner, first_half));
                star = along(star, 1.0, by_inner);
            }

            bodies = self.from_ring(ring);
            inside = deeper(self, &bodies);
            let clock = Instant::now();
            (nearby, pulls) = self.look_around(&bodies, &inside, short, light_weight(step));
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
