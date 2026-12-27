//! What is sent to the viewers. Where the bodies are goes into every picture. Their masses, gas and origins seldom change, so of those
//! a viewer only gets what is different from the last time. With 10,000 bodies that saves a phone 160 KB per merger.
//! Everything is packed as a short JSON text followed by lists of 32-bit numbers; page/js/engine.js unpacks it.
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
    pub presets: String, // the owner's own, in JSON; only for those who may use them
}

#[derive(Clone, Copy, PartialEq)]
pub struct Body {
    pub id: u32,
    pub mass: f32,
    pub gas: f32,
    pub origin: f32, // how far from the star it formed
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
    pack(&header, places.chain(ids).chain(numbers).flatten())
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
        let body = |id, mass| Body { id, mass, gas: 0.0, origin: 1.0 };
        let old = [body(1, 1.0), body(2, 1.0), body(3, 1.0), body(4, 1.0)];
        let new = [body(1, 1.0), body(3, 2.0), body(4, 1.0), body(9, 0.5)]; // 2 merged into 3, and 9 broke off
        let packed = differences(&old, &new);
        let start = 4 + u32::from_le_bytes(packed[..4].try_into().unwrap()) as usize;
        let header: Value = serde_json::from_slice(&packed[4..start]).unwrap();
        assert!(header["gone"] == 1 && header["changed"] == 2);
        let numbers: Vec<[u8; 4]> = packed[start..].chunks(4).map(|n| n.try_into().unwrap()).collect();
        assert_eq!(numbers[..5], [1u32, 1, 3, 3, 9].map(u32::to_le_bytes), "2 was in place 1; now 3 is there, and 9 in place 3");
        assert_eq!(numbers[5..7], [2.0f32, 0.5].map(f32::to_le_bytes));
    }
}
