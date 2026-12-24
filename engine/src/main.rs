//! Trial of the simulator's math outside the browser (see README.md).
//!   solar-engine start.bin [--steps=1000] [--gravity=card|card64|processor] [--threads=8] [--out=end.bin] [--any-card]
mod gpu;
mod sim;
use sim::{Gravity, PHASES, Sim};
use std::time::Instant;

const CHUNKS: usize = 5; // the median chunk is reported, as in tools/bench.js

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opt = |k: &str| args.iter().find_map(|a| a.strip_prefix(&format!("--{k}=")).map(str::to_owned));
    let file = args.iter().find(|a| !a.starts_with("--")).expect("give a state file made by export.js");
    let state: Vec<f64> = bytemuck::pod_collect_to_vec(&std::fs::read(file).expect("cannot read the state file"));
    let (steps, threads) = (opt("steps").map_or(1000usize, |v| v.parse().unwrap()), opt("threads").map_or(8, |v| v.parse().unwrap()));
    rayon::ThreadPoolBuilder::new().num_threads(threads).build_global().unwrap();
    let mode = opt("gravity").unwrap_or("card".into());
    let n = state[0] as usize;
    let mut card = None;
    let gravity = match mode.as_str() {
        "processor" => Gravity::Processor,
        "card" | "card64" => { let c = gpu::Card::new(n, mode == "card64", args.iter().any(|a| a == "--any-card")); card = Some(c.name.clone()); Gravity::Card(c) }
        _ => panic!("unknown --gravity"),
    };
    let mut s = Sim::new(&state, gravity);
    let warm = steps.min(20);
    for _ in 0..warm { s.step(); }
    s.spent = [0.0; 6];
    let per = (steps - warm).div_ceil(CHUNKS);
    let (mut done, mut times) = (warm, vec![]);
    while done < steps {
        let (k, t) = (per.min(steps - done), Instant::now());
        for _ in 0..k { s.step(); }
        times.push(t.elapsed().as_secs_f64() * 1000.0 / k as f64);
        done += k;
    }
    let count = (steps - warm).max(1) as f64;
    times.sort_by(f64::total_cmp);
    let ms = times.get(times.len() / 2).copied().unwrap_or(f64::NAN);
    let (de, dl) = s.error();
    println!("{n} bodies, {steps} steps, gravity: {} , {threads} threads", card.as_deref().map_or("processor".into(), |c| format!("{mode} ({c})")));
    println!("  {ms:.3} ms/step, {:.2} simulated years per second", 10.0 / ms);
    println!("  {}", PHASES.iter().zip(s.spent).map(|(p, t)| format!("{p} {:.3}", 1000.0 * t / count)).collect::<Vec<_>>().join(", "));
    println!("  t {:.2} yr, {} bodies left, {} mergers, {} bounces, {} into the star, dE/E {de:.2e}, dL/L {dl:.2e}", s.t, s.x.len(), s.mergers, s.hit_runs, s.accreted);
    if let Some(out) = opt("out") { std::fs::write(out, bytemuck::cast_slice(&s.state())).unwrap(); }
}
