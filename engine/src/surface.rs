//! What the surface of a planet is like: how warm is it, does it have air, seas, ice? The numbers beside the picture and the picture itself both come from
//! this one record, so they cannot disagree. It never changes the motion.
//!
//! All planets grow in the same way. What sets them apart is their mass, the light they get from the star, and how much water their
//! building blocks brought along. Sources and assumptions: PHYSICS.md, Surfaces.
use crate::climate::Climate;
use crate::heat::MELTS;
use crate::sim::Sim;
use crate::vectors::*;

/// The temperature of the ground in kelvin, and three shares between 0 and 1.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Surface {
    pub temperature: f64,
    pub air: f64, // 0 = none, 0.3 = thin like that of Mars, 1 = as thick as that of the Earth or more. Each step is ten times more.
    pub sea: f64, // the part under liquid water
    pub ice: f64, // the part under ice
}

/// From 0 to 1 while `x` goes from `start` to `end`, gradually.
fn rise(x: f64, start: f64, end: f64) -> f64 {
    let t = ((x - start) / (end - start)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The temperature in kelvin of a black ball in the light of the star. The Earth would have 278.3 without its air.
/// ASSUMPTION: a grown-up star shines as mass^4, and the temperature goes as the fourth root of that.
pub fn starlight(distance: f64, star_mass: f64) -> f64 {
    278.3 * star_mass / distance.sqrt()
}

impl Surface {
    fn new(climate: &Climate) -> Surface {
        let air = (1.0 + climate.pressure().max(1e-9).log10() / 3.2).clamp(0.0, 1.0);
        Surface { temperature: climate.temperature, air, sea: climate.sea, ice: climate.ice }
    }

    fn words(&self) -> &'static str {
        match self {
            s if s.sea > 0.9 => "Sea all over",
            s if s.sea > 0.1 && s.ice > 0.3 => "Seas, land and much ice",
            s if s.sea > 0.1 => "Seas and land",
            s if s.ice > 0.5 => "Frozen over",
            s if s.air > 0.9 && s.temperature > 400.0 => "Too hot for seas, under thick air",
            s if s.air > 0.9 => "Dry land under thick air",
            s if s.air > 0.0 => "Desert with thin air",
            _ => "Bare rock without air",
        }
    }
}

/// Clouds of a giant, by the light it gets from its star, and by the part of it that is gas. The small ones are blue like Neptune.
fn clouds(light: f64, gas: f64) -> &'static str {
    match light {
        w if w < 75.0 || (w < 140.0 && gas < 0.5) => "Haze and methane",
        w if w < 180.0 => "Clouds of ammonia",
        w if w < 320.0 => "White clouds of water",
        w if w < 900.0 => "Clear blue gas, too warm for clouds",
        _ => "Dark hot gas",
    }
}

/// A body with more gas than this part of its mass has no surface to stand on.
const GASEOUS: f64 = 0.02;
/// And up to this many a crust keeps the heat in. ASSUMPTION.
const CRUST: f64 = 700.0;
/// Heat from below that makes the ground this many degrees warmer turns all water into steam.
const STEAMS: f64 = 80.0;

impl Sim {
    pub fn has_ground(&self, i: usize) -> bool {
        self.matter[i].gas <= GASEOUS * self.mass[i]
    }

    /// The light that a body gets, as the temperature of a black ball in it. A moon gets as much as its planet does.
    pub fn light(&self, i: usize, star_velocity: Vector) -> f64 {
        let around_star = self.planet_of(i).map_or(i, |(planet, _)| planet);
        let size = self.orbit_from(around_star, star_velocity).size;
        let distance = if size > 0.0 { size } else { length(self.position[around_star]) };
        starlight(distance, self.settings.star_mass)
    }

    /// Once the ground has cooled. The temperature of a giant is that of its clouds. ASSUMPTION: they are as warm as a black ball.
    pub fn surface(&self, i: usize, star_velocity: Vector) -> Surface {
        if !self.has_ground(i) {
            return Surface { temperature: self.light(i, star_velocity), air: 1.0, sea: 0.0, ice: 0.0 };
        }
        let calm = Surface::new(&self.climate(i, star_velocity));
        // On hot rock water is steam. It rains down once the ground has cooled.
        let cooled = 1.0 - rise(self.heat_on_top(i), 20.0, STEAMS);
        Surface { sea: cooled * calm.sea, ice: cooled * calm.ice, ..calm }
    }

    /// By how many degrees the heat inside warms the top. ASSUMPTION: all of it gets there while the rock is molten, and nothing once there is a thick crust.
    fn heat_on_top(&self, i: usize) -> f64 {
        self.glow(i) * rise(self.glow(i), CRUST, MELTS)
    }

    /// The temperature on top in kelvin, also while the rock is still hot, and what is to be seen there.
    pub fn surface_in_words(&self, i: usize) -> (f64, &'static str) {
        let star_velocity = self.star_velocity();
        let surface = self.surface(i, star_velocity);
        if !self.has_ground(i) {
            return (surface.temperature, clouds(surface.temperature, self.matter[i].gas / self.mass[i]));
        }
        let words = match self.glow(i) {
            glow if glow > MELTS => "Molten rock",
            _ if self.heat_on_top(i) > STEAMS => "Hot rock with a thin crust",
            _ => surface.words(),
        };
        (surface.temperature + self.heat_on_top(i), words)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::air::Air;
    use crate::materials::{Matter, solids_at};
    use crate::settings::{EARTH, G, Settings};

    /// One planet alone: mass in Earths, water as a part of it, gases compared with those of the Earth, distance in AU.
    fn planet(earths: f64, water: f64, gases: f64, distance: f64) -> Sim {
        let mut sim = Sim::empty(Settings::new(&serde_json::Map::new()).unwrap(), None);
        let mass = earths * EARTH;
        let matter = Matter { ice: water * mass, co2: 0.0, co: 0.0, ..solids_at(&sim.settings, 1.0, mass) };
        sim.add_body([distance, 0.0, 0.0], [0.0, (G / distance).sqrt(), 0.0], mass, matter, 1);
        sim.air[0] = Air { inside: 0.0, out: gases * mass * 8e-5 };
        sim
    }

    #[test]
    fn seas_come_once_the_rock_has_cooled() {
        let mut sim = planet(1.0, 6.2e-4, 1.0, 1.0);
        assert_eq!(sim.surface_in_words(0).1, "Seas and land");
        sim.start_hot();
        let (temperature, words) = sim.surface_in_words(0);
        assert!(words == "Molten rock" && temperature > 1500.0 && sim.surface(0, sim.star_velocity()).sea == 0.0);
    }

    #[test]
    fn our_own_planets_come_out_right() {
        // Mass, water, gases, distance; then the average temperature of the ground in degrees Celsius, how far off it may be, and what is there.
        for (name, mass, water, gases, distance, celsius, margin, words) in [
            ("Mercury", 0.055, 0.0, 0.0, 0.39, 167.0, 25.0, "Bare rock without air"),
            ("Venus", 0.815, 0.0, 1.2, 0.72, 464.0, 40.0, "Too hot for seas, under thick air"),
            ("the Earth", 1.0, 6.2e-4, 1.0, 1.0, 15.0, 10.0, "Seas and land"), // without life it would be somewhat warmer
            ("Mars", 0.107, 0.0, 6e-4, 1.52, -63.0, 10.0, "Desert with thin air"),
            ("Europa", 0.008, 0.08, 0.0, 5.2, -171.0, 15.0, "Frozen over"),
        ] {
            let sim = planet(mass, water, gases, distance);
            let (temperature, seen) = sim.surface_in_words(0);
            assert!((temperature - 273.15 - celsius).abs() < margin, "{name}: {}", temperature - 273.15);
            assert_eq!(seen, words, "{name}: {:?}", sim.surface(0, sim.star_velocity()));
        }
    }
}
