//! Everything the page shows about one body, worked out from its state and its history. Masses are in millionths of the star's mass.
use crate::disk::outer_end;
use crate::giant_gas::molecules;
use crate::history::{Birth, Break, Change};
use crate::impact_moons::ImpactMoon;
use crate::materials::*;
use crate::mix::Mix;
use crate::settings::*;
use crate::sim::Sim;
use crate::vectors::*;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::f64::consts::PI;

/// The chart of where the material came from has this many bars.
const ZONES: usize = 8;
/// Shares smaller than this are left out.
const TRACE: f64 = 1e-6;

/// Size and shape of an orbit: `size` is half its longest side, in AU (negative if the body flies away for good); `stretch`
/// is 0 for a circle and nearly 1 for a long ellipse; angles are in radians, and a `tilt` of more than half pi means backwards.
pub struct Orbit {
    pub size: f64,
    pub stretch: f64,
    pub tilt: f64,
    pub nearest: f64, // the direction, seen from above, of the point nearest to the middle
}

impl Orbit {
    /// `position` and `velocity` are as seen from the body in the middle, and `mass` is that of the two together.
    pub fn new(position: Vector, velocity: Vector, mass: f64) -> Orbit {
        let strength = G * mass;
        let (distance, speed_squared) = (length(position), dot(velocity, velocity));
        let towards_nearest =
            [0, 1, 2].map(|k| ((speed_squared - strength / distance) * position[k] - dot(position, velocity) * velocity[k]) / strength);
        let axis = cross(position, velocity);
        Orbit {
            size: 1.0 / (2.0 / distance - speed_squared / strength),
            stretch: length(towards_nearest),
            tilt: axis[0].hypot(axis[1]).atan2(axis[2]),
            nearest: towards_nearest[1].atan2(towards_nearest[0]),
        }
    }

    /// The time that one round would take, in years, if the body always went round as fast as where it is closest to the star. On a circle there it
    /// would be sqrt(closest^3 / mass), the third law of Kepler. On a long orbit the body passes there faster, up to sqrt(2) times.
    pub fn shortest_round(&self, mass: f64) -> f64 {
        let closest = self.size * (1.0 - self.stretch); // also right for a body that flies away: then both are negative
        (closest.powi(3) / (1.0 + self.stretch) / mass).sqrt()
    }

    /// The time for one round, in years.
    pub fn years(&self, mass: f64) -> f64 {
        (self.size.powi(3) / mass).sqrt()
    }
}

impl Sim {
    /// Around the star.
    pub fn orbit(&self, i: usize) -> Orbit {
        self.orbit_from(i, self.star_velocity())
    }

    /// The same for many bodies in a row, because working out the velocity of the star takes a look at every body.
    pub fn orbit_from(&self, i: usize, star_velocity: Vector) -> Orbit {
        Orbit::new(self.position[i], subtract(self.velocity[i], star_velocity), self.star_mass + self.mass[i])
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
            json!({ "into": m.kept(), "t": m.year(), "mass": self.millionths(m.mass_lost()) })
        } else if let Some((year, _)) = h.star.iter().find(|fall| fall.1 == id) {
            json!({ "t": year })
        } else if let Some((year, _)) = h.flung.iter().find(|left| left.1 == id) {
            json!({ "flung": true, "t": year })
        } else {
            json!({})
        }
    }

    /// All starting bodies that this one was built from. Going back in time finds the ones that merged into those, too.
    fn ancestors(&self, id: u32) -> HashSet<u32> {
        let mut family = HashSet::from([id]);
        for change in self.history.changes().iter().rev() {
            match change {
                Change::Merged(merger) if family.contains(&merger.kept()) => {
                    family.insert(merger.lost());
                }
                Change::Broke(one) if (one.first..one.first + one.count).any(|piece| family.contains(&piece)) => {
                    family.insert(one.body);
                }
                _ => {}
            }
        }
        family.retain(|one| self.history.born.contains_key(one));
        family
    }

    fn life(&self, i: usize) -> Value {
        let (h, s, id, mass) = (&self.history, &self.settings, self.id[i], self.mass[i]);
        let family = self.ancestors(id);

        // Where the solids came from: the mass that started in each zone of the disk.
        let width = (outer_end(s, s.r_in, s.r_out) - s.r_in) / ZONES as f64;
        let zone = |distance: f64| (((distance - s.r_in) / width).max(0.0) as usize).min(ZONES - 1);
        let in_zones =
            h.built_from(|&Birth(from, mass)| std::array::from_fn(|k| if k == zone(from) { self.millionths(mass) } else { 0.0 }));
        let zones: Option<&[f64; ZONES]> = in_zones.get(&id);
        let zone_list =
            |k: usize| json!({ "from": s.r_in + k as f64 * width, "to": s.r_in + (k + 1) as f64 * width, "mass": zones.map(|all| all[k]) });

        // Its mass over time, from the first year on record to now.
        let mut own: Vec<_> = h.merges.iter().filter(|m| m.kept() == id).collect();
        let samples = h.growth.get(&id).cloned().unwrap_or_default();
        let (born, first_mass) = h.born.get(&id).map(|birth| (birth.0, birth.1)).unzip();
        let first_mass = first_mass.or(own.first().map(|m| m.mass_kept())).or(samples.first().map(|p| p.1)).unwrap_or(mass);
        let piece_of = h.breaks.iter().find(|b| (b.first..b.first + b.count).contains(&id));
        let first = piece_of.map_or((h.since, first_mass), |b| (b.year, (b.before - b.left) / b.count as f64));
        let breaks: Vec<&Break> = h.breaks.iter().filter(|b| b.body == id).collect();
        let mut growth = vec![first];
        growth.extend(own.iter().map(|m| (m.year(), m.mass_kept() + m.mass_lost())));
        growth.extend(breaks.iter().map(|b| (b.year, b.left)));
        growth.extend(samples);
        growth.push((self.time, mass));
        growth.sort_by(|a, b| a.0.total_cmp(&b.0));
        let growth: Vec<(f64, f64)> = growth.into_iter().map(|(year, mass)| (year, self.millionths(mass))).collect();

        let mergers = own.len();
        own.sort_by(|a, b| b.mass_lost().total_cmp(&a.mass_lost()));
        let impact = |m: &&crate::history::Merger| json!({ "t": m.year(), "from": m.lost(), "mass": self.millionths(m.mass_lost()), "before": self.millionths(m.mass_kept()) });
        let impacts: Vec<Value> = own.iter().take(8).map(impact).collect();

        // A moon goes round the star together with its planet, so what it does there is what the planet does.
        let planet = self.planet_of(i);
        let around_star = planet.map_or(i, |(planet, _)| planet);
        let moon_of = planet.map(|(planet, since)| {
            let mut orbit = self.moon_orbit(planet, i);
            orbit["id"] = json!(self.id[planet]);
            orbit["since"] = json!(since);
            orbit
        });
        let mut moons: Vec<Value> = (0..self.count())
            .filter(|&moon| self.planet_of(moon).is_some_and(|(planet, _)| planet == i))
            .map(|moon| self.moon_orbit(i, moon))
            .chain(self.impact_moon[i].iter().map(|moon| self.impact_moon_orbit(i, moon)))
            .collect();
        moons.sort_by(|a, b| a["a"].as_f64().partial_cmp(&b["a"].as_f64()).unwrap());

        let orbit = self.orbit(around_star);
        let bound = orbit.size > 0.0;
        let (temperature, surface) = self.surface_in_words(i);
        let (materials, elements) = shares(&s.mix(), mass, &self.matter[i]);
        let turning = match self.turning(i) {
            Ok(turning) => json!({ "days": turning.days, "tilt": turning.tilt, "locked": turning.locked }),
            Err(why) => json!({ "unknown": why }),
        };
        json!({
            "id": id, "kind": self.kind(i), "mass": self.millionths(mass), "t": self.time, "since": first.0, "estimated": h.estimated,
            "orbit": {
                "a": orbit.size, "e": orbit.stretch, "inc": orbit.tilt, "r": length(self.position[around_star]),
                "years": bound.then(|| orbit.years(self.star_mass)),
            },
            "turning": turning, "moonOf": moon_of, "moons": moons,
            "layers": self.matter[i].layer_ends(mass).into_iter().map(|(kind, end)| json!({ "kind": kind, "end": end })).collect::<Vec<_>>(),
            "air": self.can_have_air(i).then(|| self.air_above(i)),
            "gases": (!self.has_ground(i)).then(|| {
                molecules(&self.matter[i], temperature).into_iter().map(|(name, share)| json!({ "name": name, "share": share })).collect::<Vec<_>>()
            }),
            "materials": materials, "elements": elements,
            "temperature": temperature, "surface": surface, "heat": self.glow(i),
            "born": born, "zones": zones.map(|_| (0..ZONES).map(zone_list).collect::<Vec<_>>()),
            "bodies": family.len(), "bounces": h.bounces.get(&id).unwrap_or(&0),
            "pieceOf": piece_of.map(|b| json!({ "id": b.body, "t": b.year })), "breaks": breaks.len(),
            "growth": growth, "impacts": impacts, "mergers": mergers,
        })
    }

    /// What the air above each piece of ground weighs, in bar, and the share of each gas in it.
    fn air_above(&self, i: usize) -> Value {
        let climate = self.climate(i, self.star_velocity());
        let bars = climate.pressure();
        let gases = [("Carbon dioxide", climate.carbon), ("Steam", climate.steam), ("Nitrogen and others", climate.nitrogen)];
        json!({ "bars": bars, "gases": gases.iter().filter(|g| g.1 > 0.0).map(|g| json!({ "name": g.0, "share": g.1 / bars })).collect::<Vec<_>>() })
    }

    /// One moon as the page draws it: its orbit around the planet, and where it is on it now.
    pub fn moon_orbit(&self, planet: usize, moon: usize) -> Value {
        let orbit = self.orbit_around(planet, moon);
        let [x, y, _] = subtract(self.position[moon], self.position[planet]);
        json!({
            "id": self.id[moon], "mass": self.millionths(self.mass[moon]), "a": orbit.size, "e": orbit.stretch, "nearest": orbit.nearest,
            "backwards": orbit.tilt > PI / 2.0, "days": 365.25 * orbit.years(self.mass[planet] + self.mass[moon]), "x": x, "y": y,
        })
    }

    /// The same for a moon that a hit has made. It is not a body of its own, so it has no number, and `made` says when that was.
    pub fn impact_moon_orbit(&self, planet: usize, moon: &ImpactMoon) -> Value {
        let (years, [right, up, height]) = (moon.round(self.mass[planet]), moon.axis);
        let angle = 2.0 * PI * (self.time / years).fract();
        // Seen from above, its circle looks narrower the more it is tilted: across the axis by the factor `height`. `along` is the direction in which it is not.
        let along = right.atan2(-up);
        let (far, wide) = (moon.distance * angle.cos(), moon.distance * angle.sin() * height);
        json!({
            "id": null, "made": moon.since, "mass": self.millionths(moon.mass), "a": moon.distance, "e": 0, "nearest": 0,
            "backwards": height < 0.0, "days": 365.25 * years, "height": height, "along": along, "angle": angle,
            "x": far * along.cos() - wide * along.sin(), "y": far * along.sin() + wide * along.cos(),
        })
    }

    pub fn is_icy(&self, i: usize) -> bool {
        let m = &self.matter[i];
        m.ice >= 0.25 * (self.mass[i] - m.gas)
    }

    pub fn kind(&self, i: usize) -> &'static str {
        let (mass, m) = (self.mass[i], &self.matter[i]);
        if self.planet_of(i).is_some() {
            "Moon"
        } else if mass < self.planet_mass() {
            "Small body"
        } else if m.gas >= 0.5 * mass {
            "Gas giant"
        } else if m.gas >= 0.1 * mass {
            "Gas-rich planet"
        } else if self.is_icy(i) {
            "Icy planet"
        } else {
            "Rocky planet"
        }
    }
}

/// Which part of the mass is each material, and each element. The elements are sorted, most common first.
fn shares(mix: &Mix, mass: f64, matter: &Matter) -> (Vec<Value>, Vec<Value>) {
    let amounts = all_materials(mass, matter);
    let materials = materials(mix)
        .iter()
        .zip(amounts)
        .filter(|(_, amount)| amount / mass > TRACE)
        .map(|(m, amount)| json!({ "key": m.key, "label": m.label, "group": m.kind, "share": amount / mass }))
        .collect();
    let mut elements: Vec<(&str, f64)> =
        ELEMENTS.iter().map(|e| e.0).zip(all_elements(mix, mass, matter)).filter(|e| e.1 > TRACE).collect();
    elements.sort_by(|a, b| b.1.total_cmp(&a.1));
    (materials, elements.into_iter().map(|(key, share)| json!({ "key": key, "share": share })).collect())
}
