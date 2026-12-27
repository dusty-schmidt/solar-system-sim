//! Grows many small systems, one after the other, and counts what came out. This answers questions such as: how often are there giants?
//! `solar-engine survey --systems=20 --n=500` draws 20 systems (draw.rs), grows each until giants can no longer grow, and prints a line for each.
use crate::draw::draw;
use crate::settings::{EARTH, Settings};
use crate::sim::Sim;
use rayon::prelude::*;
use serde_json::{Map, Value};

/// Mass of Jupiter, in Earths.
const JUPITER: f64 = 318.0;
/// Planets above this many Earths count as giants if they are mostly gas. Surveys of other stars count from about there
/// (Winn & Petigura 2024, arXiv:2401.16451).
const GIANT: f64 = 30.0;
/// They look for giants out to this many AU.
const SEEN: f64 = 10.0;

struct Outcome {
    line: String,
    giants: usize,
    near: usize,
}

pub fn survey(given: &Map<String, Value>, first_seed: usize, systems: usize) -> Result<(), String> {
    println!("  seed  star  solids  out to  gas (Suns)  until (yr)  giants, in Jupiters @ AU; then the heaviest other planet, in Earths");
    let one = |seed: usize| grow(given, seed).inspect(|outcome| println!("{}", outcome.line));
    let outcomes: Vec<Outcome> = (first_seed..first_seed + systems).into_par_iter().with_max_len(1).map(one).collect::<Result<_, _>>()?;
    let count = |test: &dyn Fn(&Outcome) -> bool| outcomes.iter().filter(|&o| test(o)).count();
    println!("{} of {systems} systems have a giant, {} have one within {SEEN} AU", count(&|o| o.giants > 0), count(&|o| o.near > 0));
    Ok(())
}

fn grow(given: &Map<String, Value>, seed: usize) -> Result<Outcome, String> {
    let settings = Settings::new(&draw(given, seed as f64)?)?;
    let mut sim = Sim::new(settings, None);
    while sim.gas_flows() {
        sim.step();
    }
    let s = &sim.settings;
    let is_giant = |i: usize| sim.mass[i] >= GIANT * EARTH && sim.matter[i].gas >= 0.5 * sim.mass[i];
    let mut giants: Vec<(f64, f64)> = (0..sim.count()).filter(|&i| is_giant(i)).map(|i| (sim.orbit(i).size, sim.mass[i])).collect();
    giants.retain(|&(size, _)| size > 0.0); // the others are flying away
    giants.sort_by(|a, b| a.0.total_cmp(&b.0));
    let other = (0..sim.count()).filter(|&i| !is_giant(i)).map(|i| sim.mass[i] / EARTH).fold(0.0, f64::max);
    let list: Vec<String> = giants.iter().map(|(size, mass)| format!("{:.1} @ {size:.1}", mass / EARTH / JUPITER)).collect();
    Ok(Outcome {
        line: format!(
            "{seed:6} {:5.2} {:7.0} {:7.0} {:11.4} {:11.0}  {}; {other:.1}",
            s.star_mass,
            s.disk_mass / EARTH,
            s.r_out,
            s.gas_disk_mass,
            sim.time,
            if list.is_empty() { "none".to_string() } else { list.join(", ") }
        ),
        near: giants.iter().filter(|(size, _)| *size <= SEEN).count(),
        giants: giants.len(),
    })
}
