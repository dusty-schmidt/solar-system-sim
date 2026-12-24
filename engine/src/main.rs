//! Runs the simulation for a number of steps and says how long they took. README.md explains how to use it.
mod card;
mod close_passes;
mod collisions;
mod drag;
mod energy;
mod gravity;
mod orbits;
mod pairs;
mod settings;
mod sim;
mod vectors;

use card::Card;
use sim::{Seconds, Sim};
use std::time::Instant;

/// The first steps are slower, because everything is still starting up. They are not timed.
const WARM_UP: usize = 20;

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let given = |name: &str| arguments.iter().any(|a| a == name);
    let value = |name: &str| arguments.iter().find_map(|a| a.strip_prefix(name)?.strip_prefix('='));
    let number = |name: &str, default: usize| value(name).map_or(default, |v| v.parse().expect("not a number"));

    let file = arguments.iter().find(|a| !a.starts_with("--")).expect("which file has the starting disk? See README.md");
    let state: Vec<f64> = bytemuck::pod_collect_to_vec(&std::fs::read(file).expect("cannot read that file"));
    let steps = number("--steps", 1000).max(WARM_UP + 1);
    let threads = number("--threads", 8);
    rayon::ThreadPoolBuilder::new().num_threads(threads).build_global().expect("cannot start the threads");
    let card = (!given("--processor")).then(|| Card::new(state[0] as usize, given("--any-card")));
    let gravity_on = card.as_ref().map_or("the processor".to_string(), |c| c.name.clone());

    let mut sim = Sim::new(&state, card);
    for _ in 0..WARM_UP {
        sim.step();
    }
    sim.seconds = Seconds::default();
    let clock = Instant::now();
    for _ in WARM_UP..steps {
        sim.step();
    }
    let per_step = |seconds: f64| 1000.0 * seconds / (steps - WARM_UP) as f64;
    let total = per_step(clock.elapsed().as_secs_f64());

    let s = &sim.seconds;
    println!("{} bodies, {threads} threads, gravity on {gravity_on}", state[0]);
    println!("  {total:.3} ms per step, {:.2} simulated years per second", settings::STEP * 1000.0 / total);
    print!("  gravity {:.3}, close passes {:.3}, ", per_step(s.gravity), per_step(s.close_passes));
    println!("collisions {:.3}, orbits {:.3}, drag {:.3}", per_step(s.collisions), per_step(s.orbits), per_step(s.drag));
    let (energy, spin) = sim.unexplained();
    print!("  year {:.2}: {} bodies left, {} mergers, {} bounces, ", sim.time, sim.count(), sim.mergers, sim.bounces);
    println!("{} fell into the star, lost energy {energy:.2e} and spin {spin:.2e}", sim.fallen);
    if let Some(file) = value("--out") {
        std::fs::write(file, bytemuck::cast_slice(&sim.state())).expect("cannot write that file");
    }
}
