//! What the gas looks like, for the page: how much there is at every distance from the star, and around the planets that pull it in.
//!
//! Three things shape it. It thins out everywhere as time goes on. A heavy planet pushes it away from its orbit, which leaves a dark ring. And what a planet
//! catches does not flow on towards the star, so the disk inside its orbit gets thinner as well.
//!
//! This is for looking at only: the bodies feel the smooth disk of gas_pull.rs, except that a planet knows its own gap.
use crate::disk::climb;
use crate::gas_pull::{STIRRING, gap};
use crate::sim::Sim;
use serde_json::{Value, json};
use std::f64::consts::PI;

/// Grams per cm^2 in one Sun per AU^2.
const GRAMS: f64 = 1.98892e33 / (1.495978707e13 * 1.495978707e13);
/// Number of distances in the picture of the big disk, and of a small one around a planet. Each is the same factor farther out than the one before.
const RINGS: usize = 256;
const SMALL_RINGS: usize = 64;
/// The innermost ring around a planet, compared with the outermost one. Closer in there is only the planet.
const INNERMOST: f64 = 1.0 / 300.0;
/// A gap less deep than this cannot be seen.
const SHALLOW: f64 = 1.02;

/// How a planet changes the gas around the star.
struct Clearing {
    distance: f64,
    depth: f64,  // of its gap: how many times thinner the gas is in the middle
    width: f64,  // K'^(1/4) in the paper
    passes: f64, // the part of the gas that gets past the planet
}

impl Clearing {
    /// What is left of the gas at this distance. The bottom of the gap is flat and has walls on both sides. How deep it is and where the walls are comes from a fit to
    /// simulations of gas with a planet in it (Kanagawa et al. 2017, arXiv:1609.02706). Theirs are straight; here their corners are rounded.
    fn leaves(&self, distance: f64) -> f64 {
        let (away, least) = ((distance / self.distance - 1.0).abs(), 1.0 / self.depth);
        let (bottom, top) = ((0.25 * least + 0.08) * self.width, 0.33 * self.width);
        let outside = climb(distance, self.distance * (1.0 - top).max(0.1), self.distance * (1.0 + top));
        let wall = if top > bottom { ((away - bottom) / (top - bottom)).clamp(0.0, 1.0) } else { 1.0 };
        (self.passes + (1.0 - self.passes) * outside) * (least + (1.0 - least) * wall * wall * (3.0 - 2.0 * wall))
    }
}

/// `count` distances, from the first to the last.
fn rings(from: f64, to: f64, count: usize) -> impl Iterator<Item = f64> {
    (0..count).map(move |k| from * (to / from).powf(k as f64 / (count - 1) as f64))
}

impl Sim {
    fn clearings(&self) -> Vec<Clearing> {
        let least = self.planet_mass();
        let clearing = |i: usize| {
            let distance = self.orbit(i).size; // and not where it is now, or the gap would swing in and out with it
            if !self.has_gas_at(distance) {
                return None;
            }
            let (ratio, thickness) = (self.mass[i] / self.star_mass, self.thickness(distance));
            let width = (ratio * ratio / thickness.powi(3) / STIRRING).sqrt().sqrt();
            Some(Clearing { distance, depth: gap(ratio, thickness), width, passes: 1.0 - self.share_taken(i) })
        };
        let planets = (0..self.count()).filter(|&i| self.mass[i] >= least);
        planets.filter_map(clearing).filter(|c| c.depth * (2.0 - c.passes) > SHALLOW).collect()
    }

    /// The gas in grams per cm^2, from the inner edge outwards, and then the same for the small disk around each planet that has one.
    /// The text says which distances these are, in AU.
    pub fn gas_picture(&self) -> (Value, Vec<f32>) {
        let s = &self.settings;
        let (from, to) = (s.gas_start, s.gas_extent * s.blur);
        let clearings = self.clearings();
        let around_star = |distance: f64| {
            // Nothing in a disk stops at an exact line, so the edges are as soft as those of the solids.
            let edges = climb(distance, from, from * s.blur) * (1.0 - climb(distance, s.gas_extent / s.blur, to));
            let left: f64 = clearings.iter().map(|c| c.leaves(distance)).product();
            (GRAMS * edges * left * self.gas_in_ring() / (2.0 * PI * distance)) as f32
        };
        let mut amounts: Vec<f32> = rings(from, to, RINGS).map(around_star).collect();
        let disks = self.moon_disks();
        for disk in &disks {
            let around_planet = |distance: f64| (GRAMS * disk.per_area(self, distance)) as f32;
            amounts.extend(rings(INNERMOST * disk.edge, disk.edge, SMALL_RINGS).map(around_planet));
        }
        let small: Vec<Value> = disks
            .iter()
            .map(|disk| json!({ "id": self.id[disk.planet], "from": INNERMOST * disk.edge, "to": disk.edge, "rings": SMALL_RINGS }))
            .collect();
        (json!({ "from": from, "to": to, "rings": RINGS, "planets": small }), amounts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{EARTH, Settings};

    /// The usual disk with one planet of this many Earths at 5 AU, and the amount of gas at a distance.
    fn disk_with(earths: f64) -> (Sim, impl Fn(&Sim, f64) -> f64) {
        let mut sim = Sim::new(Settings::new(json!({ "n": 2 }).as_object().unwrap()).unwrap(), None);
        let round = (crate::settings::G * sim.star_mass / 5.0).sqrt();
        sim.position[0] = [5.0, 0.0, 0.0];
        sim.velocity[0] = crate::vectors::along(sim.star_velocity(), 1.0, [0.0, round, 0.0]);
        sim.mass[0] = earths * EARTH;
        let at = |sim: &Sim, distance: f64| {
            let (text, amounts) = sim.gas_picture();
            let (from, to) = (text["from"].as_f64().unwrap(), text["to"].as_f64().unwrap());
            amounts[((distance / from).ln() / (to / from).ln() * (RINGS - 1) as f64).round() as usize] as f64
        };
        (sim, at)
    }

    #[test]
    fn a_giant_clears_its_orbit_and_starves_the_disk_inside() {
        let ((small, at), (giant, _)) = (disk_with(0.01), disk_with(318.0));
        let left = |distance: f64| at(&giant, distance) / at(&small, distance);
        assert!((at(&small, 1.0) / 425.0 - 1.0).abs() < 0.03, "{} g per cm^2 at 1 AU", at(&small, 1.0));
        assert!(left(5.0) < 0.01, "in the gap {} is left", left(5.0));
        assert!((left(12.0) - 1.0).abs() < 1e-6, "far outside nothing changes");
        assert!((0.02..0.6).contains(&left(1.0)), "inside {} is left", left(1.0));
    }

    #[test]
    fn it_fades_and_gathers_around_a_giant() {
        let (mut sim, at) = disk_with(318.0);
        let (text, amounts) = sim.gas_picture();
        assert!(text["planets"][0]["id"] == sim.id[0] && amounts.len() == RINGS + SMALL_RINGS);
        assert!(
            amounts[RINGS] > 100.0 * at(&sim, 12.0) as f32 && amounts[RINGS + SMALL_RINGS - 1] < 1.0,
            "dense inside, and nothing at the edge"
        );
        let before = at(&sim, 12.0);
        sim.gas.left *= 0.01;
        assert!((at(&sim, 12.0) / before - 0.01).abs() < 1e-6);
        assert!(sim.gas_picture().1.len() == RINGS, "the wind takes what is left, so none falls onto the planet");
    }
}
