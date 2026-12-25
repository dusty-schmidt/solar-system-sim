//! The motion around the star. For one body and one star there is an exact answer, found by Kepler and Newton: the orbit is an
//! ellipse. So the length of the step does not matter here, and no error builds up.
use crate::settings::G;
use crate::sim::{BATCH, Sim};
use crate::vectors::*;
use rayon::prelude::*;

impl Sim {
    /// Moves every body along its orbit, except those in `passing`, which close_passes.rs has already moved.
    pub fn move_along_orbits(&mut self, years: f64, passing: &[bool]) {
        let star_mass = self.star_mass;
        let bodies = self.position.par_iter_mut().zip(&mut self.velocity).zip(&self.mass).zip(passing);
        bodies.with_min_len(BATCH).for_each(|(((position, velocity), mass), &passing)| {
            if !passing {
                // The star moves the other way, so seen from it the body is a little faster. And their masses pull together.
                let faster = 1.0 + mass / star_mass;
                let mut seen_from_star = velocity.map(|v| faster * v);
                move_along_orbit(position, &mut seen_from_star, G * (star_mass + mass), years);
                *velocity = seen_from_star.map(|v| v / faster);
            }
        });
    }
}

/// `star` is G times the mass of the two together. The method ("universal variables") also works for bodies that fly away for good.
pub fn move_along_orbit(position: &mut Vector, velocity: &mut Vector, star: f64, years: f64) {
    let distance = length(*position);
    let root = star.sqrt();
    let outward = dot(*position, *velocity) / root;
    let tightness = 2.0 / distance - dot(*velocity, *velocity) / star; // 1 / size of the orbit; negative if it flies away

    // How far along the orbit the body gets, s, follows from an equation that cannot be solved directly.
    // So start with a guess and improve it until it stops changing (Laguerre's method). It takes about 3 rounds.
    let mut s = root * years / distance;
    let mut solved = false;
    for _ in 0..60 {
        let z = tightness * s * s;
        let (c2, c3) = stumpff(z);
        let miss = outward * s * s * c2 + (1.0 - tightness * distance) * s * s * s * c3 + distance * s - root * years;
        let slope = outward * s * (1.0 - z * c3) + (1.0 - tightness * distance) * s * s * c2 + distance;
        let bend = outward * (1.0 - z * c2) + (1.0 - tightness * distance) * s * (1.0 - z * c3);
        let spread = (16.0 * slope * slope - 20.0 * miss * bend).abs().sqrt();
        let change = 5.0 * miss / (slope + spread.copysign(slope));
        s -= change;
        if change.abs() < 1e-13 * (1.0 + s.abs()) {
            solved = true;
            break;
        }
    }
    assert!(solved && s.is_finite(), "no solution for an orbit");

    // The new position and velocity are both mixtures of the old ones.
    let (c2, c3) = stumpff(tightness * s * s);
    let f = 1.0 - s * s * c2 / distance;
    let g = years - s * s * s * c3 / root;
    let new_position = along(along([0.0; 3], f, *position), g, *velocity);
    let new_distance = length(new_position);
    let f_rate = root / (new_distance * distance) * s * (tightness * s * s * c3 - 1.0);
    let g_rate = 1.0 - s * s * c2 / new_distance;
    *velocity = along(along([0.0; 3], f_rate, *position), g_rate, *velocity);
    *position = new_position;
}

/// Two functions that join the sine and cosine of an ellipse to their counterparts for a body that flies away.
/// Near zero the formulas would divide zero by zero, so the first terms of their series are used.
fn stumpff(z: f64) -> (f64, f64) {
    if z > 1e-3 {
        let q = z.sqrt();
        ((1.0 - q.cos()) / z, (q - q.sin()) / (q * z))
    } else if z < -1e-3 {
        let q = (-z).sqrt();
        ((1.0 - q.cosh()) / z, (q.sinh() - q) / (q * -z))
    } else {
        (1.0 / 2.0 - z / 24.0 + z * z / 720.0, 1.0 / 6.0 - z / 120.0 + z * z / 5040.0)
    }
}
