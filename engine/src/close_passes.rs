//! Bodies that pass close to each other. Their pull changes too fast for one push per step, so they are moved together in as
//! many small steps as it takes, feeling the star and each other at the same time (Chambers 1999, MNRAS 304, 793).
use crate::gravity::close_share;
use crate::pairs::{Box2, closest_approach, find_pairs, touched};
use crate::settings::*;
use crate::sim::{BATCH, Sim};
use crate::vectors::*;
use rayon::prelude::*;

/// Largest error allowed in one small step.
const TOLERANCE: f64 = 1e-10;
/// How close two bodies must get to count as passing, in close distances, and the same for the list made in advance (`find_nearby`).
const MARGIN: f64 = 1.2;
const LOOK_AHEAD: f64 = 1.3;
/// Position and velocity of one body.
type Numbers = [f64; 6];

/// A planet heavier than this many star masses (one Earth), on an orbit stretched at least this much, that is now where one round on a circle takes fewer steps
/// than this, is moved in small steps too, together with the star's own motion. With usual steps that is within 0.6 AU of a Sun. PHYSICS.md explains why
/// ("Close to the star"). Not those on rounder orbits: the small steps lose a little energy each time, and in a million years a planet that never leaves would sink.
const HEAVY: f64 = 3e-6;
pub const STRETCHED: f64 = 0.3;
const FEW_STEPS: f64 = 46.5;

/// Bodies that must be moved together, because each passes close to at least one other, or because they are heavy and near the star.
#[derive(Default)]
pub struct Group {
    pub bodies: Vec<usize>,
    pub near_star: bool,
    pairs: Vec<Pair>,
}
struct Pair {
    first: usize, // place of each body in the list of the group
    second: usize,
    first_mass: f64,
    second_mass: f64,
    near: f64,
    touching: f64, // the two radii together
}

/// Where one body was as seen from another, at the start and the end of the short time in which they touched.
pub type Touch = (Vector, Vector);

impl Sim {
    /// Two bodies are close within 3 Hill radii. Inside about one, they pull on each other more than the star separates them.
    pub fn close_distance(&self, i: usize, j: usize) -> f64 {
        let from_star = (length(self.position[i]) + length(self.position[j])) / 2.0;
        3.0 * ((self.mass[i] + self.mass[j]) / (3.0 * self.star_mass)).cbrt() * from_star
    }

    /// A box for each body, wide enough that two boxes overlap if the bodies may get within `LOOK_AHEAD` times their close distance
    /// during the next `years`, and at least `room` wide on every side. With `reach` for each body the sum is always enough:
    /// the close distance depends on the masses and distances of both, and one body cannot be much farther out than the other.
    /// Two bodies too light to pull on each other (`pulls_from`) only matter if they touch. So such a body gets just its `room`, and the
    /// others get enough reach for both. That keeps the many small boxes small.
    fn reach_boxes(&self, bodies: &[usize], years: f64, room: &[f64]) -> Vec<Box2> {
        let hill = |mass: f64| LOOK_AHEAD * 3.0 * (mass / (3.0 * self.star_mass)).cbrt();
        let widest = hill(self.mass.iter().copied().fold(0.0, f64::max));
        let lightest = self.pulls_from();
        let one = |(&i, &room): (&usize, &f64)| {
            let (p, v) = (self.position[i], self.velocity[i]);
            let hills = if self.mass[i] < lightest { 0.0 } else { hill(self.mass[i]) + hill(lightest) };
            let reach =
                if hills == 0.0 { 0.0 } else { (1.0 + 1e-9) * (hills * length(p) + 2.0 * widest * years * length(v)) / (1.0 - widest) };
            let wide = if widest < 0.9 { reach.max(room) } else { 1e300 };
            Box2::around([p[0], p[1]], [p[0] + years * v[0], p[1] + years * v[1]], wide)
        };
        bodies.par_iter().zip(room).with_min_len(BATCH).map(one).collect()
    }

    /// The shortest distance between two bodies during the next `years`, if both go straight on.
    fn closest(&self, i: usize, j: usize, years: f64) -> f64 {
        let apart = subtract(self.position[j], self.position[i]);
        let speed = subtract(self.velocity[j], self.velocity[i]);
        length(closest_approach(apart, speed, years))
    }

    /// Lists the pairs that may pass close to each other or touch in the next step. Until then, the pulls and the gas still change the
    /// velocities and masses a little, so this looks somewhat wider than `find_groups` and `find_hits`, which then pick from this list.
    /// Only among `bodies`, whose numbers must go up.
    pub fn find_nearby(&self, bodies: &[usize], years: f64) -> Vec<(usize, usize)> {
        // For this moment the bodies are taken to go straight on. In truth their orbits bend, and near the star that is a lot: by this much.
        let bend = |i: usize| G * self.star_mass / dot(self.position[i], self.position[i]) * years * years / 2.0;
        let room: Vec<f64> = bodies.par_iter().with_min_len(BATCH).map(|&i| LOOK_AHEAD * (self.radius(self.mass[i]) + bend(i))).collect();
        let boxes = self.reach_boxes(bodies, years, &room);
        crate::probe::add("nearby: calls (count/1000)", 1e-3);
        let pairs = find_pairs(&boxes, |a, b| {
            let (i, j) = (bodies[a], bodies[b]);
            let closest = self.closest(i, j, years);
            closest < room[a] + room[b] || (self.pull_on_each_other(i, j) && closest < LOOK_AHEAD * self.close_distance(i, j))
        });
        crate::probe::add("nearby: pairs found (count/1000)", pairs.len() as f64 / 1e3);
        pairs.into_iter().map(|(a, b)| (bodies[a], bodies[b])).collect()
    }

    /// The same near the star, where paths bend so much that a box around a straight one takes in half the inner disk. But two bodies can only meet if their
    /// distances from the star do, so here they are put in the order of that, and each is compared with those that follow until one is too far out.
    pub fn find_nearby_star(&self, bodies: &[usize], years: f64) -> Vec<(usize, usize)> {
        struct Ring {
            from: f64,
            to: f64,
            reach: f64,
            body: usize,
        }
        let ring = |&i: &usize| {
            let distance = length(self.position[i]);
            let reach = self.radial_reach(i, distance, years);
            Ring { from: distance - reach, to: distance + reach, reach: 1.1 * self.reach(i), body: i }
        };
        let mut rings: Vec<Ring> = bodies.par_iter().with_min_len(BATCH).map(ring).collect();
        rings.par_sort_unstable_by(|a, b| a.from.total_cmp(&b.from).then(a.body.cmp(&b.body)));
        let bend = |i: usize| G * self.star_mass / dot(self.position[i], self.position[i]) * years * years / 2.0;
        let room: Vec<f64> = rings.iter().map(|r| LOOK_AHEAD * (self.radius(self.mass[r.body]) + bend(r.body))).collect();
        let of_one = |a: usize| {
            let (rings, room) = (&rings, &room);
            let near = move |&b: &usize| {
                let (i, j) = (rings[a].body, rings[b].body);
                let apart = subtract(self.position[j], self.position[i]);
                let closest = closest_approach(apart, subtract(self.velocity[j], self.velocity[i]), years);
                let squared = dot(closest, closest);
                // Most are out of reach. That is quick to see, and saves the cube root in `close_distance`.
                if squared > (room[a] + room[b]).max(rings[a].reach + rings[b].reach).powi(2) {
                    return false;
                }
                let closest = squared.sqrt();
                closest < room[a] + room[b] || (self.pull_on_each_other(i, j) && closest < LOOK_AHEAD * self.close_distance(i, j))
            };
            let pair = move |b: usize| (rings[a].body.min(rings[b].body), rings[a].body.max(rings[b].body));
            (a + 1..rings.len()).take_while(move |&b| rings[b].from <= rings[a].to).filter(near).map(pair)
        };
        let mut found: Vec<(usize, usize)> = (0..rings.len()).into_par_iter().with_min_len(32).flat_map_iter(of_one).collect();
        found.sort_unstable();
        found
    }

    /// How far a body reaches to be close to another one, if that reaches as far as it does itself.
    pub fn reach(&self, i: usize) -> f64 {
        LOOK_AHEAD * (3.0 * self.hill_radius(i) + self.radius(self.mass[i]))
    }

    /// Finds all of these bodies that a step along an orbit is not good enough for. At most one group is near the star: all heavy planets
    /// there are in it, because each of them moves the star, and so the others.
    pub fn find_groups(&self, years: f64, bodies: &[usize], nearby: &[(usize, usize)]) -> Vec<Group> {
        let near =
            |&(i, j): &(usize, usize)| self.pull_on_each_other(i, j) && self.closest(i, j, years) < MARGIN * self.close_distance(i, j);
        let passes: Vec<(usize, usize)> = nearby.par_iter().with_min_len(BATCH).copied().filter(near).collect();

        let heavy = HEAVY * self.star_mass;
        let near = self.distance_of_round(FEW_STEPS * years.min(self.settings.dt));
        let candidates: Vec<usize> = bodies.iter().copied().filter(|&i| self.mass[i] > heavy && length(self.position[i]) < near).collect();
        let near_star = if candidates.is_empty() {
            candidates
        } else {
            let star_velocity = self.star_velocity();
            candidates.into_iter().filter(|&i| self.orbit_from(i, star_velocity).stretch > STRETCHED).collect()
        };
        self.make_groups(&passes, near_star)
    }

    /// Moves the bodies of these groups. Also notes in `passes` which of them touched. Bodies pull each other into a curve, so in
    /// one step they can swing round each other and apart again. A straight line from start to end would miss such a hit, or show
    /// one where there was none. `others` is the momentum of the bodies outside the group, where that counts in small steps too.
    pub fn move_groups(&mut self, groups: &[Group], years: f64, others: Vector) {
        // Each group is independent of the others, so the processor threads can share them out.
        let moved: Vec<(Vec<Numbers>, Vec<Option<Touch>>)> =
            groups.par_iter().with_max_len(8).map(|group| self.move_group(group, years, others)).collect();
        for (group, (numbers, touches)) in groups.iter().zip(moved) {
            let bodies = &group.bodies;
            self.passes.extend(group.pairs.iter().zip(touches).map(|(pair, touch)| (bodies[pair.first], bodies[pair.second], touch)));
            for (&i, n) in bodies.iter().zip(numbers) {
                self.position[i] = [n[0], n[1], n[2]];
                self.velocity[i] = [n[3], n[4], n[5]];
            }
        }
    }

    /// If A passes B and B passes C, then A, B and C are one group.
    fn make_groups(&self, passes: &[(usize, usize)], near_star: Vec<usize>) -> Vec<Group> {
        if passes.is_empty() && near_star.is_empty() {
            return Vec::new();
        }
        // Every body points at another one of its group, and the last one in the chain, the leader, points at itself.
        fn leader(points_at: &mut [usize], mut i: usize) -> usize {
            while points_at[i] != i {
                points_at[i] = points_at[points_at[i]]; // a shortcut for the next time
                i = points_at[i];
            }
            i
        }
        let mut points_at: Vec<usize> = (0..self.count()).collect();
        let mut grouped = vec![false; self.count()];
        near_star.iter().for_each(|&i| grouped[i] = true);
        for (i, j) in passes.iter().copied().chain(near_star.windows(2).map(|two| (two[0], two[1]))) {
            let (a, b) = (leader(&mut points_at, i), leader(&mut points_at, j));
            points_at[a] = b;
            (grouped[i], grouped[j]) = (true, true);
        }

        let mut groups: Vec<Group> = Vec::new();
        let mut group_of_leader = vec![None; self.count()];
        let mut place = vec![0; self.count()]; // of a body in the list of its group
        for i in (0..self.count()).filter(|&i| grouped[i]) {
            let number = *group_of_leader[leader(&mut points_at, i)].get_or_insert_with(|| {
                groups.push(Group::default());
                groups.len() - 1
            });
            place[i] = groups[number].bodies.len();
            groups[number].bodies.push(i);
        }
        for &(i, j) in passes {
            let number = group_of_leader[leader(&mut points_at, i)].unwrap();
            let near = self.close_distance(i, j);
            let touching = self.radius(self.mass[i]) + self.radius(self.mass[j]);
            let pair = Pair { first: place[i], second: place[j], first_mass: self.mass[i], second_mass: self.mass[j], near, touching };
            groups[number].pairs.push(pair);
        }
        if let Some(&i) = near_star.first() {
            groups[group_of_leader[leader(&mut points_at, i)].unwrap()].near_star = true;
        }
        groups.sort_by_key(|group| std::cmp::Reverse(group.pairs.len())); // the longest job first, so no thread is left with it
        groups
    }

    /// Returns where each body ends up, and for each pair whether it touched.
    fn move_group(&self, group: &Group, years: f64, others: Vector) -> (Vec<Numbers>, Vec<Option<Touch>>) {
        let together = |&i: &usize| {
            let (p, v) = (self.position[i], self.velocity[i]);
            [p[0], p[1], p[2], v[0], v[1], v[2]]
        };
        let start = group.bodies.iter().map(together).collect();
        let star = G * self.star_mass;
        let softening = self.settings.softening;
        let masses: Vec<f64> = group.bodies.iter().map(|&i| self.mass[i]).collect();
        // How fast each number is changing: a position by the velocity, and a velocity by the pulls.
        let find_change = |now: &[Numbers], change: &mut [Numbers]| {
            // Positions are measured from the star. When that moves one way, everything seems to move the other way.
            let momentum = now.iter().zip(&masses).fold(others, |sum, (n, &mass)| along(sum, mass, [n[3], n[4], n[5]]));
            let drift = momentum.map(|p| p / self.star_mass);
            for (now, change) in now.iter().zip(change.iter_mut()) {
                let squared = now[0] * now[0] + now[1] * now[1] + now[2] * now[2];
                let strength = -star / (squared * squared.sqrt());
                for k in 0..3 {
                    change[k] = now[3 + k] + drift[k];
                    change[3 + k] = strength * now[k];
                }
            }
            for &Pair { first, second, first_mass, second_mass, near, .. } in &group.pairs {
                let apart = apart(now, first, second);
                let distance = length(apart);
                if distance >= near {
                    continue;
                }
                let squared = distance * distance + softening * softening;
                let strength = close_share(distance, near) * G / (squared * squared.sqrt());
                for k in 0..3 {
                    change[first][3 + k] += strength * second_mass * apart[k];
                    change[second][3 + k] -= strength * first_mass * apart[k];
                }
            }
        };
        let mut touches = vec![None; group.pairs.len()];
        let end = small_steps(start, years, find_change, |before, after| {
            for (touch, pair) in touches.iter_mut().zip(&group.pairs) {
                let (from, to) = (apart(before, pair.first, pair.second), apart(after, pair.first, pair.second));
                let closing_in = dot(from, subtract(to, from)) < 0.0;
                if touch.is_none() && closing_in && touched(from, to, pair.touching) {
                    *touch = Some((from, to));
                }
            }
        });
        (end, touches)
    }
}

/// From one body of a group to another.
fn apart(now: &[Numbers], first: usize, second: usize) -> Vector {
    let (a, b) = (&now[first], &now[second]);
    [b[0] - a[0], b[1] - a[1], b[2] - a[2]]
}

// Runge-Kutta-Fehlberg: each small step tries out the changes at 6 moments and mixes them, by the weights in these tables.
#[rustfmt::skip]
const TRIES: [[f64; 5]; 6] = [
    [0.0; 5],
    [1.0 / 4.0, 0.0, 0.0, 0.0, 0.0],
    [3.0 / 32.0, 9.0 / 32.0, 0.0, 0.0, 0.0],
    [1932.0 / 2197.0, -7200.0 / 2197.0, 7296.0 / 2197.0, 0.0, 0.0],
    [439.0 / 216.0, -8.0, 3680.0 / 513.0, -845.0 / 4104.0, 0.0],
    [-8.0 / 27.0, 2.0, -3544.0 / 2565.0, 1859.0 / 4104.0, -11.0 / 40.0],
];
const BEST: [f64; 6] = [16.0 / 135.0, 0.0, 6656.0 / 12825.0, 28561.0 / 56430.0, -9.0 / 50.0, 2.0 / 55.0];
const ROUGH: [f64; 6] = [25.0 / 216.0, 0.0, 1408.0 / 2565.0, 2197.0 / 4104.0, -1.0 / 5.0, 0.0];

/// Follows `now` over the given time in small steps. `find_change(numbers, change)` says how fast each number is changing.
/// Two mixtures, one better than the other, show how large the error is.
/// If it is too large the step is done again with a shorter one; if it is small, the next step is longer.
/// `look(before, after)` gets to see the numbers at both ends of every small step.
fn small_steps(
    mut now: Vec<Numbers>,
    years: f64,
    find_change: impl Fn(&[Numbers], &mut [Numbers]),
    mut look: impl FnMut(&[Numbers], &[Numbers]),
) -> Vec<Numbers> {
    let bodies = now.len();
    let mut change: [Vec<Numbers>; 6] = std::array::from_fn(|_| vec![[0.0; 6]; bodies]);
    let mut trial = now.clone();
    let (mut done, mut step) = (0.0, years); // most passes are gentle enough to be done in one go
    while done < years * (1.0 - 1e-12) {
        step = f64::min(step, years - done);
        find_change(&now, &mut change[0]);
        for (t, weights) in TRIES.iter().enumerate().skip(1) {
            for i in 0..bodies {
                let mix = mixture(&change[..t], i, weights);
                trial[i] = std::array::from_fn(|k| now[i][k] + step * mix[k]);
            }
            find_change(&trial, &mut change[t]);
        }
        let mut error: f64 = 0.0;
        for i in 0..bodies {
            let (best, rough) = (mixture(&change, i, &BEST), mixture(&change, i, &ROUGH));
            for k in 0..6 {
                trial[i][k] = now[i][k] + step * best[k];
                error = error.max((step * (best[k] - rough[k])).abs() / (1.0 + trial[i][k].abs()));
            }
        }
        let shortest = step < years * 1e-6; // go on anyway, or it would never end
        if error <= TOLERANCE || shortest {
            look(&now, &trial);
            done += step;
            now.copy_from_slice(&trial);
        }
        step *= (0.9 * (TOLERANCE / error.max(1e-30)).powf(0.2)).clamp(0.1, 4.0);
    }
    now
}

/// The changes of one body, mixed by these weights.
fn mixture(change: &[Vec<Numbers>], body: usize, weights: &[f64]) -> Numbers {
    let mut mix = [0.0; 6];
    for (change, weight) in change.iter().zip(weights) {
        for k in 0..6 {
            mix[k] += weight * change[body][k];
        }
    }
    mix
}
