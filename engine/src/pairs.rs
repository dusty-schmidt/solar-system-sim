//! Finds bodies that are near each other without looking at every pair.
//!
//! Each body gets a box around the area it covers in a step. A grid is laid over the disk, and every body goes on the list of each
//! cell that its box touches. Bodies whose boxes overlap then share a cell, so only bodies on the same list are compared.
use crate::vectors::*;
use rayon::prelude::*;

/// The most cells that a box may touch on average.
const CELLS_PER_BODY: usize = 8;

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

    /// `&` works out all four answers, where `&&` would stop at the first "no". That is quicker here: a processor guesses whether to
    /// stop, and loses more time with a wrong guess than with a comparison.
    pub fn overlaps(&self, other: &Box2) -> bool {
        (self.left <= other.right) & (other.left <= self.right) & (self.bottom <= other.top) & (other.bottom <= self.top)
    }
}

/// Which cells a box touches: the first and last column, and the first and last row.
#[derive(Clone, Copy)]
struct Cells {
    columns: [u32; 2],
    rows: [u32; 2],
}

impl Cells {
    fn count(&self) -> usize {
        ((self.columns[1] - self.columns[0] + 1) * (self.rows[1] - self.rows[0] + 1)) as usize
    }
}

/// Calls `check(i, j)` for all bodies i < j with overlapping boxes. If it answers `Some(x)`, then (i, j, x) goes on the list
/// that is returned. That list is sorted, so the result does not depend on which thread was first.
pub fn find_pairs<T: Send>(boxes: &[Box2], check: impl Fn(usize, usize) -> Option<T> + Sync) -> Vec<(usize, usize, T)> {
    let (side, touched) = lay_grid(boxes);
    let numbers = |cells: &Cells| {
        let columns = cells.columns[0]..=cells.columns[1];
        (cells.rows[0]..=cells.rows[1]).flat_map(move |row| columns.clone().map(move |column| row as usize * side + column as usize))
    };

    // The lists of all cells stand behind each other in `members`. The list of a cell goes from its number in `starts` to the next one.
    let mut starts = vec![0; side * side + 1];
    touched.iter().flat_map(numbers).for_each(|cell| starts[cell + 1] += 1);
    for cell in 0..side * side {
        starts[cell + 1] += starts[cell];
    }
    let mut free = starts.clone(); // the next free place in each list
    let mut members = vec![0; starts[side * side]];
    for (i, cells) in touched.iter().enumerate() {
        for cell in numbers(cells) {
            members[free[cell]] = i;
            free[cell] += 1;
        }
    }

    let search_row = |row: usize| {
        let mut found = Vec::new();
        for column in 0..side {
            let cell = row * side + column;
            let list = &members[starts[cell]..starts[cell + 1]];
            for (k, &i) in list.iter().enumerate() {
                for &j in &list[k + 1..] {
                    // Two bodies can share several cells. They count only in the first of those.
                    let first = |cells: fn(&Cells) -> u32| cells(&touched[i]).max(cells(&touched[j])) as usize;
                    if boxes[i].overlaps(&boxes[j]) && first(|c| c.columns[0]) == column && first(|c| c.rows[0]) == row {
                        found.extend(check(i, j).map(|answer| (i, j, answer)));
                    }
                }
            }
        }
        found
    };
    let mut found: Vec<(usize, usize, T)> = (0..side).into_par_iter().flat_map_iter(search_row).collect();
    found.sort_unstable_by_key(|&(i, j, _)| (i, j));
    found
}

/// Chooses how many columns and rows the grid has, about as many cells as bodies, and says which of them each box touches.
/// The columns and rows are narrow near the star, where it is crowded, and get wider outwards. The last ones go on forever.
fn lay_grid(boxes: &[Box2]) -> (usize, Vec<Cells>) {
    let distance = |b: &Box2| b.left.abs().min(b.right.abs());
    let middle = 1e-9 + boxes.iter().map(distance).sum::<f64>() / boxes.len().max(1) as f64;
    let mut side = (boxes.len() as f64).sqrt().ceil().max(1.0);
    loop {
        // From 0 at the far left, through half of `side` at the star, to `side` at the far right.
        let cell = |x: f64| (side / 2.0 * (1.0 + x / (x.abs() + middle))).min(side - 1.0) as u32;
        let touched = |b: &Box2| Cells { columns: [cell(b.left), cell(b.right)], rows: [cell(b.bottom), cell(b.top)] };
        let cells: Vec<Cells> = boxes.par_iter().with_min_len(1024).map(touched).collect();
        if side == 1.0 || cells.iter().map(Cells::count).sum::<usize>() <= CELLS_PER_BODY * boxes.len() {
            return (side as usize, cells);
        }
        side = (side / 2.0).ceil(); // the cells are too small for these boxes
    }
}

/// Where two things are closest, seen from one of them, when the other starts at `apart` and goes straight on at `speed`.
/// Not before the start, and not after `years`.
pub fn closest_approach(apart: Vector, speed: Vector, years: f64) -> Vector {
    let squared = dot(speed, speed);
    let when = if squared > 0.0 { (-dot(apart, speed) / squared).clamp(0.0, years) } else { 0.0 };
    along(apart, when, speed)
}

/// Whether two bodies came closer than `reach`, when one moved in a straight line from `start` to `end` as seen from the other.
pub fn touched(start: Vector, end: Vector, reach: f64) -> bool {
    let closest = closest_approach(start, subtract(end, start), 1.0);
    dot(closest, closest) < reach * reach
}
