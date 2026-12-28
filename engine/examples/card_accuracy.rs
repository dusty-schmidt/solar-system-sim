// Trial: pulls from the card with groups, against every pull on the processor.
use solar_engine::{card::Card, settings::Settings, sim::Sim, vectors::*};
fn main() {
    let n: usize = std::env::args().nth(1).map_or(20000, |a| a.parse().unwrap());
    let make = |angle: f64, card| {
        let given = serde_json::json!({"n": n, "groupAngle": angle, "lightPullsEvery": 1});
        Sim::new(Settings::new(given.as_object().unwrap()).unwrap(), card)
    };
    let exact = make(0.0, None);
    for angle in [0.0, 0.1, 0.2, 0.3, 0.4, 0.5] {
        let sim = make(angle, Card::find(true));
        let mut e: Vec<f64> = (0..n).map(|i| length(subtract(sim.pull[i], exact.pull[i])) / length(exact.pull[i])).collect();
        e.sort_by(f64::total_cmp);
        println!("angle {angle}: typical {:.1e}, 1 in 100 above {:.1e}, worst {:.1e}; {} inner", e[n / 2], e[n * 99 / 100], e[n - 1], sim.inner.iter().filter(|&&x| x).count());
    }
}
