//! Arithmetic with positions and velocities. Each is three numbers: along x, y and z.
pub type Vector = [f64; 3];

/// The arrow from `b` to `a`.
pub fn subtract(a: Vector, b: Vector) -> Vector {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// `start` moved along `direction`, `amount` times its length.
pub fn along(start: Vector, amount: f64, direction: Vector) -> Vector {
    [start[0] + amount * direction[0], start[1] + amount * direction[1], start[2] + amount * direction[2]]
}

/// Positive if two arrows point the same way, zero if they are at right angles, negative if they point apart.
pub fn dot(a: Vector, b: Vector) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn length(a: Vector) -> f64 {
    dot(a, a).sqrt()
}

/// At right angles to both arrows. Position cross velocity shows how a body goes round (its angular momentum).
pub fn cross(a: Vector, b: Vector) -> Vector {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
