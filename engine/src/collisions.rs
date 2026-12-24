//! What happens when bodies touch each other, or fall into the star.
use crate::pairs::{Box2, find_pairs};
use crate::settings::*;
use crate::sim::Sim;
use crate::vectors::*;
use rayon::prelude::*;
use std::f64::consts::PI;

enum Outcome {
    Nothing,
    Merge,
    Bounce(Vector), // the change of their speed relative to each other
}

/// Radius of a ball of rock (3000 kg per cubic metre) in AU, made wider by INFLATION.
fn radius(mass: f64) -> f64 {
    let suns_per_cubic_au = 3000.0 * 1.495978707e11f64.powi(3) / 1.98892e30;
    INFLATION * (3.0 * mass / (4.0 * PI * suns_per_cubic_au)).cbrt()
}

impl Sim {
    pub fn collide(&mut self) {
        let hits = self.find_hits();
        if hits.is_empty() {
            return;
        }
        let mut involved: Vec<usize> = hits.iter().flat_map(|&(i, j, _)| [i, j]).collect();
        involved.sort_unstable();
        involved.dedup();
        let before = self.energy_and_spin_of(&involved);

        let mut gone = vec![false; self.count()];
        for (i, j, _) in hits {
            if gone[i] || gone[j] {
                continue;
            }
            match self.outcome(i, j) {
                Outcome::Nothing => {}
                Outcome::Merge => {
                    let (big, small) = if self.mass[i] >= self.mass[j] { (i, j) } else { (j, i) };
                    self.merge(big, small);
                    gone[small] = true;
                }
                Outcome::Bounce(change) => self.bounce(i, j, change),
            }
        }
        self.remove(&gone);

        // The lists are shorter now, so a body has moved up by the number of bodies gone before it.
        let gone_before = |i: usize| gone[..i].iter().filter(|&&g| g).count();
        let left: Vec<usize> = involved.iter().filter(|&&i| !gone[i]).map(|&i| i - gone_before(i)).collect();
        let after = self.energy_and_spin_of(&left);
        self.books.explain(before, after);
    }

    /// Pairs that touched during this step. It looks at the whole path, so that fast bodies cannot jump over each other.
    fn find_hits(&mut self) -> Vec<(usize, usize, ())> {
        let mut order = std::mem::take(&mut self.orders.touching);
        let (now, previous) = (&self.position, &self.previous);
        let radius: Vec<f64> = self.mass.par_iter().with_min_len(1024).map(|&m| radius(m)).collect();
        let path = |i: usize| Box2::around([previous[i][0], previous[i][1]], [now[i][0], now[i][1]], radius[i]);
        let boxes: Vec<Box2> = (0..self.count()).map(path).collect();
        let hits = find_pairs(&boxes, &mut order, |i, j| {
            let start = subtract(previous[j], previous[i]);
            let change = subtract(subtract(now[j], now[i]), start);
            let squared = dot(change, change);
            let when = if squared > 0.0 { (-dot(start, change) / squared).clamp(0.0, 1.0) } else { 0.0 };
            let closest = along(start, when, change);
            (dot(closest, closest) < (radius[i] + radius[j]).powi(2)).then_some(())
        });
        self.orders.touching = order;
        hits
    }

    /// Slow or head-on hits merge. Fast grazing ones bounce. js/core/collisions.js has the sources for this rule.
    fn outcome(&self, i: usize, j: usize) -> Outcome {
        let start = subtract(self.previous[j], self.previous[i]);
        let end = subtract(self.position[j], self.position[i]);
        let path = subtract(end, start);
        if dot(start, path) >= 0.0 {
            return Outcome::Nothing; // they were already moving apart
        }
        let (radius_i, radius_j) = (radius(self.mass[i]), radius(self.mass[j]));
        let (touching, mass) = (radius_i + radius_j, self.mass[i] + self.mass[j]);

        // How far off centre they hit: 0 is head-on, 1 only just touches.
        let direction = path.map(|p| p / length(path));
        let sideways = along(start, -dot(start, direction), direction);
        let off_centre = (length(sideways) / touching).min(1.0);
        let grazing = off_centre > radius_i.max(radius_j) / touching;

        // Speed of the hit, in escape speeds: what they came with, and what they gain by falling towards each other.
        let speed = subtract(self.velocity[j], self.velocity[i]);
        let distance = length(end);
        let from_afar = (dot(speed, speed) - 2.0 * G * mass / distance).max(0.0);
        let escape = 2.0 * G * mass * INFLATION / touching; // with their real radius; both are speeds squared
        let fast = (1.0 + from_afar / escape).sqrt() > BOUNCE_SPEED;

        if !(grazing && fast) {
            return Outcome::Merge;
        }
        let towards = -dot(speed, end) / distance;
        let push = if towards > 0.0 { (1.0 + BOUNCE_LEFT) * towards } else { 0.0 }; // else they have already passed
        Outcome::Bounce(end.map(|e| -e / distance * push))
    }

    /// The merged body is at the average position and has the average velocity, where the heavier one counts for more.
    fn merge(&mut self, big: usize, small: usize) {
        let mass = self.mass[big] + self.mass[small];
        let share = self.mass[small] / mass;
        let (apart, speed) = (subtract(self.position[small], self.position[big]), subtract(self.velocity[small], self.velocity[big]));
        self.position[big] = along(self.position[big], share, apart);
        self.velocity[big] = along(self.velocity[big], share, speed);
        self.mass[big] = mass;
        self.mergers += 1;
    }

    /// The lighter body changes its speed the most.
    fn bounce(&mut self, i: usize, j: usize, change: Vector) {
        let mass = self.mass[i] + self.mass[j];
        self.velocity[i] = along(self.velocity[i], self.mass[j] / mass, change);
        self.velocity[j] = along(self.velocity[j], -self.mass[i] / mass, change);
        self.bounces += 1;
    }

    pub fn fall_into_star(&mut self) {
        for i in (0..self.count()).rev() {
            if length(self.position[i]) >= STAR_REACH {
                continue;
            }
            let before = self.energy_and_spin_of(&[i]);
            // The star moves to the centre of mass of the two. Positions are measured from it, so all others shift.
            let share = self.mass[i] / (self.star_mass + self.mass[i]);
            let fallen = self.position[i];
            self.star_mass += self.mass[i];
            self.fallen += 1;
            let mut gone = vec![false; self.count()];
            gone[i] = true;
            self.remove(&gone);
            for position in &mut self.position {
                *position = along(*position, -share, fallen);
            }
            let after = self.energy_and_spin_of(&[]);
            self.books.explain(before, after);
        }
    }
}
