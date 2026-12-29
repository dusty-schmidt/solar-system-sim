//! The list of planets beside the picture: what each one is, how far out it goes round, and its moons.
use crate::settings::G;
use crate::sim::Sim;
use crate::vectors::*;
use serde_json::{Value, json};
use std::collections::HashMap;

impl Sim {
    /// Masses are shown compared with the star, because that means something in every system. One is a millionth of the star's mass.
    pub fn millionths(&self, mass: f64) -> f64 {
        1e6 * mass / self.star_mass
    }

    /// From the star outwards. One that is flying away has no distance and comes last. A planet that was caught by another one is a moon.
    pub fn planet_list(&self) -> Vec<Value> {
        let places: HashMap<u32, usize> = self.id.iter().enumerate().map(|(i, &id)| (id, i)).collect();
        let mut moons: HashMap<u32, Vec<Value>> = HashMap::new();
        for (id, moon) in self.history.moons.iter().filter(|(_, moon)| moon.lasting(self.time)) {
            if let (Some(&planet), Some(&i)) = (places.get(&moon.planet), places.get(id)) {
                moons.entry(moon.planet).or_default().push(self.moon_orbit(planet, i));
            }
        }
        for (i, moon) in self.impact_moon.iter().enumerate().filter_map(|(i, moon)| Some((i, moon.as_ref()?))) {
            moons.entry(self.id[i]).or_default().push(self.impact_moon_orbit(i, moon));
        }
        let least = self.planet_mass();
        let is_moon = |i: usize| self.history.moons.get(&self.id[i]).is_some_and(|moon| moon.lasting(self.time));
        let mut planets: Vec<(f64, usize)> = (0..self.count())
            .filter(|&i| self.mass[i] >= least && !is_moon(i))
            .map(|i| (self.orbit(i).size, i))
            .map(|(size, i)| (if size > 0.0 { size } else { f64::INFINITY }, i))
            .collect();
        planets.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut entry = |&(size, i): &(f64, usize)| {
            json!({
                "id": self.id[i], "kind": self.kind(i), "mass": self.millionths(self.mass[i]),
                "a": size.is_finite().then_some(size), "moons": moons.remove(&self.id[i]).unwrap_or_default(),
            })
        };
        planets.iter().map(&mut entry).collect()
    }

    /// Moves moons a little further along their orbits, for a picture between two steps. `places` is where all bodies are drawn,
    /// moved along their orbits around the star. A moon would leave its planet that way.
    pub fn turn_moons(&self, places: &mut [Vector], years: f64) {
        if self.history.moons.is_empty() {
            return;
        }
        let known: HashMap<u32, usize> = self.id.iter().enumerate().map(|(i, &id)| (id, i)).collect();
        for (id, moon) in &self.history.moons {
            if let (Some(&planet), Some(&i)) = (known.get(&moon.planet), known.get(id)) {
                let mut position = subtract(self.position[i], self.position[planet]);
                let mut velocity = subtract(self.velocity[i], self.velocity[planet]);
                crate::orbits::move_along_orbit(&mut position, &mut velocity, G * (self.mass[planet] + self.mass[i]), years);
                places[i] = along(places[planet], 1.0, position);
            }
        }
    }
}
