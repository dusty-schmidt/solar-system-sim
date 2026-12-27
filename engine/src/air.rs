//! The air of planets: hot rock breathes it out, the star and hard hits take it away. A record only: it never changes the motion.
//!
//! Followed are the gases that come out of rock, mostly carbon dioxide with a little nitrogen. How much of that is in the air, and how much rain has washed
//! into rock again, follows from the climate (climate.rs). Water counts with what a body is made of. Sources and assumptions: PHYSICS.md, Air.
use crate::climate::TRIPLE_POINT;
use crate::collisions::rock_radius;
use crate::heat::MELTS;
use crate::materials::Matter;
use crate::settings::*;
use crate::sim::Sim;
use crate::vectors::*;
use serde::{Deserialize, Serialize};

/// Gases that a body can have as air, in Suns.
#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Air {
    pub inside: f64, // still in the rock
    pub out: f64,    // in the air, in the sea, or in rock that rain has made from it
}

/// Of the carbon of a body this much can come out as gas, with its oxygen counted. The rest sinks into the core or stays deep down. Chosen so that a planet
/// like Venus gets the 92 bar that it has. (The Earth has about as much, in its limestone.)
const COMES_OUT: f64 = 0.024;
/// Nitrogen and others that rain cannot wash out, as a part of the gases. Measured on Venus: 3.5% of its air, by number.
const NITROGEN: f64 = 0.022;

/// Light that is too violet to see heats the top of the air until it flows away. It can lift this much, in Suns per year, off a planet like the Earth in the light of
/// the young Sun: a fifth of the energy goes into that (Zahnle & Catling 2017). After 100 million years that light fades with this power of the age.
const LIFTS: f64 = 3.7e-18;
const BRIGHT_YEARS: f64 = 1e8;
const FADES: f64 = -1.24;
/// Mars can barely hold its air: a planet of this mass (in Earths), in this light.
const MARS: (f64, f64) = (0.107, 225.5);
/// The light at 1 AU from the Sun, as the temperature of a black ball in it.
const EARTHLIGHT: f64 = 278.3;
/// Air this heavy, in Suns, weighs one bar on a planet like the Earth.
const ONE_BAR: f64 = 2.6e-12;
/// The ground of the Earth in square metres.
const GROUND: f64 = 5.1e14;
const SUN: f64 = 1.98892e30; // kg

/// Of the water of the Earth, this part is on the ground; the rest is in its rock (Cowan & Abbot 2014).
const ON_TOP: f64 = 0.37;
/// If all water on the ground of the Earth lay on a smooth ball, it would be this many km deep. It is this part of the mass.
const EARTH_SEA: (f64, f64) = (2.6, 2.3e-4);
/// The ground of the Earth, read from its height curve: km of water on a smooth ball that would fill it up to some height, and the part of the ground below that.
const HEIGHTS: [(f64, f64); 6] = [(0.0, 0.0), (0.15, 0.29), (1.97, 0.62), (2.63, 0.71), (3.03, 0.9), (8.26, 1.0)];

impl Air {
    pub fn in_rock(matter: &Matter) -> Air {
        Air { inside: COMES_OUT * matter.organics, out: 0.0 }
    }
    pub fn part(&self, share: f64) -> Air {
        Air { inside: share * self.inside, out: share * self.out }
    }
}

/// The weight of this much air on each piece of ground, in bar. A heavier planet pulls harder but is also larger, which nearly cancels.
fn bars(air: f64, earths: f64) -> f64 {
    air / ONE_BAR * earths.powf(-0.08)
}

/// Can light take the air of a planet away? In the solar system and beyond, bodies with and without air lie on two sides of a line: light = a constant times
/// (escape speed)^4. Light goes as temperature^4 and escape speed as the cube root of the mass, so the 4th powers drop out.
fn slips_away(earths: f64, light: f64) -> bool {
    earths.cbrt() / light < MARS.0.cbrt() / MARS.1
}

/// Ice turns into vapour this fast without air above it, in kg per square metre and year (from the pressure of vapour over ice).
fn vapour(temperature: f64) -> f64 {
    let pascal = 611.0 * (6141.0 * (1.0 / 273.16 - 1.0 / temperature)).exp();
    pascal * (0.018 / (2.0 * std::f64::consts::PI * 8.314 * temperature)).sqrt() * 3.156e7
}

/// The part of the ground that this much water covers. `deep` in km, on a smooth ball. Mountains are lower where the pull is stronger (Cowan & Abbot 2014).
fn flooded(deep: f64, pull: f64) -> f64 {
    let deep = deep * pull;
    let next = HEIGHTS.iter().position(|&(water, _)| water > deep);
    let Some(next) = next else { return 1.0 };
    let ((from, a), (to, b)) = (HEIGHTS[next - 1], HEIGHTS[next]);
    a + (b - a) * (deep - from) / (to - from)
}

/// Of the air, the part that a hit blows off (Schlichting et al. 2015). `punch` is speed times mass of the smaller one, over escape speed times mass of the larger.
fn blown_off(punch: f64) -> f64 {
    let x = punch.min(1.0);
    (0.4 * x + 1.4 * x * x - 0.8 * x * x * x).min(1.0)
}

impl Sim {
    /// Smaller bodies are not followed: what comes out of them is lost at once, or stays inside until they end up in a planet.
    pub fn can_have_air(&self, i: usize) -> bool {
        self.mass[i] >= 0.1 * self.settings.planet_mass() && self.has_ground(i)
    }

    /// Carbon dioxide and nitrogen that have come out, in bar.
    pub fn gases(&self, i: usize) -> (f64, f64) {
        let all = bars(self.air[i].out, self.mass[i] / EARTH);
        ((1.0 - NITROGEN) * all, NITROGEN * all)
    }

    /// Mass of the water. Other ices would be gone first, so only water counts.
    fn water(&self, i: usize) -> f64 {
        let m = &self.matter[i];
        (m.ice - m.co2 - m.co).max(0.0)
    }

    /// The water on the ground, in bar, if all of it were steam.
    pub fn steam_bars(&self, i: usize) -> f64 {
        bars(ON_TOP * self.water(i), self.mass[i] / EARTH)
    }

    /// The part of the ground that its water would cover.
    pub fn covered(&self, i: usize) -> f64 {
        let pull = (self.mass[i] / EARTH).powf(0.46); // also mass for each piece of ground
        flooded(EARTH_SEA.0 * ON_TOP * self.water(i) / self.mass[i] / EARTH_SEA.1 * pull, pull)
    }

    /// Once a year. Everything here is sped up as much as growth is.
    pub fn breathe(&mut self) {
        if self.steps % self.steps_per_year() != 0 {
            return;
        }
        let pace = self.settings.gas_pace();
        let years = pace * self.steps_per_year() as f64 * self.step_length();
        let lifts = LIFTS * years * (pace * self.time / BRIGHT_YEARS).max(1.0).powf(FADES);
        let star_velocity = self.star_velocity();
        for i in 0..self.count() {
            if !self.can_have_air(i) {
                continue;
            }
            if self.glow(i) > MELTS {
                // Rock that hardens keeps hardly any gas.
                self.air[i].out += std::mem::take(&mut self.air[i].inside);
            }
            // A large and light planet catches more light and lets go more easily: radius^3 / mass.
            let (earths, light) = (self.mass[i] / EARTH, self.light(i, star_velocity));
            let lifted = lifts * (light / EARTHLIGHT).powi(4) * earths.powf(-0.19);
            if slips_away(earths, light) {
                self.air[i].out -= lifted.min(self.air[i].out);
            }
            // Steam rises to the top, where light splits it, and the hydrogen leaves. Without air, vapour from the ice goes the same way.
            let climate = self.climate(i, star_velocity);
            let rises = if climate.steam > 0.0 {
                lifted
            } else if climate.pressure() < TRIPLE_POINT {
                lifted.min(vapour(climate.temperature) * GROUND * earths.powf(0.54) * years / SUN)
            } else {
                0.0
            };
            self.matter[i].ice -= rises.min(self.water(i));
        }
    }

    /// Just before `small` merges into `big`.
    pub fn blow_off_air(&mut self, big: usize, small: usize) {
        let (a, b) = (self.mass[big], self.mass[small]);
        let speed = subtract(self.velocity[small], self.velocity[big]);
        let distance = length(subtract(self.position[small], self.position[big]));
        // The bodies are drawn too wide, so they touch early. This is the speed that real ones would hit with, over the escape speed.
        let from_afar = (dot(speed, speed) - 2.0 * G * (a + b) / distance).max(0.0);
        let escape = 2.0 * G * (a + b) / (rock_radius(a) + rock_radius(b));
        self.air[big].out *= 1.0 - blown_off((1.0 + from_afar / escape).sqrt() * b / a);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::materials::solids_at;

    /// The planet with this mass, at this distance, after some million years. It started molten.
    fn planet(earths: f64, distance: f64, million_years: f64) -> Sim {
        let mut sim = Sim::empty(Settings::new(&serde_json::Map::new()).unwrap(), None);
        let matter = solids_at(&sim.settings, distance, earths * EARTH);
        sim.add_body([distance, 0.0, 0.0], [0.0, (G / distance).sqrt(), 0.0], earths * EARTH, matter, 1);
        sim.start_hot();
        for year in 1..=(1e6 * million_years / sim.settings.gas_pace()) as usize {
            sim.time = year as f64;
            sim.cool();
            sim.breathe();
        }
        sim
    }

    #[test]
    fn heavy_planets_keep_their_air_and_light_ones_near_the_star_lose_it() {
        let climate = |sim: &Sim| sim.climate(0, sim.star_velocity());
        let earth = climate(&planet(1.0, 1.0, 30.0));
        assert!((0.5..4.0).contains(&earth.pressure()) && earth.sea > 0.4, "rain has washed out most of it: {earth:?}");
        let venus = climate(&planet(0.815, 0.72, 30.0));
        assert!((60.0..130.0).contains(&venus.carbon) && venus.steam > 0.0 && venus.sea == 0.0, "{venus:?}");
        assert_eq!(climate(&planet(0.055, 0.39, 30.0)).pressure(), 0.0, "Mercury");
        assert_eq!(climate(&planet(0.107, 1.0, 60.0)).pressure(), 0.0, "a Mars where the Earth is");
    }

    #[test]
    fn water_covers_as_much_as_on_the_earth() {
        assert!((flooded(2.63, 1.0) - 0.71).abs() < 1e-9 && flooded(20.0, 1.0) == 1.0 && flooded(0.0, 1.0) == 0.0);
    }

    #[test]
    fn only_large_hits_blow_off_much_air() {
        assert!(blown_off(0.01) < 0.005 && blown_off(1.0) > 0.9);
    }
}
