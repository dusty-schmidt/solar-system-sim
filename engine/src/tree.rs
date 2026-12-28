//! Trial: far bodies in groups. The bodies are put in an order in which neighbours in the list are neighbours in the disk. Then every
//! LEAF of them in a row make a group, every FANOUT groups a larger group, and so on up to one group with everything.
use crate::vectors::*;
use rayon::prelude::*;
use std::f64::consts::PI;

pub const LEAF: usize = 8;
pub const FANOUT: usize = 4;

#[derive(Clone, Copy, Default)]
pub struct Node {
    pub center: Vector, // centre of mass
    pub mass: f64,
    pub radius: f64,       // no body in it is farther from the centre
    pub spread: [f64; 6],  // sum of mass * x * y about the centre: xx yy zz xy xz yz
    pub near: f64,         // the largest close factor in it
    pub from_star: f64,    // the largest distance from the star
}

pub struct Tree {
    pub order: Vec<usize>,
    pub levels: Vec<Vec<Node>>, // levels[0] are the groups of LEAF bodies
}

/// Place along a Hilbert curve through a square of 2^BITS by 2^BITS cells.
const BITS: u32 = 16;
fn hilbert(mut x: u32, mut y: u32) -> u64 {
    let mut d = 0u64;
    let mut s = 1u32 << (BITS - 1);
    while s > 0 {
        let (rx, ry) = ((x & s > 0) as u32, (y & s > 0) as u32);
        d += (s as u64) * (s as u64) * ((3 * rx) ^ ry) as u64;
        if ry == 0 {
            if rx == 1 {
                x = (1 << BITS) - 1 - x;
                y = (1 << BITS) - 1 - y;
            }
            std::mem::swap(&mut x, &mut y);
        }
        s >>= 1;
    }
    d
}

/// The logarithm of the distance and the direction make a map on which all parts of the disk have the same shape.
fn key(p: Vector) -> u64 {
    let around = (p[1].atan2(p[0]) / (2.0 * PI) + 0.5).clamp(0.0, 0.999999);
    let out = ((length(p) / 0.01).ln() / (2.0 * PI)).clamp(0.0, 7.999);
    let cells = (1u32 << BITS) as f64;
    ((out as u64) << (2 * BITS)) + hilbert((out.fract() * cells) as u32, (around * cells) as u32)
}

impl Tree {
    /// `near` is the close factor of each body, as in card.rs.
    pub fn new(bodies: &[usize], position: &[Vector], mass: &[f64], near: &[f64]) -> Tree {
        let mut keys: Vec<(u64, u32)> = bodies.par_iter().with_min_len(512).map(|&i| (key(position[i]), i as u32)).collect();
        keys.par_sort_unstable();
        let order: Vec<usize> = keys.into_iter().map(|(_, i)| i as usize).collect();
        let point = |&i: &usize| Node { center: position[i], mass: mass[i], near: near[i], from_star: length(position[i]), ..Node::default() };
        let leaves: Vec<Node> = order.par_chunks(LEAF).with_min_len(64).map(|c| join(c.iter().map(point))).collect();
        let mut levels = vec![leaves];
        while levels.last().unwrap().len() > 1 {
            let next = levels.last().unwrap().par_chunks(FANOUT).with_min_len(64).map(|c| join(c.iter().copied())).collect();
            levels.push(next);
        }
        Tree { order, levels }
    }
}

fn join(parts: impl Iterator<Item = Node> + Clone) -> Node {
    let mut all = Node::default();
    for p in parts.clone() {
        all.mass += p.mass;
        all.center = along(all.center, p.mass, p.center);
        all.near = all.near.max(p.near);
        all.from_star = all.from_star.max(p.from_star);
    }
    if all.mass == 0.0 {
        return all;
    }
    all.center = all.center.map(|c| c / all.mass);
    for p in parts {
        let d = subtract(p.center, all.center);
        all.radius = all.radius.max(length(d) + p.radius);
        for (k, (a, b)) in [(0, 0), (1, 1), (2, 2), (0, 1), (0, 2), (1, 2)].into_iter().enumerate() {
            all.spread[k] += p.spread[k] + p.mass * d[a] * d[b];
        }
    }
    all
}

/// Pull per G of a whole group, at `d` from me to its centre: that of its mass at the centre, and the correction for its shape.
pub fn group_pull(d: Vector, n: &Node, softening2: f64) -> Vector {
    let r2 = dot(d, d) + softening2;
    let i2 = 1.0 / r2;
    let i3 = i2 * i2.sqrt();
    let s = &n.spread;
    let sd = [s[0] * d[0] + s[3] * d[1] + s[4] * d[2], s[3] * d[0] + s[1] * d[1] + s[5] * d[2], s[4] * d[0] + s[5] * d[1] + s[2] * d[2]];
    let along_d = i3 * (n.mass + i2 * (7.5 * dot(d, sd) * i2 - 1.5 * (s[0] + s[1] + s[2])));
    along(d.map(|x| x * along_d), -3.0 * i3 * i2, sd)
}

impl Tree {
    /// Pull per G on a body at `me` that is not close to anything, with the number of groups and bodies looked at.
    pub fn pull_at(&self, me: Vector, near: f64, theta: f64, softening2: f64, position: &[Vector], mass: &[f64], count: &mut [usize; 3]) -> Vector {
        let my_from_star = length(me);
        let mut sum = [0.0; 3];
        let top = self.levels.len() - 1;
        let mut stack = vec![(top, 0usize)];
        while let Some((level, k)) = stack.pop() {
            let n = &self.levels[level][k];
            let d = subtract(n.center, me);
            let r = length(d);
            count[0] += 1;
            if n.radius < theta * r && r - n.radius > (near + n.near) * (my_from_star + n.from_star) {
                count[1] += 1;
                sum = along(sum, 1.0, group_pull(d, n, softening2));
            } else if level > 0 {
                let below = self.levels[level - 1].len();
                stack.extend((k * FANOUT..((k + 1) * FANOUT).min(below)).map(|c| (level - 1, c)));
            } else {
                for &j in &self.order[k * LEAF..((k + 1) * LEAF).min(self.order.len())] {
                    count[2] += 1;
                    let d = subtract(position[j], me);
                    let r2 = dot(d, d) + softening2;
                    sum = along(sum, mass[j] / (r2 * r2.sqrt()), d);
                }
            }
        }
        sum
    }
}

/// The tree in the order of opening, for the card: each node, the place to go on if it is not opened, and its bodies (0 for a larger group).
impl Tree {
    pub fn flat(&self, first_node: usize, first_body: usize, out: &mut Vec<(Node, usize, usize, usize)>) {
        if self.order.is_empty() {
            return;
        }
        debug_assert_eq!(first_node, out.len());
        self.add_flat(self.levels.len() - 1, 0, first_body, out);
    }
    fn add_flat(&self, level: usize, k: usize, first_body: usize, out: &mut Vec<(Node, usize, usize, usize)>) {
        let here = out.len();
        let bodies = if level == 0 { LEAF.min(self.order.len() - k * LEAF) } else { 0 };
        out.push((self.levels[level][k], 0, first_body + k * LEAF, bodies));
        if level > 0 {
            for c in k * FANOUT..((k + 1) * FANOUT).min(self.levels[level - 1].len()) {
                self.add_flat(level - 1, c, first_body, out);
            }
        }
        out[here].1 = out.len();
    }
}
