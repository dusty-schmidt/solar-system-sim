//! The numbers behind the simulation. Change one, run it again and see what happens.
//!
//! Units everywhere: distance in AU (1 = Earth to Sun), mass in Suns, time in years.
//! They are the default settings of js/core/params.js, which also gives sources and says which ones are assumptions.
use std::f64::consts::PI;

/// Strength of gravity. In these units it is 4 pi^2, because a body at 1 AU from 1 Sun goes round once a year.
pub const G: f64 = 4.0 * PI * PI;
/// Mass of the Earth, in Suns.
pub const EARTH: f64 = 1.0 / 332946.0;

/// Length of one step. The innermost orbit, at 0.5 AU, takes 0.35 years, so it gets 35 steps.
pub const STEP: f64 = 0.01;
/// Keeps the pull between two bodies finite when they are almost on top of each other.
pub const SOFTENING: f64 = 1e-4;

/// Bodies are drawn and collide as if they were this many times wider than real ones, to see growth in a short run.
pub const INFLATION: f64 = 50.0;
/// Bodies closer to the star than this fall into it.
pub const STAR_REACH: f64 = 0.1;
/// A grazing hit faster than this many times the escape speed is a bounce instead of a merger.
pub const BOUNCE_SPEED: f64 = 1.2;
/// Share of the speed towards each other that is left after a bounce.
pub const BOUNCE_LEFT: f64 = 0.5;

/// The gas goes round slower than the bodies, by this share.
pub const GAS_LAG: f64 = 0.002;
/// Time in which the gas slows down an average starting body at 1 AU.
pub const GAS_STOPPING_TIME: f64 = 2000.0;
/// Time in which the gas thins out to about a third.
pub const GAS_LIFETIME: f64 = 3000.0;
