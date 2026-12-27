//! Auto mode, for a screen that is left on. A system grows up as fast as the computer can work it out. After that it slows down to show
//! planets hitting or just missing each other, and races through the quiet years in between. A settled system makes way for a new one.
//! The numbers are choices about viewing, not physics.
use crate::disk::Random;
use crate::orbits::move_along_orbit;
use crate::settings::{G, Settings};
use crate::sim::Sim;
use crate::vectors::*;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// Simulated years per second: more than any computer can do, so as fast as it goes.
pub const RACE: f64 = 1e3;
/// While two planets meet: at the distance of the Earth, one round takes ten seconds.
const WATCH: f64 = 0.1;
/// For a system that has settled.
const CALM: f64 = 0.5;
/// The nearer a meeting is, the slower time goes: at this many seconds before it, if the pace stayed as it is.
const EASE_SECONDS: f64 = 4.0;
/// How many years to look ahead for meetings, and how often to look again.
const AHEAD: f64 = 20.0;
const LOOK_EVERY: f64 = 5.0;
/// In years. While following two planets ahead, they are taken to go straight on for this long.
const STRIDE: f64 = 0.02;

/// A system has settled when no two planets have merged for the last half of its late stage (late.rs), but not before LEAST years of that.
/// After MOST years it makes way anyway, and so does one that never gets there. That limit is for the usual growth: with slower growth
/// (`slowdown` in settings.rs) it is later.
const LEAST: f64 = 500_000.0;
const MOST: f64 = 5_000_000.0;
const NEVER_LATE: f64 = 300_000.0;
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

/// When planets last met and when they will meet next.
#[derive(Default)]
pub struct Meetings {
    looked: Option<f64>, // all of these are years
    last: Option<f64>,
    next: Option<f64>,
}

impl Meetings {
    /// Looks ahead again if it is time to.
    pub fn update(&mut self, sim: &Sim) {
        if self.next.is_some_and(|next| next <= sim.time) {
            self.last = self.next.take();
            self.looked = None;
        }
        // Halfway to a meeting, look again. By then the pulls of others may have changed it.
        let wait = self.next.zip(self.looked).map_or(LOOK_EVERY, |(next, looked)| (0.5 * (next - looked)).clamp(0.5, LOOK_EVERY));
        if self.looked.is_none_or(|looked| sim.time >= looked + wait) {
            self.looked = Some(sim.time);
            self.next = next_meeting(sim, AHEAD).map(|years| sim.time + years);
        }
    }

    /// Simulated years per second.
    pub fn pace(&self, sim: &Sim) -> f64 {
        if settled(sim) {
            return CALM;
        }
        if sim.late.is_none() {
            return RACE;
        }
        let years = |to: Option<f64>| to.map_or(f64::INFINITY, |year| (year - sim.time).abs());
        (years(self.last).min(years(self.next)) / EASE_SECONDS).clamp(WATCH, RACE)
    }
}

/// How many years from now two planets will next hit or just miss each other, if that is at most `ahead` years.
/// Each is followed along its own orbit. The pulls between planets change those too slowly to matter for so short a time.
fn next_meeting(sim: &Sim, ahead: f64) -> Option<f64> {
    let (star, least) = (sim.star_velocity(), sim.settings.planet_mass());
    let is_planet = |&i: &usize| sim.mass[i] >= least && !sim.history.moons.contains_key(&sim.id[i]);
    let planets: Vec<usize> = (0..sim.count()).filter(is_planet).collect();
    let mut soonest = ahead;
    for (k, &i) in planets.iter().enumerate() {
        for &j in &planets[k + 1..] {
            let near = near_miss(sim, i, j);
            let (one, two) = (sim.orbit_from(i, star), sim.orbit_from(j, star));
            // Do the two rings that they stay in overlap? Not if the farthest point of one is closer in than the nearest of the other.
            // A body that flies away has no farthest point.
            let ring = |size: f64, stretch: f64| (size * (1.0 - stretch), if size > 0.0 { size * (1.0 + stretch) } else { f64::INFINITY });
            let ((from, to), (other_from, other_to)) = (ring(one.size, one.stretch), ring(two.size, two.stretch));
            if from > other_to + near || other_from > to + near {
                continue;
            }
            if let Some(years) = first_meeting([i, j].map(|i| Follow::new(sim, i, star)), near, soonest) {
                soonest = years;
            }
        }
    }
    (soonest < ahead).then_some(soonest)
}

/// So close that it is worth watching: they touch or nearly do, or come so near that one can throw the other onto a new orbit.
fn near_miss(sim: &Sim, i: usize, j: usize) -> f64 {
    let touching = sim.radius(sim.mass[i]) + sim.radius(sim.mass[j]);
    f64::max(1.5 * touching, sim.close_distance(i, j) / 9.0)
}

/// A planet on its orbit around the star.
struct Follow {
    position: Vector,
    velocity: Vector,
    strength: f64, // of the pull that holds it there
}

impl Follow {
    fn new(sim: &Sim, i: usize, star: Vector) -> Follow {
        Follow { position: sim.position[i], velocity: subtract(sim.velocity[i], star), strength: G * (sim.star_mass + sim.mass[i]) }
    }
}

fn first_meeting([mut one, mut two]: [Follow; 2], near: f64, within: f64) -> Option<f64> {
    let mut years = 0.0;
    while years < within {
        let (apart, speed) = (subtract(two.position, one.position), subtract(two.velocity, one.velocity));
        let closest = (-dot(apart, speed) / dot(speed, speed)).clamp(0.0, STRIDE); // years from here
        if length(along(apart, closest, speed)) < near {
            return Some(years + closest).filter(|&years| years < within);
        }
        for planet in [&mut one, &mut two] {
            move_along_orbit(&mut planet.position, &mut planet.velocity, planet.strength, STRIDE);
        }
        years += STRIDE;
    }
    None
}

pub fn settled(sim: &Sim) -> bool {
    let Some(late) = sim.late else { return sim.time >= NEVER_LATE * sim.settings.slowdown() };
    let (years, least) = (sim.time - late.since, sim.settings.planet_mass());
    let quiet_since = late.since + years / 2.0;
    let quiet = || !sim.history.merges.iter().rev().take_while(|m| m.year() > quiet_since).any(|m| m.mass_lost() >= least);
    years >= MOST || (years >= LEAST && quiet())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::Merger;
    use crate::late::Late;
    use crate::materials::Matter;
    use crate::settings::EARTH;

    /// Two planets on circles, the outer one this many degrees behind the inner one, and going round backwards if `backwards`.
    fn two_planets(inner: f64, outer: f64, degrees: f64, backwards: bool) -> Sim {
        let mut sim = Sim::empty(Settings::new(&Map::new()).unwrap(), None);
        let mut add = |distance: f64, angle: f64, way: f64, id: u32| {
            let (sin, cos) = angle.sin_cos();
            let speed = way * (G / distance).sqrt();
            sim.add_body([distance * cos, distance * sin, 0.0], [-speed * sin, speed * cos, 0.0], EARTH, Matter::default(), id);
        };
        add(inner, 0.0, 1.0, 1);
        add(outer, degrees.to_radians(), if backwards { -1.0 } else { 1.0 }, 2);
        sim.late = Some(Late { since: 0.0, step: 0.04 });
        sim
    }

    #[test]
    fn meetings_are_seen_in_advance() {
        // Towards each other, half a round apart: they meet after a quarter of a year.
        let next = next_meeting(&two_planets(1.0, 1.001, 180.0, true), AHEAD).unwrap();
        assert!((next - 0.25).abs() < 0.01, "{next}");
        assert!(next_meeting(&two_planets(1.0, 1.2, 180.0, true), AHEAD).is_none(), "these never come close");
    }

    #[test]
    fn time_slows_down_for_a_meeting_and_races_when_it_is_quiet() {
        let mut sim = two_planets(1.0, 1.2, 180.0, false);
        let mut meetings = Meetings::default();
        meetings.update(&sim);
        assert_eq!(meetings.pace(&sim), RACE);
        meetings.next = Some(10.0);
        let far = meetings.pace(&sim);
        sim.time = 9.0;
        let near = meetings.pace(&sim);
        sim.time = 10.0;
        meetings.update(&sim);
        assert!(RACE > far && far > near && near > WATCH && meetings.pace(&sim) == WATCH);
        sim.time = 1e5;
        meetings.update(&sim);
        assert_eq!(meetings.pace(&sim), RACE);
        sim.late = None;
        sim.time = 10.0;
        assert_eq!(meetings.pace(&sim), RACE, "a young system grows up as fast as it can");
    }

    #[test]
    fn a_system_has_settled_when_its_planets_have_not_merged_for_a_long_time() {
        let mut sim = two_planets(1.0, 1.2, 0.0, false);
        let mut settled_at = |year: f64, mass: f64| {
            sim.time = year;
            sim.history.merges = vec![Merger(400_000.0, 1, 3, EARTH, mass)];
            settled(&sim)
        };
        assert!(!settled_at(LEAST - 1.0, 0.0) && settled_at(LEAST, 0.0), "small bodies do not count");
        assert!(!settled_at(LEAST, EARTH) && settled_at(800_000.0, EARTH) && settled_at(MOST, EARTH));
        sim.late = None;
        sim.time = NEVER_LATE;
        assert!(settled(&sim));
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
