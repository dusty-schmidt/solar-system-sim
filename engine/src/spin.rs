//! How fast each planet turns, and how its axis is tilted. A record only: it never changes the motion.
//!
//! A hit that is not head-on sets a body turning, as a push beside the middle does with a door. What counts is "spin" (angular momentum): how heavy the two
//! bodies are, how fast they come, and how far off centre. It does not get lost, so the merged body has the spin of the two bodies and that of the hit.
//! Later the star slows planets near it down with its tides, until the same side always faces it. Sources and assumptions: PHYSICS.md, Turning.
//!
//! Spin is an arrow here. It points along the axis, on the side from which the body is seen turning anticlockwise, as the Earth is from above its north pole.
use crate::biography::Orbit;
use crate::inside::LAYERS;
use crate::materials::Matter;
use crate::settings::*;
use crate::sim::Sim;
use crate::vectors::*;
use std::f64::consts::PI;

/// To turn kilograms per cubic metre into Suns per cubic AU.
const DENSITY: f64 = 1.495978707e11 * 1.495978707e11 * 1.495978707e11 / 1.98892e30;
/// To turn pascals into Suns per AU per year squared.
const PASCAL: f64 = 1.495978707e11 * 3.15576e7 * 3.15576e7 / 1.98892e30;
/// How stiff rock is, in pascals.
const STIFFNESS: f64 = 3e10;
/// Tides knead a body, and turn one part in so many of the work into heat ("Q" in the literature). That is what slows it down. ASSUMPTION: 100, about that of
/// solid rock. The Earth with its seas has 12.
const SPRINGY: f64 = 100.0;
/// A body counts as locked when its spin is this close to that of one turn per round.
const LOCKED: f64 = 0.01;

/// The size of a body, and how hard it is to set turning.
pub struct Ball {
    pub mass: f64,
    pub radius: f64,
    /// Spin divided by turning speed, in radians per year ("moment of inertia"). Mass far from the axis counts for more.
    pub inertia: f64,
}

impl Ball {
    /// Made of layers, as in inside.rs.
    pub fn new(mass: f64, matter: &Matter) -> Ball {
        let (mut volume, mut inertia, mut inner) = (0.0, 0.0, 0.0f64);
        for (mass, (_, density)) in matter.layers(mass).into_iter().zip(LAYERS) {
            volume += mass.max(0.0) / (density * DENSITY);
            let outer = (3.0 * volume / (4.0 * PI)).cbrt();
            inertia += 8.0 * PI / 15.0 * density * DENSITY * (outer.powi(5) - inner.powi(5));
            inner = outer;
        }
        Ball { mass, radius: inner, inertia }
    }

    /// The most spin that it can have. Turning faster, its ground would fly off at the equator.
    fn most(&self) -> f64 {
        self.inertia * (G * self.mass / self.radius.powi(3)).sqrt()
    }

    /// How much spin per year the tides of a body with the mass `other` take, at this distance (Gladman et al. 1996, Icarus 122, 166).
    pub fn tides(&self, other: f64, distance: f64) -> f64 {
        let density = self.mass / (4.0 / 3.0 * PI * self.radius.powi(3));
        let bends = 1.5 / (1.0 + 19.0 / 2.0 * STIFFNESS * PASCAL * self.radius / (density * G * self.mass)); // "k2"
        3.0 * G * other * other * bends / SPRINGY * self.radius.powi(5) / distance.powi(6)
    }
}

/// The way of a body round the star, or of a moon round its planet.
pub struct Round {
    pub size: f64,
    pub stretch: f64,
    pub years: f64,
    axis: Vector,    // of length 1, at right angles to the orbit
    pub around: f64, // the mass in the middle
}

/// What the page shows.
pub struct Turning {
    pub days: f64, // for one turn, as seen from the stars
    pub tilt: f64, // of the axis, in radians: 0 is upright on the orbit, and more than half pi means that it turns backwards
    pub locked: bool,
}

impl Sim {
    pub fn ball(&self, i: usize) -> Ball {
        Ball::new(self.mass[i], &self.matter[i])
    }

    /// The spin that a merger of `i` and `j` brings. `off_centre` points along the axis of the hit, and is 0 long if it is head-on and 1 if they only just touch.
    /// `from_afar` is the square of their speed before they fell towards each other. Bodies are too wide in the simulation, so this is
    /// worked out for two of real size that hit each other in the same way.
    pub fn spin_of_hit(&self, i: usize, j: usize, off_centre: Vector, from_afar: f64) -> Vector {
        let (a, b) = (self.ball(i), self.ball(j));
        let (mass, touching) = (a.mass + b.mass, a.radius + b.radius);
        let speed = (from_afar + 2.0 * G * mass / touching).sqrt();
        off_centre.map(|x| a.mass * b.mass / mass * speed * touching * x)
    }

    /// Body `i` has just taken in `more`, which brought this spin along.
    pub fn add_spin(&mut self, i: usize, more: Option<Vector>) {
        self.spin[i] = self.spin[i].zip(more).map(|(own, more)| along(own, 1.0, more));
    }

    /// Nothing can turn faster than its pull can hold together. What is too much leaves with a little matter from the equator.
    pub fn limit_spin(&mut self, i: usize) {
        let most = self.ball(i).most();
        self.spin[i] = self.spin[i].map(|spin| spin.map(|x| x * (most / length(spin).max(most))));
    }

    /// Body `i` had this `mass` and `matter` until its outside broke off. The rest goes on turning as fast as before.
    pub fn keep_turning(&mut self, i: usize, mass: f64, matter: &Matter) {
        let share = self.ball(i).inertia / Ball::new(mass, matter).inertia;
        self.spin[i] = self.spin[i].map(|spin| spin.map(|x| share * x));
    }

    /// Once a year: tides. Those of the star, or of the planet that a moon goes round, push the spin of a body straight towards that of one turn per round, upright on its orbit. Sped up as much as growth is.
    pub fn slow_spins(&mut self) {
        if self.steps % self.steps_per_year() != 0 {
            return;
        }
        let years = self.pace() * self.steps_per_year() as f64 * self.step_length();
        let star_velocity = self.star_velocity();
        for i in 0..self.count() {
            if !self.has_ground(i) {
                self.spin[i] = None; // most of it would now come from gas, and how much nobody can work out yet
            }
            self.move_moon(i, years);
            let Some(spin) = self.spin[i].filter(|&spin| spin != [0.0; 3]) else { continue };
            let Some(round) = self.round(i, star_velocity) else { continue };
            let ball = self.ball(i);
            let missing = subtract(round.axis.map(|x| ball.inertia * 2.0 * PI / round.years * x), spin);
            let share = (years * ball.tides(round.around, round.size) / length(missing)).min(1.0);
            if share > 0.0 {
                self.spin[i] = Some(along(spin, share, missing));
            }
        }
    }

    /// `None` for a body that is flying away.
    pub fn round(&self, i: usize, star_velocity: Vector) -> Option<Round> {
        let (position, velocity, around) = match self.planet_of(i) {
            Some((planet, _)) => {
                (subtract(self.position[i], self.position[planet]), subtract(self.velocity[i], self.velocity[planet]), self.mass[planet])
            }
            None => (self.position[i], subtract(self.velocity[i], star_velocity), self.star_mass),
        };
        let orbit = Orbit::new(position, velocity, around + self.mass[i]);
        let axis = cross(position, velocity);
        let long = length(axis);
        (orbit.size > 0.0 && long > 0.0).then(|| Round {
            size: orbit.size,
            stretch: orbit.stretch,
            years: orbit.years(around + self.mass[i]),
            axis: axis.map(|x| x / long),
            around,
        })
    }

    /// How a body turns, or why that is not known.
    pub fn turning(&self, i: usize) -> Result<Turning, &'static str> {
        if !self.has_ground(i) {
            return Err("How fast a planet with much gas turns cannot be worked out yet, so it is left out");
        }
        let spin = self.spin[i].ok_or("How it turns is not known, because its record begins too late")?;
        if spin == [0.0; 3] {
            return Err("Nothing has merged with it yet, so how it turns is not known");
        }
        let round = self.round(i, self.star_velocity()).ok_or("It is flying away, so its axis cannot be compared with an orbit")?;
        let (ball, long) = (self.ball(i), length(spin));
        let locked = ball.inertia * 2.0 * PI / round.years;
        Ok(Turning {
            days: 365.25 * 2.0 * PI * ball.inertia / long,
            tilt: (dot(spin, round.axis) / long).clamp(-1.0, 1.0).acos(),
            locked: length(subtract(spin, round.axis.map(|x| locked * x))) < LOCKED * locked,
        })
    }

    /// The direction of the axis, of length 1, if it is known.
    pub fn axis(&self, i: usize) -> Option<Vector> {
        let spin = self.spin[i].filter(|&spin| self.has_ground(i) && spin != [0.0; 3])?;
        Some(spin.map(|x| x / length(spin)))
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn rock(mass: f64) -> Matter {
        Matter { metal: 0.325 * mass, ..Matter::default() }
    }
    /// Bodies of rock and metal around a Sun without gas. Mass in Earths, distance in AU.
    pub fn system(bodies: &[(f64, f64)]) -> Sim {
        let given = serde_json::json!({ "drag": false, "gasPull": 0, "gasDiskMass": 0 });
        let mut sim = Sim::empty(Settings::new(given.as_object().unwrap()).unwrap(), None);
        for (k, &(earths, distance)) in bodies.iter().enumerate() {
            let mass = earths * EARTH;
            sim.add_body([distance, 0.0, 0.0], [0.0, (G / distance).sqrt(), 0.0], mass, rock(mass), k as u32 + 1);
        }
        sim
    }
    /// The spin of a body like the Earth that turns once in this many days.
    pub fn turns_in(sim: &Sim, i: usize, days: f64) -> f64 {
        sim.ball(i).inertia * 2.0 * PI * 365.25 / days
    }

    #[test]
    fn the_earth_has_its_real_size_and_spin() {
        let earth = Ball::new(EARTH, &rock(EARTH));
        assert!((earth.radius * 1.495978707e8 / 6371.0 - 1.0).abs() < 0.01, "{}", earth.radius);
        let share = earth.inertia / (earth.mass * earth.radius * earth.radius);
        assert!((share - 0.331).abs() < 0.02, "{share}"); // as measured; 0.4 if it were the same all through
        let shortest = 24.0 * 365.25 * 2.0 * PI * earth.inertia / earth.most();
        assert!((shortest - 1.4).abs() < 0.05, "hours for one turn at which the ground flies off: {shortest}");
    }

    #[test]
    fn a_hit_like_the_one_that_made_our_moon_gives_a_day_of_a_few_hours() {
        // A body like Mars at 45 degrees, hardly faster than it falls: the Earth and the Moon together have the spin of an Earth with a day of about 4 hours.
        let mut sim = system(&[(0.9, 1.0), (0.107, 1.0)]);
        sim.spin[0] = Some(sim.spin_of_hit(0, 1, [0.0, 0.0, 0.5f64.sqrt()], 0.0));
        let turning = sim.turning(0).ok().unwrap();
        assert!((3.5..6.0).contains(&(24.0 * turning.days)) && turning.tilt < 1e-6, "{} hours", 24.0 * turning.days);
    }

    #[test]
    fn no_planet_turns_so_fast_that_it_flies_apart_and_a_broken_one_turns_as_before() {
        let mut sim = system(&[(1.0, 1.0)]);
        let most = sim.ball(0).most();
        sim.add_spin(0, Some([0.0, 3.0 * most, 0.0]));
        sim.limit_spin(0);
        assert!((length(sim.spin[0].unwrap()) / most - 1.0).abs() < 1e-12);
        let (days, matter) = (sim.turning(0).ok().unwrap().days, sim.matter[0]);
        sim.mass[0] *= 0.7;
        sim.keep_turning(0, EARTH, &matter);
        assert!((sim.turning(0).ok().unwrap().days / days - 1.0).abs() < 1e-9);
    }

    #[test]
    fn tides_lock_planets_near_the_star_and_leave_the_others_alone() {
        let mut sim = system(&[(1.0, 0.1), (1.0, 1.0)]);
        for i in 0..2 {
            sim.spin[i] = Some([turns_in(&sim, i, 0.5), 0.0, 0.0]); // lying on its side
        }
        // By hand, for the second one: about 1e11 years. The first is 10 times nearer, so a million times quicker.
        for _ in 0..1000 {
            sim.slow_spins(); // a year each, 1,000 with the speed-up
        }
        let (near, far) = (sim.turning(0).ok().unwrap(), sim.turning(1).ok().unwrap());
        assert!(near.locked && near.tilt < 0.01 && (near.days - 365.25 * 0.1f64.powf(1.5)).abs() < 0.2, "{} days", near.days);
        assert!(!far.locked && (far.days - 0.5).abs() < 0.001 && (far.tilt - PI / 2.0).abs() < 0.001);
    }
}
