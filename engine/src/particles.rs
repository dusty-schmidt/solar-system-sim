//! Light particles: rubble that feels the star and every body, but pulls on nothing. That makes thousands of them cheap.
//! Each stands for a small mass of solids. A body that touches one takes it in, and so does the star. Particles that touch
//! stick together, and such a clump becomes a full body, with gravity of its own, when there is room for one.
use crate::close_passes::small_steps;
use crate::disk::{Random, place};
use crate::gravity::close_share;
use crate::history::Birth;
use crate::materials::{Matter, solids_at};
use crate::orbits::move_along_orbit;
use crate::pairs::{Box2, closest_approach, find_pairs, find_visitors};
use crate::settings::*;
use crate::sim::{BATCH, Sim, keep_rest};
use crate::vectors::*;
use rayon::prelude::*;

/// One entry per particle in each list, as for the bodies in sim.rs.
#[derive(Default)]
pub struct Particles {
    pub position: Vec<Vector>,
    pub velocity: Vec<Vector>,
    pub mass: Vec<f64>,
    pub matter: Vec<Matter>,
    pub pieces: Vec<f64>, // how many of the first particles are in it
    pub born: Vec<f64>,   // distance from the star where it started; for a clump the average
    pub pull: Vec<Vector>,
    pub previous: Vec<Vector>,

    pub hit_body: f64, // first particles gone into bodies, into the star, and into new bodies
    pub hit_star: f64,
    pub promoted: f64,
    pub new_bodies: usize,
    order: Vec<u32>,                   // from left to right, for the search in pairs.rs
    passes: Vec<(usize, usize, bool)>, // close passes of a particle and a body in this step, and whether they touched
}

/// What becomes of a particle after a step.
#[derive(Clone, Copy, PartialEq)]
enum Fate {
    Stays,
    IntoBody(usize),
    IntoStar,
    Merged, // into another particle
    NewBody,
}

impl Particles {
    pub fn add(&mut self, position: Vector, velocity: Vector, mass: f64, matter: Matter, pieces: f64, born: f64) {
        self.position.push(position);
        self.velocity.push(velocity);
        self.mass.push(mass);
        self.matter.push(matter);
        self.pieces.push(pieces);
        self.born.push(born);
        self.pull.push([0.0; 3]);
        self.previous.push(position);
    }

    pub fn count(&self) -> usize {
        self.position.len()
    }

    fn remove(&mut self, gone: &[bool]) {
        keep_rest(&mut self.position, gone);
        keep_rest(&mut self.velocity, gone);
        keep_rest(&mut self.mass, gone);
        keep_rest(&mut self.matter, gone);
        keep_rest(&mut self.pieces, gone);
        keep_rest(&mut self.born, gone);
        keep_rest(&mut self.pull, gone);
        keep_rest(&mut self.previous, gone);
    }
}

impl Sim {
    /// The starting ring. It has random numbers of its own, so the bodies start in the same places with or without it.
    pub fn add_particles(&mut self) {
        let s = self.settings.clone();
        let mut random = Random::new((s.seed as i64 as i32 ^ 0x5bd1e995) as f64);
        let star_velocity = self.star_velocity();
        for _ in 0..s.particles {
            let start = place(&s, s.particle_in, s.particle_out, &mut random);
            let matter = solids_at(&s, start.distance, s.particle_mass());
            self.particles.add(start.position, along(start.velocity, 1.0, star_velocity), s.particle_mass(), matter, 1.0, start.distance);
        }
    }

    /// Moves the particles over the same time as the bodies, which have moved already: `before` is where they were.
    /// A particle about to pass close to some bodies takes small steps along the paths of those bodies.
    pub fn move_particles(&mut self, before: &Sources, years: f64) {
        let star = G * self.star_mass;
        let p = &self.particles;
        let fastest = p.velocity.iter().map(|v| length(*v)).fold(0.0, f64::max);
        // The close distance is this factor times (distance of the particle + distance of the body) from the star.
        let factor: Vec<f64> = self.mass.iter().map(|m| close_factor(*m, self.star_mass)).collect();
        let reach = |j: usize| {
            let wide = 1.2 * factor[j];
            if wide > 0.9 {
                return f64::INFINITY;
            }
            let moved = years * (fastest + length(before.velocity[j]));
            (1.0 + 1e-9) * (2.0 * wide * length(before.position[j]) + moved) / (1.0 - wide)
        };
        let ranges: Vec<(f64, f64)> =
            (0..self.count()).map(|j| (before.position[j][0] - reach(j), before.position[j][0] + reach(j))).collect();
        let mut order = std::mem::take(&mut self.particles.order);
        let p = &self.particles;
        let passes = find_visitors(&p.position, &ranges, &mut order, |i, j| {
            let apart = subtract(before.position[j], p.position[i]);
            let speed = subtract(before.velocity[j], p.velocity[i]);
            let near = factor[j] * (length(p.position[i]) + length(before.position[j]));
            (length(closest_approach(apart, speed, years)) < 1.2 * near).then_some(near)
        });

        let path = |j: usize| Path::new(before.position[j], before.velocity[j], self.position[j], self.velocity[j], star, years);
        let softening = self.settings.softening;
        let size: Vec<f64> = self.mass.iter().map(|m| self.radius(*m)).collect();
        let radius = self.particle_radii();
        let moved: Vec<(Vector, Vector, Vec<(usize, usize, bool)>)> = (0..p.count())
            .into_par_iter()
            .with_min_len(BATCH)
            .map(|i| {
                let (mut position, mut velocity) = (p.position[i], p.velocity[i]);
                let first = passes.partition_point(|pass| pass.0 < i);
                let mine = passes[first..].iter().take_while(|pass| pass.0 == i);
                let bodies: Vec<(Path, f64, f64, usize)> = mine.map(|&(_, j, near)| (path(j), near, G * self.mass[j], j)).collect();
                if bodies.is_empty() {
                    move_along_orbit(&mut position, &mut velocity, star, years);
                    return (position, velocity, Vec::new());
                }
                let start = position.into_iter().chain(velocity).collect();
                let find_change = |now: &[f64], time: f64, change: &mut [f64]| {
                    let here = [now[0], now[1], now[2]];
                    let mut pull = here.map(|x| -star / length(here).powi(3) * x);
                    for (path, near, strength, _) in &bodies {
                        let apart = subtract(path.at(time / years), here);
                        let distance = length(apart);
                        let softened = distance * distance + softening * softening;
                        pull = along(pull, close_share(distance, *near) * strength / softened.powf(1.5), apart);
                    }
                    change[..3].copy_from_slice(&now[3..]);
                    change[3..].copy_from_slice(&pull);
                };
                // As in close_passes.rs, look for hits in every small step.
                let mut seen: Vec<(usize, usize, bool)> = bodies.iter().map(|body| (i, body.3, false)).collect();
                let end = small_steps(start, years, find_change, |before, after, from, to| {
                    for ((path, _, _, j), (_, _, touching)) in bodies.iter().zip(&mut seen) {
                        let apart = |now: &[f64], time: f64| subtract(path.at(time / years), [now[0], now[1], now[2]]);
                        *touching |= touched(apart(before, from), apart(after, to), size[*j] + radius[i]);
                    }
                });
                ([end[0], end[1], end[2]], [end[3], end[4], end[5]], seen)
            })
            .collect();
        self.particles.order = order;
        self.particles.passes.clear();
        for (i, (position, velocity, seen)) in moved.into_iter().enumerate() {
            self.particles.position[i] = position;
            self.particles.velocity[i] = velocity;
            self.particles.passes.extend(seen);
        }
    }

    /// Without clumping, particles are points.
    fn particle_radii(&self) -> Vec<f64> {
        self.particles.mass.iter().map(|m| if self.settings.clumping { self.radius(*m) } else { 0.0 }).collect()
    }

    /// After they have moved: bodies and the star take in the particles they touch, particles merge, and clumps become bodies.
    pub fn particle_contacts(&mut self) {
        let radius = self.particle_radii();
        let mut fate = vec![Fate::Stays; self.particles.count()];
        for (i, j) in self.particles_touching_bodies(&radius) {
            if fate[i] == Fate::Stays {
                fate[i] = Fate::IntoBody(j);
            }
        }
        for (i, position) in self.particles.position.iter().enumerate() {
            if fate[i] == Fate::Stays && length(*position) < self.settings.accrete_radius {
                fate[i] = Fate::IntoStar;
            }
        }
        if self.settings.clumping {
            self.clump(&radius, &mut fate);
        }
        if fate.iter().all(|f| *f == Fate::Stays) {
            return;
        }
        self.hand_over(&fate);
        let gone: Vec<bool> = fate.iter().map(|f| *f != Fate::Stays).collect();
        self.particles.remove(&gone);
        self.changes += 1;
    }

    fn particles_touching_bodies(&mut self, radius: &[f64]) -> Vec<(usize, usize)> {
        let mut order = std::mem::take(&mut self.particles.order);
        let p = &self.particles;
        let widest = radius.iter().copied().fold(0.0, f64::max);
        let moved = (0..p.count()).map(|i| (p.position[i][0] - p.previous[i][0]).abs()).fold(0.0, f64::max);
        let size: Vec<f64> = self.mass.iter().map(|m| self.radius(*m)).collect();
        let range = |j: usize| {
            let room = size[j] + widest + moved + (self.position[j][0] - self.previous[j][0]).abs();
            (self.position[j][0] - room, self.position[j][0] + room)
        };
        let ranges: Vec<(f64, f64)> = (0..self.count()).map(range).collect();
        let hits = find_visitors(&p.position, &ranges, &mut order, |i, j| {
            let (start, end) = (subtract(self.previous[j], p.previous[i]), subtract(self.position[j], p.position[i]));
            let passed_close = || p.passes.binary_search_by_key(&(i, j), |pass| (pass.0, pass.1)).is_ok();
            (touched(start, end, size[j] + radius[i]) && !passed_close()).then_some(())
        });
        self.particles.order = order;
        let mut all: Vec<(usize, usize)> = hits.into_iter().map(|(i, j, _)| (i, j)).collect();
        all.extend(self.particles.passes.iter().filter(|pass| pass.2).map(|pass| (pass.0, pass.1)));
        all.sort_unstable();
        all
    }

    /// Particles that touch always stick together. The heavier one stays and takes in the other.
    fn clump(&mut self, radius: &[f64], fate: &mut [Fate]) {
        let p = &mut self.particles;
        let path = |i: usize| Box2::around([p.previous[i][0], p.previous[i][1]], [p.position[i][0], p.position[i][1]], radius[i]);
        let boxes: Vec<Box2> = (0..p.count()).map(path).collect();
        let hits = find_pairs(&boxes, &mut Vec::new(), |i, j| {
            let (start, end) = (subtract(p.previous[j], p.previous[i]), subtract(p.position[j], p.position[i]));
            touched(start, end, radius[i] + radius[j]).then_some(())
        });
        for (a, b, _) in hits {
            if fate[a] != Fate::Stays || fate[b] != Fate::Stays {
                continue;
            }
            let (i, j) = if p.mass[a] >= p.mass[b] { (a, b) } else { (b, a) };
            let total = p.mass[i] + p.mass[j];
            let share = if total > 0.0 { p.mass[j] / total } else { 0.5 };
            p.position[i] = along(p.position[i], share, subtract(p.position[j], p.position[i]));
            p.velocity[i] = along(p.velocity[i], share, subtract(p.velocity[j], p.velocity[i]));
            p.born[i] += share * (p.born[j] - p.born[i]);
            p.mass[i] = total;
            p.pieces[i] += p.pieces[j];
            let matter = p.matter[j];
            p.matter[i] += matter;
            fate[j] = Fate::Merged;
        }

        // Clumps become bodies, heaviest first, while there are fewer bodies than at the start. That keeps the run quick.
        let room = self.settings.n.saturating_sub(self.position.len());
        let mut clumps: Vec<usize> = (0..fate.len()).filter(|&i| fate[i] == Fate::Stays && p.pieces[i] > 1.0).collect();
        clumps.sort_by(|&a, &b| p.mass[b].total_cmp(&p.mass[a]).then(a.cmp(&b)));
        for &i in clumps.iter().take(room) {
            fate[i] = Fate::NewBody;
        }
    }

    /// Gives the mass and momentum of particles to the bodies and the star. The books count only those, so for them it comes from outside.
    fn hand_over(&mut self, fate: &[Fate]) {
        let mut involved: Vec<usize> = fate.iter().filter_map(|f| if let Fate::IntoBody(j) = f { Some(*j) } else { None }).collect();
        involved.sort_unstable();
        involved.dedup();
        let before = self.energy_and_spin_of(&involved);
        let old_count = self.count();
        let mut gained = [0.0; 3]; // momentum
        for (i, fate) in fate.iter().enumerate() {
            let p = &self.particles;
            let (position, velocity, mass, pieces, born) = (p.position[i], p.velocity[i], p.mass[i], p.pieces[i], p.born[i]);
            let matter = p.matter[i];
            match *fate {
                Fate::Stays | Fate::Merged => continue,
                Fate::IntoBody(j) => {
                    self.particles.hit_body += pieces;
                    let share = mass / (self.mass[j] + mass);
                    self.position[j] = along(self.position[j], share, subtract(position, self.position[j]));
                    self.velocity[j] = along(self.velocity[j], share, subtract(velocity, self.velocity[j]));
                    self.mass[j] += mass;
                    self.matter[j] += matter;
                    if mass > 0.0 {
                        self.history.sweep(self.id[j], born, mass, pieces);
                    }
                }
                Fate::IntoStar => {
                    self.particles.hit_star += pieces;
                    let share = mass / (self.star_mass + mass);
                    self.star_mass += mass;
                    self.shift(position.map(|x| -share * x));
                }
                Fate::NewBody => {
                    if self.particles.new_bodies == 0 {
                        self.event("First new body made of clumped light particles".to_string());
                    }
                    self.particles.promoted += pieces;
                    self.particles.new_bodies += 1;
                    let id = self.next_id();
                    self.history.born.insert(id, Birth::Clump(length(position), mass, pieces, born));
                    self.add_body(position, velocity, mass, matter, id);
                }
            }
            gained = along(gained, mass, velocity);
        }
        involved.extend(old_count..self.count());
        self.recentre(gained);
        self.explain_since(before, &involved);
    }
}

/// Positions and velocities of the bodies before they moved.
pub struct Sources {
    pub position: Vec<Vector>,
    pub velocity: Vec<Vector>,
}

/// 3 Hill radii of a body and a particle without mass, per AU of (distance of one + distance of the other).
pub fn close_factor(mass: f64, star_mass: f64) -> f64 {
    1.5 * (mass / (3.0 * star_mass)).cbrt()
}

/// Whether two things came closer than `reach`, when one moved in a straight line from `start` to `end` as seen from the other.
pub fn touched(start: Vector, end: Vector, reach: f64) -> bool {
    let closest = closest_approach(start, subtract(end, start), 1.0);
    dot(closest, closest) < reach * reach
}

/// The way a body went during a step: a curve with the right position, speed and pull of the star at both ends.
/// With 100 steps per orbit it is off by about 1e-12 of the distance.
struct Path([Vector; 6]);

impl Path {
    fn new(from: Vector, from_velocity: Vector, to: Vector, to_velocity: Vector, star: f64, years: f64) -> Path {
        let bend = |p: Vector| p.map(|x| -star / length(p).powi(3) * x * years * years);
        let (bend_from, bend_to) = (bend(from), bend(to));
        let mut curve = [[0.0; 3]; 6];
        for k in 0..3 {
            let (c0, c1, c2) = (from[k], years * from_velocity[k], bend_from[k] / 2.0);
            // What the first three terms still miss at the end, in position, speed and bend.
            let position = to[k] - c0 - c1 - c2;
            let speed = years * to_velocity[k] - c1 - 2.0 * c2;
            let bend = bend_to[k] - 2.0 * c2;
            let c3 = 10.0 * position - 4.0 * speed + bend / 2.0;
            let c4 = -15.0 * position + 7.0 * speed - bend;
            let c5 = 6.0 * position - 3.0 * speed + bend / 2.0;
            for (term, value) in [c0, c1, c2, c3, c4, c5].into_iter().enumerate() {
                curve[term][k] = value;
            }
        }
        Path(curve)
    }

    /// `part` runs from 0 at the start of the step to 1 at the end.
    fn at(&self, part: f64) -> Vector {
        self.0.iter().rev().fold([0.0; 3], |sum, term| along(*term, part, sum))
    }
}
