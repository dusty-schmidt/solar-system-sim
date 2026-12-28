//! The gas has gravity too. That does two things:
//! 1. All of it together pulls bodies inwards a little. Long orbits then slowly turn, and less so as the gas fades. While that changes, a giant
//!    stirs different places one after the other (Thommes et al. 2008, arXiv:0802.0541).
//! 2. A planet pulls the gas near it into waves, and the waves pull back. That makes its orbit rounder and flatter within hundreds or thousands
//!    of years, and much more slowly carries it inwards (Tanaka & Ward 2004, ApJ 602, 388; Cresswell & Nelson 2008, arXiv:0811.4322).
//!
//! Gravity works at its real pace here, also in runs in which growth is sped up. PHYSICS.md says what follows from that.
use crate::biography::Orbit;
use crate::settings::G;
use crate::sim::{BATCH, Sim};
use crate::vectors::*;
use rayon::prelude::*;
use std::f64::consts::PI;

/// No gas is closer to the star than this many AU. ASSUMPTION: it ends where the solids of a usual disk do.
static EDGE: std::sync::LazyLock<f64> = std::sync::LazyLock::new(|| std::env::var("EDGE").map_or(0.5, |e| e.parse().unwrap()));
/// Thickness of the gas over the distance from the star, at 1 AU from the Sun (Hayashi 1981).
const THICKNESS: f64 = 0.033;
/// How strongly the gas is stirred, "alpha" in the literature. ASSUMPTION: disks seem to have 0.0001 to 0.01.
pub const STIRRING: f64 = 0.001;
/// Bodies whose orbit would get rounder by less than one part in this many over the whole life of the gas are left alone, which saves work.
const TOO_SLOW: f64 = 30.0;

/// The times in which the waves make an orbit 2.7 times rounder, make it 2.7 times flatter, and slow the body down 2.7 times.
struct Times {
    round: f64,
    flat: f64,
    inwards: f64,
}

/// A heavy planet clears a gap: the gas near its orbit is this many times thinner than without it (Kanagawa et al. 2018,
/// arXiv:1805.11101). `ratio` is the planet's mass over that of the star.
pub fn gap(ratio: f64, thickness: f64) -> f64 {
    1.0 + 0.04 * ratio * ratio / thickness.powi(5) / STIRRING
}

/// How much slower than a body the gas goes round, as a part of that speed. Its pressure falls outwards, and that carries part of its weight. `falls` says how
/// fast: pressure goes as distance^-falls.
pub fn headwind(thickness: f64, falls: f64) -> f64 {
    0.5 * falls * thickness * thickness
}

impl Sim {
    /// Thickness of the gas at this distance from the star, over that distance. Warm gas swells, and a heavy star pulls it flat: the square of this goes as
    /// temperature x distance / star mass. How warm it is follows from the snow line, as in `disk_temperature`.
    pub fn thickness(&self, distance: f64) -> f64 {
        THICKNESS * (self.settings.ice_line / 2.7 * distance).sqrt().sqrt() / self.star_mass.sqrt()
    }

    /// Whether the disk has gas at this distance from the star.
    pub fn has_gas_at(&self, distance: f64) -> bool {
        ((*EDGE)..self.settings.gas_extent).contains(&distance)
    }

    /// Mass per AU of distance, in Suns. The gas thins out as 1 / distance, so every ring of the same width has the same mass.
    fn gas_in_ring(&self) -> f64 {
        let width = self.settings.gas_extent - (*EDGE);
        if width <= 0.0 { 0.0 } else { self.gas.left / width }
    }

    /// The same, as far as it pulls.
    fn gas_per_ring(&self) -> f64 {
        self.settings.gas_pull * self.gas_in_ring()
    }

    /// Suns per AU^2.
    pub fn gas_per_area(&self, distance: f64) -> f64 {
        if self.has_gas_at(distance) { self.gas_in_ring() / (2.0 * PI * distance) } else { 0.0 }
    }

    /// The gas closer to the star than this. In such a disk the gas farther out does not count, and the rest pulls as if it were
    /// all in the star (Mestel 1963, MNRAS 126, 553). The formula is for a disk without edges, so near those it is rough.
    fn gas_inside(&self, distance: f64) -> f64 {
        self.gas_per_ring() * (distance.min(self.settings.gas_extent) - (*EDGE)).max(0.0)
    }

    /// Everything that keeps the gas at this distance on its round orbit.
    pub fn mass_inside(&self, distance: f64) -> f64 {
        self.star_mass + self.gas_inside(distance)
    }

    /// How hard all of the gas pulls on a body at `position`.
    pub fn gas_pull(&self, position: Vector) -> Vector {
        let distance = length(position);
        position.map(|x| -G * self.gas_inside(distance) / distance.powi(3) * x)
    }

    /// The energy of all bodies in the pull of the gas: what it takes to lift them out of it.
    pub fn gas_energy(&self) -> f64 {
        let (per_ring, edge) = (self.gas_per_ring(), self.settings.gas_extent);
        if per_ring == 0.0 {
            return 0.0;
        }
        let one = |(position, mass): (&Vector, &f64)| {
            let distance = length(*position);
            let outside = 1.0 / distance.max(edge); // from here to far away
            let within = distance.clamp((*EDGE), edge); // and from here to the edge
            -G * per_ring * mass * ((edge / within).ln() + (*EDGE) * (1.0 / edge - 1.0 / within) + (edge - (*EDGE)) * outside)
        };
        // Added up in parts of fixed size, so that the number of threads does not change the rounding.
        let parts = self.position.par_chunks(BATCH).zip(self.mass.par_chunks(BATCH));
        let sums: Vec<f64> = parts.map(|(position, mass)| position.iter().zip(mass).map(one).sum()).collect();
        sums.iter().sum()
    }

    /// The velocity of body `i` after the waves in the gas have worked on it for `years`.
    pub fn after_waves(&self, i: usize, velocity: Vector, star_velocity: Vector, years: f64) -> Vector {
        let seen = subtract(velocity, star_velocity); // from the star
        let Some(times) = self.wave_times(i, seen) else { return velocity };
        let share = |time: f64| -(-years / time).exp_m1(); // of the speed that disappears in this step
        let position = self.position[i];
        let outward = dot(seen, position) / dot(position, position);
        let slower = along(velocity, -share(times.inwards), seen);
        // Moving outwards and inwards, or up and down, is only half of what makes an orbit long or tilted. So it is slowed twice as fast.
        let rounder = along(slower, -share(times.round / 2.0) * outward, position);
        along(rounder, -share(times.flat / 2.0) * seen[2], [0.0, 0.0, 1.0])
    }

    /// Formulas 9 to 13 of Cresswell & Nelson 2008. `None` if the waves do next to nothing.
    fn wave_times(&self, i: usize, seen: Vector) -> Option<Times> {
        let per_ring = self.gas_per_ring();
        let wave_time = |distance: f64| {
            let ratio = self.mass[i] / self.star_mass;
            let thickness = self.thickness(distance);
            let gas_nearby = per_ring * distance / (2.0 * PI) / self.star_mass; // mass per area times distance^2
            let gap = gap(ratio, thickness); // less gas to make waves in
            let radians_per_year = (G * self.star_mass / distance.powi(3)).sqrt();
            (thickness, gap, gap * thickness.powi(4) / (ratio * gas_nearby * radians_per_year))
        };
        // Most bodies are too light. Seeing that first, at the place where they are, saves working out their orbits.
        if per_ring == 0.0 || wave_time(length(self.position[i])).2 > TOO_SLOW * self.settings.gas_tau {
            return None;
        }
        let orbit = Orbit::new(self.position[i], seen, self.star_mass + self.mass[i]);
        if !self.has_gas_at(orbit.size) {
            return None;
        }
        let (thickness, gap, time) = wave_time(orbit.size);
        let (e, t) = (orbit.stretch / thickness, orbit.tilt / thickness); // stretch and tilt of the orbit
        let p = (1.0 + (e / 2.25).powf(1.2) + (e / 2.84).powi(6)) / (1.0 - (e / 2.02).powi(4));
        // A giant in a deep gap touches the gas only if its orbit is longer than the gas is thick. Below that nothing makes it rounder
        // (Duffell & Chiang 2015, arXiv:1507.08667, who even find that such orbits get longer).
        let touches = 1.0 / gap + (1.0 - 1.0 / gap) * (1.0 - 1.0 / e).max(0.0);
        Some(Times {
            round: time / touches / 0.780 * (1.0 - 0.14 * e.powi(2) + 0.06 * e.powi(3) + 0.18 * e * t * t),
            flat: time / 0.544 * (1.0 - 0.30 * t.powi(2) + 0.24 * t.powi(3) + 0.14 * e * e * t),
            // 1.1 because the gas thins out as 1 / distance. Very long orbits give a negative time, and push the body outwards.
            inwards: 2.0 * time / (2.7 + 1.1) / thickness.powi(2) * (p + p.signum() * (0.070 * t + 0.085 * t.powi(4) - 0.080 * e * t * t)),
        })
    }
}
