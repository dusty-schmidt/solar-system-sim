//! The simulation: what it keeps track of, and what happens in one step.
//!
//! The star pulls thousands of times harder than anything else, so its pull is treated separately. In every step each body
//! 1. gets half a push from the pulls of the other bodies (`push`),
//! 2. moves along its orbit around the star, which a formula gives exactly (orbits.rs),
//! 3. gets the other half of the push.
//!
//! This is the "Wisdom-Holman" method. It allows long steps without orbits slowly growing or shrinking.
//! Between those come close passes, collisions and the gas, each in its own file.
use crate::card::Card;
use crate::close_passes::Touch;
use crate::disk::make_disk;
use crate::gas::Gas;
use crate::history::History;
use crate::materials::Matter;
use crate::particles::{Particles, Sources};
use crate::settings::*;
use crate::vectors::*;
use std::time::Instant;

/// How many bodies a processor thread takes at a time. Handing them out one by one would take longer than the work itself.
pub const BATCH: usize = 256;
/// Messages kept for the page.
const EVENTS: usize = 40;

pub struct Sim {
    pub settings: Settings,

    // One entry per body. Body number 5 is entry 5 of every list.
    pub position: Vec<Vector>, // from the star
    pub velocity: Vec<Vector>, // from the centre of mass of everything, which the star moves around a little too
    pub mass: Vec<f64>,
    pub matter: Vec<Matter>,
    pub id: Vec<u32>,          // stays the same when other bodies disappear and the lists get shorter
    pub pull: Vec<Vector>,     // of all other bodies together: change of velocity per year
    pub previous: Vec<Vector>, // position at the start of this step

    pub particles: Particles,
    pub star_mass: f64,
    pub gas: Gas,
    pub time: f64,
    pub steps: usize,

    pub mergers: usize,
    pub bounces: usize,
    pub fallen: usize,  // into the star
    pub changes: usize, // goes up whenever a mass changes or a body disappears
    pub events: Vec<(f64, String)>,
    pub history: History,

    pub average_mass: f64, // of a body at the start
    pub grown_mass: f64,   // bodies heavier than this have clearly grown
    pub books: Books,
    pub card: Option<Card>,                         // the graphics card, if it does the gravity
    pub passes: Vec<(usize, usize, Option<Touch>)>, // close passes in this step, sorted, and whether the two touched
    pub orders: Orders,
    pub seconds: Seconds,
}

/// Checks that nothing is lost. Energy and spin (angular momentum) may only change for a reason, such as a collision.
#[derive(Default)]
pub struct Books {
    pub start: [f64; 4],     // energy, then spin around x, y and z
    pub explained: [f64; 4], // changes since the start that have a reason
}

/// Bodies from left to right, as last sorted by each of the searches in pairs.rs.
#[derive(Default)]
pub struct Orders {
    pub close: Vec<u32>,
    pub split: Vec<u32>,
    pub touching: Vec<u32>,
}

/// Time spent on each part, in seconds.
#[derive(Default)]
pub struct Seconds {
    pub close_passes: f64,
    pub orbits: f64,
    pub collisions: f64,
    pub gravity: f64,
    pub gas: f64,
    pub particles: f64,
}

impl Sim {
    /// A new disk around a new star.
    pub fn new(settings: Settings, card: Option<Card>) -> Sim {
        let mut sim = Sim::empty(settings, card);
        for (k, (position, velocity, mass, matter)) in make_disk(&sim.settings).into_iter().enumerate() {
            sim.add_body(position, velocity, mass, matter, k as u32 + 1);
        }
        sim.record_births();
        sim.add_particles();
        sim.find_pulls();
        sim.books.start = sim.energy_and_spin();
        sim
    }

    /// Only a star, and gas.
    pub fn empty(settings: Settings, card: Option<Card>) -> Sim {
        Sim {
            position: Vec::new(),
            velocity: Vec::new(),
            mass: Vec::new(),
            matter: Vec::new(),
            id: Vec::new(),
            pull: Vec::new(),
            previous: Vec::new(),
            particles: Particles::default(),
            star_mass: settings.star_mass,
            gas: Gas { left: settings.gas_disk_mass, ..Gas::default() },
            time: 0.0,
            steps: 0,
            mergers: 0,
            bounces: 0,
            fallen: 0,
            changes: 0,
            events: Vec::new(),
            history: History::default(),
            average_mass: settings.average_mass(),
            grown_mass: settings.grown_mass(),
            books: Books::default(),
            card,
            passes: Vec::new(),
            orders: Orders::default(),
            seconds: Seconds::default(),
            settings,
        }
    }

    pub fn count(&self) -> usize {
        self.position.len()
    }

    pub fn steps_per_year(&self) -> usize {
        (1.0 / self.settings.dt).round().max(1.0) as usize
    }

    /// Moves everything forward by one step.
    pub fn step(&mut self) {
        let step = self.settings.dt;
        self.previous.clone_from(&self.position);
        self.particles.previous.clone_from(&self.particles.position);
        self.push(step / 2.0);
        self.follow_star(step / 2.0);
        let has_particles = self.particles.count() > 0;
        let before = has_particles.then(|| Sources { position: self.position.clone(), velocity: self.velocity.clone() });

        let clock = Instant::now();
        let passing = self.move_close_passes(step);
        self.seconds.close_passes += clock.elapsed().as_secs_f64();

        let clock = Instant::now();
        self.move_along_orbits(step, &passing);
        self.seconds.orbits += clock.elapsed().as_secs_f64();

        let clock = Instant::now();
        if let Some(before) = before {
            self.move_particles(&before, step);
        }
        self.follow_star(step / 2.0);
        self.time += step;
        self.steps += 1;
        if has_particles {
            self.particle_contacts();
        }
        self.seconds.particles += clock.elapsed().as_secs_f64();

        let clock = Instant::now();
        self.collide();
        self.fall_into_star();
        self.seconds.collisions += clock.elapsed().as_secs_f64();

        let clock = Instant::now();
        self.find_pulls();
        self.seconds.gravity += clock.elapsed().as_secs_f64();
        self.push(step / 2.0);

        let clock = Instant::now();
        self.drag(step);
        self.gas(step);
        self.seconds.gas += clock.elapsed().as_secs_f64();
        self.record_growth();
    }

    /// Changes the velocities by what the pulls do in `years`.
    fn push(&mut self, years: f64) {
        let p = &mut self.particles;
        let bodies = self.velocity.iter_mut().zip(&self.pull);
        for (velocity, pull) in bodies.chain(p.velocity.iter_mut().zip(&p.pull)) {
            *velocity = along(*velocity, years, *pull);
        }
    }

    /// The star is pulled around by the bodies. Positions are measured from it, so when it moves, all of them shift.
    fn follow_star(&mut self, years: f64) {
        let momentum = self.momentum();
        self.shift(momentum.map(|p| years / self.star_mass * p));
    }

    pub fn shift(&mut self, by: Vector) {
        for position in self.position.iter_mut().chain(&mut self.particles.position) {
            *position = along(*position, 1.0, by);
        }
    }

    /// Mass times velocity of all bodies together. The star has exactly the opposite.
    pub fn momentum(&self) -> Vector {
        let mut sum = [0.0; 3];
        for (velocity, mass) in self.velocity.iter().zip(&self.mass) {
            sum = along(sum, *mass, *velocity);
        }
        sum
    }

    pub fn star_velocity(&self) -> Vector {
        self.momentum().map(|p| -p / self.star_mass)
    }

    /// After momentum came in from outside, for example with gas: measure all velocities from the new centre of mass.
    pub fn recentre(&mut self, gained: Vector) {
        let total = self.star_mass + self.mass.iter().sum::<f64>();
        for velocity in self.velocity.iter_mut().chain(&mut self.particles.velocity) {
            *velocity = along(*velocity, -1.0 / total, gained);
        }
    }

    pub fn add_body(&mut self, position: Vector, velocity: Vector, mass: f64, matter: Matter, id: u32) {
        self.position.push(position);
        self.velocity.push(velocity);
        self.mass.push(mass);
        self.matter.push(matter);
        self.id.push(id);
        self.pull.push([0.0; 3]);
        self.previous.push(position);
    }

    /// A number that no body has or had.
    pub fn next_id(&self) -> u32 {
        let ever_born = self.history.born.keys().last().copied().unwrap_or(0);
        let ever_merged = self.history.merges.iter().map(|m| m.kept().max(m.lost())).max().unwrap_or(0);
        let present = self.id.iter().copied().max().unwrap_or(0);
        ever_born.max(ever_merged).max(present) + 1
    }

    /// Takes the bodies marked in `gone` off every list.
    pub fn remove(&mut self, gone: &[bool]) {
        keep_rest(&mut self.position, gone);
        keep_rest(&mut self.velocity, gone);
        keep_rest(&mut self.mass, gone);
        keep_rest(&mut self.matter, gone);
        keep_rest(&mut self.id, gone);
        keep_rest(&mut self.pull, gone);
        keep_rest(&mut self.previous, gone);
    }

    pub fn event(&mut self, text: String) {
        self.events.push((self.time, text));
        if self.events.len() > EVENTS {
            self.events.remove(0);
        }
    }
}

pub fn keep_rest<T>(list: &mut Vec<T>, gone: &[bool]) {
    let mut marks = gone.iter();
    list.retain(|_| !marks.next().unwrap());
}
