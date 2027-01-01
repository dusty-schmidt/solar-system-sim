//! The start: a disk of small bodies going round a young star.
use crate::materials::{Matter, solids_at};
use crate::settings::{G, Settings};
use crate::vectors::*;
use std::f64::consts::PI;

/// Random numbers between 0 and 1. The same seed always gives the same row of numbers, and so the same disk.
/// The method is called mulberry32; it stirs a counter until nothing of the order is left.
pub struct Random(u32);

impl Random {
    pub fn new(seed: f64) -> Random {
        Random(seed as i64 as u32)
    }
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6D2B79F5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        (t ^ (t >> 14)) as f64 / 4294967296.0
    }
}

pub struct Start {
    pub position: Vector,
    pub velocity: Vector, // from the star
    pub distance: f64,
}

/// Climbs smoothly from 0 at one distance to 1 at another. Nothing in a disk of gas and dust starts or stops at an exact line.
pub fn climb(distance: f64, from: f64, to: f64) -> f64 {
    if from >= to {
        return if distance >= from { 1.0 } else { 0.0 };
    }
    let part = ((distance / from).ln() / (to / from).ln()).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// How far solids from this distance have the ice of the outer disk: 0 is dry, 1 is as icy as it gets. The snow line is halfway.
pub fn iciness(s: &Settings, distance: f64) -> f64 {
    climb(distance, s.ice_line / s.blur, s.ice_line * s.blur)
}

/// Where the last solids are, if the disk has thinned out to half at `to`. A narrow ring gets sharper edges, or it would no longer be one.
fn edge_blur(s: &Settings, from: f64, to: f64) -> f64 {
    s.blur.min((to / from).max(1.0).powf(0.25))
}
pub fn outer_end(s: &Settings, from: f64, to: f64) -> f64 {
    to * edge_blur(s, from, to)
}

/// The part of `ring_mass` that comes from the slope of the disk: area times solids per area.
fn thinning(s: &Settings, distance: f64) -> f64 {
    distance.powf(1.0 - s.disk_slope)
}

/// Mass of the solids in a ring at this distance, compared with rings of the same width elsewhere.
/// The solids per area thin out as distance^-diskSlope, and a ring farther out is longer, so its area grows with distance. With a
/// slope of 1 the two cancel, and without edges and ice every ring would hold the same. A steeper disk has more close to the star.
/// Where water is frozen there is more, by the mass of the ice.
fn ring_mass(s: &Settings, from: f64, to: f64, distance: f64) -> f64 {
    let blur = edge_blur(s, from, to);
    let edges = climb(distance, from, from * blur) * (1.0 - climb(distance, to / blur, to * blur));
    edges * thinning(s, distance) * (1.0 + (s.ice_boost() - 1.0) * iciness(s, distance))
}

/// How much of the solids is there, compared with a disk that begins right at the star and is icy everywhere. What is missing is the ice inside the
/// snow line, which is vapour, and what would be closer in than the disk begins.
pub fn solids_present(s: &Settings) -> f64 {
    let rings = 2000;
    let width = (outer_end(s, s.r_in, s.r_out) - s.r_in) / rings as f64;
    let there: f64 = (0..rings).map(|k| width * ring_mass(s, s.r_in, s.r_out, s.r_in + (k as f64 + 0.5) * width)).sum();
    // Up to rOut, without the soft edge: mass = distance^(2 - slope) / (2 - slope).
    there / (s.ice_boost() * s.r_out.powf(2.0 - s.disk_slope) / (2.0 - s.disk_slope))
}

/// One body on a nearly round orbit, somewhere between two distances.
pub fn place(s: &Settings, from: f64, to: f64, random: &mut Random) -> Start {
    // Try distances until one is accepted. Rings with more mass accept more often, so they end up with more bodies.
    let end = outer_end(s, from, to);
    let most = s.ice_boost() * thinning(s, from).max(thinning(s, end)); // no ring has more than this
    let mut distance = from;
    while from < to {
        distance = from + (end - from) * random.next();
        if random.next() * most < ring_mass(s, from, to, distance) {
            break;
        }
    }

    let (sin, cos) = (2.0 * PI * random.next()).sin_cos();
    let speed = (G * s.star_mass / distance).sqrt(); // that of a round orbit
    let outward = (random.next() - 0.5) * 0.02;
    let forward = 1.0 + (random.next() - 0.5) * 0.02;
    let up = (random.next() - 0.5) * 0.01;
    Start {
        position: [distance * cos, distance * sin, 0.0],
        velocity: [speed * (-sin * forward + cos * outward), speed * (cos * forward + sin * outward), speed * up],
        distance,
    }
}

/// Position, velocity, mass and material of all starting bodies.
pub fn make_disk(s: &Settings) -> Vec<(Vector, Vector, f64, Matter)> {
    let mut random = Random::new(s.seed);
    let mut bodies: Vec<_> = s
        .starting_masses()
        .into_iter()
        .map(|mass| {
            let start = place(s, s.r_in, s.r_out, &mut random);
            (start.position, start.velocity, mass, solids_at(s, start.distance, mass))
        })
        .collect();

    // Measure velocities from the centre of mass, so that everything together stays where it is.
    let (mut momentum, mut mass) = ([0.0; 3], s.star_mass);
    for body in &bodies {
        momentum = along(momentum, body.2, body.1);
        mass += body.2;
    }
    for body in &mut bodies {
        body.1 = along(body.1, -1.0 / mass, momentum);
    }
    bodies
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// How many of 20,000 places, per AU, lie between two distances.
    fn crowding(s: &Settings, from: f64, to: f64) -> f64 {
        let mut random = Random::new(1.0);
        let places = (0..20_000).map(|_| place(s, s.r_in, s.r_out, &mut random).distance);
        places.filter(|d| (from..to).contains(d)).count() as f64 / (to - from)
    }

    #[test]
    fn the_disk_has_no_sudden_steps() {
        let settings = |given: serde_json::Value| Settings::new(given.as_object().unwrap()).unwrap();
        // With a slope of 1 only the ice and the edges are left to see.
        let (soft, sharp) = (settings(json!({ "diskSlope": 1 })), settings(json!({ "diskSlope": 1, "blur": 1 })));
        let step = |s: &Settings, at: f64| crowding(s, at, at + 0.3) / crowding(s, at - 0.3, at);
        assert!(step(&sharp, 2.7) > 1.35, "half as many solids again from the snow line on");
        assert!(step(&soft, 2.7) < 1.3, "{}", step(&soft, 2.7));
        assert!(crowding(&sharp, 12.0, 20.0) == 0.0);
        let half = crowding(&soft, 11.7, 12.3) / crowding(&soft, 6.0, 8.0);
        assert!((half - 0.5).abs() < 0.08, "at rOut half is left, not {half}");
        assert!(iciness(&soft, 1.0) == 0.0 && (iciness(&soft, 2.7) - 0.5).abs() < 1e-12 && iciness(&soft, 12.0) == 1.0);
    }

    #[test]
    fn a_steeper_disk_has_more_close_to_the_star() {
        // Without ice and soft edges the mass between two distances is simple to work out: distance^(2 - slope) at one, minus the other.
        for slope in [0.0, 1.0, 1.5, 3.0] {
            let s = Settings::new(json!({ "rIn": 0.5, "diskSlope": slope, "blur": 1, "iceFraction": 0 }).as_object().unwrap()).unwrap();
            let up_to = |distance: f64| distance.powf(2.0 - slope);
            let expected = (up_to(2.0) - up_to(0.5)) / (up_to(12.0) - up_to(0.5));
            let found = crowding(&s, 0.5, 2.0) * 1.5 / 20_000.0;
            assert!((found - expected).abs() < 0.015, "slope {slope}: {found}, not {expected}");
        }
    }

    #[test]
    fn a_narrow_ring_stays_narrow() {
        let s = Settings::new(json!({ "rIn": 5, "rOut": 5.5 }).as_object().unwrap()).unwrap();
        assert!(outer_end(&s, s.r_in, s.r_out) < 5.7);
    }
}
