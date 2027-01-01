//! What bodies are made of. This is a record only: it never changes the motion.
//!
//! All of it comes out of one cloud of gas and dust, the same that made the star (mix.rs). Every atom of the cloud goes into one of the materials below.
use crate::disk::iciness;
use crate::mix::Mix;
use crate::settings::Settings;
use serde::{Deserialize, Serialize};
use std::ops::AddAssign;

/// The ice and gas in a body, and those materials that cannot be worked out from the rest. Masses in Suns.
#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Matter {
    pub ice: f64, // water, frozen or not, and all other ices together
    pub gas: f64, // all of it, with the next two
    pub gas_carbon: f64,
    pub gas_oxygen: f64,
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
            gas_carbon: share * self.gas_carbon,
            gas_oxygen: share * self.gas_oxygen,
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
        self.gas_carbon += more.gas_carbon;
        self.gas_oxygen += more.gas_oxygen;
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
    atoms: Vec<(&'static str, f64)>,
    /// It is solid only where the disk is colder than this (kelvin).
    solid_below: f64,
}

/// Of the carbon in the cloud, these parts are in solid grains, carbon dioxide and carbon monoxide (Oberg et al. 2011, ApJL 743, L16, Table 1: 0.6, 0.3 and
/// 1.5 of 2.4). ASSUMPTION: the same in every cloud.
const IN_GRAINS: f64 = 0.25;
const IN_CO2: f64 = 0.125;
const IN_CO: f64 = 0.625;

/// All materials, with as much of each as a cloud of this mix has. Rock and the two gases with carbon take the oxygen they need. The rest of it is in water.
/// So a star with much carbon has little water. The temperatures at which ices turn into gas are from Oberg et al. 2011 too.
#[rustfmt::skip]
pub fn materials(mix: &Mix) -> [Material; 11] {
    const ALWAYS: f64 = f64::INFINITY;
    let of = |element: &str| mix.atoms(element);
    let (c, s, al) = (of("C"), of("S").min(of("Fe")), of("Al"));
    let in_silicate = of("Mg") + 2.0 * of("Si"); // MgO and SiO2, however they are combined
    let in_oxides = of("Ca") + 1.5 * al; // CaO and Al2O3
    let in_water = (of("O") - in_silicate - in_oxides - (IN_CO + 2.0 * IN_CO2) * c).max(0.0);
    let material = |key, kind, label, atoms: &[(&'static str, f64)], solid_below| Material { key, kind, label, atoms: atoms.to_vec(), solid_below };
    [
        material("metal", Kind::Metal, "Iron-nickel metal", &[("Fe", of("Fe") - s), ("Ni", of("Ni"))], ALWAYS),
        material("sulfide", Kind::Metal, "Iron sulfide", &[("Fe", s), ("S", s)], ALWAYS),
        material("silicate", Kind::Rock, "Silicate rock", &[("Mg", of("Mg")), ("Si", of("Si")), ("O", in_silicate)], ALWAYS),
        material("oxides", Kind::Rock, "Calcium-aluminium oxides", &[("Ca", of("Ca")), ("Al", al), ("O", in_oxides)], ALWAYS),
        material("organics", Kind::Carbon, "Carbon compounds", &[("C", IN_GRAINS * c)], ALWAYS),
        material("water", Kind::Ice, "Water", &[("H", 2.0 * in_water), ("O", in_water)], ALWAYS), // the snow line decides (disk.rs)
        material("co2", Kind::Ice, "Carbon dioxide ice", &[("C", IN_CO2 * c), ("O", 2.0 * IN_CO2 * c)], 47.0),
        material("co", Kind::Ice, "Carbon monoxide ice", &[("C", IN_CO * c), ("O", IN_CO * c)], 20.0),
        material("gas", Kind::Gas, "Hydrogen and helium", &[("H", of("H")), ("He", of("He"))], 0.0),
        material("gasCarbon", Kind::Gas, "Carbon in the gas", &[("C", 1.0)], 0.0),
        material("gasOxygen", Kind::Gas, "Oxygen in the gas", &[("O", 1.0)], 0.0),
    ]
}

/// Mass of one atom, in units of about one hydrogen atom.
#[rustfmt::skip]
pub const ELEMENTS: [(&str, f64); 11] = [("H", 1.008), ("He", 4.0026), ("C", 12.011), ("O", 15.999), ("Mg", 24.305), ("Al", 26.982),
    ("Si", 28.085), ("S", 32.06), ("Ca", 40.078), ("Fe", 55.845), ("Ni", 58.693)];

impl Material {
    pub fn atoms_of(&self, element: &str) -> f64 {
        self.atoms.iter().filter(|a| a.0 == element).map(|a| a.1).sum()
    }
    /// Mass of a given element in this material, and of all of them together.
    pub fn mass_of(&self, element: &str) -> f64 {
        let weight = ELEMENTS.iter().find(|e| e.0 == element).unwrap().1;
        weight * self.atoms_of(element)
    }
    pub fn total_mass(&self) -> f64 {
        self.atoms.iter().map(|a| self.mass_of(a.0)).sum()
    }
}

/// Temperature of the young disk in kelvin (Hayashi 1981): 170 K at the snow line, and warmer closer in.
pub fn disk_temperature(distance: f64, ice_line: f64) -> f64 {
    170.0 * (ice_line / distance).sqrt()
}

/// Rock is not quite dry. This part of it is water: the least that was measured in the meteorites that are most like the Earth (Piani et al. 2020).
const IN_ROCK: f64 = 8e-4;

/// Close to the star the young disk was once so hot that most carbon and sulfur turned into gas and never came back. This part of them was left:
/// as much as the Earth has. The farther out a body formed, the more ice it has, and just as much more carbon and sulfur.
const CARBON_LEFT: f64 = 0.03;
const SULFUR_LEFT: f64 = 0.08;

/// How much of what is lost closest in is still there at this distance. ASSUMPTION: it rises together with the ice.
fn left(s: &Settings, distance: f64, least: f64) -> f64 {
    least + (1.0 - least) * iciness(s, distance)
}

/// What solids from this distance are made of: the materials that are solid at the temperature there.
pub fn solids_at(s: &Settings, distance: f64, mass: f64) -> Matter {
    let frozen = mass * s.ice_fraction * iciness(s, distance);
    let ice = frozen + (mass - frozen) * IN_ROCK;
    let all = materials(&s.mix());
    let [metal, sulfide, silicate, oxides, organics, water, co2, co, ..] = &all;

    // The ices: those that are solid here share the ice between them.
    let temperature = disk_temperature(distance, s.ice_line);
    let solid = |m: &Material| if temperature < m.solid_below { m.total_mass() } else { 0.0 };
    let ices = solid(water) + solid(co2) + solid(co);
    let of_ice = |m: &Material| if ices > 0.0 { ice * solid(m) / ices } else { 0.0 };

    // The rest. When iron sulfide breaks up only the sulfur is lost, and its iron joins the metal.
    let sulfur_left = left(s, distance, SULFUR_LEFT);
    let metal = metal.total_mass() + sulfide.mass_of("Fe") * (1.0 - sulfur_left);
    let sulfide = sulfide.total_mass() * sulfur_left;
    let organics = organics.total_mass() * left(s, distance, CARBON_LEFT);
    let oxides = oxides.total_mass();
    let part = (mass - ice) / (sulfide + organics + metal + oxides + silicate.total_mass());

    Matter {
        ice,
        metal: part * metal,
        sulfide: part * sulfide,
        oxides: part * oxides,
        organics: part * organics,
        co2: of_ice(co2),
        co: of_ice(co),
        ..Matter::default()
    }
}

/// The same for the gas. Hydrogen and helium are gas everywhere. The carbon and oxygen in it are those of the materials that are not solid at this distance:
/// steam inside the snow line, carbon dioxide and carbon monoxide much farther out. So a giant shows by its gas where it grew (Oberg et al. 2011).
pub fn gas_at(s: &Settings, distance: f64, mass: f64) -> Matter {
    let all = materials(&s.mix());
    let [.., organics, water, co2, co, light, _, _] = &all;
    let temperature = disk_temperature(distance, s.ice_line);
    let vapour = |m: &Material| if temperature < m.solid_below { 0.0 } else { 1.0 };
    let in_gas =
        [(organics, 1.0 - left(s, distance, CARBON_LEFT)), (water, 1.0 - iciness(s, distance)), (co2, vapour(co2)), (co, vapour(co))];
    let of = |element: &str| in_gas.iter().map(|(m, part)| part * m.mass_of(element)).sum::<f64>();
    let (carbon, oxygen) = (of("C"), of("O"));
    let part = mass / (light.total_mass() + carbon + oxygen); // the hydrogen of the steam is too little to matter
    Matter { gas: mass, gas_carbon: part * carbon, gas_oxygen: part * oxygen, ..Matter::default() }
}

/// Mass of each of the materials in a body. Silicate, water and hydrogen with helium are what is left of the rock, the ice and the gas.
pub fn all_materials(mass: f64, m: &Matter) -> [f64; 11] {
    let silicate = (mass - m.gas - m.ice - m.metal - m.sulfide - m.oxides - m.organics).max(0.0);
    let water = (m.ice - m.co2 - m.co).max(0.0);
    let light = (m.gas - m.gas_carbon - m.gas_oxygen).max(0.0);
    [m.metal, m.sulfide, silicate, m.oxides, m.organics, water, m.co2, m.co, light, m.gas_carbon, m.gas_oxygen]
}

/// How much of a body is each of the ELEMENTS, as a part of its mass.
pub fn all_elements(mix: &Mix, mass: f64, matter: &Matter) -> [f64; 11] {
    let (all, amounts) = (materials(mix), all_materials(mass, matter));
    let there = all.iter().zip(amounts).filter(|(_, amount)| *amount > 0.0);
    let part = |name: &str| there.clone().map(|(m, amount)| amount * m.mass_of(name) / m.total_mass()).sum::<f64>() / mass;
    ELEMENTS.map(|(name, _)| part(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_planet_at_the_place_of_the_earth_has_its_elements() {
        let s = Settings::new(&serde_json::Map::new()).unwrap();
        let elements = |distance: f64| all_elements(&s.mix(), 1.0, &solids_at(&s, distance, 1.0));
        let of = |distance: f64, name: &str| elements(distance)[ELEMENTS.iter().position(|e| e.0 == name).unwrap()];
        // The real ones, and how far off they may be: Wang et al. 2018 (arXiv:1708.08718), Table 1.
        for (name, real, margin) in
            [("O", 0.308, 0.03), ("Fe", 0.312, 0.04), ("Si", 0.16, 0.02), ("Mg", 0.151, 0.02), ("C", 0.0026, 0.002), ("S", 0.0061, 0.002)]
        {
            assert!((of(1.0, name) - real).abs() < margin, "{name}: {}", of(1.0, name));
        }
        assert!(of(2.7, "C") > 5.0 * of(1.0, "C"));
        // Far out 33% is ice, which is 0.89 oxygen, and the rest rock with 0.27: it has more carbon and sulfur than near the star.
        assert!((of(8.0, "O") - 0.47).abs() < 0.03, "{}", of(8.0, "O"));
        for distance in [0.3, 1.0, 2.0, 3.0, 8.0, 100.0, 500.0] {
            assert!((elements(distance).iter().sum::<f64>() - 1.0).abs() < 1e-12, "nothing gets lost");
        }
    }

    #[test]
    fn gas_has_the_carbon_and_oxygen_that_are_not_frozen() {
        let s = Settings::new(&serde_json::Map::new()).unwrap();
        let ratio = |distance: f64| {
            let gas = gas_at(&s, distance, 1.0);
            (gas.gas_carbon / 12.011) / (gas.gas_oxygen / 15.999)
        };
        // Close in only what is in the rock is missing. Beyond the snow line more of the oxygen is, and where carbon dioxide freezes, only carbon monoxide is left.
        assert!((ratio(1.0) - 0.64).abs() < 0.02, "{}", ratio(1.0));
        assert!((ratio(8.0) - 0.86).abs() < 0.02, "{}", ratio(8.0));
        assert!((ratio(60.0) - 1.0).abs() < 1e-9 && gas_at(&s, 300.0, 1.0).gas_oxygen == 0.0);
    }
}
