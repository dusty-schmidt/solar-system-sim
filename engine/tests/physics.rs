//! Laws of nature that must hold, and things that must not make a difference.
use serde_json::json;
use solar_engine::card::Card;
use solar_engine::materials::{Matter, all_materials};
use solar_engine::pairs::{Box2, find_pairs};
use solar_engine::settings::*;
use solar_engine::sim::{Books, Sim};
use solar_engine::vectors::*;
use std::f64::consts::PI;

fn settings(given: serde_json::Value) -> Settings {
    Settings::new(given.as_object().unwrap()).unwrap()
}
fn run(mut sim: Sim, steps: usize) -> Sim {
    for _ in 0..steps {
        sim.step();
    }
    sim
}
/// A narrow, crowded ring: a lot happens in a short time.
fn crowd(pulls_from: f64) -> Settings {
    settings(json!({ "n": 500, "rOut": 2, "diskMass": 100.0 * EARTH, "radiusInflation": 150, "pullsFrom": pulls_from }))
}

#[test]
fn pictures_between_two_steps_show_bodies_on_their_orbits() {
    // At 0.05 AU a round takes 4 days, less than one step.
    let mut sim = Sim::empty(settings(json!({ "drag": false, "gasPull": 0 })), None);
    let (distance, year) = (0.05, 0.05f64.powf(1.5));
    sim.add_body([distance, 0.0, 0.0], [0.0, 2.0 * PI * distance / year, 0.0], 1e-12, Matter::default(), 1);
    for part in [0.1, 0.25, 0.5, 0.9, 1.3, 2.6] {
        let [x, y, _] = sim.places_ahead(part * year)[0];
        let (sin, cos) = (2.0 * PI * part).sin_cos();
        assert!((x - distance * cos).hypot(y - distance * sin) < 1e-6 * distance, "after {part} rounds it is at {x}, {y}");
    }
}

#[test]
fn a_planet_stays_on_its_orbit() {
    let mut sim = Sim::empty(settings(json!({ "drag": false, "gasPull": 0 })), None);
    sim.add_body([1.0, 0.0, 0.0], [0.0, G.sqrt(), 0.0], EARTH, Matter::default(), 1);
    let sim = run(sim, 100_000); // a thousand years
    assert!((length(sim.position[0]) - 1.0).abs() < 1e-4, "{:?}", sim.position[0]);
}

/// Five planets among small bodies, and no gas any more.
fn grown_up_system() -> Sim {
    let mut sim = Sim::empty(settings(json!({ "rOut": 3 })), None);
    sim.gas.left = 0.0;
    let mut add = |distance: f64, angle: f64, mass: f64, id: u32| {
        let ((sin, cos), speed) = (angle.sin_cos(), (G / distance).sqrt());
        sim.add_body([distance * cos, distance * sin, 0.0], [-speed * sin, speed * cos, 0.01 * angle.sin()], mass, Matter::default(), id);
    };
    for k in 0..5 {
        add(0.8 + 0.12 * k as f64, 2.0 * k as f64, EARTH, k + 1);
    }
    for k in 0..200 {
        add(0.7 + 0.004 * k as f64, 2.4 * k as f64, 0.01 * EARTH, k + 6);
    }
    sim.find_pulls();
    sim.books.start = sim.energy_and_spin();
    sim
}

#[test]
fn the_late_stage_begins_by_itself_and_loses_nothing() {
    let sim = run(grown_up_system(), 100 * 100);
    let late = sim.late.expect("the gas is gone and planets hold most of the solids");
    assert!(late.step == 4.0 * sim.settings.dt, "step {}", late.step);
    let sim = run(sim, 50_000);
    let (energy, spin) = sim.unexplained();
    assert!(sim.mergers > 10 && energy.abs() < 1e-5 && spin.abs() < 1e-6, "{} mergers, energy {energy}, spin {spin}", sim.mergers);
    // A run saved in the late stage goes on in it.
    let again = run(Sim::load(&sim.save(), None).unwrap(), 100);
    assert_eq!(again.position, run(sim, 100).position);

    // Mars-sized planets at 0.4 to 0.6 AU, where one long step is a sixth of a round. They must take short ones, or the energy drifts.
    let mut near = Sim::empty(settings(json!({ "rOut": 3 })), None);
    near.gas.left = 0.0;
    for k in 0..5 {
        let (distance, (sin, cos)) = (0.4 + 0.05 * k as f64, (2.0 * k as f64).sin_cos());
        let speed = (G / distance).sqrt();
        near.add_body([distance * cos, distance * sin, 0.0], [-speed * sin, speed * cos, 0.0], 0.1 * EARTH, Matter::default(), 900 + k);
    }
    near.start_inner();
    near.find_pulls();
    near.books.start = near.energy_and_spin();
    let near = run(near, 60_000);
    let (energy, _) = near.unexplained();
    assert!(near.late.is_some() && energy.abs() < 3e-8, "energy {energy}");

    let mut young = grown_up_system();
    young.gas.left = young.settings.gas_disk_mass;
    assert!(run(young, 100 * 100).late.is_none(), "not while there is gas");
}

#[test]
fn bodies_shrink_to_their_real_size_when_asked_to() {
    let mut sim = grown_up_system();
    sim.settings.real_size_from = 150.0;
    let sim = run(sim, 100 * 100);
    assert!(sim.late.is_some() && !sim.real_size(), "too early");
    let (wide, jupiter) = (sim.radius(EARTH), 317.8 * EARTH);
    let sim = run(sim, 100 * 25);
    assert!(sim.real_size() && (wide / sim.radius(EARTH) - 50.0).abs() < 1e-9);
    assert!((sim.radius(jupiter) / solar_engine::collisions::real_radius(jupiter) - 1.3).abs() < 1e-9);
    assert!(sim.softening() < sim.radius(0.001 * EARTH), "small bodies must feel their full pull until they touch");
    let sim = run(sim, 100 * 25);
    assert!((sim.age() - (1000.0 * 200.0 + 100.0)).abs() < 1.0, "from then on a year is a year: {}", sim.age());
    let (energy, spin) = sim.unexplained();
    assert!(energy.abs() < 1e-5 && spin.abs() < 1e-6, "energy {energy}, spin {spin}");
    let again = run(Sim::load(&sim.save(), None).unwrap(), 100);
    assert!(again.real_size());
    assert_eq!(again.position, run(sim, 100).position);
}

/// 4.7 days for one round, which is little more than one usual step.
#[test]
fn the_first_heavy_planet_ends_the_early_stage() {
    let mut sim = run(Sim::new(settings(json!({ "n": 300 })), None), 101);
    assert_eq!((sim.early, sim.step_length()), (true, 2.0 * sim.settings.dt));
    assert!(Sim::load(&sim.save(), None).unwrap().early);
    let heaviest = (0..sim.count()).max_by(|&i, &j| sim.mass[i].total_cmp(&sim.mass[j])).unwrap();
    sim.mass[heaviest] = 11.0 * EARTH;
    sim.find_pulls();
    sim.books = Books { start: sim.energy_and_spin(), ..Books::default() };
    let sim = run(sim, 500);
    assert_eq!((sim.early, sim.step_length()), (false, sim.settings.dt));
    let (energy, spin) = sim.unexplained();
    assert!(energy.abs() < 1e-4 && spin < 1e-6, "{energy:e} {spin:e}");
}

#[test]
fn planets_close_to_the_star_take_short_steps() {
    let ring = json!({ "n": 300, "rOut": 0.6, "diskMass": 5.0 * EARTH });
    let sim = run(Sim::new(settings(ring), None), 1000);
    let (energy, spin) = sim.unexplained();
    assert!(sim.short_steps == 8 && sim.mergers > 50, "{} short steps, {} mergers", sim.short_steps, sim.mergers);
    // 16 seeds gave 1e-6 to 4e-6 with the coarse steps of the early stage. Every kind of processor rounds in its own way, which works like another seed.
    assert!(energy.abs() < 1e-5 && spin.abs() < 1e-7, "energy {energy}, spin {spin}");
    let again = run(Sim::load(&sim.save(), None).unwrap(), 50);
    assert_eq!(again.position, run(sim, 50).position);

    // They do not keep the late stage from taking long steps, and stay where they are.
    let mut late = grown_up_system();
    for (k, distance) in [0.06, 0.09, 0.14, 0.25].into_iter().enumerate() {
        late.add_body([distance, 0.0, 0.0], [0.0, (G / distance).sqrt(), 0.0], EARTH, Matter::default(), 900 + k as u32);
    }
    late.start_inner();
    late.find_pulls();
    late.books.start = late.energy_and_spin();
    let late = run(late, 60_000);
    assert_eq!((late.late.unwrap().step, late.short_steps), (4.0 * late.settings.dt, 32));
    let inner: Vec<f64> = (0..late.count()).filter(|&i| (900..904).contains(&late.id[i])).map(|i| late.orbit(i).size).collect();
    assert!(inner.len() == 4 && (inner[0] / 0.06 - 1.0).abs() < 1e-3, "{inner:?}");
    let (energy, spin) = late.unexplained();
    // With long steps the spin goes up and down all the time. It ended at 3e-8 to 1.3e-6 when the planets started a billionth farther out, 8 times.
    assert!(energy.abs() < 1e-5 && spin.abs() < 3e-6, "energy {energy}, spin {spin}");
}

/// Two giants: one dives to 0.15 AU from the star, where a step is too long, and the other moves the star meanwhile.
#[test]
fn a_giant_thrown_close_to_the_star_keeps_its_energy() {
    let mut sim = Sim::empty(settings(json!({ "drag": false, "gasAccretion": false })), None);
    let (size, closest, farthest) = (4.0, 0.15, 7.85);
    let speed = (G * (2.0 / farthest - 1.0 / size)).sqrt();
    assert_eq!(closest + farthest, 2.0 * size);
    sim.add_body([farthest, 0.0, 0.0], [0.0, speed, 0.0], 300.0 * EARTH, Matter::default(), 1);
    sim.add_body([-20.0, 0.0, 0.3], [0.0, -(G / 20.0).sqrt(), 0.0], 300.0 * EARTH, Matter::default(), 2);
    sim.find_pulls();
    sim.books.start = sim.energy_and_spin();
    let sim = run(sim, 40_000); // 400 years, 50 dives
    let (energy, _) = sim.unexplained();
    assert!(sim.count() == 2 && energy.abs() < 1e-4, "energy {energy}");
}

/// While one giant swings round the star, planets there need short steps, and the star moves back and forth within one usual step. The other giant must feel that.
#[test]
fn a_giant_among_planets_near_the_star_keeps_the_spin() {
    let mut sim = Sim::empty(settings(json!({ "drag": false, "gasAccretion": false, "gasPull": 0 })), None);
    let (closest, farthest) = (0.1, 4.9);
    let speed = (G * (2.0 / farthest - 2.0 / (closest + farthest))).sqrt();
    sim.add_body([farthest, 0.0, 0.0], [0.0, speed, 0.0], 2000.0 * EARTH, Matter::default(), 1);
    sim.add_body([-12.0, 0.0, 0.0], [0.0, -(G / 12.0).sqrt(), 0.0], 2000.0 * EARTH, Matter::default(), 2);
    sim.add_body([0.0, 0.05, 0.0], [-(G / 0.05).sqrt(), 0.0, 0.0], 1e-6 * EARTH, Matter::default(), 3);
    sim.start_inner();
    sim.find_pulls();
    sim.books.start = sim.energy_and_spin();
    let sim = run(sim, 2000); // 20 years, 5 dives
    let (energy, spin) = sim.unexplained();
    assert!(sim.short_steps == 16 && energy.abs() < 1e-3 && spin < 2e-6, "{} short steps, energy {energy}, spin {spin}", sim.short_steps);
}

#[test]
fn nothing_gets_lost() {
    let start = Sim::new(crowd(0.1 * EARTH), None);
    let mass = |s: &Sim| s.star_mass + s.mass.iter().sum::<f64>() - s.gas.taken;
    let before = mass(&start);
    let sim = run(start, 1000);
    assert!(sim.mergers > 5);
    assert!((mass(&sim) - before).abs() < 1e-14);
    let (energy, spin) = sim.unexplained();
    assert!(energy.abs() < 1e-4 && spin.abs() < 1e-6, "energy {energy}, spin {spin}");
    for i in 0..sim.count() {
        let parts: f64 = all_materials(sim.mass[i], &sim.matter[i]).iter().sum();
        assert!((parts / sim.mass[i] - 1.0).abs() < 1e-9, "materials do not add up to the mass");
    }
}

#[test]
fn the_number_of_threads_makes_no_difference() {
    let with = |threads| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap()
            .install(|| run(Sim::new(crowd(0.1 * EARTH), None), 200).save())
    };
    assert!(with(1) == with(4));
}

#[test]
fn a_saved_run_goes_on_exactly() {
    let half = run(Sim::new(crowd(0.1 * EARTH), None), 150);
    let loaded = Sim::load(&half.save(), None).unwrap();
    assert!(run(half, 150).save() == run(loaded, 150).save());
    assert!(Sim::load("{}", None).is_err());
    assert!(Sim::load("not a run", None).is_err());
}

#[test]
fn the_graphics_card_agrees_with_the_processor() {
    let Some(card) = Card::find(true) else {
        assert!(std::env::var("NEED_CARD").is_err(), "no graphics card found, but NEED_CARD is set"); // GitHub sets it, so that this is never skipped there
        println!("skipped: no graphics card here, not even one imitated by software");
        return;
    };
    let processor = Sim::new(crowd(0.1 * EARTH), None);
    let mut card = Sim::new(crowd(0.1 * EARTH), Some(card));
    let compare = |a: &[Vector], b: &[Vector]| {
        for (a, b) in a.iter().zip(b) {
            assert!(length(subtract(*a, *b)) < 1e-4 * length(*b), "{a:?} instead of {b:?}");
        }
    };
    compare(&card.pull, &processor.pull);
    // Not for long: near the star a round takes 5 steps, and every close pass there makes the tiny difference in the last digits larger, until another two bodies hit.
    card = run(card, 16);
    let processor = run(processor, 16);
    assert_eq!(card.id, processor.id);
    compare(&card.pull, &processor.pull);
    for i in 0..card.count() {
        assert!(length(subtract(card.position[i], processor.position[i])) < 1e-6);
    }
}

/// A crowd so close to the star that all of it takes short steps.
fn crowd_near_the_star() -> Settings {
    settings(json!({ "n": 900, "rIn": 0.055, "rOut": 0.3, "gasStart": 0.055, "diskMass": 100.0 * EARTH, "lightPullsEvery": 1 }))
}

#[test]
fn the_graphics_card_agrees_near_the_star() {
    let Some(card) = Card::find(true) else {
        return; // the test above says so
    };
    let (mut on_card, mut on_processor) = (Sim::new(crowd_near_the_star(), Some(card)), Sim::new(crowd_near_the_star(), None));
    let bodies: Vec<usize> = (0..on_card.count()).filter(|&i| on_card.inner[i]).collect();
    assert!(bodies.len() > 800);
    let short = on_card.settings.dt / 8.0;
    let ((near, pulls), (also_near, right)) = (on_card.look_around(&bodies, short, 1.0), on_processor.look_around(&bodies, short, 1.0));
    assert_eq!(near, also_near);
    for (pull, right) in pulls.iter().zip(&right) {
        assert!(length(subtract(*pull, *right)) < 1e-4 * length(*right), "{pull:?} instead of {right:?}");
    }
}

#[test]
fn the_search_near_the_star_misses_none() {
    let sim = Sim::new(crowd_near_the_star(), None);
    let bodies: Vec<usize> = (0..sim.count()).collect();
    let found = sim.find_nearby_star(&bodies, 0.0);
    // Without time to move, any two that are close must be on the list, and the other search finds the same.
    let close = |&(i, j): &(usize, usize)| length(subtract(sim.position[i], sim.position[j])) < sim.close_distance(i, j);
    let all = bodies.iter().flat_map(|&i| (i + 1..sim.count()).map(move |j| (i, j)));
    assert!(all.filter(close).all(|pair| found.binary_search(&pair).is_ok()));
    assert!(found.len() > 50 && found == sim.find_nearby(&bodies, 0.0), "{} pairs", found.len());
}

#[test]
fn joining_the_inner_group_changes_no_pull_from_outside() {
    // Every time that bodies join or leave the group, the pulls corrected for that must be those worked out from nothing.
    let mut sim = Sim::new(settings(json!({ "n": 600, "rOut": 1, "lightPullsEvery": 1 })), None);
    let (mut joined, mut left) = (0, 0);
    for _ in 0..800 {
        sim.step();
        let before = sim.inner.clone();
        sim.choose_inner();
        let changes = |to: bool| (0..before.len()).filter(|&i| before[i] != to && sim.inner[i] == to).count();
        (joined, left) = (joined + changes(true), left + changes(false));
        let corrected = sim.pull.clone();
        sim.find_pulls();
        for (pull, right) in corrected.iter().zip(&sim.pull) {
            assert!(length(subtract(*pull, *right)) < 1e-9 * length(*right), "{pull:?} instead of {right:?}");
        }
    }
    assert!(joined > 0 && left > 0, "{joined} joined and {left} left");
}

#[test]
fn only_the_pull_between_two_light_bodies_can_be_left_out() {
    // Two light bodies and a heavy one. What the light ones do to each other is gone, and nothing else.
    let pulls = |pulls_from: f64| {
        let mut sim = Sim::empty(settings(json!({ "pullsFrom": pulls_from })), None);
        for (id, x, mass) in [(1, 1.0, 1.0), (2, 1.5, 1.0), (3, -5.0, 100.0)] {
            sim.add_body([x, 0.0, 0.0], [0.0, 0.0, 0.0], mass * EARTH, Matter::default(), id);
        }
        sim.find_pulls();
        [sim.pull[0][0], sim.pull[1][0], sim.pull[2][0]]
    };
    let (all, some) = (pulls(0.0), pulls(10.0 * EARTH));
    let between = G * EARTH / 0.25;
    assert!((all[0] - some[0] - between).abs() < 1e-6 * between && (all[1] - some[1] + between).abs() < 1e-6 * between);
    assert!(all[2] == some[2] && all[2] > 0.0, "the heavy one feels the light ones");
}

#[test]
fn pulls_that_are_worked_out_less_often_add_up_to_the_same() {
    for pulls_from in [0.0, 0.1 * EARTH] {
        let mut sim = Sim::new(crowd(pulls_from), None);
        let mut sum = vec![[0.0; 3]; sim.count()];
        for _ in 0..4 {
            sim.find_pulls();
            sum.iter_mut().zip(&sim.pull).for_each(|(sum, pull)| *sum = along(*sum, 0.25, *pull));
            sim.steps += 1; // but nothing moves
        }
        sim.settings.light_pulls_every = 1;
        sim.find_pulls();
        for (often, rarely) in sim.pull.iter().zip(&sum) {
            assert!(length(subtract(*often, *rarely)) < 1e-9 * length(*often), "{rarely:?} instead of {often:?}");
        }
    }
}

#[test]
fn the_search_for_pairs_misses_none() {
    let mut random = solar_engine::disk::Random::new(3.0);
    // From boxes as large as the disk to small ones, with one far outside and one that covers everything.
    for size in [1.0, 0.3, 0.1, 0.03, 0.01] {
        let mut one = || {
            let (x, y) = (4.0 * random.next() - 2.0, 4.0 * random.next() - 2.0);
            Box2::around([x, y], [x + size * random.next(), y - size * random.next()], 0.0)
        };
        let mut boxes: Vec<Box2> = (0..148).map(|_| one()).collect();
        boxes.extend([Box2::around([500.0, 1.0], [500.0, 1.0], 499.0), Box2::around([0.0; 2], [0.0; 2], 1e300)]);
        let overlap = |a: &Box2, b: &Box2| a.left <= b.right && b.left <= a.right && a.bottom <= b.top && b.bottom <= a.top;
        let all = (0..150).flat_map(|i| (i + 1..150).map(move |j| (i, j)));
        let wanted: Vec<_> = all.filter(|&(i, j)| overlap(&boxes[i], &boxes[j])).collect();
        let found = find_pairs(&boxes, |_, _| true);
        assert_eq!(found, wanted);
    }
}

#[test]
fn wrong_settings_are_refused_and_others_follow() {
    let refused = |given: serde_json::Value| Settings::new(given.as_object().unwrap()).is_err();
    assert!(
        refused(json!({ "bodies": 5 })) && refused(json!({ "n": -1 })) && refused(json!({ "n": "many" })) && refused(json!({ "drag": 1 }))
    );
    let heavy = settings(json!({ "starMass": 2, "diskMass": 0.001 }));
    assert!((heavy.ice_line - 2.7 * 2f64.powf(2.0 / 3.0)).abs() < 1e-12 && heavy.gas_disk_mass == 0.1);
    assert!((heavy.r_in - 0.055 * 2f64.cbrt()).abs() < 1e-12 && heavy.gas_start == heavy.r_in);
    assert!((heavy.dt - 0.01 / 2f64.sqrt()).abs() < 1e-15);
    assert_eq!(settings(json!({ "starMass": 2, "iceLine": 3 })).ice_line, 3.0);
    let masses = settings(json!({})).starting_masses();
    assert!((masses.iter().sum::<f64>() / settings(json!({})).disk_mass - 1.0).abs() < 1e-12);
}

#[test]
fn slower_growth_slows_the_gas_as_well() {
    let (usual, slower, real) =
        (settings(json!({})), settings(json!({ "radiusInflation": 10 })), settings(json!({ "radiusInflation": 1 })));
    assert_eq!((usual.gas_tau, usual.gas_pace(), usual.softening), (3000.0, 1000.0, 2e-5));
    assert!((real.gas_tau / 3e6 - 1.0).abs() < 1e-9, "around a real star the gas lasts millions of years");
    let factor = slower.slowdown();
    assert!(factor > 17.0 && factor < 18.0);
    assert!((slower.gas_tau / usual.gas_tau / factor - 1.0).abs() < 1e-12);
    assert!(real.gas_pace() - 1.0 < 1e-9, "nothing the gas does is sped up then");
    assert_eq!(settings(json!({ "radiusInflation": 10, "gasTau": 5000 })).gas_tau, 5000.0);
}

/// Two Earths of real size fall towards each other, 1 AU from the star. Without their own pull they would pass at the distance `aside`.
fn meet(aside: f64) -> Sim {
    let mut sim = Sim::empty(settings(json!({ "drag": false, "radiusInflation": 1 })), None);
    for (id, side) in [(1, -0.5), (2, 0.5)] {
        sim.add_body([1.0 + side * 0.004, 0.0, side * aside], [-side * 0.5, G.sqrt(), 0.0], EARTH, Matter::default(), id);
    }
    sim.find_pulls();
    run(sim, 1)
}

#[test]
fn hits_in_the_middle_of_a_step_are_seen() {
    // Their pull bends the paths, so they hit although they were heading past each other at three times the touching distance.
    let touching = 2.0 * meet(1.0).radius(EARTH);
    assert_eq!(meet(3.0 * touching).mergers, 1);
    assert_eq!(meet(10.0 * touching).mergers, 0);
}

#[test]
fn giants_are_near_their_real_size() {
    let sim = Sim::empty(settings(json!({})), None);
    let jupiter = sim.radius(317.8 * EARTH) * 149_597_870.7; // km
    assert!((jupiter / 69_911.0 - 1.0).abs() < 0.03, "{jupiter}");
    assert!(sim.radius(3000.0 * EARTH) == sim.radius(500.0 * EARTH), "heavier giants are not larger");
    let real = Sim::empty(settings(json!({ "radiusInflation": 1 })), None);
    assert!((sim.radius(EARTH) / real.radius(EARTH) - 50.0).abs() < 1e-9 && real.radius(EARTH) * 149_597_870.7 < 8000.0);
}

#[test]
fn a_body_that_is_too_fast_leaves_for_good() {
    let mut sim = Sim::empty(settings(json!({ "drag": false })), None);
    sim.add_body([5.0, 0.0, 0.0], [0.0, (G / 5.0).sqrt(), 0.0], 300.0 * EARTH, Matter::default(), 1);
    sim.add_body([0.0, 239.0, 0.0], [0.0, 2.0, 0.0], EARTH, Matter::default(), 2); // too fast for the star to hold
    sim.add_body([0.0, -239.0, 0.0], [0.0, -0.5, 0.0], EARTH, Matter::default(), 3); // slow enough to come back
    sim.books.start = sim.energy_and_spin();
    let sim = run(sim, 400);
    assert!(sim.id == [1, 3] && sim.history.flung[0].1 == 2, "{:?}", sim.id);
    let (energy, spin) = sim.unexplained();
    assert!(energy.abs() < 1e-9 && spin.abs() < 1e-9, "energy {energy}, spin {spin}");
}

/// Rock that keeps falling in keeps the gas around a core warm. A light core has to wait longer until it is quiet.
#[test]
fn a_core_pulls_in_gas_once_little_falls_onto_it() {
    let begins = |earths: f64| {
        let mut sim = Sim::empty(settings(json!({ "gasTau": 1e6, "gasWind": 0, "gasPull": 0, "drag": false, "dt": 0.1 })), None);
        sim.add_body([5.0, 0.0, 0.0], [0.0, (G / 5.0).sqrt(), 0.0], earths * EARTH, Matter::default(), 1);
        while sim.matter[0].gas == 0.0 && sim.time < 20_000.0 {
            sim.step();
        }
        sim.time
    };
    let (light, usual, heavy) = (begins(5.0), begins(10.0), begins(20.0));
    // The rain of a body that has only just come together fades by a factor of 2.7 in each cooling time: 316 years here for 10 Earths.
    let expected = 316.2 * (10.0 / 316_228.0 / 1e-6f64).ln();
    assert!((usual / expected - 1.0).abs() < 0.01, "{usual} years, not {expected}");
    assert!(light > 5.0 * usual && heavy < 0.2 * usual, "{light}, {usual} and {heavy} years");
}

/// A giant at 5 AU, and a small body that drifts by, 1 Hill radius away. The star will pull it away again, unless something slows it down.
/// Gas goes round the giant only while new gas falls in.
fn visitor(gas_accretion: bool) -> Sim {
    let mut sim = Sim::empty(settings(json!({ "gasAccretion": gas_accretion })), None);
    let speed = (G / 5.0).sqrt();
    sim.add_body([5.0, 0.0, 0.0], [0.0, speed, 0.0], 300.0 * EARTH, Matter::default(), 1);
    let out = sim.hill_radius(0);
    let sideways = 0.6 * (G * 300.0 * EARTH / out).sqrt();
    sim.add_body([5.0 + out, 0.0, 0.0], [0.0, speed + sideways, 0.0], 0.01 * EARTH, Matter::default(), 2);
    sim.find_pulls();
    sim.books.start = sim.energy_and_spin();
    run(sim, 10_000)
}

#[test]
fn gas_around_a_giant_turns_a_visitor_into_a_moon() {
    let without = visitor(false);
    let away = length(subtract(without.position[1], without.position[0])) / without.hill_radius(0);
    assert!(without.history.moons.is_empty() && away > 3.0, "a pull alone does not hold it: {away} Hill radii away");
    let with = visitor(true);
    assert_eq!(with.planet_of(1).map(|(planet, _)| planet), Some(0));
    let orbit = with.orbit_around(0, 1);
    assert!(orbit.size < 0.4 * with.hill_radius(0) && orbit.stretch < 0.5, "size {}, stretch {}", orbit.size, orbit.stretch);
    let (list, half_round) = (with.planet_list(), orbit.years(with.mass[0]) / 2.0);
    assert!(list.len() == 1 && list[0]["moons"][0]["id"] == 2, "the page lists it with its planet: {list:?}");
    let drawn_after = |years: f64| {
        let mut drawn = with.position.clone();
        with.turn_moons(&mut drawn, years);
        let (before, after) = (subtract(with.position[1], with.position[0]), subtract(drawn[1], drawn[0]));
        dot(before, after) / length(before) / length(after)
    };
    assert!(drawn_after(half_round) < 0.5 && drawn_after(2.0 * half_round) > 0.99, "between two steps it is drawn on its way round");
    let (energy, spin) = with.unexplained();
    assert!(energy.abs() < 1e-5 && spin.abs() < 1e-9, "energy {energy}, spin {spin}");
}

/// Two Earths, 1 AU from the star, fly towards each other at this many times their escape speed. `off_centre`: 0 is head-on, 1 only just touches.
fn crash(speed: f64, off_centre: f64) -> Sim {
    let mut sim = Sim::empty(settings(json!({ "drag": false, "dt": 0.0001, "n": 100, "sizeRange": 1, "diskMass": EARTH })), None);
    let wide = 2.0 * sim.radius(EARTH);
    let real = wide / 50.0;
    let escape = (2.0 * G * 2.0 * EARTH / real).sqrt();
    let from_afar = escape * (speed * speed - 1.0f64).sqrt();
    let turn = off_centre * wide;
    for (id, side) in [(1, -0.5), (2, 0.5)] {
        let matter = Matter { ice: 0.5 * EARTH, ..Matter::default() };
        sim.add_body([1.0 + side * turn, side * 1.5 * wide, 0.0], [0.0, G.sqrt() - side * from_afar, 0.0], EARTH, matter, id);
    }
    sim.find_pulls();
    sim.books.start = sim.energy_and_spin();
    while sim.time < 0.05 && sim.mergers + sim.bounces == 0 {
        sim.step();
    }
    sim
}

#[test]
fn hard_hits_break_bodies_and_nothing_gets_lost() {
    let slow = crash(1.001, 0.0);
    assert!(slow.mergers == 1 && slow.count() == 1, "after a slow hit everything falls back: {} bodies", slow.count());
    let grazing = crash(2.0, 0.8);
    assert!(grazing.bounces == 1 && grazing.count() >= 2, "a grazing one is not");
    let (fast, faster) = (crash(2.5, 0.0), crash(5.0, 0.0));
    assert!(fast.count() == 13 && faster.count() == 13);
    assert!(
        fast.mass[0] < EARTH && faster.mass[0] < 0.5 * fast.mass[0],
        "{} and {} Earths left",
        fast.mass[0] / EARTH,
        faster.mass[0] / EARTH
    );
    for sim in [slow, grazing, fast, faster] {
        assert!((sim.mass.iter().sum::<f64>() / (2.0 * EARTH) - 1.0).abs() < 1e-12);
        assert!((sim.matter.iter().map(|m| m.ice).sum::<f64>() / EARTH - 1.0).abs() < 1e-12);
        let (energy, spin) = sim.unexplained();
        assert!(energy.abs() < 1e-5 && spin.abs() < 1e-9, "energy {energy}, spin {spin}");
        let mut numbers = sim.id.clone();
        numbers.sort_unstable();
        numbers.dedup();
        assert_eq!(numbers.len(), sim.count(), "every body has a number of its own");
        let later = Sim::load(&sim.save(), None).unwrap();
        assert!(later.save() == sim.save());
    }
}

#[test]
fn a_body_that_comes_too_close_falls_into_the_star() {
    let mut sim = Sim::empty(settings(json!({ "drag": false })), None);
    sim.add_body([1.0, 0.0, 0.0], [0.0, 0.1 * G.sqrt(), 0.0], EARTH, Matter::default(), 1); // passes at 0.005 AU, at top speed
    sim.add_body([5.0, 0.0, 0.0], [0.0, (G / 5.0).sqrt(), 0.0], 300.0 * EARTH, Matter::default(), 2);
    sim.find_pulls();
    sim.books.start = sim.energy_and_spin();
    let sim = run(sim, 100);
    assert!(sim.fallen == 1 && sim.id == [2] && (sim.star_mass - 1.0 - EARTH).abs() < 1e-15);
    let (energy, spin) = sim.unexplained();
    assert!(energy.abs() < 1e-4 && spin.abs() < 1e-6, "energy {energy}, spin {spin}");
}

/// Two bodies that graze lose the speed towards each other and keep the rest.
#[test]
fn after_a_grazing_hit_both_fly_on_sideways() {
    let sim = crash(1.3, 0.95);
    assert!(sim.bounces == 1 && sim.mergers == 0);
    let (apart, speed) = (subtract(sim.position[1], sim.position[0]), subtract(sim.velocity[1], sim.velocity[0]));
    let away = dot(apart, speed) / length(apart) / length(speed);
    assert!((-0.05..0.3).contains(&away), "{away}");
}

#[test]
fn a_seed_always_gives_the_same_disk() {
    let disk = |seed: u32| Sim::new(settings(json!({ "seed": seed, "n": 200 })), None).save();
    assert!(disk(7) == disk(7) && disk(7) != disk(8));
}

/// One planet of `earths` Earth masses at 5 AU, with gas that lasts.
fn planet_in_gas(earths: f64, stretch: f64, given: serde_json::Value) -> Sim {
    let mut all = json!({ "gasAccretion": false, "gasTau": 1e12, "dragStrength": 0 });
    all.as_object_mut().unwrap().extend(given.as_object().unwrap().clone());
    let mut sim = Sim::empty(settings(all), None);
    let mass = 1.0 + earths * EARTH;
    let nearest = 5.0 * (1.0 - stretch);
    sim.add_body(
        [nearest, 0.0, 0.0],
        [0.0, (G * mass * (1.0 + stretch) / nearest).sqrt() / mass, 0.0],
        earths * EARTH,
        Matter::default(),
        1,
    );
    sim.find_pulls();
    sim.books.start = sim.energy_and_spin();
    sim
}

#[test]
fn the_pull_of_the_gas_slowly_turns_long_orbits() {
    let start = planet_in_gas(0.001, 0.05, json!({ "drag": false }));
    let inside = start.mass_inside(5.0) - 1.0;
    let sim = run(start, 200_000);
    // For a pull of G m / r^2 with m growing evenly outwards from the edge of the gas, the theory of small wobbles gives this many turns.
    let growing = inside * 5.0 / (5.0 - sim.settings.gas_start);
    let turns = -growing / 2.0 * sim.time / 5f64.powf(1.5);
    let turned = sim.orbit(0).nearest / (2.0 * std::f64::consts::PI);
    assert!((turned / turns - 1.0).abs() < 0.05, "{turned} turns instead of {turns}");
    assert!(sim.unexplained().0.abs() < 1e-7);
}

#[test]
fn waves_in_the_gas_make_orbits_rounder_and_flatter_and_carry_planets_inwards() {
    let mut start = planet_in_gas(10.0, 0.02, json!({}));
    let speed = start.velocity[0][1];
    start.velocity[0] = [0.0, speed * 0.01f64.cos(), speed * 0.01f64.sin()];
    let sim = run(start, 100_000); // 1,000 years
    let orbit = sim.orbit(0);
    // From Tanaka & Ward 2004, worked out by hand: 1,620 years for the waves, with 10 Earths at 5 AU, 425 g/cm^2 at 1 AU and a small gap.
    let left = |rate: f64| (-1000.0 * rate / 1620.0).exp();
    assert!((orbit.stretch / 0.02 - left(0.780)).abs() < 0.08, "{}", orbit.stretch);
    assert!((orbit.tilt / 0.01 - left(0.544)).abs() < 0.03, "{}", orbit.tilt);
    assert!((0.02..0.035).contains(&(5.0 - orbit.size)), "{}", orbit.size);
    assert!(sim.unexplained().0.abs() < 1e-8);
}

#[test]
fn giants_stop_growing_by_themselves() {
    let (years, steps_per_year) = (5000, 20);
    let grown = |given: serde_json::Value| {
        let mut all = json!({ "gasPull": 0, "drag": false, "dt": 0.05 });
        all.as_object_mut().unwrap().extend(given.as_object().unwrap().clone());
        let mut sim = Sim::empty(settings(all), None);
        for (id, distance) in [(1, 4.0), (2, 12.0)] {
            sim.add_body([distance, 0.0, 0.0], [0.0, (G / distance).sqrt(), 0.0], 12.0 * EARTH, Matter::default(), id);
        }
        sim.find_pulls();
        sim.books.start = sim.energy_and_spin();
        run(sim, steps_per_year * years)
    };
    let usual = grown(json!({}));
    let (inner, outer) = (usual.mass[0], usual.mass[1]);
    assert!(outer > 1.5 * inner, "the outer one is first to catch the gas: {} and {} Earths", inner / EARTH, outer / EARTH);
    assert!((200.0..1000.0).contains(&(outer / EARTH)), "{} Earths", outer / EARTH);
    // The wind has taken over once a third of the gas is left (at the start the flow is 3e-6 Suns a year, and the wind 1e-6).
    assert!(usual.gas.taken < usual.settings.gas_disk_mass * 2.0 / 3.0);
    assert!(usual.unexplained().0.abs() < 3e-6); // it goes down with the square of the step: 3e-7 with 0.02 years
    assert!(run(usual, 10 * steps_per_year).mass[1] == outer, "still growing");
    let windy = grown(json!({ "gasWind": 2e-9 }));
    assert!(windy.mass[1] < 0.5 * outer, "more wind leaves a planet lighter");
}

#[test]
fn hits_set_planets_turning_and_a_saved_run_remembers_it() {
    let sim = run(Sim::new(crowd(0.0), None), 1000);
    let days: Vec<f64> = (0..sim.count()).filter_map(|i| sim.turning(i).ok()).map(|turning| 24.0 * turning.days).collect();
    // The published results have most planets between 2 and 20 hours, and none can turn faster than its pull holds it together.
    let usual = days.iter().filter(|hours| (1.4..30.0).contains(*hours)).count();
    assert!(days.len() > 30 && 10 * usual > 8 * days.len() && days.iter().all(|&hours| hours > 1.0), "{days:?}");
    let saved = sim.save();
    assert_eq!(Sim::load(&saved, None).unwrap().spin, sim.spin);
    // A run from before version 1.34 has no record, and must not claim to know.
    let mut old: serde_json::Value = serde_json::from_str(&saved).unwrap();
    old.as_object_mut().unwrap().remove("spin");
    let old = run(Sim::load(&old.to_string(), None).unwrap(), 100);
    assert!((0..old.count()).all(|i| old.turning(i).is_err()));
}
