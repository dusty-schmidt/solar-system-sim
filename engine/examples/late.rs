use serde_json::{Map, Value};
use solar_engine::card::Card;
use solar_engine::{disk::Random, materials::*, settings::*, sim::*};
use std::time::Instant;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let f = |k: usize| a[k].parse::<f64>().unwrap();
    let (dt, pf, years, seed, every) = (f(1), f(2), f(3), f(4), f(5));
    let mut g = Map::new();
    g.insert("n".into(), Value::from(10000));
    g.insert("dt".into(), Value::from(dt));
    g.insert("pullsFrom".into(), Value::from(pf * EARTH));
    g.insert("lightPullsEvery".into(), Value::from(every));
    g.insert("gasAccretion".into(), Value::from(true));
    let mut s = Sim::empty(Settings::new(&g).unwrap(), if a.len() > 6 { Card::find(false) } else { None });
    s.time = 204000.0;
    let mut r = Random::new(seed);
    let mut id = 1;
    let tau = std::f64::consts::TAU;
    let mut add = |s: &mut Sim, m: f64, a: f64, e: f64, inc: f64, r: &mut Random| {
        let (w, o, mm) = (tau * r.next(), tau * r.next(), tau * r.next());
        let mut ec = mm;
        for _ in 0..50 {
            ec -= (ec - e * ec.sin() - mm) / (1.0 - e * ec.cos());
        }
        let n = (G / (a * a * a)).sqrt();
        let b = (1.0 - e * e).sqrt();
        let (x, y) = (a * (ec.cos() - e), a * b * ec.sin());
        let q = n * a / (1.0 - e * ec.cos());
        let (vx, vy) = (-q * ec.sin(), q * b * ec.cos());
        let rot = |x: f64, y: f64| {
            let (sw, cw) = w.sin_cos();
            let (so, co) = o.sin_cos();
            let (si, ci) = inc.to_radians().sin_cos();
            let (u, v) = (x * cw - y * sw, x * sw + y * cw);
            [u * co - v * ci * so, u * so + v * ci * co, v * si]
        };
        s.add_body(rot(x, y), rot(vx, vy), m * EARTH, solids_at(&s.settings.clone(), a, m * EARTH), id);
        id += 1;
    };
    let t = include_str!("planets.txt");
    for l in t.split(';') {
        let v: Vec<f64> = l.split_whitespace().map(|x| x.parse().unwrap()).collect();
        add(&mut s, v[0], v[1], v[2], v[3], &mut r);
    }
    for (lo, hi, c, m, e, i) in [
        (0.55, 0.8, 7, 0.447, 0.04, 0.28),
        (1.0, 2.0, 7, 0.002, 0.145, 3.1),
        (2.0, 3.0, 59, 0.091, 0.118, 4.7),
        (3.0, 4.0, 136, 0.291, 0.118, 4.2),
        (4.0, 6.0, 563, 1.454, 0.108, 3.1),
        (6.0, 10.0, 1547, 5.966, 0.064, 1.85),
        (10.0, 14.0, 1272, 4.643, 0.035, 0.94),
    ] {
        let w: Vec<f64> = (0..c)
            .map(|k| {
                let u = 1.0 - (k as f64 + 0.5) / c as f64;
                if lo < 0.9 || hi == 2.0 { 1.0 } else { (1.0 + u * (300f64.powf(-0.6) - 1.0)).powf(-1.0 / 0.6) }
            })
            .collect();
        let sum: f64 = w.iter().sum();
        for x in w {
            let a = lo + (hi - lo) * r.next();
            let q = 1.4 * r.next();
            add(&mut s, m * x / sum, a, e * q, i * 1.4 * r.next(), &mut r);
        }
    }
    s.recentre({
        let p = s.momentum();
        p
    });
    s.start_hot();
    s.record_births();
    s.find_pulls();
    s.books.start = s.energy_and_spin();
    let pl = |s: &Sim| s.mass.iter().filter(|m| **m >= 0.1 * EARTH).count();
    let mp = |s: &Sim| s.mass.iter().filter(|m| **m >= 0.1 * EARTH).sum::<f64>() / EARTH;
    let ecc = |s: &Sim| {
        let mut v: Vec<f64> = (0..s.count()).filter(|&i| s.mass[i] < 0.1 * EARTH).step_by(5).map(|i| s.orbit(i).stretch).collect();
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    };
    println!("dt {dt} pf {pf} ev {every}: start n {} planets {} mass {:.2} e {:.3}", s.count(), pl(&s), mp(&s), ecc(&s));
    s.seconds = Seconds::default();
    {
        let c = Instant::now();
        for _ in 0..200 {
            s.find_nearby();
        }
        let a = c.elapsed().as_secs_f64() * 5.0;
        let c = Instant::now();
        for _ in 0..200 {
            s.find_pulls();
        }
        println!("nearby {a:.3} ms, {} pairs, pulls {:.3}", s.nearby.len(), c.elapsed().as_secs_f64() * 5.0);
        s.steps = 0;
    }
    let c = Instant::now();
    let steps = (years / dt) as usize;
    for k in 0..steps {
        s.step();
        if (k + 1) % (steps / 10).max(1) == 0 {
            println!(
                "  year {:.0} n {} planets {} mergers {} dE {:.1e}",
                s.time - 204000.0,
                s.count(),
                pl(&s),
                s.mergers,
                s.unexplained().0
            );
        }
    }
    let sec = c.elapsed().as_secs_f64();
    let k = 1000.0 / steps as f64;
    let q = &s.seconds;

    println!(
        "dt {dt} pf {pf} ev {every}: n {} planets {} mass {:.2} e {:.3} mergers {} flung {} star {} dE {:.1e} | {:.3} ms/step {:.0} yr/s | grav {:.3} close {:.3} coll {:.3} orb {:.3} gas {:.3}",
        s.count(),
        pl(&s),
        mp(&s),
        ecc(&s),
        s.mergers,
        s.history.flung.len(),
        s.fallen,
        s.unexplained().0,
        sec * k,
        years / sec,
        q.gravity * k,
        q.close_passes * k,
        q.collisions * k,
        q.orbits * k,
        q.gas * k
    );
}
