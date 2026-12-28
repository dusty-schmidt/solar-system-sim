// Trial: how wrong grouped pulls are, against every pull with 16 digits.
use rayon::prelude::*;
use solar_engine::{settings::Settings, sim::Sim, tree::Tree, vectors::*};
fn main() {
    let given = serde_json::json!({"n": 50000});
    let mut sim = Sim::new(Settings::new(given.as_object().unwrap()).unwrap(), None);
    for _ in 0..3 { sim.step(); }
    let (p, m) = (sim.position.clone(), sim.mass.clone());
    let near: Vec<f64> = m.iter().map(|m| 1.5 * (m / (3.0 * sim.star_mass)).cbrt()).collect();
    let all: Vec<usize> = (0..p.len()).collect();
    let s2 = sim.settings.softening.powi(2);
    let some: Vec<usize> = (0..p.len()).step_by(25).collect();
    let exact: Vec<Vector> = some.par_iter().map(|&i| {
        let mut s = [0.0; 3];
        for j in 0..p.len() { let d = subtract(p[j], p[i]); let r2 = dot(d, d) + s2; s = along(s, m[j] / (r2 * r2.sqrt()), d); }
        s
    }).collect();
    let clock = std::time::Instant::now();
    let mut tree = Tree::new(&all, &p, &m, &near);
    for _ in 0..20 { tree = Tree::new(&all, &p, &m, &near); }
    println!("build {:.2} ms", clock.elapsed().as_secs_f64() * 1000.0 / 21.0);
    for theta in [0.3, 0.4, 0.5, 0.6, 0.7, 0.8] {
        let got: Vec<(Vector, [usize; 3])> = some.par_iter().map(|&i| { let mut c = [0; 3]; (tree.pull_at(p[i], near[i], theta, s2, &p, &m, &mut c), c) }).collect();
        let mut e: Vec<f64> = got.iter().zip(&exact).map(|(g, x)| length(subtract(g.0, *x)) / length(*x)).collect();
        e.sort_by(f64::total_cmp);
        let mean = |k: usize| got.iter().map(|g| g.1[k]).sum::<usize>() / got.len();
        println!("theta {theta}: looked at {}, groups {}, bodies {}; error typical {:.1e}, 1 in 100 above {:.1e}, worst {:.1e}", mean(0), mean(1), mean(2), e[e.len() / 2], e[e.len() * 99 / 100], e[e.len() - 1]);
    }
}
