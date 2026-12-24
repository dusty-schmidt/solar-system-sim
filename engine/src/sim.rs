//! The simulation: what it keeps track of, and what happens in one step.
//!
//! The star pulls thousands of times harder than anything else, so its pull is treated separately. In every step each body
//! 1. gets half a push from the pulls of the other bodies (`push`),
//! 2. moves along its orbit around the star, which a formula gives exactly (orbits.rs),
//! 3. gets the other half of the push.
//!
//! This is the "Wisdom-Holman" method. It allows long steps without orbits slowly growing or shrinking.
//! Between those come close passes, collisions and the drag of the gas, each in its own file.
use crate::card::Card;
use crate::settings::*;
use crate::vectors::*;
use std::time::Instant;

/// How many bodies a processor thread takes at a time. Handing them out one by one would take longer than the work itself.
pub const BATCH: usize = 256;

pub struct Sim {
    // One entry per body. Body number 5 is entry 5 of every list.
    pub position: Vec<Vector>, // from the star
    pub velocity: Vec<Vector>, // from the centre of mass of everything, which the star moves around a little too
    pub mass: Vec<f64>,
    pub id: Vec<f64>,          // stays the same when other bodies disappear and the lists get shorter
    pub pull: Vec<Vector>,     // of all other bodies together: change of velocity per year
    pub previous: Vec<Vector>, // position at the start of this step

    pub star_mass: f64,
    pub starting_mass: f64, // of an average body, at the start
    pub time: f64,
    pub mergers: usize,
    pub bounces: usize,
    pub fallen: usize, // into the star

    pub books: Books,
    pub card: Option<Card>, // the graphics card, if it does the gravity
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
    pub drag: f64,
}

impl Sim {
    /// `state` is a list of numbers made by export.js: how many bodies, star mass, average starting mass and time,
    /// then for each body its position (3 numbers), velocity (3), mass and id.
    pub fn new(state: &[f64], card: Option<Card>) -> Sim {
        let (header, numbers) = state.split_at(4);
        let bodies: Vec<&[f64]> = numbers.chunks_exact(8).collect();
        assert_eq!(bodies.len(), header[0] as usize, "damaged state file");
        let position: Vec<Vector> = bodies.iter().map(|b| [b[0], b[1], b[2]]).collect();
        let mut sim = Sim {
            previous: position.clone(),
            pull: vec![[0.0; 3]; position.len()],
            position,
            velocity: bodies.iter().map(|b| [b[3], b[4], b[5]]).collect(),
            mass: bodies.iter().map(|b| b[6]).collect(),
            id: bodies.iter().map(|b| b[7]).collect(),
            star_mass: header[1],
            starting_mass: header[2],
            time: header[3],
            mergers: 0,
            bounces: 0,
            fallen: 0,
            books: Books::default(),
            card,
            orders: Orders::default(),
            seconds: Seconds::default(),
        };
        assert!(sim.mass.iter().all(|&m| m < 10.0 * EARTH), "bodies this heavy collect gas, which the trial leaves out");
        sim.find_pulls();
        sim.books.start = sim.energy_and_spin();
        sim
    }

    /// The same list of numbers that `new` reads.
    pub fn state(&self) -> Vec<f64> {
        let mut state = vec![self.count() as f64, self.star_mass, self.starting_mass, self.time];
        for i in 0..self.count() {
            state.extend(self.position[i]);
            state.extend(self.velocity[i]);
            state.extend([self.mass[i], self.id[i]]);
        }
        state
    }

    pub fn count(&self) -> usize {
        self.position.len()
    }

    /// Moves everything forward by one step.
    pub fn step(&mut self) {
        self.previous.clone_from(&self.position);

        self.push(STEP / 2.0);
        self.follow_star(STEP / 2.0);
        let clock = Instant::now();
        let passing = self.move_close_passes(STEP);
        self.seconds.close_passes += clock.elapsed().as_secs_f64();

        let clock = Instant::now();
        self.move_along_orbits(STEP, &passing);
        self.seconds.orbits += clock.elapsed().as_secs_f64();
        self.follow_star(STEP / 2.0);
        self.time += STEP;

        let clock = Instant::now();
        self.collide();
        self.fall_into_star();
        self.seconds.collisions += clock.elapsed().as_secs_f64();

        let clock = Instant::now();
        self.find_pulls();
        self.seconds.gravity += clock.elapsed().as_secs_f64();
        self.push(STEP / 2.0);

        let clock = Instant::now();
        self.drag(STEP);
        self.seconds.drag += clock.elapsed().as_secs_f64();
    }

    /// Changes the velocities by what the pulls do in `years`.
    fn push(&mut self, years: f64) {
        for (velocity, pull) in self.velocity.iter_mut().zip(&self.pull) {
            *velocity = along(*velocity, years, *pull);
        }
    }

    /// The star is pulled around by the bodies. Positions are measured from it, so when it moves, all of them shift.
    fn follow_star(&mut self, years: f64) {
        let momentum = self.momentum();
        for position in &mut self.position {
            *position = along(*position, years / self.star_mass, momentum);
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

    /// Takes the bodies marked in `gone` off every list.
    pub fn remove(&mut self, gone: &[bool]) {
        fn keep_rest<T>(list: &mut Vec<T>, gone: &[bool]) {
            let mut marks = gone.iter();
            list.retain(|_| !marks.next().unwrap());
        }
        keep_rest(&mut self.position, gone);
        keep_rest(&mut self.velocity, gone);
        keep_rest(&mut self.mass, gone);
        keep_rest(&mut self.id, gone);
        keep_rest(&mut self.pull, gone);
        keep_rest(&mut self.previous, gone);
    }
}
