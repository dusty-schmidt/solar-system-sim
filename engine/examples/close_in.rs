//! Trial, not for release: planets close to the star. Bodies within `cut` AU, and whatever comes near those, take steps `k` times as short.
//! `fast` holds these, `slow` the rest. Pulls between the two, and among the slow ones, come once per long step from one call to the card.
use serde_json::{Map, json};
use solar_engine::{biography::Orbit, card::Card, draw::draw, settings::*, sim::Sim, vectors::*};
use std::time::Instant;

struct Both {
    all: Sim,
    fast: Sim,
    slow: Sim,
    k: usize,
    cut: f64,
    time: [f64; 5], // sorting, fast, slow, pulls, start of fast
    share: f64,
    rounds: f64,
}

fn pick<T: Clone>(from: &[T], list: &[usize]) -> Vec<T> {
    list.iter().map(|&i| from[i].clone()).collect()
}
fn fill(to: &mut Sim, from: &Sim, list: &[usize]) {
    to.position = pick(&from.position, list);
    to.velocity = pick(&from.velocity, list);
    to.mass = pick(&from.mass, list);
    to.matter = pick(&from.matter, list);
    to.heat = pick(&from.heat, list);
    to.rain = pick(&from.rain, list);
    to.air = pick(&from.air, list);
    to.climate = pick(&from.climate, list);
    to.id = pick(&from.id, list);
    to.pull = vec![[0.0; 3]; list.len()];
    to.previous = to.position.clone();
    to.star_mass = from.star_mass;
    to.gas.left = from.gas.left;
    to.gas.taken = from.gas.taken;
}

impl Both {
    fn sort(&mut self) -> (Vec<usize>, Vec<usize>) {
        let s = &self.all;
        let years = s.settings.dt;
        let star = s.star_velocity();
        let r: Vec<f64> = s.position.iter().map(|&p| length(p)).collect();
        let outward: Vec<f64> = (0..s.count()).map(|i| dot(s.position[i], subtract(s.velocity[i], star)).abs() / r[i]).collect();
        // Fast: whatever is within the cut now or gets there in this step.
        let mut is_fast: Vec<bool> = (0..s.count()).map(|i| r[i] - outward[i] * years < self.cut).collect();
        // Well within the cut a body goes round too far in one long step to say where it is. There only the distance from the star counts.
        let deep = 0.6 * self.cut;
        let reach = |i: usize| r[i] + outward[i] * years + 4.0 * (s.mass[i] / (3.0 * s.star_mass)).cbrt() * r[i] + s.radius(s.mass[i]);
        let farthest = (0..s.count()).filter(|&i| r[i] < deep).map(reach).fold(0.0, f64::max);
        for i in 0..s.count() {
            is_fast[i] |= 2.0 * r[i] - reach(i) < farthest;
        }
        loop {
            let mut changed = false;
            for &(i, j) in &s.nearby {
                if is_fast[i] != is_fast[j] {
                    (is_fast[i], is_fast[j], changed) = (true, true, true);
                }
            }
            if !changed {
                break;
            }
        }
        (0..s.count()).partition(|&i| is_fast[i])
    }

    /// Half a long push: all pulls except those among the fast ones, which they gave each other in their own steps.
    fn kick(&mut self, years: f64) {
        let n = self.fast.count();
        for i in 0..self.all.count() {
            let own = if i < n { self.fast.pull[i] } else { [0.0; 3] };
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
        a.matter = [&f.matter[..], &s.matter[..]].concat();
        a.heat = [&f.heat[..], &s.heat[..]].concat();
        a.rain = [&f.rain[..], &s.rain[..]].concat();
        a.air = [&f.air[..], &s.air[..]].concat();
        a.climate = [&f.climate[..], &s.climate[..]].concat();
        a.id = [&f.id[..], &s.id[..]].concat();
        a.pull = [&f.pull[..], &s.pull[..]].concat();
        a.previous = a.position.clone();
        a.gas = s.gas.clone();
        a.star_mass += (f.star_mass - a.star_mass) + (s.star_mass - a.star_mass);
        a.trial.every_step = (0..a.position.len()).map(|i| i < f.position.len()).collect();
    }

    /// `all.pull` and `all.nearby` are up to date before and after.
    fn step(&mut self) {
        let years = self.all.settings.dt;
        let clock = Instant::now();
        // The fast ones of the last step come first in `all`, and their own pulls belong to these positions.
        self.kick(years / 2.0);
        let (f, s) = self.sort();
        self.share += f.len() as f64 / self.all.count() as f64;
        self.rounds += 1.0;
        let mut place = vec![0; self.all.count()];
        s.iter().enumerate().for_each(|(k, &i)| place[i] = k);
        let mut is_slow = vec![false; self.all.count()];
        s.iter().for_each(|&i| is_slow[i] = true);
        let nearby = self.all.nearby.iter().filter(|&&(i, j)| is_slow[i] && is_slow[j]).map(|&(i, j)| (place[i], place[j])).collect();
        fill(&mut self.fast, &self.all, &f);
        fill(&mut self.slow, &self.all, &s);
        self.gather();
        self.slow.nearby = nearby;
        self.jump(years / 2.0);
        let n = f.len();
        self.fast.position.copy_from_slice(&self.all.position[..n]);
        self.slow.position.copy_from_slice(&self.all.position[n..]);
        self.time[0] += clock.elapsed().as_secs_f64();

        let clock = Instant::now();
        self.fast.find_pulls();
        self.time[4] += clock.elapsed().as_secs_f64();
        let clock = Instant::now();
        for _ in 0..self.k {
            self.fast.step();
        }
        self.time[1] += clock.elapsed().as_secs_f64();
        let clock = Instant::now();
        self.slow.step();
        self.time[2] += clock.elapsed().as_secs_f64();
        let clock = Instant::now();
        self.gather();
        self.jump(years / 2.0);
        self.time[0] += clock.elapsed().as_secs_f64();
        let clock = Instant::now();
        // The jump moved the fast ones all together, so their pulls on each other are still right.
        self.all.steps += 1;
        self.all.find_pulls();
        self.time[3] += clock.elapsed().as_secs_f64();
        self.kick(years / 2.0);
        self.all.time += years;
    }
    fn lost(&self) -> f64 {
        let now = self.all.energy_and_spin()[0];
        (now - self.all.books.start[0] - self.fast.books.explained[0] - self.slow.books.explained[0]) / self.all.books.start[0].abs()
    }
}

/// Planets and their orbits: mass in Earths @ size in AU.
fn planets(s: &Sim, from: f64, within: f64) -> String {
    let star = s.star_velocity();
    let mut found: Vec<(f64, f64, f64)> = (0..s.count()).map(|i| (Orbit::new(s.position[i], subtract(s.velocity[i], star), s.star_mass + s.mass[i]), s.mass[i] / EARTH)).filter(|(o, m)| *m > from && o.size > 0.0 && o.size < within).map(|(o, m)| (o.size, m, o.stretch)).collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.iter().map(|(a, m, e)| format!("{m:.2}@{a:.3}(e{e:.2})")).collect::<Vec<_>>().join(" ")
}

fn main() {
    let (mut k, mut cut, mut years, mut processor, mut threads, mut wall, mut drawn) = (16, 0.35, 100.0, 0.0, 8.0, 1e9, 0.0);
    let mut m = Map::new();
    for x in std::env::args().skip(1) {
        let (name, v) = x.split_once('=').unwrap();
        let v: f64 = v.parse().unwrap();
        match name {
            "k" => k = v as usize,
            "cut" => cut = v,
            "years" => years = v,
            "processor" => processor = v,
            "threads" => threads = v,
            "wall" => wall = v,
            "draw" => drawn = v,
            _ => drop(m.insert(name.into(), json!(v))),
        }
    }
    rayon::ThreadPoolBuilder::new().num_threads(threads as usize).build_global().unwrap();
    let settings = if drawn > 0.0 {
        let mut all = draw(&m, drawn).unwrap();
        // draw() takes the default rIn of 0.5; put the trial's edge in. The solids per area stay as drawn, so there is more in all.
        if let Some(edge) = m.get("rIn") {
            let present = |all: &Map<String, serde_json::Value>| solar_engine::disk::solids_present(&Settings::new(all).unwrap());
            let before = present(&all);
            all.insert("rIn".into(), edge.clone());
            let more = present(&all) / before * all["diskMass"].as_f64().unwrap();
            all.insert("diskMass".into(), more.into());
        }
        Settings::new(&all).unwrap()
    } else {
        Settings::new(&m).unwrap()
    };
    let card = if processor != 0.0 { None } else { Card::find(false) };
    println!("star {:.2} solids {:.0} Earths rIn {} rOut {:.0} dt {:.5} n {} gasTau {:.0} card {}", settings.star_mass, settings.disk_mass / EARTH, settings.r_in, settings.r_out, settings.dt, settings.n, settings.gas_tau, card.is_some());
    let mut all = Sim::new(settings.clone(), card);
    let clock = Instant::now();
    if k == 1 {
        let mut steps = 0.0;
        while all.time < years && clock.elapsed().as_secs_f64() < wall {
            all.step();
            steps += 1.0;
        }
        let ms = clock.elapsed().as_secs_f64() * 1000.0 / steps;
        println!("k=1 year {:.0}: {} bodies, {} mergers, {} bounces, {} broken, {} star, {} flung, lost {:.1e} | {ms:.3} ms per step, {:.2} years/s", all.time, all.count(), all.mergers, all.bounces, all.history.breaks.len(), all.fallen, all.history.flung.len(), all.unexplained().0, settings.dt * 1000.0 / ms);
        println!("  planets: {}", planets(&all, 0.1, 1e9));
        return;
    }
    let mut short = settings.clone();
    short.dt = settings.dt / k as f64;
    short.light_pulls_every = 1; // `all` counts their pulls in every step too
    let (mut fast, mut slow) = (Sim::empty(short, None), Sim::empty(settings.clone(), None));
    slow.trial.no_pulls = true;
    fast.steps = 0;
    all.trial.no_bend_within = 0.6 * cut;
    all.trial.every_step = vec![false; all.count()];
    all.find_pulls();
    let mut t = Both { all, fast, slow, k, cut, time: [0.0; 5], share: 0.0, rounds: 0.0 };
    let mut report = years / 5.0;
    while t.all.time < years && clock.elapsed().as_secs_f64() < wall {
        t.step();
        if t.all.time >= report || t.all.time >= years {
            report += years / 5.0;
            let ms = 1000.0 / t.rounds;
            println!("k={k} cut={cut} year {:.0}: {} bodies, {}+{} mergers, {}+{} bounces, {}+{} broken, {}+{} star, {} flung, lost {:.1e} | {:.3} ms per long step, {:.2} years/s; sorting {:.3} fast {:.3} (start {:.3}) slow {:.3} pulls {:.3}; share fast {:.3}",
                t.all.time, t.all.count(), t.fast.mergers, t.slow.mergers, t.fast.bounces, t.slow.bounces, t.fast.history.breaks.len(), t.slow.history.breaks.len(), t.fast.fallen, t.slow.fallen, t.fast.history.flung.len() + t.slow.history.flung.len(), t.lost(),
                clock.elapsed().as_secs_f64() * ms, t.all.time / clock.elapsed().as_secs_f64(), t.time[0] * ms, t.time[1] * ms, t.time[4] * ms, t.time[2] * ms, t.time[3] * ms, t.share / t.rounds);
            let f = &t.fast.seconds;
            println!("  fast: gravity {:.3} close {:.3} collisions {:.3} orbits {:.3} gas {:.3}", f.gravity * ms, f.close_passes * ms, f.collisions * ms, f.orbits * ms, f.gas * ms);
        }
    }
    println!("  planets: {}", planets(&t.all, 0.1, 1e9));
}
