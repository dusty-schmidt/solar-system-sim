//! Finds bodies that are near each other without looking at every pair.
//!
//! Each body gets a box around the area it covers in a step. The boxes are sorted from left to right. Going through them in
//! that order, a body can only meet the ones that start before its own box ends, and that is a short piece of the list.
use crate::vectors::*;
use rayon::prelude::*;

/// The area a body covers, seen from above.
#[derive(Clone, Copy)]
pub struct Box2 {
    pub left: f64,
    pub right: f64,
    pub bottom: f64,
    pub top: f64,
}

impl Box2 {
    /// Covers a straight path from `a` to `b`, with room to spare on every side.
    pub fn around(a: [f64; 2], b: [f64; 2], room: f64) -> Box2 {
        Box2 { left: a[0].min(b[0]) - room, right: a[0].max(b[0]) + room, bottom: a[1].min(b[1]) - room, top: a[1].max(b[1]) + room }
    }
}

/// Calls `check(i, j)` for all bodies i < j with overlapping boxes. If it answers `Some(x)`, then (i, j, x) goes on the list
/// that is returned. That list is sorted, so the result does not depend on which thread was first.
/// `order` is kept by the caller from one step to the next: bodies move little, so it is almost right already.
pub fn find_pairs<T: Send>(
    boxes: &[Box2],
    order: &mut Vec<u32>,
    check: impl Fn(usize, usize) -> Option<T> + Sync,
) -> Vec<(usize, usize, T)> {
    sort_by_left(boxes, order);
    let sorted: Vec<(Box2, usize)> = order.iter().map(|&i| (boxes[i as usize], i as usize)).collect();
    let mut found: Vec<(usize, usize, T)> = (0..sorted.len())
        .into_par_iter()
        .with_min_len(64)
        .flat_map_iter(|k| {
            let (me, i) = sorted[k];
            let mut mine = Vec::new();
            for &(other, j) in &sorted[k + 1..] {
                if other.left > me.right {
                    break;
                }
                if other.bottom > me.top || other.top < me.bottom {
                    continue;
                }
                let (first, second) = (i.min(j), i.max(j));
                if let Some(answer) = check(first, second) {
                    mine.push((first, second, answer));
                }
            }
            mine
        })
        .collect();
    found.sort_unstable_by_key(|&(i, j, _)| (i, j));
    found
}

/// The same for two different kinds of things: particles that are inside the range of a body, from left to right.
/// Returns (particle, body, answer), sorted by particle and then by body.
pub fn find_visitors<T: Send>(
    particles: &[Vector],
    ranges: &[(f64, f64)],
    order: &mut Vec<u32>,
    check: impl Fn(usize, usize) -> Option<T> + Sync,
) -> Vec<(usize, usize, T)> {
    let points: Vec<Box2> = particles.iter().map(|p| Box2::around([p[0], p[1]], [p[0], p[1]], 0.0)).collect();
    sort_by_left(&points, order);
    let mut found: Vec<(usize, usize, T)> = ranges
        .par_iter()
        .enumerate()
        .flat_map_iter(|(j, &(left, right))| {
            let first = order.partition_point(|&i| particles[i as usize][0] < left);
            let inside = order[first..].iter().map(|&i| i as usize).take_while(move |&i| particles[i][0] <= right);
            inside.filter_map(|i| check(i, j).map(|answer| (i, j, answer))).collect::<Vec<_>>()
        })
        .collect();
    found.sort_unstable_by_key(|&(i, j, _)| (i, j));
    found
}

/// Where two things are closest, seen from one of them, when the other starts at `apart` and goes straight on at `speed`.
/// Not before the start, and not after `years`.
pub fn closest_approach(apart: Vector, speed: Vector, years: f64) -> Vector {
    let squared = dot(speed, speed);
    let when = if squared > 0.0 { (-dot(apart, speed) / squared).clamp(0.0, years) } else { 0.0 };
    along(apart, when, speed)
}

/// Takes each body in turn and moves it to the left until it is in the right place. That is quick when few have to move;
/// if it turns out to be a lot of work, the general sorting method takes over.
fn sort_by_left(boxes: &[Box2], order: &mut Vec<u32>) {
    let key = |i: u32| (boxes[i as usize].left, i);
    let compare = |a: &u32, b: &u32| key(*a).partial_cmp(&key(*b)).expect("a position is not a number");
    if order.len() != boxes.len() {
        *order = (0..boxes.len() as u32).collect();
        return order.par_sort_unstable_by(compare);
    }
    let mut moves_left = 8 * order.len();
    for k in 1..order.len() {
        let body = order[k];
        let mut place = k;
        while place > 0 && key(body) < key(order[place - 1]) {
            order[place] = order[place - 1];
            place -= 1;
        }
        order[place] = body;
        if k - place > moves_left {
            return order.par_sort_unstable_by(compare);
        }
        moves_left -= k - place;
    }
}
