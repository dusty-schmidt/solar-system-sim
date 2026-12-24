//! The engine was translated from a version in JavaScript that ran in the browser. These files hold runs of that version:
//! where each started, and where it was some years later. The engine must get to the same place.
//! It cannot be identical to the last digit, because the two languages round sines and roots differently.
use solar_engine::history::Birth;
use solar_engine::settings::Settings;
use solar_engine::sim::Sim;
use solar_engine::vectors::*;

fn load(name: &str) -> Sim {
    let path = format!("{}/tests/fixtures/{name}.json", env!("CARGO_MANIFEST_DIR"));
    Sim::load(&std::fs::read_to_string(path).unwrap(), None).unwrap()
}

fn close(a: f64, b: f64, scale: f64, what: &str) {
    assert!((a - b).abs() <= 1e-6 * scale, "{what}: {a} instead of {b}");
}

fn compare(name: &str) -> Sim {
    let mut sim = load(&format!("{name}.start"));
    let end = load(&format!("{name}.end"));
    while sim.steps < end.steps {
        sim.step();
    }
    assert_eq!(sim.id, end.id, "{name}: other bodies are left");
    assert_eq!((sim.mergers, sim.bounces, sim.fallen), (end.mergers, end.bounces, end.fallen), "{name}");
    for i in 0..end.count() {
        close(length(subtract(sim.position[i], end.position[i])), 0.0, 1.0, "position");
        close(sim.mass[i], end.mass[i], end.mass[i], "mass");
        close(sim.matter[i].ice, end.matter[i].ice, end.mass[i], "ice");
        close(sim.matter[i].organics, end.matter[i].organics, end.mass[i], "carbon");
        close(sim.matter[i].gas, end.matter[i].gas, end.mass[i], "gas");
    }
    close(sim.star_mass, end.star_mass, 1.0, "star");
    close(sim.gas.taken, end.gas.taken, 1e-3, "gas taken");
    let (a, b) = (&sim.particles, &end.particles);
    assert_eq!((a.count(), a.new_bodies), (b.count(), b.new_bodies), "{name}: particles");
    assert_eq!((a.hit_body, a.hit_star, a.promoted), (b.hit_body, b.hit_star, b.promoted), "{name}: particles");
    for i in 0..b.count() {
        close(length(subtract(a.position[i], b.position[i])), 0.0, 1.0, "position of a particle");
        close(a.born[i], b.born[i], 1.0, "starting distance of a particle");
    }
    let (a, b) = (&sim.history, &end.history);
    assert_eq!((a.merges.len(), a.star.len(), a.growth.len()), (b.merges.len(), b.star.len(), b.growth.len()), "{name}: history");
    assert_eq!(a.bounces, b.bounces);
    let texts = |s: &Sim| s.events.iter().map(|e| e.1.clone()).collect::<Vec<_>>();
    assert_eq!(texts(&sim), texts(&end));
    sim
}

#[test]
fn bodies_of_all_sizes_merge() {
    assert!(compare("sizes").mergers > 0);
}
#[test]
fn heavy_cores_pull_in_gas() {
    assert!(compare("giants").gas.taken > 0.0);
}
#[test]
fn grazing_hits_bounce() {
    assert!(compare("bounces").bounces > 0);
}
#[test]
fn bodies_fall_into_the_star() {
    assert!(compare("star").fallen > 0);
}
#[test]
fn light_particles_clump_and_feed_bodies() {
    let sim = compare("particles");
    assert!(sim.particles.hit_body > 0.0);
    assert!(sim.history.born.values().any(|b| matches!(b, Birth::Clump(..))) == (sim.particles.new_bodies > 0));
}
#[test]
fn light_particles_without_mass_only_show_where_gravity_pushes() {
    compare("massless");
}

#[test]
fn a_seed_gives_the_same_disk() {
    let old = load("particles.start");
    let serde_json::Value::Object(cfg) = serde_json::to_value(&old.settings).unwrap() else { unreachable!() };
    let new = Sim::new(Settings::new(&cfg).unwrap(), None);
    assert_eq!(new.count(), old.count());
    for i in 0..old.count() {
        close(length(subtract(new.position[i], old.position[i])), 0.0, 1e-6, "position");
        close(length(subtract(new.velocity[i], old.velocity[i])), 0.0, 1e-6, "velocity");
        close(new.mass[i], old.mass[i], 1e-6 * old.mass[i], "mass");
        close(new.matter[i].metal, old.matter[i].metal, 1e-6 * old.mass[i], "metal");
    }
    for i in 0..old.particles.count() {
        close(length(subtract(new.particles.velocity[i], old.particles.velocity[i])), 0.0, 1e-6, "velocity of a particle");
    }
}
