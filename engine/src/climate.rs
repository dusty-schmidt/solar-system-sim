//! How warm the ground of a planet is, and whether its water is sea, ice or steam.
//!
//! Three things settle it together. A planet sends as much heat out as it takes in from its star (climate_fits.rs). Ice throws light back. And rain
//! washes carbon dioxide out of the air into rock, faster when it is warm, while volcanoes give it back. So a planet with seas steers its own temperature,
//! as long as it has enough carbon dioxide. Nothing here says how far from the star seas can last: it follows. Sources and assumptions: PHYSICS.md, Climate.
use crate::climate_fits::{COLDEST, RADIATES, heat_out, thrown_back};
use crate::settings::EARTH;
use crate::sim::Sim;
use crate::vectors::*;
use serde::{Deserialize, Serialize};

/// Part of the light that is thrown back by ground and clouds together. The first is for the equator, and chosen so that the Earth gets its 15 degrees Celsius,
/// because clouds cannot be worked out here. Where the star stands low it is this much more, for each step of the curve below. Ice: seen from satellites
/// (North et al. 1981), and about the same on Europa.
const CLOUDY_GROUND: f64 = 0.3355;
const LOW_STAR: f64 = 0.08;
const ICE: f64 = 0.62;
/// The same for bare rock (the Moon).
const ROCK: f64 = 0.12;
/// Measured on Mars and Venus: bar of carbon dioxide, part of the light thrown back, and how good a blanket the air is (in the "grey" model of textbooks,
/// worked out from the temperature of the ground).
const MARS: (f64, f64, f64) = (0.0061, 0.25, 0.13);
const VENUS: (f64, f64, f64) = (92.0, 0.76, 145.0);
/// Water is liquid only under more pressure than this, in bar.
pub const TRIPLE_POINT: f64 = 0.0061;
/// From the equator to the poles the temperature of the Earth follows a simple curve (North et al. 1981): average - 28 P(x). P(x) = (3 x^2 - 1) / 2, and x goes from
/// 0 at the equator to 1 at the poles. There is ice all year where that is below -10 degrees Celsius. The light follows it too: average x (1 - 0.48 P(x)).
const POLE_COLDER: f64 = 28.0;
const POLE_DARKER: f64 = 0.48;
const ICY: f64 = 263.15;
/// The fits hold up to this temperature, and between these amounts of carbon dioxide in bar.
const WARMEST: f64 = 370.0;
const CARBON: (f64, f64) = (1e-5, 10.0);

/// Air and water of a planet.
pub struct Place {
    pub light: f64,     // as the temperature in kelvin of a black ball in it
    pub carbon: f64,    // carbon dioxide in bar, if all of it were in the air
    pub nitrogen: f64,  // and gases that never leave the air by themselves, in bar
    pub water: f64,     // in bar, if all of it were steam
    pub wet: f64,       // the part of the ground that the water would cover
    pub volcanoes: f64, // carbon dioxide that they give for each piece of ground, compared with the Earth
}

/// The temperature of the ground in kelvin, what the air above each piece of it weighs in bar, and the parts of the ground under sea and ice.
#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Climate {
    pub temperature: f64,
    pub carbon: f64,
    pub nitrogen: f64,
    pub steam: f64,
    pub sea: f64,
    pub ice: f64,
}

impl Climate {
    pub fn pressure(&self) -> f64 {
        self.carbon + self.nitrogen + self.steam
    }
}

/// How far from the equator the ice begins, as x.
fn ice_edge(average: f64) -> f64 {
    ((2.0 * (average - ICY) / POLE_COLDER + 1.0) / 3.0).clamp(0.0, 1.0).sqrt()
}

/// The part of a planet that is cold enough for ice.
fn iced(average: f64) -> f64 {
    1.0 - ice_edge(average)
}

/// The part of all light that ground, clouds and ice would throw back without air above them. Added up over the planet: light x what is thrown back there.
fn ground(average: f64) -> f64 {
    let x = ice_edge(average);
    let sum_of_p = (x.powi(3) - x) / 2.0; // of P(x) up to the ice, and of its square
    let sum_of_p_squared = (1.8 * x.powi(5) - 2.0 * x.powi(3) + x) / 4.0;
    let light_on_open_ground = x - POLE_DARKER * sum_of_p;
    CLOUDY_GROUND * light_on_open_ground + LOW_STAR * (sum_of_p - POLE_DARKER * sum_of_p_squared) + ICE * (1.0 - light_on_open_ground)
}

/// A gas that gets too cold falls as snow or rain, until only this many bars of it are left. `cold` is where one bar is left, and `heat` what it takes to turn it back
/// into gas (in kelvin: divided by the gas constant).
fn stays_gas(temperature: f64, (cold, heat): (f64, f64)) -> f64 {
    (heat * (1.0 / cold - 1.0 / temperature)).exp()
}
const CARBON_DIOXIDE: (f64, f64) = (194.7, 3182.0);
const NITROGEN: (f64, f64) = (77.4, 671.0);

/// How fast rain takes carbon dioxide out of the air, compared with what volcanoes give on the Earth (Haqq-Misra et al. 2016, formula 3).
fn washed_out(temperature: f64, carbon: f64) -> f64 {
    let warmer = temperature - 288.0;
    (carbon / 0.01).sqrt() * (0.09 * warmer).exp() * (1.0 + 0.045 * warmer).max(0.0).powf(0.65)
}

impl Place {
    pub fn climate(&self) -> Climate {
        let has_water = self.wet > 0.0 && self.carbon + self.nitrogen > TRIPLE_POINT;
        if has_water && let Some(climate) = self.with_seas() { climate } else { self.without_seas(has_water) }
    }

    /// The warmest temperature at which as much goes out as comes in. A planet cools down from being molten, so that is where it stops. None if it takes in
    /// more than can ever get out through moist air: then the seas boil away.
    fn balance(&self, carbon: f64) -> Option<f64> {
        let left_over = |temperature: f64| {
            let in_air = carbon.min(stays_gas(temperature, CARBON_DIOXIDE)).max(CARBON.0);
            RADIATES * self.light.powi(4) * (1.0 - thrown_back(temperature, in_air, ground(temperature))) - heat_out(temperature, in_air)
        };
        const STEP: f64 = 2.0;
        let mut warmer = WARMEST;
        if left_over(warmer) > 0.0 {
            return None;
        }
        while warmer > COLDEST + STEP {
            let mut colder = warmer - STEP;
            if left_over(colder) > 0.0 {
                for _ in 0..8 {
                    let middle = (colder + warmer) / 2.0;
                    if left_over(middle) > 0.0 { colder = middle } else { warmer = middle }
                }
                return Some(colder);
            }
            warmer = colder;
        }
        // So cold that air hardly keeps any heat in: ice in the light of a far star.
        Some((self.light * (1.0 - ICE).powf(0.25)).min(COLDEST))
    }

    /// Looks for the amount of carbon dioxide at which rain and volcanoes keep it steady. None if the seas boil.
    fn with_seas(&self) -> Option<Climate> {
        let (mut least, mut most) = (CARBON.0.ln(), self.carbon.clamp(CARBON.0, CARBON.1).ln());
        let mut temperature = self.balance(least.exp())?;
        // It never rains on a planet that is frozen all over.
        let too_little = |temperature: f64, carbon: f64| iced(temperature) >= 1.0 || washed_out(temperature, carbon) < self.volcanoes;
        let with_all = self.balance(most.exp());
        if let Some(cool) = with_all
            && too_little(cool, most.exp())
        {
            (temperature, least) = (cool, most); // all of it stays in the air, and that is still not enough
        }
        for _ in 0..if least < most { 16 } else { 0 } {
            let middle = (least + most) / 2.0;
            match self.balance(middle.exp()) {
                Some(cool) if too_little(cool, middle.exp()) => (temperature, least) = (cool, middle),
                _ => most = middle,
            }
        }
        let carbon = if least == most && self.carbon > CARBON.1 { self.carbon } else { least.exp() };
        let ice = iced(temperature);
        Some(Climate {
            temperature,
            carbon: carbon.min(self.carbon).min(stays_gas(temperature, CARBON_DIOXIDE)),
            nitrogen: self.nitrogen.min(stays_gas(temperature, NITROGEN)),
            steam: 0.0,
            sea: self.wet * (1.0 - ice),
            ice, // snow falls on land too
        })
    }

    /// Without rain all gases stay in the air. The seas of a hot planet are steam, which keeps heat in at least as well as carbon dioxide; counting it as such
    /// makes a planet that has just lost its seas too cool rather than too hot.
    fn without_seas(&self, boiled: bool) -> Climate {
        let steam = if boiled { self.water } else { 0.0 };
        let mut temperature = self.light;
        let mut carbon = self.carbon;
        for _ in 0..if boiled { 1 } else { 30 } {
            carbon = self.carbon.min(stays_gas(temperature, CARBON_DIOXIDE));
            let bars = carbon + steam;
            // A straight line between Mars and Venus, on scales where each step is ten times more.
            let way = (bars / MARS.0).ln() / (VENUS.0 / MARS.0).ln();
            let blanket = if bars > 0.0 { MARS.2 * (VENUS.2 / MARS.2).powf(way.min(1.0)) } else { 0.0 };
            let air = MARS.1 + (VENUS.1 - MARS.1) * way.clamp(0.0, 1.0);
            let ground = if bars > MARS.0 { air } else { ROCK };
            let frost = if boiled { 0.0 } else { self.wet * iced(temperature) };
            let thrown_back = ground.max(ground + (ICE - ground) * frost);
            let next = self.light * ((1.0 - thrown_back) * (1.0 + 0.75 * blanket)).powf(0.25);
            temperature = if boiled { next } else { (temperature + next) / 2.0 };
        }
        let ice = if boiled { 0.0 } else { self.wet * iced(temperature) };
        Climate { temperature, carbon, nitrogen: self.nitrogen.min(stays_gas(temperature, NITROGEN)), steam, sea: 0.0, ice }
    }
}

/// How often it is worked out, in simulated years.
const EVERY: usize = 50;

impl Sim {
    /// Planets change slowly, so this is done every 50 years, and right after a hit. They take turns, or everything would stand still for a moment.
    pub fn work_out_climates(&mut self) {
        let all_turns = EVERY * self.steps_per_year();
        let star_velocity = self.star_velocity();
        for i in 0..self.count() {
            let its_turn = self.id[i] as usize % all_turns == self.steps as usize % all_turns;
            if its_turn || self.climate[i].is_none() {
                self.climate[i] = self.can_have_air(i).then(|| self.place(i, star_velocity).climate());
            }
        }
    }

    /// The last one that was worked out, or a new one after a hit.
    pub fn climate(&self, i: usize, star_velocity: Vector) -> Climate {
        self.climate[i].unwrap_or_else(|| self.place(i, star_velocity).climate())
    }

    fn place(&self, i: usize, star_velocity: Vector) -> Place {
        let earths = self.mass[i] / EARTH;
        let (carbon, nitrogen) = self.gases(i);
        // A planet has more rock for each piece of ground the heavier it is, and so more volcanoes.
        let volcanoes = earths.powf(0.46);
        Place { light: self.light(i, star_velocity), carbon, nitrogen, water: self.steam_bars(i), wet: self.covered(i), volcanoes }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surface::starlight;

    /// A planet like the Earth with this much carbon dioxide, at this distance from the Sun.
    fn earth(carbon: f64, distance: f64) -> Climate {
        let light = starlight(distance, 2.7);
        Place { light, carbon, nitrogen: 0.8, water: 270.0, wet: 0.7, volcanoes: 1.0 }.climate()
    }

    #[test]
    fn the_earth_has_its_temperature() {
        // Without life there is slightly more carbon dioxide in the air, and it is a few degrees warmer (Haqq-Misra et al. 2016 find 23 degrees Celsius).
        let ours = earth(90.0, 1.0);
        assert!((285.0..298.0).contains(&ours.temperature) && (1e-3..1e-2).contains(&ours.carbon), "{ours:?}");
        let light = starlight(1.0, 2.7);
        let place = Place { light, carbon: 3.3e-4, nitrogen: 0.8, water: 270.0, wet: 1.0, volcanoes: 1e9 };
        assert!((place.climate().temperature - 288.0).abs() < 1.5, "with the air of 1950: {:?}", place.climate());
    }

    #[test]
    fn seas_last_where_detailed_models_say() {
        // Kopparapu et al. 2013 (arXiv:1301.6674): between 0.97 and 1.70 AU. That is not put in anywhere.
        let has_seas = |distance: f64| earth(90.0, distance).sea > 0.1;
        let distances: Vec<f64> = (50..250).map(|k| 0.01 * k as f64).filter(|&d| has_seas(d)).collect();
        let (first, last) = (distances[0], *distances.last().unwrap());
        assert!((first - 0.97).abs() < 0.05 && (last - 1.70).abs() < 0.12, "from {first} to {last} AU");
        assert!((last - first) / 0.01 < distances.len() as f64 + 0.5, "without gaps");
        assert_eq!(earth(0.3, 1.5).sea, 0.0, "with little carbon dioxide it freezes");
    }

    #[test]
    fn seas_and_temperature_never_disagree() {
        for carbon in [0.0, 0.01, 0.3, 3.0, 30.0, 300.0, 3000.0] {
            for wet in [0.0, 0.1, 1.0] {
                for step in 0..90 {
                    let light = 30.0 + 5.0 * step as f64;
                    let place = Place { light, carbon, nitrogen: 0.022 * carbon, water: 300.0 * wet, wet, volcanoes: 1.0 };
                    let climate = place.climate();
                    let mild = (245.0..=370.0).contains(&climate.temperature); // the equator is 14 degrees warmer than the average
                    assert!(
                        climate.temperature > 0.0
                            && climate.sea + climate.ice <= 1.0 + 1e-9
                            && climate.sea <= wet
                            && (climate.sea < 0.01 || mild),
                        "{light}: {climate:?}"
                    );
                }
            }
        }
    }
}
