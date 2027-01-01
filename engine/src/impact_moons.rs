//! Moons made by giant impacts, probably as ours was. A record only: it never changes the motion.
//!
//! When two planets hit each other off centre, a part of the smaller one misses the larger one and goes on. Some of that ends up in orbit, as a disk of molten
//! rock, and about half of the disk becomes a moon. All of that follows from formulas fitted to computer simulations of single hits.
//!
//! Such a moon is born a few planet radii away. Planets are drawn into hits here by being 50 times too wide, so a body that far out would be inside its own planet.
//! That is why the moon is not a body like the others. Its mass stays in that of the planet, and only its distance is followed: tides push it outwards if the
//! planet turns faster than the moon goes round, and pull it in if not. Sources and assumptions: PHYSICS.md, Moons from impacts.
use crate::breaking::Hit;
use crate::materials::Matter;
use crate::settings::*;
use crate::sim::Sim;
use crate::spin::Ball;
use crate::vectors::*;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// The simulated hits behind the formula had a smaller body with at least this part of the mass of both. For lighter ones it says nothing.
const LIGHTEST: f64 = 0.1;
/// How far off centre the hit has to be: from, to, and up to how many times the escape speed. Outside of this the formula is wrong by more than 2 times.
const TESTED: [(f64, f64, f64); 2] = [(0.4, 0.7, 1.4), (0.4, 0.8, 1.1)];
/// From these masses on, all of the disk is vapour, and moonlets in it would be dragged into the planet before they can grow (Nakajima et al. 2022).
const ALL_VAPOUR: f64 = 6.0 * EARTH;
const ALL_VAPOUR_ICY: f64 = EARTH;
/// The part of the disk that ends up in the moon. The rest falls onto the planet. ASSUMPTION: always the same. Simulations give 0.2 to 0.55.
const COLLECTED: f64 = 0.5;
/// Where the moon forms, in Roche limits (Salmon & Canup 2012, arXiv:1210.0932).
const BORN_AT: f64 = 2.15;
/// The nearer the star, the more of the disk it pulls away: a round of this many days leaves 1 / e of it (arXiv:2608.04512).
const STAR_TAKES: f64 = 18.81;

/// Its mass is part of that of the planet.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImpactMoon {
    pub mass: f64,
    pub distance: f64, // AU, from the middle of the planet
    pub axis: Vector,  // of length 1, at right angles to its orbit
    pub since: f64,    // year
}

impl ImpactMoon {
    /// Years for one round.
    pub fn round(&self, planet: f64) -> f64 {
        (self.distance.powi(3) / planet).sqrt()
    }

    /// Its angular momentum. `planet` is the mass of the two together, as everywhere here.
    fn spin(&self, planet: f64) -> f64 {
        self.mass * (G * planet * self.distance).sqrt()
    }
}

/// How large the part is that two circles share. `apart` is from middle to middle.
fn shared_area(apart: f64, a: f64, b: f64) -> f64 {
    if apart >= a + b {
        return 0.0;
    }
    if apart <= (a - b).abs() {
        return PI * a.min(b).powi(2);
    }
    let corner = |one: f64, other: f64| ((apart * apart + one * one - other * other) / (2.0 * apart * one)).clamp(-1.0, 1.0).acos();
    let kite = (a + b - apart) * (apart + a - b) * (apart - a + b) * (apart + a + b);
    a * a * corner(a, b) + b * b * corner(b, a) - 0.5 * kite.max(0.0).sqrt()
}

/// The volume of a ball that flies straight into a larger one, `apart` off centre. What misses the larger one does not count.
fn volume_that_hits(apart: f64, large: f64, small: f64) -> f64 {
    const SLICES: usize = 100;
    let angle = PI / SLICES as f64;
    let slice = |k: usize| {
        let across = small * ((k as f64 + 0.5) * angle).sin();
        shared_area(apart, large, across) * across * angle
    };
    (0..SLICES).map(slice).sum()
}

impl Hit {
    /// The mass that goes into orbit around the merged planet (Canup 2008, Icarus 196, 518, formulas B.1 to B.4). It goes as the square of what misses the larger body.
    pub fn debris(&self) -> f64 {
        let mass = self.masses[0] + self.masses[1];
        let (small, speed) = (self.masses[1] / mass, (self.speed_squared / self.escape_squared).sqrt());
        let tested = TESTED.iter().any(|&(from, to, fastest)| (from..=to).contains(&self.off_centre) && speed <= fastest);
        if small < LIGHTEST || !tested {
            return 0.0;
        }
        // The smaller body has a core of twice the density of its rock and half its radius.
        let ([large, radius], core) = (self.radii, self.radii[1] / 2.0);
        let apart = self.off_centre * (large + radius);
        let hits = volume_that_hits(apart, large, radius) + volume_that_hits(apart, large, core);
        let misses = small * (1.0 - hits / (4.0 / 3.0 * PI * (radius.powi(3) + core.powi(3))));
        2.8 * (0.1 / small).powf(1.25) * misses * misses * mass
    }
}

impl Sim {
    /// The closest that a moon of planet `i` can be without being torn apart, the "Roche limit". The moon is made of what the planet has outside of its metal
    /// core. ASSUMPTION: rock and ice in the same proportion as there.
    fn torn_apart_within(&self, i: usize, moon: f64) -> f64 {
        let (planet, matter) = (self.mass[i], self.matter[i]);
        let core = planet - matter.layers(planet)[0];
        let of_moon = Matter { metal: 0.0, sulfide: 0.0, gas: 0.0, gas_carbon: 0.0, gas_oxygen: 0.0, ..matter }.part(moon / core);
        let density = |ball: Ball| ball.mass / ball.radius.powi(3);
        let ball = self.ball(i);
        2.456 * ball.radius * (density(self.ball(i)) / density(Ball::new(moon, &of_moon))).cbrt()
    }

    /// Two bodies have merged into planet `i`, and `debris` of the mass went into orbit. `self.spin` still holds all of the spin; the moon takes its part.
    pub fn form_moon(&mut self, i: usize, debris: f64) {
        let mass = self.mass[i];
        let too_hot = if self.is_icy(i) { ALL_VAPOUR_ICY } else { ALL_VAPOUR };
        let Some(spin) = self.spin[i].filter(|_| debris > 0.0 && self.has_ground(i)) else { return };
        if mass < self.planet_mass() || mass >= too_hot {
            return;
        }
        let Some(round) = self.round(i, self.star_velocity()) else { return };
        let moon = COLLECTED * debris * (-STAR_TAKES / (365.25 * round.years)).exp();
        let distance = BORN_AT * self.torn_apart_within(i, moon);
        let all = length(spin);
        let mut new = ImpactMoon { mass: moon, distance, axis: spin.map(|x| x / all), since: self.time };
        if new.spin(mass) >= all || distance > self.farthest_moon(i) {
            return;
        }
        self.spin[i] = Some(along(spin, -new.spin(mass), new.axis));
        // An earlier moon farther out: the two nearly always merge (Citron et al. 2018, arXiv:1806.00506). Together they keep their spin.
        if let Some(old) = self.impact_moon[i] {
            let both = new.spin(mass) + old.spin(mass);
            new.mass += old.mass;
            new.distance = (both / new.mass).powi(2) / (G * mass);
        }
        self.impact_moon[i] = Some(new);
        self.event(format!("Debris of a big impact became a moon of #{}", self.id[i]));
    }

    /// A hit gives planet `i` this extra speed, all at once. The moon is not hit, so it stays behind if that is more than its own speed round the planet.
    pub fn shake_moon(&mut self, i: usize, speed: f64) {
        if self.impact_moon[i].is_some_and(|moon| speed * speed > G * self.mass[i] / moon.distance) {
            self.lose_moon(i, "A big impact tore the moon of", "away");
        }
    }

    /// The planet gets heavier or lighter, and its moon goes round closer or farther out. If more than half of the mass goes at once, the moon does too.
    pub fn moon_follows_mass(&mut self, i: usize, before: f64) {
        let share = self.mass[i] / before;
        if share <= 0.5 {
            self.impact_moon[i] = None;
        }
        if let Some(moon) = &mut self.impact_moon[i] {
            moon.distance /= share;
        }
    }

    /// Its mass stays with the planet. A moon that got loose goes round the star on nearly the same orbit, and in the end nearly always hits the planet
    /// (Hansen 2022, arXiv:2210.02603).
    fn lose_moon(&mut self, i: usize, what: &str, how: &str) {
        self.impact_moon[i] = None;
        self.event(format!("{what} #{} {how}", self.id[i]));
    }

    /// Beyond this distance the star pulls a moon away (Domingos et al. 2006, as in moons.rs). Infinite for a planet that is flying away.
    fn farthest_moon(&self, i: usize) -> f64 {
        self.round(i, self.star_velocity()).map_or(f64::INFINITY, |round| {
            0.4895 * (1.0 - 1.0305 * round.stretch) * round.size * (self.mass[i] / (3.0 * round.around)).cbrt()
        })
    }

    /// Tides over so many years. The moon raises a bulge on its planet. If the planet turns faster than the moon goes round, the bulge runs ahead and pulls the
    /// moon along: it moves outwards, and the planet slows down. If the planet turns more slowly, it is the other way round.
    pub fn move_moon(&mut self, i: usize, years: f64) {
        let Some(moon) = self.impact_moon[i] else { return };
        if !self.has_ground(i) {
            return self.lose_moon(i, "The moon of", "sank into the gas that its planet pulls in");
        }
        let Some(spin) = self.spin[i] else { return };
        let (ball, mass) = (self.ball(i), self.mass[i]);
        let own = moon.spin(mass);
        // How much faster the planet turns than the moon goes round, after `more` spin has gone from the planet to the moon.
        let ahead = |more: f64| (dot(spin, moon.axis) - more) / ball.inertia - (G * mass).powi(2) * (moon.mass / (own + more)).powi(3);
        let way = ahead(0.0).signum();
        // The pull goes as distance^-6, so as the spin of the moon to the power -12. That has an exact answer, however long the time.
        let grown = 1.0 + 13.0 * way * ball.tides(moon.mass, moon.distance) * years / own;
        let mut more = own * (grown.max(0.0).powf(1.0 / 13.0) - 1.0);
        // The spin of the moon at which the planet is the most ahead. On the way inwards both turn equally fast before that, or not at all.
        let most_ahead = (3.0 * ball.inertia * (G * mass).powi(2) * moon.mass.powi(3)).powf(0.25) - own;
        let end = if way < 0.0 && most_ahead < 0.0 { more.max(most_ahead) } else { more };
        if ahead(end) * way < 0.0 {
            // On the way both came to turn equally fast. From then on they always show each other the same side, and nothing moves any more.
            let (mut before, mut after) = (0.0, end);
            for _ in 0..50 {
                more = (before + after) / 2.0;
                if ahead(more) * way > 0.0 { before = more } else { after = more }
            }
        }
        self.spin[i] = Some(along(spin, -more, moon.axis));
        let distance = ((own + more) / moon.mass).powi(2) / (G * mass);
        if distance < self.torn_apart_within(i, moon.mass) {
            self.spin[i] = Some(along(spin, own, moon.axis));
            self.limit_spin(i);
            return self.lose_moon(i, "Tides pulled the moon of", "down, and it broke up");
        }
        if distance > self.farthest_moon(i) {
            return self.lose_moon(i, "The moon of", "drifted so far out that the star pulled it away");
        }
        self.impact_moon[i] = Some(ImpactMoon { distance, ..moon });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spin::tests::{system, turns_in};

    /// A hit between bodies of the same density.
    fn hit(small: f64, off_centre: f64, speed: f64) -> Hit {
        let masses = [1.0 - small, small];
        Hit { masses, radii: masses.map(f64::cbrt), off_centre, speed_squared: speed * speed, escape_squared: 1.0 }
    }
    const MOON: f64 = 0.0123 * EARTH;
    const EARTH_RADIUS: f64 = 6371.0 / 1.495978707e8;

    #[test]
    fn disks_are_as_heavy_as_in_simulations_of_single_hits() {
        // Mass of the smaller body, how far off centre, and the mass of the disk, as parts of the whole. The first four are runs of Canup (2008, Table 1) in which the
        // planet hardly turned before; the others those of Nakajima et al. (2022, Table 1) for 1 Earth, where the angle was 48.6 degrees.
        let runs = [(0.13, 0.70, 0.021), (0.11, 0.70, 0.0137), (0.13, 0.65, 0.0171), (0.15, 0.70, 0.0183)];
        for (small, off_centre, found) in runs.into_iter().chain([(0.13, 0.75, 0.014), (0.3, 0.75, 0.057), (0.45, 0.75, 0.092)]) {
            let ratio = hit(small, off_centre, 1.0).debris() / found;
            assert!((0.5..2.0).contains(&ratio), "{small} {off_centre}: {ratio}");
        }
    }

    #[test]
    fn hits_that_nobody_has_tested_make_no_moon() {
        assert!(hit(0.13, 0.6, 1.3).debris() > 0.0);
        for (small, off_centre, speed) in [(0.05, 0.7, 1.0), (0.13, 0.3, 1.0), (0.13, 0.9, 1.0), (0.13, 0.75, 1.2), (0.13, 0.6, 1.5)] {
            assert_eq!(hit(small, off_centre, speed).debris(), 0.0);
        }
    }

    #[test]
    fn a_hit_like_ours_makes_a_moon_like_ours() {
        let mut sim = system(&[(1.0, 1.0)]);
        sim.spin[0] = Some([0.0, 0.0, turns_in(&sim, 0, 0.17)]);
        let before = sim.spin[0].unwrap()[2];
        sim.form_moon(0, hit(0.13, 0.7, 1.0).debris() * EARTH);
        let moon = sim.impact_moon[0].unwrap();
        assert!((0.4..1.5).contains(&(moon.mass / MOON)), "{} Moons", moon.mass / MOON);
        assert!((5.0..7.0).contains(&(moon.distance / EARTH_RADIUS)), "{} radii of the Earth", moon.distance / EARTH_RADIUS);
        assert!(((sim.spin[0].unwrap()[2] + moon.spin(EARTH)) / before - 1.0).abs() < 1e-12, "no spin gets lost");
    }

    /// An Earth with a day of 5 hours and our Moon where it formed.
    fn young_earth() -> Sim {
        let mut sim = system(&[(1.0, 1.0)]);
        sim.spin[0] = Some([0.0, 0.0, turns_in(&sim, 0, 5.0 / 24.0)]);
        sim.impact_moon[0] = Some(ImpactMoon { mass: MOON, distance: 6.0 * EARTH_RADIUS, axis: [0.0, 0.0, 1.0], since: 0.0 });
        sim
    }

    #[test]
    fn tides_bring_our_moon_about_where_it_is() {
        let mut sim = young_earth();
        for _ in 0..4500 {
            sim.move_moon(0, 1e6);
        }
        // It is at 60 Earth radii now, and a day takes 24 hours.
        let away = sim.impact_moon[0].unwrap().distance / EARTH_RADIUS;
        assert!((55.0..70.0).contains(&away), "{away}");
        let hours = 24.0 * sim.turning(0).ok().unwrap().days;
        assert!((15.0..40.0).contains(&hours), "{hours}");
        // The size of the steps makes no difference.
        let mut other = young_earth();
        (0..45).for_each(|_| other.move_moon(0, 1e8));
        assert!((other.impact_moon[0].unwrap().distance / EARTH_RADIUS / away - 1.0).abs() < 1e-3);
    }

    #[test]
    fn a_moon_falls_if_its_planet_turns_too_slowly_and_stops_when_both_turn_alike() {
        let mut slow = young_earth();
        slow.spin[0] = Some([0.0, 0.0, turns_in(&slow, 0, 5.0)]);
        (0..1000).for_each(|_| slow.move_moon(0, 1e6));
        assert!(slow.impact_moon[0].is_none());

        // A tenth of the planet is heavy enough to stop it soon, as Charon did with Pluto.
        let mut heavy = young_earth();
        heavy.impact_moon[0].as_mut().unwrap().mass = 0.1 * EARTH;
        (0..1000).for_each(|_| heavy.move_moon(0, 1e6));
        let (moon, days) = (heavy.impact_moon[0].unwrap(), heavy.turning(0).ok().unwrap().days);
        assert!((365.25 * moon.round(EARTH) / days - 1.0).abs() < 1e-3, "{days} days");
        let after = heavy.impact_moon[0].unwrap().distance;
        heavy.move_moon(0, 1e9);
        assert!((heavy.impact_moon[0].unwrap().distance / after - 1.0).abs() < 1e-9);
    }

    #[test]
    fn later_hits_take_far_moons_away_and_leave_near_ones() {
        // Citron et al. (2018) tried a moon at 18 Earth radii. After a tenth of an Earth at 1.4 times the escape speed it was still there in 88 of 100 cases, and
        // at 2 times in fewer than half.
        let escape = (2.0 * G * EARTH / EARTH_RADIUS).sqrt();
        for (speed, stays) in [(1.4, true), (2.0, false)] {
            let mut sim = young_earth();
            sim.impact_moon[0].as_mut().unwrap().distance = 18.0 * EARTH_RADIUS;
            sim.shake_moon(0, 0.1 / 1.1 * speed * escape);
            assert_eq!(sim.impact_moon[0].is_some(), stays, "{speed}");
        }
    }

    #[test]
    fn two_planets_that_merge_in_a_run_get_a_moon_unless_they_are_too_heavy() {
        for (scale, expected) in [(1.0, true), (10.0, false)] {
            let mut sim = system(&[(0.87 * scale, 1.0), (0.13 * scale, 1.0)]);
            sim.grown_mass = 0.1 * EARTH;
            let touching = sim.radius(sim.mass[0]) + sim.radius(sim.mass[1]);
            // Nearly as slow as two bodies can meet, and 0.7 off centre.
            let speed = (2.0 * G * scale * EARTH / touching).sqrt();
            sim.position[1] = along(sim.position[0], 1.0, [0.99 * touching * 0.51f64.sqrt(), 0.99 * touching * 0.7, 0.0]);
            sim.previous = vec![sim.position[0], along(sim.position[1], 0.01, [speed, 0.0, 0.0])];
            sim.velocity[1] = along(sim.velocity[0], 1.0, [-speed, 0.0, 0.0]);
            sim.collide(&[(0, 1)]);
            assert_eq!(sim.count(), 1);
            assert_eq!(sim.impact_moon[0].is_some(), expected, "{scale}");
            assert!((sim.mass[0] / (scale * EARTH) - 1.0).abs() < 1e-12, "the moon still counts as part of the planet");
            assert_eq!(Sim::load(&sim.save(), None).unwrap().impact_moon, sim.impact_moon, "a saved run remembers it");
        }
    }
}
