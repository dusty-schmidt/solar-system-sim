//! What the surface of a planet is like: does it have air, seas, ice? The page draws it from this, and it never changes the motion.
//!
//! All planets grow in the same way. What sets them apart is their mass, the warmth they get from the star, and how much water their
//! building blocks brought along. Sources and assumptions: PHYSICS.md, Surfaces.
use crate::materials::disk_temperature;
use crate::settings::EARTH;
use crate::sim::Sim;
use crate::vectors::*;

/// In kelvin, as given by `disk_temperature`: warmer than this and seas boil away, colder and they freeze over.
const BOILS: f64 = 284.0;
const FREEZES: f64 = 214.0;
/// Mars can barely hold its air: a planet of this mass (in Earths), at this temperature.
const MARS: (f64, f64) = (0.107, 227.0);
/// Water as a part of the mass: with less than the first there is no sea to speak of, with more than the second no land.
const WATER: (f64, f64) = (1e-5, 3e-3);
/// Rock from inside the snow line is not quite dry. ASSUMPTION: this part of it is water, at and beyond this many snow lines from the star, and closer in it is
/// less, as distance^4. At 1 AU that gives about as much as the Earth has.
const IN_ROCK: (f64, f64) = (1e-3, 0.6);

/// Three shares between 0 and 1, and the warmth from the star in kelvin.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Surface {
    pub warmth: f64,
    pub air: f64, // 0 = none, about a third = thin like that of Mars, 1 = thick
    pub sea: f64, // the part under liquid water
    pub ice: f64, // the part under ice
}

/// From 0 to 1 while `x` goes from `start` to `end`, gradually.
fn rise(x: f64, start: f64, end: f64) -> f64 {
    let t = ((x - start) / (end - start)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Surface {
    /// `mass` in Earths, `water` as a part of it.
    pub fn new(mass: f64, water: f64, warmth: f64) -> Surface {
        // A planet holds air if its pull is strong enough for the light it gets. The limit is: light = a constant times (escape speed)^4.
        // Light goes as temperature^4 and escape speed as the cube root of the mass, so the 4th powers drop out.
        let hold = (mass / MARS.0).cbrt() * MARS.1 / warmth;
        let air = rise(hold, 0.8, 1.35);
        let wet = rise(water.max(1e-12).log10(), WATER.0.log10(), WATER.1.log10());
        let cold = 1.0 - rise(warmth, FREEZES - 10.0, FREEZES + 10.0);
        let boiled = rise(warmth, BOILS, BOILS + 15.0);
        // Without air there is no liquid water. Then ice lasts only where it is cold: near the star it turns into vapour and is gone.
        let liquid = rise(air, 0.4, 0.8) * (1.0 - cold) * (1.0 - boiled);
        // Between the two, a planet with thin air keeps some ice at its poles.
        let poles = 0.15 * (1.0 - cold) * (1.0 - boiled) * rise(air, 0.0, 0.3);
        Surface { warmth, air, sea: wet * liquid, ice: wet * (cold + poles) }
    }

    fn words(&self) -> &'static str {
        match self {
            s if s.sea > 0.9 => "Sea all over",
            s if s.sea > 0.1 => "Seas and land",
            s if s.ice > 0.5 => "Frozen over",
            s if s.air > 0.9 && s.warmth > BOILS => "Dry, under thick hot air",
            s if s.air > 0.9 => "Dry land under thick air",
            s if s.air > 0.1 => "Desert with thin air",
            _ => "Bare rock without air",
        }
    }
}

/// Clouds of a giant, by the warmth from its star, and by the part of it that is gas. The small ones are blue like Neptune.
fn clouds(warmth: f64, gas: f64) -> &'static str {
    match warmth {
        w if w < 75.0 || (w < 140.0 && gas < 0.5) => "Haze and methane",
        w if w < 180.0 => "Clouds of ammonia",
        w if w < 320.0 => "White clouds of water",
        w if w < 900.0 => "Clear blue gas, too warm for clouds",
        _ => "Dark hot gas",
    }
}

/// A body with more gas than this part of its mass has no surface to stand on.
const GASEOUS: f64 = 0.02;
/// From this many degrees on rock is soft or liquid.
const MELTS: f64 = 1200.0;
/// And from this many on no water stays on it. ASSUMPTION: the heat is that of the inside, and a crust would keep some of it in.
const STEAMS: f64 = 700.0;

impl Sim {
    /// `origin` is how far from the star its solids formed. A moon gets as much light as its planet does.
    pub fn surface(&self, i: usize, origin: f64, star_velocity: Vector) -> Surface {
        let around_star = self.planet_of(i).map_or(i, |(planet, _)| planet);
        let size = self.orbit_from(around_star, star_velocity).size;
        let distance = if size > 0.0 { size } else { length(self.position[around_star]) };
        let m = &self.matter[i];
        // Other ices would be gone first, so only water counts.
        let in_rock = IN_ROCK.0 * (origin / (IN_ROCK.1 * self.settings.ice_line)).min(1.0).powi(4) * (self.mass[i] - m.ice - m.gas);
        let water = ((m.ice - m.co2 - m.co).max(0.0) + in_rock) / self.mass[i];
        let calm = Surface::new(self.mass[i] / EARTH, water, disk_temperature(distance, self.settings.ice_line));
        // On hot rock water is steam. It rains down once the ground has cooled.
        let cooled = 1.0 - rise(self.glow(i), STEAMS, MELTS);
        Surface { sea: cooled * calm.sea, ice: cooled * calm.ice, ..calm }
    }

    pub fn surface_words(&self, i: usize, origin: f64) -> &'static str {
        let surface = self.surface(i, origin, self.star_velocity());
        if self.matter[i].gas > GASEOUS * self.mass[i] {
            clouds(surface.warmth, self.matter[i].gas / self.mass[i])
        } else if self.glow(i) > MELTS {
            "Molten rock"
        } else {
            surface.words()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seas_come_once_the_rock_has_cooled() {
        let mut sim = Sim::empty(crate::settings::Settings::new(&serde_json::Map::new()).unwrap(), None);
        sim.add_body([1.0, 0.0, 0.0], [0.0, crate::settings::G.sqrt(), 0.0], EARTH, Default::default(), 1);
        assert_eq!(sim.surface_words(0, 1.0), "Seas and land");
        sim.start_hot();
        assert!(sim.surface_words(0, 1.0) == "Molten rock" && sim.surface(0, 1.0, sim.star_velocity()).sea == 0.0);
    }

    #[test]
    fn our_own_planets_come_out_right() {
        let at = |mass, water, distance: f64| Surface::new(mass, water, disk_temperature(distance, 2.7)).words();
        assert_eq!(at(0.055, 0.0, 0.39), "Bare rock without air"); // Mercury
        assert_eq!(at(0.815, 1e-3, 0.72), "Dry, under thick hot air"); // Venus
        assert_eq!(at(1.0, 2.3e-4, 1.0), "Seas and land"); // the Earth
        assert_eq!(at(0.107, 1e-4, 1.52), "Desert with thin air"); // Mars
        assert_eq!(at(0.008, 0.08, 5.2), "Frozen over"); // Europa
        assert_eq!(at(1.0, 0.1, 1.2), "Sea all over");
    }
}
