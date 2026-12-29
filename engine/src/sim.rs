//! The simulation: what it keeps track of, and what happens in one step.
//!
//! The star pulls thousands of times harder than anything else, so its pull is treated separately. In every step each body
//! 1. gets half a push from the pulls of the other bodies (`push`),
//! 2. moves along its orbit around the star, which a formula gives exactly (orbits.rs),
//! 3. gets the other half of the push.
//!
//! This is the "Wisdom-Holman" method. It allows long steps without orbits slowly growing or shrinking.
//! Between those come close passes, collisions and the gas, each in its own file.
use crate::air::Air;
use crate::card::Card;
use crate::climate::Climate;
use crate::close_passes::{Group, Touch};
use crate::disk::make_disk;
use crate::gas::{Gas, rain_of};
use crate::history::History;
use crate::impact_moons::ImpactMoon;
use crate::late::Late;
use crate::materials::Matter;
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
    pub heat: Vec<f64>,                // degrees that the inside is warmer than the surroundings, if it were all rock
    pub rain: Vec<f64>,                // rock and ice falling onto it lately, in Earths per year at the real pace (gas.rs)
    pub air: Vec<Air>,                 // gases in it and around it
    pub climate: Vec<Option<Climate>>, // of planets, as last worked out
    pub spin: Vec<Option<Vector>>,     // how it turns around its axis, if that is known (spin.rs)
    pub impact_moon: Vec<Option<ImpactMoon>>, // made by a hit, and part of its mass (impact_moons.rs)
    pub id: Vec<u32>,                  // stays the same when other bodies disappear and the lists get shorter
    pub pull: Vec<Vector>,             // of all other bodies together: change of velocity per year
    pub previous: Vec<Vector>,         // position at the start of this step
    pub inner: Vec<bool>,              // whether it is so close to the star that it takes short steps (inner.rs)

    pub star_mass: f64,
    pub gas: Gas,
    pub time: f64,
    pub steps: usize,
    pub early: bool,        // no heavy planet yet, so coarser steps will do (early.rs)
    pub late: Option<Late>, // once the late stage has begun
    pub short_steps: usize, // so many of them make up one step

    pub mergers: usize,
    pub bounces: usize,
    pub fallen: usize,  // into the star
    pub changes: usize, // goes up whenever a mass changes or a body disappears
    pub events: Vec<(f64, String)>,
    pub history: History,

    pub average_mass: f64, // of a body at the start
    pub lightest: f64,     // starting body
    pub heavy_mass: f64,   // one in ten starting bodies is heavier than this
    pub grown_mass: f64,   // bodies heavier than this have clearly grown
    pub books: Books,
    pub card: Option<Card>,                         // the graphics card, if it does the gravity
    pub nearby: Vec<(usize, usize)>,                // pairs that may pass close or touch in the next step, sorted
    pub passes: Vec<(usize, usize, Option<Touch>)>, // close passes in this step, sorted, and whether the two touched
    pub seconds: Seconds,
}

/// Checks that nothing is lost. Energy and spin (angular momentum) may only change for a reason, such as a collision.
#[derive(Clone, Default)]
pub struct Books {
    pub start: [f64; 4],     // energy, then spin around x, y and z
    pub explained: [f64; 4], // changes since the start that have a reason
}

/// Time spent on each part, in seconds.
#[derive(Default)]
pub struct Seconds {
    pub close_passes: f64,
    pub orbits: f64,
    pub collisions: f64,
    pub gravity: f64,
    pub gas: f64,
}

impl Sim {
    /// A new disk around a new star.
    pub fn new(settings: Settings, card: Option<Card>) -> Sim {
        let mut sim = Sim::empty(settings, card);
        for (k, (position, velocity, mass, matter)) in make_disk(&sim.settings).into_iter().enumerate() {
            sim.add_body(position, velocity, mass, matter, k as u32 + 1);
        }
        sim.early = !sim.has_heavy_planet();
        sim.start_hot();
        sim.work_out_climates();
        sim.record_births();
        sim.start_inner();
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
            heat: Vec::new(),
            rain: Vec::new(),
            air: Vec::new(),
            climate: Vec::new(),
            spin: Vec::new(),
            impact_moon: Vec::new(),
            id: Vec::new(),
            pull: Vec::new(),
            previous: Vec::new(),
            inner: Vec::new(),
            star_mass: settings.star_mass,
            gas: Gas { left: settings.gas_disk_mass, ..Gas::default() },
            time: 0.0,
            steps: 0,
            early: false,
            late: None,
            short_steps: 1,
            mergers: 0,
            bounces: 0,
            fallen: 0,
            changes: 0,
            events: Vec::new(),
            history: History::default(),
            average_mass: settings.average_mass(),
            lightest: *settings.starting_masses().last().unwrap(),
            heavy_mass: 1.001 * settings.starting_masses()[settings.n / 10], // if all are equal, none of them is heavy
            grown_mass: settings.grown_mass(),
            books: Books::default(),
            card,
            nearby: Vec::new(),
            passes: Vec::new(),
            seconds: Seconds::default(),
            settings,
        }
    }

    /// A body counts as a planet once it has grown and has about the mass of Mercury.
    pub fn planet_mass(&self) -> f64 {
        self.grown_mass.max(0.05 * EARTH)
    }

    pub fn count(&self) -> usize {
        self.position.len()
    }

    pub fn steps_per_year(&self) -> usize {
        (1.0 / self.step_length()).round().max(1.0) as usize
    }

    /// Moves everything forward by one step.
    pub fn step(&mut self) {
        let step = self.step_length();
        self.choose_inner();
        let (inner, outer): (Vec<usize>, Vec<usize>) = (0..self.count()).partition(|&i| self.inner[i]);
        let nearby = std::mem::take(&mut self.nearby);
        let nearby: Vec<(usize, usize)> = nearby.into_iter().filter(|&(i, j)| !self.inner[i] && !self.inner[j]).collect();
        self.previous.clone_from(&self.position);
        self.push(step / 2.0);
        let first_half = self.moves_star(&inner, step / 2.0);
        self.star_moved(&outer, first_half);
        let before = self.momentum_of(&outer);
        self.move_all(step, &outer, &nearby, [0.0; 3]);
        let outside = along(before, 0.5, subtract(self.momentum_of(&outer), before)); // on average during the step
        self.time += step;
        self.steps += 1;

        let clock = Instant::now();
        self.collide(&nearby);
        self.seconds.collisions += clock.elapsed().as_secs_f64();
        let star = self.move_inner(step, outside);
        let clock = Instant::now();
        let outer: Vec<usize> = (0..self.count()).filter(|&i| !self.inner[i]).collect();
        self.star_moved(&outer, subtract(star, first_half));
        self.let_go();
        self.seconds.collisions += clock.elapsed().as_secs_f64();

        let clock = Instant::now();
        self.find_pulls();
        self.seconds.gravity += clock.elapsed().as_secs_f64();
        self.push(step / 2.0);

        let clock = Instant::now();
        self.drag(step);
        self.gas(step);
        self.seconds.gas += clock.elapsed().as_secs_f64();
        self.cool();
        self.work_out_climates();
        self.breathe();
        self.record_growth();
        self.record_moons();
        self.slow_spins();
        self.look_for_end_of_early_stage();
        self.look_for_late_stage();
    }

    /// Moves these bodies as if there were no others: most along their orbits, and the difficult ones in small steps. `nearby` lists the pairs of them that
    /// may pass close to each other, and `outside` is the momentum of others that move the star meanwhile.
    pub fn move_all(&mut self, years: f64, bodies: &[usize], nearby: &[(usize, usize)], outside: Vector) {
        let clock = Instant::now();
        let groups = self.find_groups(years, bodies, nearby);
        let (near_star, passing): (Vec<Group>, Vec<Group>) = groups.into_iter().partition(|group| group.near_star);
        self.follow_star(years / 2.0, bodies, &passing, &near_star, outside);
        self.passes.clear();
        let before = self.momentum_without(bodies, &near_star);
        self.move_groups(&passing, years, [0.0; 3]);
        self.seconds.close_passes += clock.elapsed().as_secs_f64();

        let clock = Instant::now();
        let mut done = vec![true; self.count()];
        bodies.iter().for_each(|&i| done[i] = false);
        passing.iter().chain(&near_star).flat_map(|group| &group.bodies).for_each(|&i| done[i] = true);
        self.move_along_orbits(years, &done);
        self.seconds.orbits += clock.elapsed().as_secs_f64();

        // The planets near the star go last. By now it is known how the others moved the star during the step: on average, about
        // halfway between the start and the end.
        let clock = Instant::now();
        let others = along(before, 0.5, subtract(self.momentum_without(bodies, &near_star), before));
        self.move_groups(&near_star, years, along(others, 1.0, outside));
        self.passes.sort_unstable_by_key(|&(i, j, _)| (i, j));
        self.follow_star(years / 2.0, bodies, &passing, &near_star, outside);
        self.seconds.close_passes += clock.elapsed().as_secs_f64();
    }

    /// Changes the velocities by what the pulls of all bodies and of the gas do in `years`.
    fn push(&mut self, years: f64) {
        for i in 0..self.count() {
            let pull = along(self.pull[i], 1.0, self.gas_pull(self.position[i]));
            self.velocity[i] = along(self.velocity[i], years, pull);
        }
    }

    /// The star is pulled around by the bodies. Positions are measured from it, so when it moves, all of them shift.
    /// What a body does to the star itself is left out for that body, because orbits.rs already counts it. For a group, close_passes.rs
    /// counts what the whole group does, and for the planets near the star everything.
    fn follow_star(&mut self, years: f64, bodies: &[usize], passing: &[Group], near_star: &[Group], outside: Vector) {
        let everyone = along(self.momentum_of(bodies), 1.0, outside);
        let share = years / self.star_mass;
        for &i in bodies {
            let others = along(everyone, -self.mass[i], self.velocity[i]);
            self.position[i] = along(self.position[i], share, others);
        }
        for (group, all_counted) in passing.iter().map(|group| (group, false)).chain(near_star.iter().map(|group| (group, true))) {
            let counted = if all_counted { everyone } else { self.momentum_of(&group.bodies) };
            for &i in &group.bodies {
                let rest_of_counted = along(counted, -self.mass[i], self.velocity[i]);
                self.position[i] = along(self.position[i], -share, rest_of_counted);
            }
        }
    }

    fn momentum_without(&self, bodies: &[usize], groups: &[Group]) -> Vector {
        groups.iter().fold(self.momentum_of(bodies), |sum, group| subtract(sum, self.momentum_of(&group.bodies)))
    }

    /// Mass times velocity of these bodies together.
    pub fn momentum_of(&self, bodies: &[usize]) -> Vector {
        bodies.iter().fold([0.0; 3], |sum, &i| along(sum, self.mass[i], self.velocity[i]))
    }

    pub fn shift(&mut self, by: Vector) {
        for position in &mut self.position {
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
        for velocity in &mut self.velocity {
            *velocity = along(*velocity, -1.0 / total, gained);
        }
    }

    pub fn add_body(&mut self, position: Vector, velocity: Vector, mass: f64, matter: Matter, id: u32) {
        self.position.push(position);
        self.velocity.push(velocity);
        self.mass.push(mass);
        self.matter.push(matter);
        self.heat.push(0.0);
        self.rain.push(rain_of(mass, mass)); // it has only just come together
        self.air.push(Air::in_rock(&matter));
        self.climate.push(None);
        self.spin.push(Some([0.0; 3])); // it gets one from hits
        self.impact_moon.push(None);
        self.id.push(id);
        self.pull.push([0.0; 3]);
        self.previous.push(position);
        self.inner.push(false);
    }

    /// Takes the bodies marked in `gone` off every list.
    pub fn remove(&mut self, gone: &[bool]) {
        // Each list is a job for the next free thread.
        rayon::scope(|jobs| {
            jobs.spawn(|_| keep_rest(&mut self.position, gone));
            jobs.spawn(|_| keep_rest(&mut self.velocity, gone));
            jobs.spawn(|_| keep_rest(&mut self.mass, gone));
            jobs.spawn(|_| keep_rest(&mut self.matter, gone));
            jobs.spawn(|_| keep_rest(&mut self.heat, gone));
            jobs.spawn(|_| keep_rest(&mut self.rain, gone));
            jobs.spawn(|_| keep_rest(&mut self.air, gone));
            jobs.spawn(|_| keep_rest(&mut self.climate, gone));
            jobs.spawn(|_| keep_rest(&mut self.spin, gone));
            jobs.spawn(|_| keep_rest(&mut self.impact_moon, gone));
            jobs.spawn(|_| keep_rest(&mut self.id, gone));
            jobs.spawn(|_| keep_rest(&mut self.pull, gone));
            jobs.spawn(|_| keep_rest(&mut self.previous, gone));
            jobs.spawn(|_| keep_rest(&mut self.inner, gone));
        });
    }

    pub fn event(&mut self, text: String) {
        self.events.push((self.time, text));
        if self.events.len() > EVENTS {
            self.events.remove(0);
        }
    }
}

/// Moves whole stretches of the list at once, which is quicker than looking at every body.
fn keep_rest<T: Copy + Send>(list: &mut Vec<T>, gone: &[bool]) {
    let mut kept = 0;
    let mut from = 0;
    while from < list.len() {
        let to = gone[from..].iter().position(|&g| g).map_or(list.len(), |k| from + k);
        list.copy_within(from..to, kept);
        kept += to - from;
        from = to + 1;
    }
    list.truncate(kept);
}
