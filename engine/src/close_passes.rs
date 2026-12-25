//! Bodies that pass close to each other. Their pull changes too fast for one push per step, so they are moved together in as
//! many small steps as it takes, feeling the star and each other at the same time (Chambers 1999, MNRAS 304, 793).
use crate::gravity::close_share;
use crate::pairs::{Box2, closest_approach, find_pairs};
use crate::particles::touched;
use crate::settings::*;
use crate::sim::{BATCH, Sim};
use crate::vectors::*;
use rayon::prelude::*;

/// Largest error allowed in one small step.
const TOLERANCE: f64 = 1e-10;
/// Numbers per body in the lists of `Group`: position and velocity.
const NUMBERS: usize = 6;

/// Bodies that must be moved together, because each passes close to at least one other.
#[derive(Default)]
struct Group {
    bodies: Vec<usize>,
    pairs: Vec<Pair>,
}
struct Pair {
    first: usize, // where the numbers of each body start in the list of the group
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

    /// A box for each body, wide enough that two boxes overlap if the bodies may get within `scale` times their close
    /// distance during the next `years`. With `room` for each body the sum is always enough:
    /// the close distance depends on the masses and distances of both, and one body cannot be much farther out than the other.
    pub fn reach_boxes(&self, scale: f64, years: f64) -> Vec<Box2> {
        let hill = |mass: f64| scale * 3.0 * (mass / (3.0 * self.star_mass)).cbrt();
        let widest = hill(self.mass.iter().copied().fold(0.0, f64::max));
        let one = |i: usize| {
            let (p, v) = (self.position[i], self.velocity[i]);
            let room = (1.0 + 1e-9) * (hill(self.mass[i]) * length(p) + widest * years * length(v)) / (1.0 - widest);
            Box2::around([p[0], p[1]], [p[0] + years * v[0], p[1] + years * v[1]], if widest < 0.9 { room } else { 1e300 })
        };
        (0..self.count()).into_par_iter().with_min_len(BATCH).map(one).collect()
    }

    /// Moves all bodies that are about to pass close to another one. Returns a mark for each body: true if it was moved here.
    /// Also notes in `passes` which of them touched. Bodies pull each other into a curve, so in one step they can swing round each
    /// other and apart again. A straight line from start to end would miss such a hit, or show one where there was none.
    pub fn move_close_passes(&mut self, years: f64) -> Vec<bool> {
        let mut order = std::mem::take(&mut self.orders.close);
        let boxes = self.reach_boxes(1.2, years);
        let passes = find_pairs(&boxes, &mut order, |i, j| {
            let apart = subtract(self.position[j], self.position[i]);
            let speed = subtract(self.velocity[j], self.velocity[i]);
            let near = self.close_distance(i, j);
            (length(closest_approach(apart, speed, years)) < 1.2 * near).then_some(near)
        });
        self.orders.close = order;

        let mut passing = vec![false; self.count()];
        for &(i, j, _) in &passes {
            passing[i] = true;
            passing[j] = true;
        }
        let groups = self.make_groups(&passes, &passing);

        // Each group is independent of the others, so the processor threads can share them out.
        let moved: Vec<(Vec<f64>, Vec<Option<Touch>>)> =
            groups.par_iter().with_max_len(8).map(|group| self.move_group(group, years)).collect();
        self.passes.clear();
        for (group, (numbers, touches)) in groups.iter().zip(moved) {
            let body = |place: usize| group.bodies[place / NUMBERS];
            self.passes.extend(group.pairs.iter().zip(touches).map(|(pair, touch)| (body(pair.first), body(pair.second), touch)));
            for (&i, n) in group.bodies.iter().zip(numbers.chunks_exact(NUMBERS)) {
                self.position[i] = [n[0], n[1], n[2]];
                self.velocity[i] = [n[3], n[4], n[5]];
            }
        }
        self.passes.sort_unstable_by_key(|&(i, j, _)| (i, j));
        passing
    }

    /// If A passes B and B passes C, then A, B and C are one group.
    fn make_groups(&self, passes: &[(usize, usize, f64)], passing: &[bool]) -> Vec<Group> {
        // Every body points at another one of its group, and the last one in the chain, the leader, points at itself.
        fn leader(points_at: &mut [usize], mut i: usize) -> usize {
            while points_at[i] != i {
                points_at[i] = points_at[points_at[i]]; // a shortcut for the next time
                i = points_at[i];
            }
            i
        }
        let mut points_at: Vec<usize> = (0..self.count()).collect();
        for &(i, j, _) in passes {
            let (a, b) = (leader(&mut points_at, i), leader(&mut points_at, j));
            points_at[a] = b;
        }

        let mut groups: Vec<Group> = Vec::new();
        let mut group_of_leader = vec![None; self.count()];
        let mut place = vec![0; self.count()]; // where the numbers of a body start in the list of its group
        for i in (0..self.count()).filter(|&i| passing[i]) {
            let number = *group_of_leader[leader(&mut points_at, i)].get_or_insert_with(|| {
                groups.push(Group::default());
                groups.len() - 1
            });
            place[i] = NUMBERS * groups[number].bodies.len();
            groups[number].bodies.push(i);
        }
        for &(i, j, near) in passes {
            let number = group_of_leader[leader(&mut points_at, i)].unwrap();
            let touching = self.radius(self.mass[i]) + self.radius(self.mass[j]);
            let pair = Pair { first: place[i], second: place[j], first_mass: self.mass[i], second_mass: self.mass[j], near, touching };
            groups[number].pairs.push(pair);
        }
        groups.sort_by_key(|group| std::cmp::Reverse(group.pairs.len())); // the longest job first, so no thread is left with it
        groups
    }

    /// Returns the new position and velocity of each body, and for each pair whether it touched.
    fn move_group(&self, group: &Group, years: f64) -> (Vec<f64>, Vec<Option<Touch>>) {
        let start = group.bodies.iter().flat_map(|&i| self.position[i].into_iter().chain(self.velocity[i])).collect();
        let star = G * self.star_mass;
        let softening = self.settings.softening;
        // How fast each number is changing: a position by the velocity, and a velocity by the pulls.
        let find_change = |now: &[f64], _: f64, change: &mut [f64]| {
            for (now, change) in now.chunks_exact(NUMBERS).zip(change.chunks_exact_mut(NUMBERS)) {
                let squared = now[0] * now[0] + now[1] * now[1] + now[2] * now[2];
                let strength = -star / (squared * squared.sqrt());
                for k in 0..3 {
                    change[k] = now[3 + k];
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
                    change[first + 3 + k] += strength * second_mass * apart[k];
                    change[second + 3 + k] -= strength * first_mass * apart[k];
                }
            }
        };
        let mut touches = vec![None; group.pairs.len()];
        let end = small_steps(start, years, find_change, |before, after, _, _| {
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

/// From one body to another, in the list of a group.
fn apart(now: &[f64], first: usize, second: usize) -> Vector {
    [now[second] - now[first], now[second + 1] - now[first + 1], now[second + 2] - now[first + 2]]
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
/// When each of the tries is, as a part of the small step.
const MOMENTS: [f64; 6] = [0.0, 1.0 / 4.0, 3.0 / 8.0, 12.0 / 13.0, 1.0, 1.0 / 2.0];
const BEST: [f64; 6] = [16.0 / 135.0, 0.0, 6656.0 / 12825.0, 28561.0 / 56430.0, -9.0 / 50.0, 2.0 / 55.0];
const ROUGH: [f64; 6] = [25.0 / 216.0, 0.0, 1408.0 / 2565.0, 2197.0 / 4104.0, -1.0 / 5.0, 0.0];

/// Follows `now` over the given time in small steps. `find_change(numbers, time, change)` says how fast each number is changing.
/// Two mixtures, one better than the other, show how large the error is.
/// If it is too large the step is done again with a shorter one; if it is small, the next step is longer.
/// `look(before, after, from, to)` gets to see the numbers and the times at both ends of every small step.
pub fn small_steps(
    mut now: Vec<f64>,
    years: f64,
    find_change: impl Fn(&[f64], f64, &mut [f64]),
    mut look: impl FnMut(&[f64], &[f64], f64, f64),
) -> Vec<f64> {
    let size = now.len();
    let mut change = vec![vec![0.0; size]; 6];
    let mut trial = vec![0.0; size];
    let (mut done, mut step) = (0.0, years / 4.0);
    while done < years * (1.0 - 1e-12) {
        step = f64::min(step, years - done);
        find_change(&now, done, &mut change[0]);
        for t in 1..6 {
            for q in 0..size {
                let mix: f64 = (0..t).map(|k| TRIES[t][k] * change[k][q]).sum();
                trial[q] = now[q] + step * mix;
            }
            find_change(&trial, done + MOMENTS[t] * step, &mut change[t]);
        }
        let mut error: f64 = 0.0;
        for q in 0..size {
            let best: f64 = (0..6).map(|k| BEST[k] * change[k][q]).sum();
            let rough: f64 = (0..6).map(|k| ROUGH[k] * change[k][q]).sum();
            trial[q] = now[q] + step * best;
            error = error.max((step * (best - rough)).abs() / (1.0 + trial[q].abs()));
        }
        let shortest = step < years * 1e-6; // go on anyway, or it would never end
        if error <= TOLERANCE || shortest {
            look(&now, &trial, done, done + step);
            done += step;
            now.copy_from_slice(&trial);
        }
        step *= (0.9 * (TOLERANCE / error.max(1e-30)).powf(0.2)).clamp(0.1, 4.0);
    }
    now
}
