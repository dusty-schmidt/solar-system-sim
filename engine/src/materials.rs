//! What bodies are made of. This is a record only: it never changes the motion.
//!
//! Sources: Lodders 2003 (ApJ 591, 1220) for rock, metal and gas, and the temperatures at which they melt away;
//! Oberg et al. 2011 (ApJL 743, L16), Table 1, for carbon and ices. Combining the two is OUR ASSUMPTION.
use crate::disk::iciness;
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
    /// What a piece with this share of the mass is made of: the same mix.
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
    Material { key: "sulfide", kind: Kind::Metal, label: "Iron sulfide", atoms: &[("Fe", 0.4449), ("S", 0.4449)], solid_below: 704.0 },
    Material { key: "silicate", kind: Kind::Rock, label: "Silicate rock", atoms: &[("Mg", 1.02), ("Si", 1.0), ("O", 3.02)], solid_below: ALWAYS },
    Material { key: "oxides", kind: Kind::Rock, label: "Calcium-aluminium oxides", atoms: &[("Ca", 0.0629), ("Al", 0.0841), ("O", 0.1891)], solid_below: ALWAYS },
    Material { key: "organics", kind: Kind::Carbon, label: "Carbon compounds", atoms: &[("C", 1.459)], solid_below: 500.0 },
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

/// What solids from this distance are made of: the materials that are solid at the temperature there.
pub fn solids_at(s: &Settings, distance: f64, mass: f64) -> Matter {
    let frozen = mass * s.ice_fraction * iciness(s, distance);
    let ice = frozen + (mass - frozen) * IN_ROCK.0 * (distance / (IN_ROCK.1 * s.ice_line)).min(1.0).powi(4);
    let temperature = disk_temperature(distance, s.ice_line);
    let part = |key: &str| {
        let wanted = MATERIALS.iter().find(|m| m.key == key).unwrap();
        if temperature >= wanted.solid_below {
            return 0.0;
        }
        let is_ice = wanted.kind == Kind::Ice;
        let same = MATERIALS.iter().filter(|m| m.kind != Kind::Gas && (m.kind == Kind::Ice) == is_ice && temperature < m.solid_below);
        let share = wanted.total_mass() / same.map(Material::total_mass).sum::<f64>();
        if is_ice { ice * share } else { (mass - ice) * share }
    };
    Matter {
        ice,
        gas: 0.0,
        metal: part("metal"),
        sulfide: part("sulfide"),
        oxides: part("oxides"),
        organics: part("organics"),
        co2: part("co2"),
        co: part("co"),
    }
}

/// Mass of each of the MATERIALS in a body. Silicate and water are what is left of the rock and the ice.
pub fn all_materials(mass: f64, m: &Matter) -> [f64; 9] {
    let silicate = (mass - m.gas - m.ice - m.metal - m.sulfide - m.oxides - m.organics).max(0.0);
    let water = (m.ice - m.co2 - m.co).max(0.0);
    [m.metal, m.sulfide, silicate, m.oxides, m.organics, water, m.co2, m.co, m.gas]
}
