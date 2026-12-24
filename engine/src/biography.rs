//! Everything the page shows about one body, worked out from its state and its history.
use crate::disk::outer_end;
use crate::history::Birth;
use crate::materials::*;
use crate::settings::*;
use crate::sim::Sim;
use crate::vectors::*;
use serde_json::{Value, json};
use std::collections::HashSet;

/// The chart of where the material came from has this many bars.
const ZONES: usize = 8;
/// Shares smaller than this are left out.
const TRACE: f64 = 1e-6;

/// Size and shape of an orbit: `size` is half its longest side, in AU (negative if the body flies away for good); `stretch`
/// is 0 for a circle and nearly 1 for a long ellipse; `tilt` is in radians.
pub struct Orbit {
    pub size: f64,
    pub stretch: f64,
    pub tilt: f64,
}

impl Sim {
    pub fn orbit(&self, i: usize) -> Orbit {
        let position = self.position[i];
        let velocity = subtract(self.velocity[i], self.star_velocity());
        let strength = G * (self.star_mass + self.mass[i]);
        let (distance, speed_squared) = (length(position), dot(velocity, velocity));
        let towards_longest =
            [0, 1, 2].map(|k| ((speed_squared - strength / distance) * position[k] - dot(position, velocity) * velocity[k]) / strength);
        let axis = cross(position, velocity);
        Orbit {
            size: 1.0 / (2.0 / distance - speed_squared / strength),
            stretch: length(towards_longest),
            tilt: axis[0].hypot(axis[1]).atan2(axis[2]),
        }
    }

    pub fn biography(&self, id: u32) -> Value {
        match self.id.iter().position(|&other| other == id) {
            Some(i) => self.life(i),
            None => json!({ "id": id, "gone": self.end_of(id) }),
        }
    }

    fn end_of(&self, id: u32) -> Value {
        let h = &self.history;
        if let Some(m) = h.merges.iter().find(|m| m.lost() == id) {
            json!({ "into": m.kept(), "t": m.year(), "mass": m.mass_lost() / EARTH })
        } else if let Some((year, _)) = h.star.iter().find(|fall| fall.1 == id) {
            json!({ "t": year })
        } else {
            json!({})
        }
    }

    /// All bodies that ended up in this one, itself included. Going back in time finds the ones that merged into those, too.
    fn ancestors(&self, id: u32) -> HashSet<u32> {
        let mut family = HashSet::from([id]);
        for merger in self.history.merges.iter().rev() {
            if family.contains(&merger.kept()) {
                family.insert(merger.lost());
            }
        }
        family
    }

    fn life(&self, i: usize) -> Value {
        let (h, s, id, mass) = (&self.history, &self.settings, self.id[i], self.mass[i]);
        let family = self.ancestors(id);

        // Where the solids came from: the mass that started in each zone of the disk.
        let width = (outer_end(s, s.r_in, s.r_out) - s.r_in) / ZONES as f64;
        let zone = |distance: f64| (((distance - s.r_in) / width).max(0.0) as usize).min(ZONES - 1);
        let mut zones = [0.0; ZONES];
        let (mut known, mut swept, mut swept_mass) = (false, 0.0, 0.0);
        for one in &family {
            if let Some(birth) = h.born.get(one) {
                let (Birth::Body(from, mass) | Birth::Clump(_, mass, _, from)) = *birth;
                zones[zone(from)] += mass / EARTH;
                known = true;
            }
            if let Some(particles) = h.swept.get(one) {
                swept += particles.count;
                swept_mass += particles.mass / EARTH;
                for (quarter, mass) in &particles.from {
                    zones[zone((*quarter as f64 + 0.5) / 4.0)] += mass / EARTH;
                }
            }
        }
        let zone_list = |k: usize| json!({ "from": s.r_in + k as f64 * width, "to": s.r_in + (k + 1) as f64 * width, "mass": zones[k] });

        // Its mass over time, from the first year on record to now.
        let mut own: Vec<_> = h.merges.iter().filter(|m| m.kept() == id).collect();
        let samples = h.growth.get(&id).cloned().unwrap_or_default();
        let (born, first_mass, clump) = match h.born.get(&id) {
            Some(Birth::Body(from, mass)) => (Some(*from), Some(*mass), 0.0),
            Some(Birth::Clump(from, mass, pieces, _)) => (Some(*from), Some(*mass), *pieces),
            None => (None, None, 0.0),
        };
        let first_mass = first_mass.or(own.first().map(|m| m.mass_kept())).or(samples.first().map(|p| p.1)).unwrap_or(mass);
        let mut growth = vec![(h.since, first_mass)];
        growth.extend(own.iter().map(|m| (m.year(), m.mass_kept() + m.mass_lost())));
        growth.extend(samples);
        growth.push((self.time, mass));
        growth.sort_by(|a, b| a.0.total_cmp(&b.0));
        let growth: Vec<(f64, f64)> = growth.into_iter().map(|(year, mass)| (year, mass / EARTH)).collect();

        let mergers = own.len();
        own.sort_by(|a, b| b.mass_lost().total_cmp(&a.mass_lost()));
        let impact = |m: &&crate::history::Merger| json!({ "t": m.year(), "from": m.lost(), "mass": m.mass_lost() / EARTH, "before": m.mass_kept() / EARTH });
        let impacts: Vec<Value> = own.iter().take(8).map(impact).collect();

        let orbit = self.orbit(i);
        let bound = orbit.size > 0.0;
        let (materials, elements) = shares(mass, &self.matter[i]);
        json!({
            "id": id, "kind": self.kind(i), "mass": mass / EARTH, "t": self.time, "since": h.since, "estimated": h.estimated,
            "orbit": {
                "a": orbit.size, "e": orbit.stretch, "inc": orbit.tilt, "r": length(self.position[i]),
                "years": bound.then(|| (orbit.size.powi(3) / self.star_mass).sqrt()),
                "temperature": bound.then(|| disk_temperature(orbit.size, s.ice_line)),
            },
            "materials": materials, "elements": elements,
            "born": born, "clump": clump, "zones": known.then(|| (0..ZONES).map(zone_list).collect::<Vec<_>>()),
            "bodies": family.len(), "swept": swept, "sweptMass": swept_mass, "bounces": h.bounces.get(&id).unwrap_or(&0),
            "growth": growth, "impacts": impacts, "mergers": mergers,
        })
    }

    fn kind(&self, i: usize) -> &'static str {
        let (mass, m) = (self.mass[i], &self.matter[i]);
        if mass < self.settings.planet_mass() {
            "Small body"
        } else if m.gas >= 0.5 * mass {
            "Gas giant"
        } else if m.gas >= 0.1 * mass {
            "Gas-rich planet"
        } else if m.ice >= 0.25 * (mass - m.gas) {
            "Icy planet"
        } else {
            "Rocky planet"
        }
    }
}

/// Which part of the mass is each material, and each element. The elements are sorted, most common first.
fn shares(mass: f64, matter: &Matter) -> (Vec<Value>, Vec<Value>) {
    let amounts = all_materials(mass, matter);
    let with_amounts = || MATERIALS.iter().zip(amounts);
    let materials = with_amounts()
        .filter(|(_, amount)| amount / mass > TRACE)
        .map(|(m, amount)| json!({ "key": m.key, "label": m.label, "group": m.kind, "share": amount / mass }))
        .collect();
    let element = |name: &str| with_amounts().map(|(m, amount)| amount * m.mass_of(name) / m.total_mass()).sum::<f64>() / mass;
    let mut elements: Vec<(&str, f64)> = ELEMENTS.iter().map(|e| (e.0, element(e.0))).filter(|e| e.1 > TRACE).collect();
    elements.sort_by(|a, b| b.1.total_cmp(&a.1));
    (materials, elements.into_iter().map(|(key, share)| json!({ "key": key, "share": share })).collect())
}
