//! What is inside a body: metal in the middle, rock around it, then water and ice, and gas on top. A record only: it never changes the motion.
//!
//! Heavy things sink when a body melts, and all bodies start out molten here. So no body has to remember its layers: they follow from what it is made of.
//! What the layers change is what a hard hit takes away: the outside first. Sources and assumptions: PHYSICS.md, Inside.
use crate::materials::{Kind, Matter};

/// From the middle outwards, with the density of each in kg per cubic metre deep inside a planet. The first two are those of the Earth.
pub const LAYERS: [(Kind, f64); 4] = [(Kind::Metal, 11_000.0), (Kind::Rock, 4_450.0), (Kind::Ice, 1_500.0), (Kind::Gas, 1_300.0)];

impl Matter {
    /// Mass of the metal, the rock with its carbon, the water and ice, and the gas.
    pub fn layers(&self, mass: f64) -> [f64; 4] {
        let metal = self.metal + self.sulfide;
        [metal, mass - metal - self.ice - self.gas, self.ice, self.gas]
    }

    /// What goes when a body of this `mass` loses `lost` of it: first the outer layers, and metal only when nothing else is left.
    pub fn outside(&self, mass: f64, lost: f64) -> Matter {
        let [metal, rock, ice, gas] = self.layers(mass);
        let mut wanted = lost;
        let mut share_of = |layer: f64| {
            let taken = wanted.min(layer);
            wanted -= taken;
            if layer > 0.0 { taken / layer } else { 0.0 }
        };
        let (gas, ice, rock, metal) = (share_of(gas), share_of(ice), share_of(rock), share_of(metal));
        Matter {
            gas: gas * self.gas,
            gas_carbon: gas * self.gas_carbon,
            gas_oxygen: gas * self.gas_oxygen,
            ice: ice * self.ice,
            co2: ice * self.co2,
            co: ice * self.co,
            oxides: rock * self.oxides,
            organics: rock * self.organics,
            metal: metal * self.metal,
            sulfide: metal * self.sulfide,
        }
    }

    /// Where each layer ends, as a part of the way from the middle to the top.
    pub fn layer_ends(&self, mass: f64) -> Vec<(Kind, f64)> {
        let volumes: Vec<f64> = self.layers(mass).iter().zip(LAYERS).map(|(mass, (_, density))| mass.max(0.0) / density).collect();
        let whole: f64 = volumes.iter().sum();
        let mut inside = 0.0;
        let ends = LAYERS.iter().zip(volumes).filter(|(_, volume)| *volume > 0.0).map(|((kind, _), volume)| {
            inside += volume;
            (*kind, (inside / whole).cbrt())
        });
        ends.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cores_have_the_right_size() {
        // The core of the Earth is 32.5% of its mass and reaches 55% of the way up, that of Mercury about 70% and 83%.
        for (name, metal, up) in [("the Earth", 0.325, 0.55), ("Mercury", 0.7, 0.83)] {
            let (kind, end) = Matter { metal, ..Matter::default() }.layer_ends(1.0)[0];
            assert!(kind == Kind::Metal && (end - up).abs() < 0.06, "{name}: {end}");
        }
    }

    #[test]
    fn a_hit_takes_the_outside_first() {
        let whole = Matter { ice: 0.2, co2: 0.1, metal: 0.2, sulfide: 0.1, organics: 0.05, ..Matter::default() };
        let some = whole.outside(1.0, 0.1);
        assert!((some.ice - 0.1).abs() < 1e-12 && (some.co2 - 0.05).abs() < 1e-12 && some.metal + some.organics == 0.0);
        let more = whole.outside(1.0, 0.8); // all ice, all rock and a third of the metal
        assert!((more.ice - 0.2).abs() < 1e-12 && (more.organics - 0.05).abs() < 1e-12 && (more.metal + more.sulfide - 0.1).abs() < 1e-12);
    }
}
