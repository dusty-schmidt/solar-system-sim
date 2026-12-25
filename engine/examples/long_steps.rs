//! Trial, not part of the program: light bodies far from the star take steps K times as long.
//! `fast` holds heavy bodies, everything close to the star, and whatever comes near those. `slow` holds the rest. Both are ordinary
//! simulations. The pulls between the two are applied once per long step, half before and half after.
use serde_json::{Map, json};
use solar_engine::{
    biography::Orbit,
    card::Card,
    materials::Matter,
    pairs::*,
    settings::*,
    sim::{Seconds, Sim},
    vectors::*,
};
use std::time::Instant;

/// Star masses. Anything heavier always takes short steps.
const HEAVY: f64 = 3e-7;

struct Trial {
    all: Sim,
    fast: Sim,
    slow: Sim,
    k: usize,
    cut: f64,
    sorting: f64,
    fast_time: f64,
    slow_time: f64,
    pull_time: f64,
    share: f64,
    rounds: f64,
    order: Vec<u32>,
}

fn fill(to: &mut Sim, from: &Sim, list: &[usize]) {
    to.position = list.iter().map(|&i| from.position[i]).collect();
    to.velocity = list.iter().map(|&i| from.velocity[i]).collect();
    to.mass = list.iter().map(|&i| from.mass[i]).collect();
    to.matter = list.iter().map(|&i| from.matter[i].clone()).collect();
    to.id = list.iter().map(|&i| from.id[i]).collect();
    to.pull = vec![[0.0; 3]; list.len()];
    to.previous = to.position.clone();
    to.star_mass = from.star_mass;
}

impl Trial {
    fn sort(&mut self) -> (Vec<usize>, Vec<usize>) {
        let (s, years) = (&self.all, self.k as f64 * self.fast.settings.dt);
        let star = s.star_velocity();
        let mut is_fast: Vec<bool> = (0..s.count())
            .map(|i| {
                if s.mass[i] > HEAVY * s.star_mass || length(s.position[i]) < self.cut {
                    return true;
                }
                let o = Orbit::new(s.position[i], subtract(s.velocity[i], star), s.star_mass);
                o.size > 0.0 && o.size * (1.0 - o.stretch) < self.cut || o.size <= 0.0
            })
            .collect();
        let boxes = s.reach_boxes(1.4, years);
        let near = find_pairs(&boxes, &mut self.order, |i, j| {
            let (apart, speed) = (subtract(s.position[j], s.position[i]), subtract(s.velocity[j], s.velocity[i]));
            (length(closest_approach(apart, speed, years)) < 1.4 * s.close_distance(i, j)).then_some(())
        });
        // Whatever comes near a fast body is fast too, and so on.
        loop {
            let mut changed = false;
            for &(i, j, _) in &near {
                if is_fast[i] != is_fast[j] {
                    is_fast[i] = true;
                    is_fast[j] = true;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        (0..s.count()).partition(|&i| is_fast[i])
    }

    /// Pulls between the two groups: all pulls, minus those inside each.
    fn kick(&mut self, years: f64) {
        let clock = Instant::now();
        self.all.find_pulls();
        self.pull_time += clock.elapsed().as_secs_f64();
        let n = self.fast.count();
        for i in 0..self.all.count() {
            let own = if i < n { self.fast.pull[i] } else { self.slow.pull[i - n] };
            self.all.velocity[i] = along(self.all.velocity[i], years, subtract(self.all.pull[i], own));
        }
    }
    /// Each group moves the star, and so shifts the other.
    fn jump(&mut self, years: f64) {
        let n = self.fast.count();
        let sum = |from: usize, to: usize| (from..to).fold([0.0; 3], |sum, i| along(sum, self.all.mass[i], self.all.velocity[i]));
        let (a, b) = (sum(0, n), sum(n, self.all.count()));
        for i in 0..self.all.count() {
            self.all.position[i] = along(self.all.position[i], years / self.all.star_mass, if i < n { b } else { a });
        }
    }
    fn gather(&mut self) {
        let (a, f, s) = (&mut self.all, &self.fast, &self.slow);
        a.position = [&f.position[..], &s.position[..]].concat();
        a.velocity = [&f.velocity[..], &s.velocity[..]].concat();
        a.mass = [&f.mass[..], &s.mass[..]].concat();
        a.matter = f.matter.iter().chain(&s.matter).cloned().collect();
        a.id = [&f.id[..], &s.id[..]].concat();
        a.pull = [&f.pull[..], &s.pull[..]].concat();
        a.previous = a.position.clone();
        a.gas = f.gas.clone();
        a.star_mass += (f.star_mass - a.star_mass) + (s.star_mass - a.star_mass);
    }

    fn step(&mut self) {
        let years = self.k as f64 * self.fast.settings.dt;
        let clock = Instant::now();
        let (f, s) = self.sort();
        self.share += f.len() as f64 / self.all.count() as f64;
        self.rounds += 1.0;
        fill(&mut self.fast, &self.all, &f);
        fill(&mut self.slow, &self.all, &s);
        self.gather();
        self.jump(years / 2.0);
        self.sorting += clock.elapsed().as_secs_f64();
        let n = f.len();
        self.fast.position.copy_from_slice(&self.all.position[..n]);
        self.slow.position.copy_from_slice(&self.all.position[n..]);
        let clock = Instant::now();
        self.fast.find_pulls();
        self.fast_time += clock.elapsed().as_secs_f64();
        self.slow.find_pulls();
        self.kick(years / 2.0);
        self.fast.velocity.copy_from_slice(&self.all.velocity[..n]);
        self.slow.velocity.copy_from_slice(&self.all.velocity[n..]);

        let clock = Instant::now();
        for _ in 0..self.k {
            self.fast.step();
        }
        self.fast_time += clock.elapsed().as_secs_f64();
        let (clock, gravity) = (Instant::now(), self.slow.seconds.gravity);
        self.slow.step();
        self.slow_time += clock.elapsed().as_secs_f64() - (self.slow.seconds.gravity - gravity); // its gravity is in pull_time as well
        self.gather();
        self.kick(years / 2.0);
        self.jump(years / 2.0);
        self.all.time += years;
    }
    fn lost(&self) -> f64 {
        let now = self.all.energy_and_spin()[0];
        (now - self.all.books.start[0] - self.fast.books.explained[0] - self.slow.books.explained[0]) / self.all.books.start[0].abs()
    }
}

/// Average stretch and tilt of the orbits of light bodies.
fn shape(s: &Sim) -> String {
    let star = s.star_velocity();
    let orbits: Vec<Orbit> = (0..s.count())
        .filter(|&i| s.mass[i] < 10.0 * EARTH)
        .map(|i| Orbit::new(s.position[i], subtract(s.velocity[i], star), s.star_mass))
        .filter(|o| o.size > 0.0)
        .collect();
    let n = orbits.len() as f64;
    format!("stretch {:.4} tilt {:.4}", orbits.iter().map(|o| o.stretch).sum::<f64>() / n, orbits.iter().map(|o| o.tilt).sum::<f64>() / n)
}

fn main() {
    let (mut k, mut cut, mut years, mut giants, mut processor, mut threads, mut wall) = (8, 0.0, 100.0, 0.0, 0.0, 1.0, 1e9);
    let mut m = Map::new();
    for x in std::env::args().skip(1) {
        let (name, v) = x.split_once('=').unwrap();
        let v: f64 = v.parse().unwrap();
        match name {
            "k" => k = v as usize,
            "cut" => cut = v,
            "years" => years = v,
            "giants" => giants = v,
            "processor" => processor = v,
            "threads" => threads = v,
            "wall" => wall = v,
            "earths" => {
                m.insert("diskMass".into(), (v * EARTH).into());
            }
            _ => {
                m.insert(name.into(), if name == "drag" || name == "gasAccretion" { json!(v != 0.0) } else { json!(v) });
            }
        }
    }
    rayon::ThreadPoolBuilder::new().num_threads(threads as usize).build_global().unwrap();
    let card = || if processor != 0.0 { None } else { Card::find(false) };
    let seed = m.get("seed").map_or(1.0, |s| s.as_f64().unwrap());
    let settings = Settings::new(&m).unwrap();
    let mut all = Sim::new(settings.clone(), card());
    for g in 0..giants as usize {
        // crowded giants, which throw each other around
        let (a, t) = (1.2 * 1.27f64.powi(g as i32), (2.4 + seed) * g as f64);
        let v = (G / a).sqrt();
        all.add_body(
            [a * t.cos(), a * t.sin(), 0.01 * g as f64],
            [-v * t.sin(), v * t.cos(), 0.0],
            250.0 * EARTH,
            Matter::default(),
            90000 + g as u32,
        );
    }
    all.find_pulls();
    all.books.start = all.energy_and_spin();
    let dt = settings.dt;
    let nearest =
        |s: &Sim, q: &mut f64| (0..s.count()).filter(|&i| s.mass[i] > 100.0 * EARTH).for_each(|i| *q = q.min(length(s.position[i])));
    let mut q = 9.9;
    if k == 1 {
        for _ in 0..20 {
            all.step();
        }
        all.seconds = Seconds::default();
        let (clock, mut steps) = (Instant::now(), 0.0);
        while all.time < years && clock.elapsed().as_secs_f64() < wall {
            all.step();
            steps += 1.0;
            nearest(&all, &mut q);
        }
        let ms = 1000.0 / steps;
        println!(
            "k=1 n={} t={:.0} mergers={} star={} flung={} lost {:.1e} giant nearest {q:.2} {} | {:.3} ms per 0.01-step; gravity {:.3} close {:.3} collisions {:.3} orbits {:.3} gas {:.3}",
            all.count(),
            all.time,
            all.mergers,
            all.fallen,
            all.history.flung.len(),
            all.unexplained().0,
            shape(&all),
            clock.elapsed().as_secs_f64() * ms,
            all.seconds.gravity * ms,
            all.seconds.close_passes * ms,
            all.seconds.collisions * ms,
            all.seconds.orbits * ms,
            all.seconds.gas * ms
        );
        return;
    }
    let mut slow = settings.clone();
    slow.dt = dt * k as f64;
    let mut t = Trial {
        all,
        fast: Sim::empty(settings, card()),
        slow: Sim::empty(slow, card()),
        k,
        cut,
        sorting: 0.0,
        fast_time: 0.0,
        slow_time: 0.0,
        pull_time: 0.0,
        share: 0.0,
        rounds: 0.0,
        order: vec![],
    };
    for _ in 0..3 {
        t.step();
    }
    (t.sorting, t.fast_time, t.slow_time, t.pull_time, t.share, t.rounds) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    let clock = Instant::now();
    while t.all.time < years && clock.elapsed().as_secs_f64() < wall {
        t.step();
        nearest(&t.all, &mut q);
    }
    let ms = 1000.0 / t.rounds / k as f64;
    // The pulls after one long step are those before the next, so a finished version needs only one of the two calls.
    let (sorting, fast, slow, pull) = (t.sorting * ms, t.fast_time * ms, t.slow_time * ms, t.pull_time * ms / 2.0);
    println!(
        "k={k} cut={cut} n={} t={:.0} mergers={} star={} flung={} lost {:.1e} giant nearest {q:.2} {} | {:.3} ms per 0.01-step as it is, {:.3} finished; sorting {sorting:.3} fast {fast:.3} slow {slow:.3} pulls {pull:.3}; share fast {:.2}",
        t.all.count(),
        t.all.time,
        t.fast.mergers + t.slow.mergers,
        t.fast.fallen + t.slow.fallen,
        t.fast.history.flung.len() + t.slow.history.flung.len(),
        t.lost(),
        shape(&t.all),
        clock.elapsed().as_secs_f64() * ms,
        sorting + fast + slow + pull,
        t.share / t.rounds
    );
}
