//! What the surface of a planet is like: how warm is it, does it have air, seas, ice? The numbers beside the picture and the picture itself both come from
//! this one record, so they cannot disagree. It never changes the motion.
//!
//! All planets grow in the same way. What sets them apart is their mass, the light they get from the star, and how much water their
//! building blocks brought along. Sources and assumptions: PHYSICS.md, Surfaces.
use crate::materials::disk_temperature;
use crate::settings::EARTH;
use crate::sim::Sim;
use crate::vectors::*;

/// Between these two seas can last. In kelvin, for a black ball without air in the same light: warmer than the first and they boil away, colder than
/// the second and no air can keep them from freezing.
const BOILS: f64 = 284.0;
const FREEZES: f64 = 214.0;
/// Rain and rock keep the air of a planet with seas just thick enough. So its ground is this warm (in kelvin) at the cold and at the warm end. ASSUMPTION.
const WITH_SEAS: (f64, f64) = (274.0, 289.0);
const WATER_FREEZES: f64 = 273.0;
/// Without air to press on it, ice turns into vapour long before it could melt. ASSUMPTION: from this temperature on it is gone.
const ICE_VANISHES: f64 = 205.0;
/// Mars can barely hold its air: a planet of this mass (in Earths), in this light.
const MARS: (f64, f64) = (0.107, 227.0);
/// Water as a part of the mass: with less than the first there is no sea to speak of, with more than the second no land.
const WATER: (f64, f64) = (1e-5, 3e-3);
/// Air as a blanket: how many layers there are that heat has to pass on its way out. ASSUMPTIONS: thick air is as good a blanket as that of the Earth,
/// and once the seas have boiled away it is one like that of Venus.
const BLANKET: f64 = 0.84;
const HOT_BLANKET: f64 = 145.0;
/// The part of the light that is thrown back: by bare rock, what clouds in thick air add, what ice all over adds, and by the closed clouds of a hot planet.
const THROWN_BACK: (f64, f64, f64, f64) = (0.12, 0.18, 0.2, 0.76);

/// The temperature of the ground in kelvin, and three shares between 0 and 1.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Surface {
    pub temperature: f64,
    pub air: f64, // 0 = none, about a third = thin like that of Mars, 1 = thick
    pub sea: f64, // the part under liquid water
    pub ice: f64, // the part under ice
}

/// From 0 to 1 while `x` goes from `start` to `end`, gradually.
fn rise(x: f64, start: f64, end: f64) -> f64 {
    let t = ((x - start) / (end - start)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How warm the ground gets. `light` is the temperature of a black ball in it. Some light is thrown back, and air keeps heat in (the "grey" model that
/// textbooks start with).
fn ground(light: f64, thrown_back: f64, blanket: f64) -> f64 {
    light * ((1.0 - thrown_back) * (1.0 + 0.75 * blanket)).powf(0.25)
}

impl Surface {
    /// `mass` in Earths, `water` as a part of it, `light` as the temperature in kelvin of a black ball in it.
    pub fn new(mass: f64, water: f64, light: f64) -> Surface {
        // A planet holds air if its pull is strong enough for the light it gets. The limit is: light = a constant times (escape speed)^4.
        // Light goes as temperature^4 and escape speed as the cube root of the mass, so the 4th powers drop out.
        let hold = (mass / MARS.0).cbrt() * MARS.1 / light;
        let air = rise(hold, 0.8, 1.35);
        let pressed = rise(air, 0.4, 0.8); // enough air for water to be liquid
        let wet = rise(water.max(1e-12).log10(), WATER.0.log10(), WATER.1.log10());

        // First the temperature, from the light and the air.
        let (rock, clouds, white, closed) = THROWN_BACK;
        let snow = wet * (1.0 - rise(light, FREEZES - 5.0, FREEZES));
        let plain = ground(light, rock + clouds * air + white * snow, BLANKET * air * air);
        let temperature = if light > BOILS {
            let boiled = pressed * rise(light, BOILS, BOILS + 5.0);
            plain + boiled * (ground(light, closed, HOT_BLANKET) - plain)
        } else if light > FREEZES {
            let steered = WITH_SEAS.0 + (WITH_SEAS.1 - WITH_SEAS.0) * (light - FREEZES) / (BOILS - FREEZES);
            plain + pressed * rise(wet, 0.0, 0.1) * (steered - plain)
        } else {
            plain
        };

        // Then what becomes of the water at that temperature. Without enough air, ice is gone before it could melt.
        let warmer_than = |limit: f64| rise(temperature, limit - 10.0, limit + 10.0);
        let cold = 1.0 - warmer_than(ICE_VANISHES + pressed * (WATER_FREEZES - ICE_VANISHES));
        let boiled = rise(temperature, 320.0, 350.0);
        // A planet with some air that is not cold all over still has ice at its poles.
        let poles = 0.15 * (1.0 - cold) * (1.0 - boiled) * rise(air, 0.0, 0.3);
        Surface { temperature, air, sea: wet * pressed * warmer_than(WATER_FREEZES) * (1.0 - boiled), ice: wet * (cold + poles) }
    }

    fn words(&self) -> &'static str {
        match self {
            s if s.sea > 0.9 => "Sea all over",
            s if s.sea > 0.1 && s.ice > 0.3 => "Seas, land and much ice",
            s if s.sea > 0.1 => "Seas and land",
            s if s.ice > 0.5 => "Frozen over",
            s if s.air > 0.9 && s.temperature > 400.0 => "Dry, under thick hot air",
            s if s.air > 0.9 => "Dry land under thick air",
            s if s.air > 0.1 => "Desert with thin air",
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
/// From this many degrees on rock is soft or liquid.
const MELTS: f64 = 1200.0;
/// And up to this many a crust keeps the heat in. ASSUMPTION.
const CRUST: f64 = 700.0;
/// Heat from below that makes the ground this many degrees warmer turns all water into steam.
const STEAMS: f64 = 80.0;

impl Sim {
    fn has_ground(&self, i: usize) -> bool {
        self.matter[i].gas <= GASEOUS * self.mass[i]
    }

    /// The light that a body gets, as the temperature of a black ball in it. A moon gets as much as its planet does.
    fn light(&self, i: usize, star_velocity: Vector) -> f64 {
        let around_star = self.planet_of(i).map_or(i, |(planet, _)| planet);
        let size = self.orbit_from(around_star, star_velocity).size;
        let distance = if size > 0.0 { size } else { length(self.position[around_star]) };
        disk_temperature(distance, self.settings.ice_line)
    }

    /// Once the ground has cooled. The temperature of a giant is that of its clouds. ASSUMPTION: they are as warm as a black ball.
    pub fn surface(&self, i: usize, star_velocity: Vector) -> Surface {
        let (m, light) = (&self.matter[i], self.light(i, star_velocity));
        // Other ices would be gone first, so only water counts.
        let water = (m.ice - m.co2 - m.co).max(0.0) / self.mass[i];
        let calm = Surface::new(self.mass[i] / EARTH, water, light);
        if !self.has_ground(i) {
            return Surface { temperature: light, ..calm };
        }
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
    use crate::materials::solids_at;
    use crate::settings::{G, Settings};

    #[test]
    fn seas_come_once_the_rock_has_cooled() {
        let mut sim = Sim::empty(Settings::new(&serde_json::Map::new()).unwrap(), None);
        let rock = solids_at(&sim.settings, 1.0, EARTH);
        sim.add_body([1.0, 0.0, 0.0], [0.0, G.sqrt(), 0.0], EARTH, rock, 1);
        assert_eq!(sim.surface_in_words(0).1, "Seas and land");
        sim.start_hot();
        let (temperature, words) = sim.surface_in_words(0);
        assert!(words == "Molten rock" && temperature > 1500.0 && sim.surface(0, sim.star_velocity()).sea == 0.0);
    }

    #[test]
    fn our_own_planets_come_out_right() {
        // Mass, water, distance; then the average temperature of the ground in degrees Celsius, how far off it may be, and what is there.
        for (name, mass, water, distance, celsius, margin, words) in [
            ("Mercury", 0.055, 0.0, 0.39, 167.0, 25.0, "Bare rock without air"),
            ("Venus", 0.815, 1e-3, 0.72, 464.0, 25.0, "Dry, under thick hot air"),
            ("the Earth", 1.0, 2.3e-4, 1.0, 15.0, 3.0, "Seas and land"),
            ("Mars", 0.107, 1e-4, 1.52, -63.0, 15.0, "Desert with thin air"),
            ("Europa", 0.008, 0.08, 5.2, -171.0, 15.0, "Frozen over"),
        ] {
            let surface = Surface::new(mass, water, disk_temperature(distance, 2.7));
            assert!((surface.temperature - 273.15 - celsius).abs() < margin, "{name}: {surface:?}");
            assert_eq!(surface.words(), words, "{name}: {surface:?}");
        }
        assert_eq!(Surface::new(1.0, 0.1, disk_temperature(1.2, 2.7)).words(), "Sea all over");
    }

    #[test]
    fn seas_and_temperature_never_disagree() {
        for mass in [0.02, 0.1, 0.2, 0.35, 1.0, 5.0] {
            for water in [0.0, 1e-5, 1e-4, 1e-3, 0.5] {
                for step in 0..1000 {
                    let surface = Surface::new(mass, water, disk_temperature(0.3 + 0.005 * step as f64, 2.7));
                    let liquid = (263.0..350.0).contains(&surface.temperature);
                    assert!(surface.sea == 0.0 || liquid, "{mass} Earths, {water} water: {surface:?}");
                }
            }
        }
    }
}
