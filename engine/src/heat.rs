//! How hot each body is inside. A record only: it never changes the motion.
//!
//! Two things heat a body. Every hit turns part of its energy into heat, and in the first million years so does aluminium-26, a radioactive kind of
//! aluminium that young disks have. A body cools by itself, a large one more slowly than a small one. So a young system
//! glows, and later only what was hit hard does. Sources and assumptions: PHYSICS.md, Heat.
use crate::settings::*;
use crate::sim::Sim;

/// To turn (AU per year) squared into joules per kilogram.
const JOULES: f64 = 4740.5 * 4740.5;
/// Joules that warm a kilogram of rock by one degree.
const CAPACITY: f64 = 1200.0;
/// The part of the energy of a hit that stays in the body as heat. The rest is radiated away at once. ASSUMPTION.
const KEPT: f64 = 0.5;
/// Everything in degrees above the surroundings. The starting bodies are molten (ASSUMPTION), and hotter than HOTTEST rock becomes vapour.
const MOLTEN: f64 = 1600.0;
const HOTTEST: f64 = 4000.0;
/// From this many degrees on rock is soft or liquid.
pub const MELTS: f64 = 1200.0;
/// Aluminium-26: what all of it gives, in joules per kilogram of rock, and the time in years in which a third of it is left (a half-life of 717,000).
const ALUMINIUM: f64 = 6.9e6;
const ALUMINIUM_TAU: f64 = 1.034e6;
/// The time in which a body of one Earth mass loses two thirds of its heat, in years. Heavier ones take no longer: they are mostly gas, and what
/// can be seen of them is the top of it. ASSUMPTION.
const COOLING: f64 = 1e6;
/// How hot gas is that falls onto a planet: it glows dull red. ASSUMPTION.
pub const FALLING_GAS: f64 = 1200.0;
/// To melt ice and boil the water away takes as much heat as warming the same mass of rock by this many degrees.
const ICE: f64 = 3.0e6 / CAPACITY;

/// How much warmer a hit makes the two bodies on average. `speed_squared` is the part of their speed that is lost in it.
pub fn warmth_of_hit(a: f64, b: f64, speed_squared: f64) -> f64 {
    let energy = a * b / (a + b) * speed_squared / 2.0;
    KEPT * energy / (a + b) * JOULES / CAPACITY
}

impl Sim {
    /// For a new disk.
    pub fn start_hot(&mut self) {
        self.heat.fill(MOLTEN);
    }

    pub fn warm(&mut self, i: usize, degrees: f64) {
        self.heat[i] = (self.heat[i] + degrees).min(HOTTEST);
    }

    /// Body `i` takes in something with this temperature, which becomes a part `share` of the whole.
    pub fn mix_heat(&mut self, i: usize, share: f64, heat: f64) {
        self.heat[i] += share * (heat - self.heat[i]);
    }

    /// Once a year. Growth is sped up, and cooling has to keep up with it, or everything would stay molten: both are faster by the
    /// same factor as the fading of the gas.
    pub fn cool(&mut self) {
        if self.steps % self.steps_per_year() != 0 {
            return;
        }
        let pace = self.settings.gas_pace();
        let years = pace * self.steps_per_year() as f64 * self.step_length();
        let aluminium = ALUMINIUM / CAPACITY * years / ALUMINIUM_TAU * (-pace * self.time / ALUMINIUM_TAU).exp();
        for i in 0..self.count() {
            // Heat is in the whole body but leaves through its surface. The one over the other grows as the size, the cube root of the mass.
            let cooling = COOLING * (self.mass[i] / EARTH).min(1.0).cbrt();
            self.heat[i] *= (-years / cooling).exp();
            let m = &self.matter[i];
            self.warm(i, aluminium * (1.0 - (m.ice + m.gas) / self.mass[i]).max(0.0));
        }
    }

    /// How hot the rock of a body is, in degrees above its surroundings. While a body still has ice, the ice takes the heat.
    pub fn glow(&self, i: usize) -> f64 {
        (self.heat[i] - ICE * self.matter[i].ice / self.mass[i]).max(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::materials::Matter;
    use crate::settings::Settings;

    #[test]
    fn a_giant_impact_melts_a_planet_and_a_small_one_does_not() {
        let hit = |a: f64, b: f64, km_per_second: f64| warmth_of_hit(a * EARTH, b * EARTH, (km_per_second / 4.7405f64).powi(2));
        // The hit that made our Moon: a body like Mars at 9.3 km/s. By hand: 0.0874 * 4.32e7 J/kg, half of it kept.
        let moon_forming = hit(1.0, 0.107, 9.3);
        assert!((moon_forming - 1573.0).abs() < 20.0, "{moon_forming}");
        assert!(hit(0.01, 0.01, 2.5) < 400.0, "small bodies fall towards each other too slowly");
    }

    #[test]
    fn small_and_icy_bodies_cool_first() {
        let settings = Settings::new(&serde_json::Map::new()).unwrap();
        let mut sim = Sim::empty(settings, None);
        let icy = Matter { ice: 0.5 * EARTH, ..Matter::default() };
        for (id, mass, matter) in [(1, EARTH, Matter::default()), (2, 0.01 * EARTH, Matter::default()), (3, EARTH, icy)] {
            sim.add_body([id as f64, 0.0, 0.0], [0.0; 3], mass, matter, id);
        }
        sim.start_hot();
        assert!(sim.glow(2) < 0.5 * sim.glow(0));
        for year in 1..=6000 {
            sim.time = year as f64;
            sim.cool();
            if year == 1000 {
                assert!(sim.glow(0) > 1500.0 && sim.glow(1) < 0.7 * sim.glow(0), "{:?}", sim.heat);
            }
        }
        assert!(sim.heat.iter().all(|&heat| heat < 400.0), "{:?}", sim.heat);
    }
}
