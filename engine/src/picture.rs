//! What is sent to the viewers. Where the bodies are goes into every picture. Their masses, gas, origins and looks seldom change, so of those
//! a viewer only gets what is different from the last time. With 10,000 bodies that saves a phone 160 KB per merger.
//! Everything is packed as a short JSON text followed by lists of 32-bit numbers, and for the looks of bytes; page/js/engine.js unpacks it.
use crate::surface::Surface;
use crate::vectors::Vector;
use serde_json::{Value, json};
use std::sync::{Arc, Condvar, Mutex};

/// The newest picture, and a bell that rings when there is a newer one.
#[derive(Default)]
pub struct Screen {
    pub picture: Mutex<Arc<Picture>>,
    pub bell: Condvar,
}

#[derive(Default)]
pub struct Picture {
    pub number: usize,
    pub frame: Vec<u8>, // where everything is
    pub bodies: Arc<Vec<Body>>,
    pub presets: String,      // the owner's own, in JSON; only for those who may use them
    pub gallery: Arc<String>, // the systems that were kept, for the same people
}

#[derive(Clone, Copy, PartialEq)]
pub struct Body {
    pub id: u32,
    pub mass: f32,
    pub gas: f32,
    pub origin: f32, // how far from the star it formed
    pub look: Look,
}

/// How hot it is and what its surface is like, each in one byte and in coarse steps: every step is something to send. The first two go up by
/// 100 and 10 degrees, the others from 0 (nothing) to 255 (everywhere).
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Look {
    pub glow: u8,
    pub temperature: u8, // of the ground once it has cooled, or of the clouds; like the next three only for planets and what is becoming one
    pub air: u8,
    pub sea: u8,
    pub ice: u8,
    pub axis: [u8; 2], // which way its axis leans on the screen, to the right and up. Both 0 if that is not known
}

const GLOW_STEP: f64 = 100.0;
const TEMPERATURE_STEP: f64 = 10.0;
/// Steps of the axis between upright and flat on the screen, and how far apart their bytes are. Upright is 128.
const AXIS_STEPS: f64 = 20.0;
const AXIS_BYTES: f64 = 6.0;
/// Steps between nothing and everywhere.
const STEPS: f64 = 15.0;

impl Look {
    /// There are thousands of small bodies, and nobody can see their exact colour, so they take larger steps.
    pub fn small(glow: f64) -> Look {
        Look { glow: 3 * (glow / (3.0 * GLOW_STEP)).round() as u8, ..Look::default() }
    }
    pub fn planet(glow: f64, surface: Surface, axis: Option<Vector>) -> Look {
        let share = |x: f64| ((x * STEPS).round() * 255.0 / STEPS) as u8;
        // Seen from above, only one of its two ends is in view, so it makes no difference which one that is.
        let lean = |[x, y, z]: Vector| [x, y].map(|v| (128.0 + AXIS_BYTES * (AXIS_STEPS * v * z.signum()).round()) as u8);
        Look {
            glow: (glow / GLOW_STEP).round() as u8,
            temperature: (surface.temperature / TEMPERATURE_STEP).round() as u8,
            air: share(surface.air),
            sea: share(surface.sea),
            ice: share(surface.ice),
            axis: axis.map_or([0; 2], lean),
        }
    }
}

/// What a viewer who knows the `old` bodies has to be told: the places in the old list of those that are gone, and the places in the
/// new list of those that changed or are new, with everything about them.
/// Bodies keep their order and new ones come last, so walking through both lists side by side is enough.
pub fn differences(old: &[Body], new: &[Body]) -> Vec<u8> {
    let (mut gone, mut changed) = (Vec::new(), Vec::new());
    let mut next = 0; // place in the new list
    for (place, body) in old.iter().enumerate() {
        match new.get(next) {
            Some(now) if now.id == body.id => {
                if now != body {
                    changed.push(next);
                }
                next += 1;
            }
            _ => gone.push(place),
        }
    }
    changed.extend(next..new.len());
    let header = json!({ "type": "bodies", "n": new.len(), "gone": gone.len(), "changed": changed.len() });
    let places = gone.iter().chain(&changed).map(|&place| (place as u32).to_le_bytes());
    let all = |number: fn(&Body) -> [u8; 4]| changed.iter().map(move |&place| number(&new[place]));
    let ids = all(|b| b.id.to_le_bytes());
    let numbers = all(|b| b.mass.to_le_bytes()).chain(all(|b| b.gas.to_le_bytes())).chain(all(|b| b.origin.to_le_bytes()));
    let byte = |part: fn(&Look) -> u8| changed.iter().map(move |&place| part(&new[place].look));
    let looks = byte(|l| l.glow).chain(byte(|l| l.temperature)).chain(byte(|l| l.air)).chain(byte(|l| l.sea)).chain(byte(|l| l.ice));
    let looks = looks.chain(byte(|l| l.axis[0])).chain(byte(|l| l.axis[1]));
    pack(&header, places.chain(ids).chain(numbers).flatten().chain(looks))
}

/// The length of the text, the text, and the numbers. Spaces after the text let the numbers start at a multiple of 4.
pub fn pack(header: &Value, numbers: impl Iterator<Item = u8>) -> Vec<u8> {
    let mut text = header.to_string().into_bytes();
    text.resize(text.len().next_multiple_of(4), b' ');
    let mut packed = (text.len() as u32).to_le_bytes().to_vec();
    packed.extend(text);
    packed.extend(numbers);
    packed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_changed_is_sent() {
        let body = |id, mass| Body { id, mass, gas: 0.0, origin: 1.0, look: Look { ice: id as u8, ..Look::default() } };
        let old = [body(1, 1.0), body(2, 1.0), body(3, 1.0), body(4, 1.0)];
        let new = [body(1, 1.0), body(3, 2.0), body(4, 1.0), body(9, 0.5)]; // 2 merged into 3, and 9 broke off
        let packed = differences(&old, &new);
        let start = 4 + u32::from_le_bytes(packed[..4].try_into().unwrap()) as usize;
        let header: Value = serde_json::from_slice(&packed[4..start]).unwrap();
        assert!(header["gone"] == 1 && header["changed"] == 2);
        let (numbers, looks) = packed[start..].split_at(4 * (1 + 2 + 2 * 4));
        assert_eq!(looks, [0, 0, 0, 0, 0, 0, 0, 0, 3, 9, 0, 0, 0, 0], "glow, temperature, air, sea, ice and axis of both");
        let numbers: Vec<[u8; 4]> = numbers.chunks(4).map(|n| n.try_into().unwrap()).collect();
        assert_eq!(numbers[..5], [1u32, 1, 3, 3, 9].map(u32::to_le_bytes), "2 was in place 1; now 3 is there, and 9 in place 3");
        assert_eq!(numbers[5..7], [2.0f32, 0.5].map(f32::to_le_bytes));
    }
}
