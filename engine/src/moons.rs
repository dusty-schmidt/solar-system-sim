//! Moons: how planets catch them, and which bodies are one.
//!
//! A planet's pull alone cannot keep a body that comes in from outside. It speeds up on the way in, and that speed takes it out again,
//! sooner or later. To stay, it has to lose energy. Around a giant that is still pulling in gas, that gas is the brake: it
//! forms a small disk of its own around the planet, and slows down whatever flies through it (Suetsugu & Ohtsuki 2016,
//! arXiv:1604.08373). The same gas then makes a moon drift inwards. So the first ones end up in the planet, and those that are left when
//! the gas is gone stay (Canup & Ward 2006, Nature 441, 834).
use crate::biography::Orbit;
use crate::sim::Sim;
use crate::vectors::*;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// Edge of the gas around a planet, in Hill radii. Farther out the star disturbs it too much (Martin & Lubow 2011, arXiv:1012.4102).
const EDGE: f64 = 0.4;

/// The gas around one planet.
pub struct MoonDisk {
    planet: usize,
    edge: f64,
}

/// Which planet a moon goes round, and the year it was caught.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Moon {
    pub planet: u32,
    pub since: f64,
}

/// Many bodies go round a planet a few times and are off again. After this many years it counts as a moon.
const LASTING: f64 = 10.0;

impl Moon {
    pub fn lasting(&self, now: f64) -> bool {
        now - self.since >= LASTING
    }
}

impl MoonDisk {
    pub fn holds(&self, sim: &Sim, i: usize) -> bool {
        i != self.planet && length(subtract(sim.position[i], sim.position[self.planet])) < self.edge
    }

    /// How much thinner the gas is than around the star at 1 AU. At its edge it is `moonGas` times denser than around the star
    /// there, and it gets denser towards the planet in the same way as it does towards the star.
    pub fn thinner(&self, sim: &Sim, i: usize) -> f64 {
        let s = &sim.settings;
        let inwards = length(subtract(sim.position[i], sim.position[self.planet])) / self.edge;
        (length(sim.position[self.planet]) * inwards).powf(s.gas_power) / s.moon_gas
    }

    pub fn gas_velocity(&self, sim: &Sim, i: usize) -> Vector {
        let around = sim.gas_around(subtract(sim.position[i], sim.position[self.planet]), sim.mass[self.planet]);
        along(sim.velocity[self.planet], 1.0, around)
    }
}

impl Sim {
    /// How far a planet's pull reaches before that of the star takes over.
    pub fn hill_radius(&self, i: usize) -> f64 {
        length(self.position[i]) * (self.mass[i] / (3.0 * self.star_mass)).cbrt()
    }

    /// One around each planet that is heavy enough to pull in gas.
    pub fn moon_disks(&self) -> Vec<MoonDisk> {
        if self.settings.moon_gas == 0.0 {
            return Vec::new();
        }
        let heavy = (0..self.count()).filter(|&i| self.mass[i] - self.matter[i].gas >= self.settings.crit_core);
        heavy.map(|planet| MoonDisk { planet, edge: EDGE * self.hill_radius(planet) }).collect()
    }

    /// The orbit of body `i` around body `planet`, as if there were nothing else.
    pub fn orbit_around(&self, planet: usize, i: usize) -> Orbit {
        let position = subtract(self.position[i], self.position[planet]);
        let velocity = subtract(self.velocity[i], self.velocity[planet]);
        Orbit::new(position, velocity, self.mass[planet] + self.mass[i])
    }

    /// Whether body `i` is close enough to a planet for the star not to pull it away again. A moon that goes round backwards can be about
    /// twice as far out. The formulas come from simulations (Domingos et al. 2006, MNRAS 373, 1227, as quoted in arXiv:0912.3484).
    fn is_held_by(&self, planet: usize, i: usize) -> bool {
        let hill = self.hill_radius(planet);
        if self.mass[i] >= self.mass[planet] || length(subtract(self.position[i], self.position[planet])) > hill {
            return false;
        }
        let (own, planets) = (self.orbit_around(planet, i), self.orbit(planet));
        let farthest = if own.tilt < PI / 2.0 {
            0.4895 * (1.0 - 1.0305 * planets.stretch - 0.2738 * own.stretch)
        } else {
            0.9309 * (1.0 - 1.0764 * planets.stretch - 0.9812 * own.stretch)
        };
        own.size > 0.0 && own.size < farthest * hill
    }

    /// Once a year: who is a moon of whom. It only keeps a record, and never changes the motion.
    pub fn record_moons(&mut self) {
        if self.steps % self.steps_per_year() != 0 {
            return;
        }
        let year = self.steps_per_year() as f64 * self.step_length(); // about one: since the last look
        let least = self.settings.planet_mass(); // takes a moment to work out, so only once
        let planets: Vec<usize> = (0..self.count()).filter(|&i| self.mass[i] >= least).collect();
        let before = std::mem::take(&mut self.history.moons);
        for i in 0..self.count() {
            let Some(&planet) = planets.iter().find(|&&planet| self.is_held_by(planet, i)) else { continue };
            let (id, planet) = (self.id[i], self.id[planet]);
            let known = before.get(&id).filter(|moon| moon.planet == planet);
            let moon = known.copied().unwrap_or(Moon { planet, since: self.time });
            if moon.lasting(self.time) && !moon.lasting(self.time - year) {
                self.event(format!("#{id} is now a moon of #{planet}"));
            }
            self.history.moons.insert(id, moon);
        }
    }

    /// The planet that body `i` is a moon of, and since when.
    pub fn planet_of(&self, i: usize) -> Option<(usize, f64)> {
        let moon = self.history.moons.get(&self.id[i]).filter(|moon| moon.lasting(self.time))?;
        Some((self.id.iter().position(|&id| id == moon.planet)?, moon.since))
    }
}
