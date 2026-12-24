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

/// One body or particle on a nearly round orbit, somewhere between two distances.
pub fn place(s: &Settings, from: f64, to: f64, random: &mut Random) -> Start {
    // The disk thins out as 1 / distance, so every ring of the same width holds the same mass. Beyond the snow line there
    // is iceBoost times more, because ice is solid there.
    let line = s.ice_line.clamp(from, to);
    let inner = line - from;
    let pick = random.next() * (inner + s.ice_boost * (to - line));
    let distance = if pick < inner { from + pick } else { line + (pick - inner) / s.ice_boost };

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
            (start.position, start.velocity, mass, solids_at(start.distance, mass, s.ice_line, s.ice_fraction))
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
