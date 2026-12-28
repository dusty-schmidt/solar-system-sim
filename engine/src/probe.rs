//! Trial only: adds up seconds per named piece of a step.
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Instant;
pub static SPENT: Mutex<BTreeMap<&'static str, f64>> = Mutex::new(BTreeMap::new());
pub fn add(name: &'static str, amount: f64) {
    *SPENT.lock().unwrap().entry(name).or_insert(0.0) += amount;
}
pub fn time<T>(name: &'static str, work: impl FnOnce() -> T) -> T {
    let clock = Instant::now();
    let answer = work();
    add(name, clock.elapsed().as_secs_f64());
    answer
}
