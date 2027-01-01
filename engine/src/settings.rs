//! What a run starts with. `settings.json` lists every setting with its default, its limits and what it means; the page reads that
//! same file. Change a default there and see what happens.
//!
//! Units everywhere: distance in AU (1 = Earth to Sun), mass in Suns, time in years.
use crate::mix::Mix;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::f64::consts::PI;

/// Strength of gravity. In these units it is 4 pi^2, because a body at 1 AU from 1 Sun goes round once a year.
pub const G: f64 = 4.0 * PI * PI;
/// Mass of the Earth, in Suns.
pub const EARTH: f64 = 1.0 / 332946.0;
/// Mass of the gas over the mass of the solids in a young disk.
const GAS_TO_SOLIDS: f64 = 100.0;

/// Settings of earlier versions that are gone, because real physics decides now. Saved runs and presets may still have them, and go on without.
const GONE: [&str; 10] =
    ["critCore", "maxPlanet", "eta", "stopTime0", "gasPower", "moonGas", "iceBoost", "gasKH", "hitRunSpeed", "restitution"];

/// How many times wider than real the bodies are in a usual run. Growth then goes about 1,000 times faster than in reality.
const USUAL_INFLATION: f64 = 50.0;
const USUAL_SPEEDUP: f64 = 1000.0;

/// How many times slower than usual planets grow, if bodies are this many times wider than real. Wider bodies hit each other more often.
/// Everything the gas does is slowed by the same factor (`follow` below). Otherwise the gas would be gone before there are planets.
/// ASSUMPTION: growth speeds up as a fixed power of the width, the one that gives 1 for real sizes. PHYSICS.md says how well that holds.
pub fn slowdown_of(inflation: f64) -> f64 {
    (USUAL_INFLATION / inflation).powf(USUAL_SPEEDUP.ln() / USUAL_INFLATION.ln())
}

pub const LIST: &str = include_str!("../settings.json");

/// Each field is the setting of the same name in settings.json, where its meaning is explained (`disk_mass` is `diskMass` there).
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub seed: f64,
    pub n: usize,
    pub size_range: f64,
    pub size_slope: f64,
    pub pulls_from: f64,
    pub light_pulls_every: usize,
    pub star_mass: f64,
    pub disk_mass: f64,
    pub disk_slope: f64,
    pub r_in: f64,
    pub r_out: f64,
    pub dt: f64,
    pub radius_inflation: f64,
    pub giant_width: f64,
    pub real_size_from: f64,
    pub softening: f64,
    pub accrete_radius: f64,
    pub drag: bool,
    pub drag_strength: f64,
    pub gas_tau: f64,
    pub gas_pull: f64,
    pub blur: f64,
    pub ice_line: f64,
    pub ice_fraction: f64,
    pub iron: f64,
    pub silicon: f64,
    pub magnesium: f64,
    pub carbon: f64,
    pub oxygen: f64,
    pub gas_accretion: bool,
    pub gas_disk_mass: f64,
    pub gas_start: f64,
    pub gas_extent: f64,
    pub gas_wind: f64,
    pub pieces: f64,
}

/// One line of settings.json.
#[derive(Deserialize)]
struct Rule {
    name: String,
    default: Value,
    min: Option<f64>,
    max: Option<f64>,
}

impl Settings {
    /// `given` holds the settings that differ from the defaults. Unknown names and values outside the limits are errors.
    pub fn new(given: &Map<String, Value>) -> Result<Settings, String> {
        let rules: Vec<Rule> = serde_json::from_str(LIST).expect("settings.json is damaged");
        let mut all = Map::new();
        for rule in &rules {
            all.insert(rule.name.clone(), rule.default.clone());
        }
        for (name, value) in given.iter().filter(|(name, _)| !GONE.contains(&name.as_str())) {
            let rule = rules.iter().find(|r| r.name == *name).ok_or(format!("Unknown setting: {name}"))?;
            let fits = match value.as_f64() {
                Some(v) => rule.default.is_number() && Some(v) >= rule.min && Some(v) <= rule.max,
                None => rule.default.is_boolean() && value.is_boolean(),
            };
            if !fits {
                return Err(format!("Bad value for {name}: {value}"));
            }
            all.insert(name.clone(), value.clone());
        }

        // Some settings follow from another one, unless they are given too.
        let number = |name: &str| all[name].as_f64().unwrap();
        let within_limits = |name: &str, value: f64| {
            let rule = rules.iter().find(|r| r.name == name).unwrap();
            value.clamp(rule.min.unwrap(), rule.max.unwrap())
        };
        let star = number("starMass");
        let (inflation, slower) = (number("radiusInflation"), slowdown_of(number("radiusInflation")));
        let mix = Mix {
            iron: number("iron"),
            silicon: number("silicon"),
            magnesium: number("magnesium"),
            carbon: number("carbon"),
            oxygen: number("oxygen"),
        };
        let follow = [
            ("iceFraction", within_limits("iceFraction", mix.ice_fraction())),
            ("gasDiskMass", within_limits("gasDiskMass", GAS_TO_SOLIDS * number("diskMass"))),
            // While planets form, the gas that falls onto the star is what warms the disk, more than starlight does, and it goes as the mass of the star
            // (Kennedy & Kenyon 2008, arXiv:0710.1065, section 6.1).
            ("iceLine", within_limits("iceLine", number("iceLine") * star.powf(2.0 / 3.0))),
            // Everything goes round a heavier star faster. A shorter step keeps the number of steps per orbit.
            ("dt", number("dt") / star.max(1.0).sqrt()),
            // Young stars turn once in 4.7 days, whatever their mass. The disk begins where one round takes as long (draw.rs), farther out around a heavy star.
            ("rIn", within_limits("rIn", number("rIn") * star.cbrt())),
            ("gasStart", within_limits("gasStart", number("gasStart") * star.cbrt())),
            // Slower growth needs gas that lasts longer. All else that the gas does follows from that (`gas_pace`).
            ("gasTau", within_limits("gasTau", number("gasTau") * slower)),
            // Narrow bodies come closer before they touch, and must feel their full pull until then.
            ("softening", within_limits("softening", number("softening") * (inflation / 10.0).min(1.0))),
        ];
        for (name, value) in follow {
            if !given.contains_key(name) {
                all.insert(name.to_string(), Value::from(value));
            }
        }
        for whole in ["n", "lightPullsEvery"] {
            all[whole] = Value::from(all[whole].as_f64().unwrap() as u64);
        }
        serde_json::from_value(Value::Object(all)).map_err(|e| e.to_string())
    }

    /// How many times slower than usual planets grow in this run.
    pub fn slowdown(&self) -> f64 {
        slowdown_of(self.radius_inflation)
    }

    /// How many times more solids there are per area far beyond the snow line than inside it: the same rock, and the ice on top.
    pub fn ice_boost(&self) -> f64 {
        1.0 / (1.0 - self.ice_fraction)
    }

    /// Average mass of a starting body.
    pub fn average_mass(&self) -> f64 {
        self.disk_mass / self.n as f64
    }

    /// Masses of the starting bodies, heaviest first. There are many more light ones than heavy ones: how many falls as
    /// mass^-sizeSlope. Body i gets the middle of the i-th of n equal shares of that distribution.
    pub fn starting_masses(&self) -> Vec<f64> {
        if self.size_range == 1.0 {
            return vec![self.average_mass(); self.n];
        }
        let power = 1.0 - self.size_slope;
        let size = |i: usize| {
            let share = 1.0 - (i as f64 + 0.5) / self.n as f64;
            if power.abs() < 1e-9 {
                self.size_range.powf(share)
            } else {
                (1.0 + share * (self.size_range.powf(power) - 1.0)).powf(1.0 / power)
            }
        };
        let sizes: Vec<f64> = (0..self.n).map(size).collect();
        let scale = self.average_mass() * self.n as f64 / sizes.iter().sum::<f64>();
        sizes.iter().map(|s| s * scale).collect()
    }

    /// Clearly more than anything had at the start.
    pub fn grown_mass(&self) -> f64 {
        (5.0 * self.average_mass()).max(2.0 * self.starting_masses()[0])
    }

    /// How many times faster than in reality planets grow and the gas fades. Everything else that belongs to the growth speed-up, and is not gravity, follows it.
    pub fn gas_pace(&self) -> f64 {
        USUAL_SPEEDUP / self.slowdown()
    }
}
