//! Where each body came from and how it grew. A record only: it never changes the motion.
use crate::sim::Sim;
use crate::vectors::length;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct History {
    pub since: f64,      // the year the record starts
    pub estimated: bool, // it comes from an old save without a record of materials
    pub born: BTreeMap<u32, Birth>,
    pub merges: Vec<Merger>,                    // oldest first
    pub growth: BTreeMap<u32, Vec<(f64, f64)>>, // year and mass, for growth from gas and light particles
    pub swept: BTreeMap<u32, Swept>,
    pub star: Vec<(f64, u32)>, // year and body, for those that fell into the star
    pub bounces: BTreeMap<u32, u32>,
}

/// Year, the body that stayed, the one that merged into it, and the mass of each. Without names, a save holds a short list per merger.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Merger(pub f64, pub u32, pub u32, pub f64, pub f64);
impl Merger {
    pub fn year(&self) -> f64 {
        self.0
    }
    pub fn kept(&self) -> u32 {
        self.1
    }
    pub fn lost(&self) -> u32 {
        self.2
    }
    pub fn mass_kept(&self) -> f64 {
        self.3
    }
    pub fn mass_lost(&self) -> f64 {
        self.4
    }
}

/// Distance from the star and mass. For a clump of light particles also how many, and their average starting distance.
#[derive(Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Birth {
    Clump(f64, f64, f64, f64),
    Body(f64, f64),
}

/// Light particles taken in by a body. `from` holds their mass by starting distance, in quarters of an AU.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Swept {
    pub mass: f64,
    pub count: f64,
    pub from: BTreeMap<u32, f64>,
}

/// A new point on the growth curve after this much growth.
const NEXT_POINT: f64 = 1.05;

impl History {
    pub fn sweep(&mut self, id: u32, born: f64, mass: f64, count: f64) {
        let swept = self.swept.entry(id).or_default();
        swept.mass += mass;
        swept.count += count;
        *swept.from.entry((4.0 * born) as u32).or_default() += mass;
    }

    /// For every body on record, how far from the star its solids started: the average over everything it was built from,
    /// in which heavy parts count for more. The page takes the colours from this.
    pub fn origins(&self) -> HashMap<u32, f64> {
        // For each body the mass it brought along, and that mass times its distance.
        let mut parts: HashMap<u32, (f64, f64)> = HashMap::with_capacity(self.born.len());
        for (id, birth) in &self.born {
            let (Birth::Body(from, mass) | Birth::Clump(_, mass, _, from)) = *birth;
            parts.insert(*id, (mass, mass * from));
        }
        for (id, swept) in &self.swept {
            let part = parts.entry(*id).or_default();
            for (quarter, mass) in &swept.from {
                part.0 += mass;
                part.1 += mass * (*quarter as f64 + 0.5) / 4.0;
            }
        }
        for merger in &self.merges {
            if let Some(lost) = parts.remove(&merger.lost()) {
                let kept = parts.entry(merger.kept()).or_default();
                kept.0 += lost.0;
                kept.1 += lost.1;
            }
        }
        parts.into_iter().filter(|(_, (mass, _))| *mass > 0.0).map(|(id, (mass, sum))| (id, sum / mass)).collect()
    }
}

impl Sim {
    pub fn record_births(&mut self) {
        for i in 0..self.count() {
            self.history.born.insert(self.id[i], Birth::Body(length(self.position[i]), self.mass[i]));
        }
    }

    /// Once a year.
    pub fn record_growth(&mut self) {
        if self.steps % self.steps_per_year() != 0 {
            return;
        }
        for i in 0..self.count() {
            if self.matter[i].gas == 0.0 && !self.history.swept.contains_key(&self.id[i]) {
                continue;
            }
            let curve = self.history.growth.entry(self.id[i]).or_default();
            if curve.last().is_none_or(|last| self.mass[i] >= NEXT_POINT * last.1) {
                curve.push((self.time, self.mass[i]));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origins_are_averages_over_everything_taken_in() {
        let mut history = History::default();
        history.born.insert(1, Birth::Body(1.0, 3.0));
        history.born.insert(2, Birth::Body(5.0, 1.0));
        history.born.insert(3, Birth::Clump(9.0, 2.0, 4.0, 8.0)); // formed at 9 AU, from particles that started at 8
        history.born.insert(4, Birth::Body(2.0, 1.0));
        history.merges.push(Merger(10.0, 2, 3, 1.0, 2.0));
        history.merges.push(Merger(20.0, 1, 2, 3.0, 3.0));
        history.sweep(4, 6.0, 1.0, 1.0);
        let origins = history.origins();
        assert_eq!(origins.len(), 2, "bodies that merged into another one are gone");
        assert!((origins[&1] - (3.0 * 1.0 + 5.0 + 2.0 * 8.0) / 6.0).abs() < 1e-12);
        assert!((origins[&4] - (2.0 + 6.125) / 2.0).abs() < 1e-12);
    }
}
