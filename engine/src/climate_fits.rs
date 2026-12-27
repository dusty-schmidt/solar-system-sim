//! How much heat a planet with water and air lets out, and how much light it throws back, for its temperature and the carbon dioxide in its air.
//!
//! These are formulas that Williams & Kasting (1997, Icarus 129, 254) fitted to hundreds of runs of a detailed model, one that follows light of many colors through many
//! layers of moist air. The numbers are theirs (copied from the open-source program VPLanet, which uses them too). They hold for 190 to 370 kelvin and up to 10 bar.

/// What a black ball sends out, in watts per square metre, is this times temperature^4.
pub const RADIATES: f64 = 5.670374e-8;
/// Below this moist air hardly keeps any heat in.
pub const COLDEST: f64 = 190.0;
/// Moist air never lets out more than this, however hot the ground gets.
const MOST: f64 = 300.0;

/// Heat that gets out to space, in watts per square metre. `carbon` in bar.
pub fn heat_out(temperature: f64, carbon: f64) -> f64 {
    let t = temperature;
    if t < COLDEST {
        return RADIATES * t.powi(4);
    }
    let c = (carbon / 3.3e-4).ln();
    let heat = 9.468980 - 2.794778 * t + 2.212108e-2 * t * t - 3.361939e-5 * t * t * t
        + c * (-7.714727e-5 - 3.244753e-3 * t + 3.088497e-5 * t * t - 1.679112e-7 * t * t * t)
        + c * c * (-3.547406e-4 + 2.229142e-3 * t - 2.789815e-5 * t * t + 6.590999e-8 * t * t * t)
        + c.powi(3) * (-3.442973e-3 + 9.173169e-3 * t - 7.775195e-5 * t * t + 1.528125e-7 * t * t * t)
        + c.powi(4) * (-3.367567e-2 - 1.631909e-4 * t + 3.663871e-6 * t * t - 9.255646e-9 * t * t * t);
    heat.min(MOST)
}

/// The part of the light that is thrown back. `g` is what the ground alone would throw back. The star stands at 60 degrees, the average over a planet;
/// `m` is the cosine of that.
pub fn thrown_back(temperature: f64, carbon: f64, g: f64) -> f64 {
    let (t, p, m) = (temperature, carbon, 0.5);
    if t <= 280.0 {
        -0.68910 + 1.0460 * g + 7.8054e-3 * t - 2.8373e-3 * p - 0.28899 * m - 3.7412e-2 * g * p - 6.3499e-3 * m * p + 0.20122 * g * m
            - 1.8508e-3 * g * t
            + 1.3649e-4 * m * t
            + 9.8581e-5 * p * t
            + 7.3239e-2 * g * g
            - 1.6555e-5 * t * t
            + 6.5817e-4 * p * p
            + 8.1218e-2 * m * m
    } else {
        1.1082 + 1.5172 * g - 5.7993e-3 * t + 1.9705e-2 * p - 0.18670 * m - 3.1355e-2 * g * p - 1.0214e-2 * m * p + 0.20986 * g * m
            - 3.7098e-3 * g * t
            - 1.1335e-4 * m * t
            + 5.3714e-5 * p * t
            + 7.5887e-2 * g * g
            + 9.2690e-6 * t * t
            - 4.1327e-4 * p * p
            + 6.3298e-2 * m * m
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fits_give_what_they_should_for_the_earth() {
        // Satellites measure about 240 watts per square metre.
        assert!((heat_out(288.0, 3.3e-4) - 236.0).abs() < 1.0, "{}", heat_out(288.0, 3.3e-4));
        assert!((thrown_back(288.0, 3.3e-4, 0.3) - 0.286).abs() < 0.001 && (thrown_back(288.0, 3.3e-4, 0.2) - 0.227).abs() < 0.001);
    }
}
