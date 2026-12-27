//! The gas around a young star slows bodies down, as air slows a ball. It goes round slightly slower than they do, because its own pressure
//! carries part of its weight, so even a body on a round orbit has a constant headwind.
//! A planet that pulls in gas has a small disk of its own, in which the gas goes round the planet (moons.rs).
//! Heavy bodies also feel the waves they make in the gas (gas_pull.rs).
//!
//! Nothing here is chosen by hand. How strong the drag is follows from how much gas there is, how warm it is, and how large the body really is
//! (Adachi, Hayashi & Nakazawa 1976, Progress of Theoretical Physics 56, 1756).
use crate::collisions::real_radius;
use crate::gas_pull::thickness;
use crate::settings::*;
use crate::sim::{BATCH, Sim};
use crate::vectors::*;
use rayon::prelude::*;
use std::f64::consts::PI;

/// Mass of a gas molecule over the area it takes up, in Suns per AU^2: 3.9e-27 kg and 2e-19 m^2 (as in Tanigawa et al. 2014, arXiv:1401.4218).
const MOLECULE: f64 = 3.9e-27 / 2e-19 * 1.495978707e11 * 1.495978707e11 / 1.98892e30;
/// When less than this part of the gas is left, its drag no longer matters.
const GONE: f64 = 1e-8;

/// The gas at one place.
pub struct Wind {
    pub density: f64, // in Suns per cubic AU
    pub velocity: Vector,
    pub sound: f64, // speed of sound, which says how warm the gas is
}

impl Wind {
    /// Share of its speed through the gas that a body loses each year.
    fn rate(&self, mass: f64, speed: f64) -> f64 {
        if self.density <= 0.0 || speed <= 0.0 {
            return 0.0;
        }
        let radius = real_radius(mass);
        // How far a molecule flies before it hits another one, and how sticky that makes the gas.
        let free_path = MOLECULE / self.density;
        let viscosity = 0.353 * (8.0 / PI).sqrt() * self.sound * free_path;
        let form = drag_coefficient(2.0 * radius * speed / viscosity, speed / self.sound);
        form * PI * radius * radius * self.density * speed / (2.0 * mass)
    }
}

/// How well a ball catches the wind. `reynolds` is small for tiny bodies in thin gas, where the gas sticks, and huge for all bodies here. `mach` is
/// the speed over that of sound. Faster than sound the drag gets up to 10 times stronger. A fit to measurements (Adachi et al. 1976,
/// in the form of Tanigawa et al. 2014).
fn drag_coefficient(reynolds: f64, mach: f64) -> f64 {
    let rough = if reynolds < 2e5 { 0.4 } else { 0.2 };
    let sticky = 1.0 / (24.0 / reynolds + 40.0 / (10.0 + reynolds)) + 0.23 * mach;
    1.0 / sticky + (2.0 - rough) * mach / (1.6 + mach) + rough
}

impl Sim {
    /// The gas of the big disk at `position`. It is densest in the middle plane, and thins out above and below.
    fn wind(&self, position: Vector, star_velocity: Vector) -> Wind {
        let distance = length(position);
        let height = thickness(distance) * distance;
        let layer = (-0.5 * (position[2] / height).powi(2)).exp() / ((2.0 * PI).sqrt() * height);
        let round = (G * self.star_mass / distance).sqrt();
        Wind {
            density: self.gas_per_area(distance) * layer,
            velocity: self.gas_velocity(position, star_velocity),
            sound: thickness(distance) * round,
        }
    }

    pub fn drag(&mut self, years: f64) {
        if !self.settings.drag || self.gas.left <= GONE * self.settings.gas_disk_mass {
            return;
        }
        let momentum = self.momentum();
        let before = self.velocity.clone();
        let star_velocity = self.star_velocity();
        let moon_disks = self.moon_disks();
        // Growth is sped up and the gas has a shorter life here. It has to slow bodies down faster by the same factor, to do as much in that life.
        let strength = self.settings.drag_strength * self.settings.gas_pace();
        let slowed = |i: usize| {
            let moon_disk = moon_disks.iter().find(|disk| disk.holds(self, i));
            let wind = moon_disk.map_or_else(|| self.wind(self.position[i], star_velocity), |disk| disk.wind(self, i));
            let against = subtract(wind.velocity, self.velocity[i]);
            // The slower a body gets, the weaker the drag. For that, the share that is lost after some time is x / (1 + x).
            let x = strength * wind.rate(self.mass[i], length(against)) * years;
            let velocity = along(self.velocity[i], x / (1.0 + x), against);
            if moon_disk.is_some() { velocity } else { self.after_waves(i, velocity, star_velocity, years) }
        };
        let velocity: Vec<Vector> = (0..self.count()).into_par_iter().with_min_len(BATCH).map(slowed).collect();
        self.velocity = velocity;

        // The gas has taken some momentum.
        let mut taken = [0.0; 3];
        for i in 0..self.count() {
            taken = along(taken, self.mass[i], subtract(self.velocity[i], before[i]));
        }
        self.recentre(taken);

        // Book the change. Adding up the small differences is more exact than subtracting two large totals.
        let momentum_now = self.momentum();
        let mut change = [(dot(momentum_now, momentum_now) - dot(momentum, momentum)) / (2.0 * self.star_mass), 0.0, 0.0, 0.0];
        for i in 0..self.count() {
            let difference = subtract(self.velocity[i], before[i]);
            change[0] += 0.5 * self.mass[i] * dot(difference, along(self.velocity[i], 1.0, before[i]));
            let spin = cross(self.position[i], difference);
            for k in 0..3 {
                change[1 + k] += self.mass[i] * spin[k];
            }
        }
        self.books.explain([0.0; 4], change);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::materials::Matter;
    use serde_json::json;

    /// Worked out by hand for a ball of rock 1,000 km across at 1 AU, in the gas of the usual disk (425 g/cm^2 there).
    #[test]
    fn the_headwind_and_the_drag_are_those_of_the_real_disk() {
        let s = Settings::new(json!({ "radiusInflation": 1 }).as_object().unwrap()).unwrap();
        let mut sim = Sim::empty(s, None);
        let mass = 3000.0 * 4.0 / 3.0 * PI * 5e5f64.powi(3) / 1.98892e30; // kg over that of the Sun
        sim.add_body([1.0, 0.0, 0.0], [0.0, G.sqrt(), 0.0], mass, Matter::default(), 1);
        let wind = sim.wind(sim.position[0], [0.0; 3]);
        let grams = wind.density * 1.98892e33 / 1.495978707e13f64.powi(3);
        assert!((grams / 3.4e-10 - 1.0).abs() < 0.03, "{grams} g/cm^3");
        let headwind = (G.sqrt() - wind.velocity[1]) * 4740.5; // m/s
        assert!((40.0..50.0).contains(&headwind), "{headwind} m/s");
        // 0.25 * 3 * density * speed / (8 * radius * 3 g/cm^3), at 1 km/s, a third of which is faster than sound.
        let speed = 1000.0 / 4740.5;
        let mach = speed / wind.sound;
        let expected = drag_coefficient(1e9, mach) * 3.0 * grams * 1e5 / (8.0 * 5e7 * 3.0) * 3.156e7;
        assert!((wind.rate(mass, speed) / expected - 1.0).abs() < 0.01);
    }

    #[test]
    fn drag_is_stronger_above_the_speed_of_sound() {
        assert!((drag_coefficient(1e9, 0.0) - 0.2).abs() < 1e-6);
        assert!((1.8..2.1).contains(&drag_coefficient(1e9, 50.0)));
        assert!((drag_coefficient(1e-3, 0.0) * 1e-3 / 24.0 - 1.0).abs() < 0.01, "tiny bodies: Stokes' law");
    }
}
