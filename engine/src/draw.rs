//! Draws a new system: how heavy its star is, how much gas and solids go round it, how far out, for how long, and what they are made of.
//!
//! Real disks differ enormously, so there is no usual one. Every number here is drawn from the spread that astronomers measured, and nothing is
//! chosen to get a certain kind of planet. The recipe is that of a well known study that grew thousands of systems in a computer (Emsenhuber et
//! al. 2021, arXiv:2007.05562, called "the study" below); for stars of other masses that of Burn et al. 2021 (arXiv:2105.04596).
use crate::disk::{Random, solids_present};
use crate::settings::{Settings, slowdown_of};
use serde_json::{Map, Value};
use std::f64::consts::{E, PI};

/// The settings that are drawn, besides the seed. Those that follow from them (settings.rs) are worked out again.
/// The edge of the star goes back to its usual value: in runs from before version 1.30 it was so wide that it would swallow the inner disk.
const DRAWN: [&str; 13] = [
    "starMass",
    "gasDiskMass",
    "diskMass",
    "gasStart",
    "gasExtent",
    "rIn",
    "rOut",
    "gasTau",
    "iron",
    "silicon",
    "magnesium",
    "carbon",
    "oxygen",
];
const FOLLOW: [&str; 6] = ["iceFraction", "iceLine", "dt", "diskSlope", "gasWind", "accreteRadius"];

/// Stars, in Suns. There are more light than heavy ones: their number falls as mass^-2.3 (Kroupa 2001, arXiv:astro-ph/0009005).
/// ASSUMPTION: the limits. Lighter stars are the most common of all, but not tried here yet.
/// Heavier ones are rare.
const STARS: (f64, f64) = (0.5, 2.0);
const STAR_SLOPE: f64 = 2.3;
/// Gas over the mass of the star, as a power of ten: middle, spread and limits. Measured in the youngest disks (Tychoniec et al. 2018, in the study).
const GAS: Bell = Bell { middle: -1.49, spread: 0.35, from: -2.4, to: -0.8 };
/// Iron in the star compared with the Sun, as a power of ten. The disk is made of the same stuff (Santos et al. 2005, in the study).
const IRON: Bell = Bell { middle: -0.02, spread: 0.22, from: -0.6, to: 0.5 };
/// The single elements, as powers of ten. Iron is the measure of all heavy elements, and the others rise with it, some more slowly: these are the slopes of straight
/// lines through averages of many thousand stars (Bitsch & Battistini 2020, arXiv:1911.09725, Table A.1), and how far single stars lie from them.
/// ASSUMPTION: all of that spread is real. A part of it comes from the measuring.
const SILICON_RISES: f64 = 0.91;
const SILICON: Bell = Bell { middle: 0.0, spread: 0.06, from: -0.2, to: 0.2 };
const OXYGEN_RISES: f64 = 0.53;
const OXYGEN: Bell = Bell { middle: 0.03, spread: 0.07, from: -0.2, to: 0.26 };
/// Two ratios are known better than the single elements: magnesium over silicon, and carbon over oxygen, here compared with the Sun. From 849 stars near us (Brewer &
/// Fischer 2016, arXiv:1608.06286). They have 1.02 atoms of magnesium for one of silicon, where the Sun has 1.05, and 40% have less than 1; and 0.47 +- 0.07 of
/// carbon for one of oxygen (the Sun 0.55), and none more than 0.66. The errors of the measuring, 3% and 10%, are taken out of the spreads.
const MAGNESIUM_TO_SILICON: Bell = Bell { middle: -0.013, spread: 0.031, from: -0.1, to: 0.125 };
const CARBON_TO_OXYGEN: Bell = Bell { middle: -0.068, spread: 0.048, from: -0.26, to: 0.079 };
/// Heavier disks are larger: a disk with SMALL_DISK Suns of gas reaches out to 10 AU, and the mass goes as distance^1.6 (Andrews et al. 2010, in the study).
const SMALL_DISK: f64 = 0.002;
const SIZE_POWER: f64 = 1.6;
/// Dust drifts inwards before it clumps together, so the solids reach half as far as the gas (Ansdell et al. 2018, in the study).
const SOLIDS_REACH: f64 = 0.5;
/// The magnetic field of the star keeps the disk away from it, out to about where one round takes as long as the star needs to turn once. That is in
/// days, as a power of ten: 4.7 in the middle, and not less than 0.77 (young stars in Venuti et al. 2017, in the study). Solids and gas both begin there.
const FIRST_ROUND: Bell = Bell { middle: 0.676, spread: 0.306, from: -0.114, to: f64::INFINITY };
const DAYS: f64 = 365.25;
/// How many million years disks last, on average. In groups of young stars their number falls evenly, like that of radioactive atoms. Those of stars
/// above 1.3 Suns are gone sooner (Mamajek 2009, arXiv:0906.5011).
const LASTS: f64 = 2.5;
const LASTS_HEAVY_STAR: f64 = 1.2;
const HEAVY_STAR: f64 = 1.3;

/// A bell curve without its far ends.
struct Bell {
    middle: f64,
    spread: f64,
    from: f64,
    to: f64,
}

impl Bell {
    fn draw(&self, random: &mut Random) -> f64 {
        loop {
            // The method of Box and Muller makes a bell curve out of even random numbers.
            let (one, two) = (1.0 - random.next(), random.next());
            let value = self.middle + self.spread * (-2.0 * one.ln()).sqrt() * (2.0 * PI * two).cos();
            if (self.from..=self.to).contains(&value) {
                return value;
            }
        }
    }
}

/// A seed for a system that nobody has seen yet.
pub fn new_seed(random: &mut Random) -> f64 {
    1.0 + (random.next() * 1e9).floor()
}

/// The settings of a new system. What is not drawn, such as the number of bodies, is taken from `given`.
/// The seed decides everything, so the same seed and the same `given` give the same system again.
pub fn draw(given: &Map<String, Value>, seed: f64) -> Result<Map<String, Value>, String> {
    let mut all = given.clone();
    all.retain(|name, _| !DRAWN.contains(&name.as_str()) && !FOLLOW.contains(&name.as_str()));
    all.insert("seed".to_string(), seed.into());

    let mut random = Random::new(seed);
    let power = 1.0 - STAR_SLOPE;
    let (lightest, heaviest) = (STARS.0.powf(power), STARS.1.powf(power));
    let star = (lightest + random.next() * (heaviest - lightest)).powf(1.0 / power);
    let gas = star * 10f64.powf(GAS.draw(&mut random));
    let reach = 10.0 * (gas / SMALL_DISK).powf(1.0 / SIZE_POWER);
    let iron = IRON.draw(&mut random);
    let mean = if star > HEAVY_STAR { LASTS_HEAVY_STAR } else { LASTS };
    let lasts = -1e6 * mean * (1.0 - random.next()).ln();

    let days = 10f64.powf(FIRST_ROUND.draw(&mut random));
    let start = ((days / DAYS).powi(2) * star).cbrt(); // the third law of Kepler

    // Last, so that the rest of a system does not depend on it.
    let silicon = SILICON_RISES * iron + SILICON.draw(&mut random);
    let oxygen = OXYGEN_RISES * iron + OXYGEN.draw(&mut random);
    let magnesium = silicon + MAGNESIUM_TO_SILICON.draw(&mut random);
    let carbon = oxygen + CARBON_TO_OXYGEN.draw(&mut random);

    let mut set = |name: &str, value: f64| all.insert(name.to_string(), value.into());
    set("starMass", star);
    set("gasDiskMass", gas);
    set("gasStart", start);
    set("gasExtent", reach);
    set("rIn", start);
    set("rOut", SOLIDS_REACH * reach);

    for (name, power) in [("iron", iron), ("silicon", silicon), ("magnesium", magnesium), ("carbon", carbon), ("oxygen", oxygen)] {
        set(name, 10f64.powf(power));
    }

    // Two of them need the rest of the settings.
    let so_far = Settings::new(&all)?;
    all.insert("diskMass".to_string(), (so_far.mix().solids_over_gas() * gas * solids_present(&so_far)).into());
    let fades = fading_time(gas, so_far.gas_wind * star, lasts);
    all.insert("gasTau".to_string(), (fades / 1000.0 * slowdown_of(so_far.radius_inflation)).max(1.0).into());
    Ok(all)
}

/// In how many years a third of the gas must be left, for the disk to be gone after `lasts` years. The gas fades more and more slowly, and a disk is
/// gone once it loses no more than what the wind takes: gas / time x e^(-lasts / time) = wind (Clarke et al. 2001, MNRAS 328, 485).
/// The wind empties a light disk in the end, however slowly it fades. So that one gets the longest life that is possible.
fn fading_time(gas: f64, wind: f64, lasts: f64) -> f64 {
    let life = |time: f64| time * (gas / time / wind).ln();
    let (mut short, mut long) = (0.0, gas / wind / E); // a disk that fades in the longer time lives longest
    if lasts >= life(long) {
        return long;
    }
    for _ in 0..60 {
        let middle = 0.5 * (short + long);
        if life(middle) < lasts { short = middle } else { long = middle }
    }
    long
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::EARTH;

    fn systems() -> Vec<Settings> {
        (0..2000).map(|seed| Settings::new(&draw(&Map::new(), seed as f64).unwrap()).unwrap()).collect()
    }
    fn middle(systems: &[Settings], value: impl Fn(&Settings) -> f64) -> f64 {
        let mut all: Vec<f64> = systems.iter().map(value).collect();
        all.sort_by(f64::total_cmp);
        all[all.len() / 2]
    }

    #[test]
    fn systems_are_spread_as_measured() {
        let all = systems();
        assert!(all.iter().all(|s| (STARS.0..=STARS.1).contains(&s.star_mass) && s.r_out < s.gas_extent));
        assert!((middle(&all, |s| s.gas_disk_mass / s.star_mass) / 0.032 - 1.0).abs() < 0.1);
        assert!((middle(&all, |s| s.star_mass) - 0.76).abs() < 0.05, "half of the stars are lighter than this");
        assert!((middle(&all, |s| (s.r_in.powi(3) / s.star_mass).sqrt() * DAYS) - 4.7).abs() < 0.3, "days for the first round");
        assert!(all.iter().all(|s| s.r_in > 1.2 * s.accrete_radius && s.r_in < s.r_out && s.gas_start == s.r_in));
        assert!((middle(&all, |s| s.carbon / s.oxygen * 0.55) - 0.47).abs() < 0.01, "carbon over oxygen");
        let share = |test: &dyn Fn(&Settings) -> bool| all.iter().filter(|s| test(s)).count() as f64 / all.len() as f64;
        assert!((share(&|s| s.magnesium / s.silicon * 1.05 < 1.0) - 0.4).abs() < 0.05, "magnesium over silicon");
        assert!((0.25..0.45).contains(&middle(&all, |s| s.ice_fraction)) && share(&|s| s.ice_fraction < 0.1) < 0.02);
        let light = all.iter().filter(|s| s.disk_mass < 50.0 * EARTH).count();
        let heavy = all.iter().filter(|s| s.disk_mass > 200.0 * EARTH).count();
        assert!(light > 200 && heavy > 150, "all kinds: {light} light and {heavy} heavy disks");
    }

    #[test]
    fn a_disk_is_gone_when_the_wind_takes_all_that_flows() {
        let (gas, wind) = (0.03, 1e-9);
        let time = fading_time(gas, wind, 3e6);
        assert!((gas / time * (-3e6 / time).exp() / wind - 1.0).abs() < 1e-6);
        assert_eq!(fading_time(0.001, wind, 1e7), 0.001 / wind / E, "a light disk cannot last that long");
    }

    #[test]
    fn the_same_seed_gives_the_same_system_and_what_is_not_drawn_stays() {
        let given = serde_json::json!({ "n": 300, "radiusInflation": 10, "diskMass": 0.01, "iceLine": 9, "accreteRadius": 0.1 });
        let (one, two) = (draw(given.as_object().unwrap(), 7.0).unwrap(), draw(given.as_object().unwrap(), 7.0).unwrap());
        assert_eq!(one, two);
        assert_ne!(one["starMass"], draw(given.as_object().unwrap(), 8.0).unwrap()["starMass"]);
        let s = Settings::new(&one).unwrap();
        assert!(
            s.n == 300 && s.disk_mass != 0.01 && s.accrete_radius == 0.01 && (s.ice_line - 2.7 * s.star_mass.powf(2.0 / 3.0)).abs() < 1e-9
        );
        let usual = Settings::new(&draw(&Map::new(), 7.0).unwrap()).unwrap();
        assert!((s.gas_tau / usual.gas_tau / s.slowdown() - 1.0).abs() < 1e-9, "slower growth needs gas that lasts longer");
    }
}
