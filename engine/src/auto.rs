//! Auto mode, for a screen that is left on. The pace follows the collisions, and a settled system makes way for a new one.
//! The numbers are choices about viewing, not physics. One system takes two to three days.
//! They are for the usual growth. With slower growth (`slowdown` in settings.rs) the years are longer and go by faster.
use crate::disk::Random;
use crate::history::Merger;
use crate::settings::Settings;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// Simulated years per second: one year in 17 minutes, and one year in 10 seconds.
const SLOWEST: f64 = 0.001;
const FASTEST: f64 = 0.1;
/// Each of the last few mergers gets about this much time on screen.
const RECENT_MERGERS: usize = 5;
const SECONDS_PER_MERGER: f64 = 500.0;
/// A system has settled when it had fewer than QUIET mergers in the last WINDOW years, but not before MIN_YEARS.
const MIN_YEARS: f64 = 5000.0;
const MAX_YEARS: f64 = 40000.0;
const WINDOW: f64 = 3000.0;
const QUIET: usize = 8;
/// How long a settled system stays on screen.
pub const HOLD_SECONDS: f64 = 600.0;

#[derive(Clone, Serialize, Deserialize)]
pub struct Auto {
    pub base: Map<String, Value>, // the settings that the systems vary around
    pub cycle: usize,
}

impl Auto {
    pub fn around(s: &Settings) -> Auto {
        let base = json!({ "n": s.n, "sizeRange": s.size_range, "pullsFrom": s.pulls_from,
            "diskMass": s.disk_mass, "diskSlope": s.disk_slope, "starMass": s.star_mass, "radiusInflation": s.radius_inflation, "giantWidth": s.giant_width,
            "dragStrength": s.drag_strength, "moonGas": s.moon_gas, "gasPull": s.gas_pull, "pieces": s.pieces });
        let Value::Object(base) = base else { unreachable!() };
        Auto { base, cycle: 1 }
    }

    /// The next system: a new random disk, with up to twice the solids and 1.25 times the star of the base, or that much less.
    pub fn next(&mut self, random: &mut Random) -> Map<String, Value> {
        self.cycle += 1;
        self.base.retain(|name, _| !name.starts_with("particle")); // before version 1.5 there were light particles as well
        let mut next = self.base.clone();
        let mut vary = |name: &str, factor: f64, least: f64, most: f64| {
            let value = self.base[name].as_f64().unwrap() * factor.powf(2.0 * random.next() - 1.0);
            next.insert(name.to_string(), Value::from(value.clamp(least, most)));
        };
        vary("diskMass", 2.0, 1e-9, 0.05);
        vary("starMass", 1.25, 0.1, 3.0);
        next.insert("seed".to_string(), Value::from(1.0 + (random.next() * 1e9).floor()));
        next
    }
}

/// Simulated years per second. Slow while collisions come quickly, faster when they stop.
pub fn pace(year: f64, merges: &[Merger], slowdown: f64) -> f64 {
    let earlier = if merges.len() >= RECENT_MERGERS { merges[merges.len() - RECENT_MERGERS].year() } else { 0.0 };
    ((year - earlier) / (RECENT_MERGERS as f64 * SECONDS_PER_MERGER)).clamp(SLOWEST * slowdown, FASTEST * slowdown)
}

pub fn settled(year: f64, merges: &[Merger], slowdown: f64) -> bool {
    let lately = merges.iter().rev().take_while(|m| m.year() > year - WINDOW * slowdown).take(QUIET).count();
    year >= MAX_YEARS * slowdown || (year >= MIN_YEARS * slowdown && lately < QUIET)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mergers_in(years: impl Iterator<Item = f64>) -> Vec<Merger> {
        years.map(|year| Merger(year, 1, 2, 0.0, 0.0)).collect()
    }

    #[test]
    fn the_pace_is_slow_while_collisions_come_quickly() {
        let busy = mergers_in((0..5).map(|k| 99.0 + 0.2 * k as f64));
        assert_eq!(pace(0.0, &[], 1.0), SLOWEST);
        assert_eq!(pace(100.0, &busy, 1.0), SLOWEST);
        assert!(pace(200.0, &busy, 1.0) > pace(150.0, &busy, 1.0));
        assert_eq!(pace(30000.0, &busy, 1.0), FASTEST);
    }

    #[test]
    fn a_system_has_settled_when_it_is_old_and_quiet_or_very_old() {
        let many = mergers_in((0..QUIET).map(|k| 6000.0 + k as f64));
        assert!(!settled(MIN_YEARS - 1.0, &[], 1.0) && settled(MIN_YEARS, &[], 1.0));
        assert!(!settled(7000.0, &many, 1.0) && settled(7000.0, &many[1..], 1.0));
        assert!(settled(MAX_YEARS, &many, 1.0));
        assert!(!settled(MAX_YEARS, &many, 17.0), "slower growth gets more time");
    }

    #[test]
    fn the_next_system_is_always_valid() {
        let mut random = Random::new(1.0);
        let mut auto = Auto::around(&Settings::new(&Map::new()).unwrap());
        for _ in 0..100 {
            let next = Settings::new(&auto.next(&mut random)).unwrap();
            assert!(next.n == 2500 && next.star_mass >= 0.8 && next.star_mass <= 1.25);
        }
        assert_eq!(auto.cycle, 101);
    }
}
