//! The engine was translated from a version in JavaScript that ran in the browser. These files hold runs of that version:
//! where each started, and where it was some years later. The engine must get to the same place.
//! It cannot be identical to the last digit: the two languages round sines and roots differently, and since v1.10.1 the engine works out
//! more exactly how a heavy planet moves the star.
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
        assert!(length(subtract(sim.position[i], end.position[i])) < 1e-3, "position"); // steps 40 times shorter shift some by 5e-3 AU
        close(sim.mass[i], end.mass[i], end.mass[i], "mass");
        close(sim.matter[i].ice, end.matter[i].ice, end.mass[i], "ice");
        close(sim.matter[i].organics, end.matter[i].organics, end.mass[i], "carbon");
        close(sim.matter[i].gas, end.matter[i].gas, end.mass[i], "gas");
    }
    close(sim.star_mass, end.star_mass, 1.0, "star");
    close(sim.gas.taken, end.gas.taken, 1e-3, "gas taken");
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
fn light_particles_from_old_files_become_bodies() {
    let sim = load("light_particles");
    let (lost, _) = sim.unexplained();
    assert!(sim.count() == 60 + 250 && sim.history.born.len() == sim.count() && lost == 0.0);
    let mass: f64 = sim.mass.iter().sum();
    close(mass, sim.settings.disk_mass, mass, "mass");
    assert!(Sim::load(&sim.save(), None).unwrap().save() == sim.save());
}
