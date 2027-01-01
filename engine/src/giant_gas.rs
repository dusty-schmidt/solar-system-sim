//! Which gases a giant has. All of them come from the disk (`gas_at` in materials.rs), where the carbon came as other molecules. In a giant they are mixed with
//! much hydrogen, and how warm it is decides what they turn into. A record only: it never changes the motion.
use crate::materials::{ELEMENTS, Matter};

/// Below this many kelvin carbon is in methane, above it in carbon monoxide. At a pressure of one bar there is as much of both (Lodders & Fegley 2002, Icarus 155,
/// 393: log pressure = 5.05 - 5807.5 / temperature).
const METHANE_BELOW: f64 = 1150.0;
/// Atoms of helium for each one of hydrogen in the cloud that made the Sun (Lodders 2003).
const HELIUM: f64 = 0.0964;

/// The part of all molecules that is each gas, the most common first.
pub fn molecules(matter: &Matter, temperature: f64) -> Vec<(&'static str, f64)> {
    let atoms = |name: &str, mass: f64| mass / ELEMENTS.iter().find(|e| e.0 == name).unwrap().1;
    let (carbon, oxygen) = (atoms("C", matter.gas_carbon), atoms("O", matter.gas_oxygen));
    let light = matter.gas - matter.gas_carbon - matter.gas_oxygen;
    let hydrogen = light / (1.008 + 4.0026 * HELIUM);

    let monoxide = if temperature < METHANE_BELOW { 0.0 } else { carbon.min(oxygen) };
    let (methane, steam) = (carbon - monoxide, oxygen - monoxide);
    let molecules = [
        ("Hydrogen", 0.5 * hydrogen - 2.0 * methane - steam), // two atoms each; methane takes four, water two
        ("Helium", HELIUM * hydrogen),
        ("Water", steam),
        ("Methane", methane),
        ("Carbon monoxide", monoxide),
    ];
    let all: f64 = molecules.iter().map(|m| m.1).sum();
    let mut shares: Vec<_> = molecules.into_iter().filter(|m| m.1 > 0.0).map(|(name, amount)| (name, amount / all)).collect();
    shares.sort_by(|a, b| b.1.total_cmp(&a.1));
    shares
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::materials::gas_at;
    use crate::settings::Settings;

    #[test]
    fn a_cold_giant_has_methane_and_a_hot_one_carbon_monoxide() {
        let gas = gas_at(&Settings::new(&serde_json::Map::new()).unwrap(), 5.0, 1.0);
        let share = |temperature: f64, name: &str| molecules(&gas, temperature).iter().find(|m| m.0 == name).map_or(0.0, |m| m.1);
        // Jupiter has 86% hydrogen, 14% helium and 0.2% methane. Its methane is several times more, because it swallowed solids as well.
        assert!((share(120.0, "Hydrogen") - 0.84).abs() < 0.02 && (share(120.0, "Helium") - 0.16).abs() < 0.02);
        assert!((0.0003..0.0006).contains(&share(120.0, "Methane")) && share(120.0, "Carbon monoxide") == 0.0);
        assert!(share(1500.0, "Carbon monoxide") > 0.0003 && share(1500.0, "Methane") == 0.0);
    }
}
