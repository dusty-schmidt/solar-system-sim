//! Where each body came from and how it grew. A record only: it never changes the motion.
use crate::moons::Moon;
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
    pub growth: BTreeMap<u32, Vec<(f64, f64)>>, // year and mass, for growth from gas
    pub star: Vec<(f64, u32)>,                  // year and body, for those that fell into the star
    pub flung: Vec<(f64, u32)>,                 // the same for those that left for good
    pub bounces: BTreeMap<u32, u32>,
    pub breaks: Vec<Break>,
    pub moons: BTreeMap<u32, Moon>, // only those of now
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

/// A body that broke. Its pieces are new bodies, all of the same mass, with the numbers `first`, `first` + 1 and so on.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Break {
    pub year: f64,
    pub body: u32,
    pub before: f64, // its mass
    pub left: f64,
    pub first: u32,
    pub count: u32,
    pub merges: usize, // how many mergers there had been, to know what came first
}

/// One thing that changed what bodies are built from.
pub enum Change<'a> {
    Merged(&'a Merger),
    Broke(&'a Break),
}

/// Where and how a body started: distance from the star, and mass.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Birth(pub f64, pub f64);

/// A new point on the growth curve after this much growth.
const NEXT_POINT: f64 = 1.05;

impl History {
    /// All mergers and breaks, oldest first.
    pub fn changes(&self) -> Vec<Change<'_>> {
        let mut all = Vec::with_capacity(self.merges.len() + self.breaks.len());
        let mut merges = self.merges.iter().map(Change::Merged);
        let mut taken = 0;
        for one in &self.breaks {
            all.extend(merges.by_ref().take(one.merges - taken));
            taken = one.merges;
            all.push(Change::Broke(one));
        }
        all.extend(merges);
        all
    }

    /// Goes through the record to find what each body is built from. `start` gives some amounts for every starting body. When bodies merge, the
    /// amounts are added up. When one breaks, every piece gets its share.
    pub fn built_from<const N: usize>(&self, start: impl Fn(&Birth) -> [f64; N]) -> HashMap<u32, [f64; N]> {
        let mut parts: HashMap<u32, [f64; N]> = HashMap::with_capacity(self.born.len());
        for (id, birth) in &self.born {
            parts.insert(*id, start(birth));
        }
        for change in self.changes() {
            match change {
                Change::Merged(merger) => {
                    if let Some(lost) = parts.remove(&merger.lost()) {
                        let kept = parts.entry(merger.kept()).or_insert([0.0; N]);
                        (0..N).for_each(|k| kept[k] += lost[k]);
                    }
                }
                Change::Broke(one) => {
                    let Some(whole) = parts.get(&one.body).copied() else { continue };
                    let share = (one.before - one.left) / one.count as f64 / one.before;
                    parts.extend((0..one.count).map(|k| (one.first + k, whole.map(|amount| share * amount))));
                    parts.insert(one.body, whole.map(|amount| one.left / one.before * amount));
                }
            }
        }
        parts
    }

    /// For every body on record, how far from the star its solids started: the average over everything it was built from,
    /// in which heavy parts count for more. The page takes the colours from this.
    pub fn origins(&self) -> HashMap<u32, f64> {
        let parts = self.built_from(|&Birth(from, mass)| [mass, mass * from]);
        parts.into_iter().filter(|(_, [mass, _])| *mass > 0.0).map(|(id, [mass, sum])| (id, sum / mass)).collect()
    }
}

impl Sim {
    pub fn record_births(&mut self) {
        for i in 0..self.count() {
            self.history.born.insert(self.id[i], Birth(length(self.position[i]), self.mass[i]));
        }
    }

    /// Once a year.
    pub fn record_growth(&mut self) {
        if self.steps % self.steps_per_year() != 0 {
            return;
        }
        for i in 0..self.count() {
            if self.matter[i].gas == 0.0 {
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
        history.born.insert(1, Birth(1.0, 3.0));
        history.born.insert(2, Birth(5.0, 1.0));
        history.born.insert(3, Birth(8.0, 2.0));
        history.born.insert(4, Birth(2.0, 1.0));
        history.merges.push(Merger(10.0, 2, 3, 1.0, 2.0));
        history.merges.push(Merger(20.0, 1, 2, 3.0, 3.0));
        let origins = history.origins();
        assert_eq!(origins.len(), 2, "bodies that merged into another one are gone");
        assert!((origins[&1] - (3.0 * 1.0 + 5.0 + 2.0 * 8.0) / 6.0).abs() < 1e-12);
        assert_eq!(origins[&4], 2.0);

        // Body 1 breaks, and one of its pieces merges into body 4.
        history.breaks.push(Break { year: 30.0, body: 1, before: 6.0, left: 4.0, first: 5, count: 2, merges: 2 });
        history.merges.push(Merger(40.0, 4, 5, 1.0, 1.0));
        let after = history.origins();
        assert!((after[&1] - origins[&1]).abs() < 1e-12 && (after[&6] - origins[&1]).abs() < 1e-12);
        assert!((after[&4] - (2.0 + origins[&1]) / 2.0).abs() < 1e-12 && after.len() == 3);
    }
}
