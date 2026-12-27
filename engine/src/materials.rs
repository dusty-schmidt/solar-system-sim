//! What bodies are made of. This is a record only: it never changes the motion.
//!
//! Sources: Lodders 2003 (ApJ 591, 1220) for rock, metal and gas, and the temperatures at which they melt away;
//! Oberg et al. 2011 (ApJL 743, L16), Table 1, for carbon and ices. Combining the two is OUR ASSUMPTION.
use crate::disk::{climb, iciness};
use crate::settings::Settings;
use serde::{Deserialize, Serialize};
use std::ops::AddAssign;

/// The ice and gas in a body, and those materials that cannot be worked out from the rest. Masses in Suns.
#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Matter {
    pub ice: f64, // water, frozen or not, and all other ices together
    pub gas: f64,
    pub metal: f64,
    pub sulfide: f64,
    pub oxides: f64,
    pub organics: f64,
    pub co2: f64,
    pub co: f64,
}

impl Matter {
    /// This share of it, with the same mix.
    pub fn part(&self, share: f64) -> Matter {
        Matter {
            ice: share * self.ice,
            gas: share * self.gas,
            metal: share * self.metal,
            sulfide: share * self.sulfide,
            oxides: share * self.oxides,
            organics: share * self.organics,
            co2: share * self.co2,
            co: share * self.co,
        }
    }
}

impl Matter {
    pub fn without(mut self, less: &Matter) -> Matter {
        self += less.part(-1.0);
        self
    }
}

impl AddAssign for Matter {
    fn add_assign(&mut self, more: Matter) {
        self.ice += more.ice;
        self.gas += more.gas;
        self.metal += more.metal;
        self.sulfide += more.sulfide;
        self.oxides += more.oxides;
        self.organics += more.organics;
        self.co2 += more.co2;
        self.co += more.co;
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Metal,
    Rock,
    Carbon,
    Ice,
    Gas,
}

pub struct Material {
    pub key: &'static str,
    pub kind: Kind,
    pub label: &'static str,
    /// Atoms of each element, per atom of silicon in the Sun.
    pub atoms: &'static [(&'static str, f64)],
    /// It is solid only where the disk is colder than this (kelvin).
    solid_below: f64,
}

const ALWAYS: f64 = f64::INFINITY;
#[rustfmt::skip]
pub const MATERIALS: [Material; 9] = [
    Material { key: "metal", kind: Kind::Metal, label: "Iron-nickel metal", atoms: &[("Fe", 0.3931), ("Ni", 0.0478)], solid_below: ALWAYS },
    Material { key: "sulfide", kind: Kind::Metal, label: "Iron sulfide", atoms: &[("Fe", 0.4449), ("S", 0.4449)], solid_below: ALWAYS },
    Material { key: "silicate", kind: Kind::Rock, label: "Silicate rock", atoms: &[("Mg", 1.02), ("Si", 1.0), ("O", 3.02)], solid_below: ALWAYS },
    Material { key: "oxides", kind: Kind::Rock, label: "Calcium-aluminium oxides", atoms: &[("Ca", 0.0629), ("Al", 0.0841), ("O", 0.1891)], solid_below: ALWAYS },
    Material { key: "organics", kind: Kind::Carbon, label: "Carbon compounds", atoms: &[("C", 1.459)], solid_below: ALWAYS },
    Material { key: "water", kind: Kind::Ice, label: "Water", atoms: &[("H", 4.376), ("O", 2.188)], solid_below: ALWAYS },
    Material { key: "co2", kind: Kind::Ice, label: "Carbon dioxide ice", atoms: &[("C", 0.729), ("O", 1.458)], solid_below: 47.0 },
    Material { key: "co", kind: Kind::Ice, label: "Carbon monoxide ice", atoms: &[("C", 3.647), ("O", 3.647)], solid_below: 20.0 },
    Material { key: "gas", kind: Kind::Gas, label: "Hydrogen and helium", atoms: &[("H", 0.7217 / 1.008), ("He", 0.2783 / 4.0026)], solid_below: 0.0 },
];

/// Mass of one atom, in units of about one hydrogen atom.
#[rustfmt::skip]
pub const ELEMENTS: [(&str, f64); 11] = [("H", 1.008), ("He", 4.0026), ("C", 12.011), ("O", 15.999), ("Mg", 24.305), ("Al", 26.982),
    ("Si", 28.085), ("S", 32.06), ("Ca", 40.078), ("Fe", 55.845), ("Ni", 58.693)];

impl Material {
    /// Mass of a given element in this material, and of all of them together.
    pub fn mass_of(&self, element: &str) -> f64 {
        let weight = ELEMENTS.iter().find(|e| e.0 == element).unwrap().1;
        self.atoms.iter().filter(|a| a.0 == element).map(|a| a.1 * weight).sum()
    }
    pub fn total_mass(&self) -> f64 {
        self.atoms.iter().map(|a| self.mass_of(a.0)).sum()
    }
}

/// Temperature of the young disk in kelvin (Hayashi 1981): 170 K at the snow line, and warmer closer in.
pub fn disk_temperature(distance: f64, ice_line: f64) -> f64 {
    170.0 * (ice_line / distance).sqrt()
}

/// Rock from inside the snow line is not quite dry. ASSUMPTION: this part of it is water, at and beyond this many snow lines from the star, and closer in it is
/// less, as distance^4. At 1 AU that gives about as much as the Earth has. Sources: PHYSICS.md, Surfaces.
const IN_ROCK: (f64, f64) = (1e-3, 0.6);

/// Close to the star the young disk was once so hot that most carbon and sulfur turned into gas and never came back. This part of them was left there
/// (chosen so that a planet at 1 AU gets as much as the Earth has). ASSUMPTION: from the first to the second distance, in snow lines, it climbs to all of it.
const CARBON_LEFT: f64 = 0.03;
const SULFUR_LEFT: f64 = 0.08;
const BURNED_OFF: (f64, f64) = (0.4, 1.2);

/// What solids from this distance are made of: the materials that are solid at the temperature there.
pub fn solids_at(s: &Settings, distance: f64, mass: f64) -> Matter {
    let frozen = mass * s.ice_fraction * iciness(s, distance);
    let ice = frozen + (mass - frozen) * IN_ROCK.0 * (distance / (IN_ROCK.1 * s.ice_line)).min(1.0).powi(4);
    let material = |key: &str| MATERIALS.iter().find(|m| m.key == key).unwrap();

    // The ices: those that are solid here share the ice between them.
    let temperature = disk_temperature(distance, s.ice_line);
    let solid = |m: &&Material| m.kind == Kind::Ice && temperature < m.solid_below;
    let ices: f64 = MATERIALS.iter().filter(solid).map(Material::total_mass).sum();
    let of_ice = |key: &str| Some(material(key)).filter(solid).map_or(0.0, |m| ice * m.total_mass() / ices);

    // The rest, for every atom of silicon. When iron sulfide breaks up only the sulfur is lost, and its iron joins the metal
    // (which counts as iron with 11% nickel, so there is slightly too much nickel).
    let left = |least: f64| least + (1.0 - least) * climb(distance / s.ice_line, BURNED_OFF.0, BURNED_OFF.1);
    let sulfide = material("sulfide").total_mass() * left(SULFUR_LEFT);
    let organics = material("organics").total_mass() * left(CARBON_LEFT);
    let metal = material("metal").total_mass() + material("sulfide").mass_of("Fe") * (1.0 - left(SULFUR_LEFT));
    let oxides = material("oxides").total_mass();
    let part = (mass - ice) / (sulfide + organics + metal + oxides + material("silicate").total_mass());

    Matter {
        ice,
        gas: 0.0,
        metal: part * metal,
        sulfide: part * sulfide,
        oxides: part * oxides,
        organics: part * organics,
        co2: of_ice("co2"),
        co: of_ice("co"),
    }
}

/// Mass of each of the MATERIALS in a body. Silicate and water are what is left of the rock and the ice.
pub fn all_materials(mass: f64, m: &Matter) -> [f64; 9] {
    let silicate = (mass - m.gas - m.ice - m.metal - m.sulfide - m.oxides - m.organics).max(0.0);
    let water = (m.ice - m.co2 - m.co).max(0.0);
    [m.metal, m.sulfide, silicate, m.oxides, m.organics, water, m.co2, m.co, m.gas]
}

/// How much of a body is each of the ELEMENTS, as a part of its mass.
pub fn all_elements(mass: f64, matter: &Matter) -> [f64; 11] {
    let amounts = all_materials(mass, matter);
    let part = |name: &str| MATERIALS.iter().zip(amounts).map(|(m, amount)| amount * m.mass_of(name) / m.total_mass()).sum::<f64>() / mass;
    ELEMENTS.map(|(name, _)| part(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_planet_at_the_place_of_the_earth_has_its_elements() {
        let s = Settings::new(&serde_json::Map::new()).unwrap();
        let elements = |distance: f64| all_elements(1.0, &solids_at(&s, distance, 1.0));
        let of = |distance: f64, name: &str| elements(distance)[ELEMENTS.iter().position(|e| e.0 == name).unwrap()];
        // The real ones, and how far off they may be: Wang et al. 2018 (arXiv:1708.08718), Table 1.
        for (name, real, margin) in
            [("O", 0.308, 0.03), ("Fe", 0.312, 0.04), ("Si", 0.16, 0.02), ("Mg", 0.151, 0.02), ("C", 0.0026, 0.002), ("S", 0.0061, 0.002)]
        {
            assert!((of(1.0, name) - real).abs() < margin, "{name}: {}", of(1.0, name));
        }
        assert!(of(2.0, "C") > 5.0 * of(1.0, "C") && of(8.0, "O") < 0.6);
        for distance in [0.3, 1.0, 2.0, 3.0, 8.0, 100.0, 500.0] {
            assert!((elements(distance).iter().sum::<f64>() - 1.0).abs() < 1e-12, "nothing gets lost");
        }
    }
}
