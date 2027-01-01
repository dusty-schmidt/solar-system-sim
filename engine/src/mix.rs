//! The mix of elements that a system is made of. The star, the gas and the solids all come out of the same cloud, and no two clouds are quite alike: later ones
//! have more of what older stars made. Five elements are followed one by one. They decide how much rock, metal, carbon and ice there is (materials.rs).
use crate::materials::{Kind, materials};
use crate::settings::Settings;

/// How many atoms of each there are for one of hydrogen, compared with the Sun: 1 = as many.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Mix {
    pub iron: f64,
    pub silicon: f64,
    pub magnesium: f64,
    pub carbon: f64,
    pub oxygen: f64,
}

/// Atoms in the cloud that made the Sun, for each atom of silicon (Lodders 2003, ApJ 591, 1220).
const SUN: [(&str, f64); 11] = [
    ("H", 24_310.0),
    ("He", 2_343.0),
    ("C", 7.079),
    ("O", 14.13),
    ("Mg", 1.02),
    ("Al", 0.0841),
    ("Si", 1.0),
    ("S", 0.4449),
    ("Ca", 0.0629),
    ("Fe", 0.838),
    ("Ni", 0.0478),
];

impl Mix {
    /// Atoms of an element in this cloud, for each atom of silicon in that of the Sun.
    /// ASSUMPTION: nickel goes with iron, and sulfur, calcium and aluminium go with silicon. Stars show about that, but not exactly.
    pub fn atoms(&self, element: &str) -> f64 {
        let times = match element {
            "Fe" | "Ni" => self.iron,
            "Si" | "S" | "Ca" | "Al" => self.silicon,
            "Mg" => self.magnesium,
            "C" => self.carbon,
            "O" => self.oxygen,
            _ => 1.0, // hydrogen and helium
        };
        times * SUN.iter().find(|e| e.0 == element).unwrap().1
    }

    /// Rock with metal, and water: mass compared with that of hydrogen and helium.
    fn solids(&self) -> (f64, f64) {
        let all = materials(self);
        let mass = |test: &dyn Fn(&str, Kind) -> bool| all.iter().filter(|m| test(m.key, m.kind)).map(|m| m.total_mass()).sum::<f64>();
        let gas = mass(&|key, _| key == "gas");
        (mass(&|_, kind| matches!(kind, Kind::Rock | Kind::Metal)) / gas, mass(&|key, _| key == "water") / gas)
    }

    /// Solids over gas where water is frozen. The other ices need more cold than there is where planets grow.
    pub fn solids_over_gas(&self) -> f64 {
        let (rock, water) = self.solids();
        rock + water
    }

    /// The part of the solids that is ice there.
    pub fn ice_fraction(&self) -> f64 {
        let (rock, water) = self.solids();
        water / (rock + water)
    }
}

impl Settings {
    pub fn mix(&self) -> Mix {
        Mix { iron: self.iron, silicon: self.silicon, magnesium: self.magnesium, carbon: self.carbon, oxygen: self.oxygen }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIKE_THE_SUN: Mix = Mix { iron: 1.0, silicon: 1.0, magnesium: 1.0, carbon: 1.0, oxygen: 1.0 };

    #[test]
    fn every_atom_ends_up_in_one_material() {
        for mix in [LIKE_THE_SUN, Mix { iron: 1.7, silicon: 1.4, magnesium: 1.5, carbon: 1.3, oxygen: 1.3 }] {
            for element in ["C", "O", "Mg", "Al", "Si", "S", "Ca", "Fe", "Ni"] {
                let of_solids = materials(&mix).iter().take(8).map(|m| m.atoms_of(element)).sum::<f64>();
                assert!((of_solids / mix.atoms(element) - 1.0).abs() < 1e-12, "{element}");
            }
        }
    }

    #[test]
    fn the_mix_decides_how_much_ice_there_is() {
        let ice = |mix: Mix| mix.ice_fraction();
        assert!((LIKE_THE_SUN.solids_over_gas() - 0.0076).abs() < 0.0001, "{}", LIKE_THE_SUN.solids_over_gas());
        assert!((ice(LIKE_THE_SUN) - 0.33).abs() < 0.005, "a third, like Pluto: {}", ice(LIKE_THE_SUN));
        assert!(ice(Mix { carbon: 1.2, ..LIKE_THE_SUN }) < 0.29, "carbon takes oxygen away from water");
        assert!(ice(Mix { oxygen: 1.2, ..LIKE_THE_SUN }) > 0.4);
        assert_eq!(ice(Mix { oxygen: 0.5, ..LIKE_THE_SUN }), 0.0, "none left");
    }
}
