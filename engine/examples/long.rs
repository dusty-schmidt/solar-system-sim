use serde_json::{Map, Value};
use solar_engine::{auto::*, settings::*, sim::*};
use std::time::Instant;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let Value::Object(g) = serde_json::from_str::<Value>(&a[1]).unwrap() else {
        Map::new();
        panic!()
    };
    let end: f64 = a[2].parse().unwrap();
    let limit: f64 = a[3].parse().unwrap();
    let mut s = Sim::new(Settings::new(&g).unwrap(), if a.len() > 4 { solar_engine::card::Card::find(false) } else { None });
    println!("planet mass {:.3} heavy {:.4} grown {:.3}", s.settings.planet_mass() / EARTH, s.heavy_mass / EARTH, s.grown_mass / EARTH);
    let c = Instant::now();
    let mut m = Meetings::default();
    let (mut watch, mut slow, mut last, mut next, mut meet, mut lastpace) = (0.0, 0.0, 0.0, 1000.0, 0, 1e3);
    let (mut look, mut change, mut st) = (0.0, 0, 0.0);
    while s.time < end && c.elapsed().as_secs_f64() < limit {
        let k = s.step_length();
        s.step();
        if k != s.step_length() {
            change += 1;
            if change < 12 {
                println!("   year {:.0} step {k} -> {}", s.time, s.step_length());
            }
        }
        let t = Instant::now();
        m.update(&s);
        look += t.elapsed().as_secs_f64();
        let p = m.pace(&s);
        if p < 1.0 && lastpace >= 1.0 {
            meet += 1;
        }
        lastpace = p;
        if p < 1e3 {
            watch += k / p;
        }
        st += k;
        if s.time >= next {
            let sec = c.elapsed().as_secs_f64();
            let pl = (0..s.count()).filter(|&i| s.mass[i] >= 0.05 * EARTH).count();
            let pm: f64 =
                (0..s.count()).filter(|&i| s.mass[i] >= 0.05 * EARTH).map(|i| s.mass[i] - s.matter[i].gas).sum::<f64>()
                    / (0..s.count()).map(|i| s.mass[i] - s.matter[i].gas).sum::<f64>();
            println!(
                "{:.0} n {} planets {pl} share {pm:.2} late {} merg {} flung {} star {} dE {:.1e} dL {:.1e} | {:.0} yr/s | meetings {meet} watch {:.0}s look {:.1}s settled {}",
                s.time,
                s.count(),
                s.late.map_or(0.0, |l| l.since),
                s.mergers,
                s.history.flung.len(),
                s.fallen,
                s.unexplained().0,
                s.unexplained().1,
                st / (sec - last),
                watch,
                look,
                settled(&s)
            );
            last = sec;
            st = 0.0;
            slow += 0.0;
            let _ = slow;
            next *= if next < 32000.0 { 2.0 } else { 1.3 };
        }
    }
    let mut v: Vec<(f64, f64, f64)> = (0..s.count())
        .filter(|&i| s.mass[i] >= 0.05 * EARTH)
        .map(|i| {
            let o = s.orbit(i);
            (o.size, o.stretch, s.mass[i] / EARTH)
        })
        .collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    println!("changes {change} {:?}", v.iter().map(|x| format!("{:.2}/{:.2}/{:.1}", x.0, x.1, x.2)).collect::<Vec<_>>());
}
