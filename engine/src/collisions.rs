//! What happens when bodies touch each other, or fall into the star.
use crate::biography::Orbit;
use crate::breaking::Hit;
use crate::close_passes::Touch;
use crate::gas::rain_of;
use crate::heat::warmth_of_hit;
use crate::history::Merger;
use crate::pairs::touched;
use crate::settings::*;
use crate::sim::{BATCH, Sim};
use crate::vectors::*;
use rayon::prelude::*;
use std::f64::consts::PI;

enum Outcome {
    Nothing,
    // Both start with how many degrees warmer the hit makes the two.
    Merge(f64, Brought, Option<Broken>),
    Bounce(f64, Vector, Option<Broken>), // the change of their speed relative to each other, and what is left of the smaller one
}
/// What a hit does to the merged body besides making it heavier and warmer.
struct Brought {
    spin: Vector, // (spin.rs)
    debris: f64,  // the mass that goes into orbit around it (impact_moons.rs)
    speed: f64,   // of the hit, for real sizes
}
/// The mass that stays in one piece, and two directions in the plane of the hit.
struct Broken {
    left: f64,
    ways: [Vector; 2],
}

/// Mass of Jupiter, in Suns.
const JUPITER: f64 = 9.55e-4;
/// From this mass on, planets are less and less too wide. ASSUMPTION: about where they begin to hold a lot of gas.
const NARROWER: f64 = 10.0 * EARTH;
/// How many times wider than a ball of rock a real giant is, because gas takes more room. This gives Jupiter its size.
const REAL_GIANT: f64 = 1.3;

impl Sim {
    /// Radius in AU, made wider than real (`width`). A planet heavier than Jupiter is not larger: its gas is only packed tighter
    /// (Chen & Kipping 2017, arXiv:1603.08614).
    pub fn radius(&self, mass: f64) -> f64 {
        self.width(mass) * real_radius(mass)
    }

    /// How many times wider than a ball of rock a body is. Small ones are far too wide, so that they meet often enough to grow. A giant that
    /// wide would swallow everything that comes near. Close to its real size, it flings most of it away. The change
    /// is gradual, from NARROWER to ten times that.
    fn width(&self, mass: f64) -> f64 {
        let s = &self.settings;
        let grown = (mass / NARROWER).log10().clamp(0.0, 1.0);
        let (small, giant) = if self.real_size() { (1.0, REAL_GIANT) } else { (s.radius_inflation, s.giant_width.min(s.radius_inflation)) };
        small * (giant / small).powf(grown)
    }

    /// Deals with all hits in this step. `nearby` lists the pairs that may have touched.
    pub fn collide(&mut self, nearby: &[(usize, usize)]) {
        let hits = self.find_hits(nearby);
        if hits.is_empty() {
            return;
        }
        let mut involved: Vec<usize> = hits.iter().flat_map(|&(i, j, _)| [i, j]).collect();
        involved.sort_unstable();
        involved.dedup();
        let of_all = |sim: &Sim| -> Vec<(Vector, Vector, f64)> {
            involved.iter().map(|&i| (sim.position[i], sim.velocity[i], sim.mass[i])).collect()
        };
        let old = of_all(self);

        let mut gone = vec![false; self.count()];
        for (i, j, (start, end)) in hits {
            if gone[i] || gone[j] {
                continue;
            }
            match self.outcome(i, j, start, end) {
                Outcome::Nothing => {}
                Outcome::Merge(warmth, brought, broken) => {
                    let (big, small) = self.larger_first(i, j);
                    self.merge(big, small, brought);
                    self.warm(big, warmth);
                    gone[small] = true;
                    if let Some(Broken { left, ways }) = broken {
                        self.break_up(big, left, ways);
                    }
                }
                Outcome::Bounce(warmth, change, broken) => {
                    self.bounce(i, j, change);
                    self.warm(i, warmth);
                    self.warm(j, warmth);
                    if let Some(Broken { left, ways }) = broken {
                        self.break_up(self.larger_first(i, j).1, left, ways);
                    }
                }
            }
        }
        // The books: put everything back for a moment, and see what there was before.
        let new = of_all(self);
        let mut moved: Vec<usize> =
            (0..old.len()).filter(|&k| (old[k].0, old[k].2) != (new[k].0, new[k].2) || gone[involved[k]]).map(|k| involved[k]).collect();
        let pieces = self.mass.split_off(gone.len());
        let put = |sim: &mut Sim, all: &[(Vector, Vector, f64)]| {
            for (&i, &(position, velocity, mass)) in involved.iter().zip(all) {
                (sim.position[i], sim.velocity[i], sim.mass[i]) = (position, velocity, mass);
            }
        };
        put(self, &old);
        let before = self.energy_and_spin_in_hits(&involved, &moved);
        put(self, &new);
        self.mass.extend(pieces);
        moved.extend(gone.len()..self.count());
        involved.extend(gone.len()..self.count()); // the pieces
        gone.resize(self.count(), false);
        self.remove(&gone);
        self.changes += 1;

        // The lists are shorter now, so a body has moved up by the number of bodies gone before it.
        let gone_before = |i: usize| gone[..i].iter().filter(|&&g| g).count();
        let left = |list: &[usize]| -> Vec<usize> { list.iter().filter(|&&i| !gone[i]).map(|&i| i - gone_before(i)).collect() };
        let after = self.energy_and_spin_in_hits(&left(&involved), &left(&moved));
        self.books.explain(before, after);
    }

    /// Pairs that touched during this step. For close passes, close_passes.rs has seen it. The rest hardly bend each other's path, so
    /// a straight line from where each body was to where it is will do. Looking at the whole line keeps fast bodies from jumping
    /// over each other. All that can touch are on the list `nearby`.
    fn find_hits(&self, nearby: &[(usize, usize)]) -> Vec<(usize, usize, Touch)> {
        let (now, previous) = (&self.position, &self.previous);
        let passed_close = |pair| self.passes.binary_search_by_key(&pair, |pass| (pass.0, pass.1)).is_ok();
        let hit = |&(i, j): &(usize, usize)| {
            let (start, end) = (subtract(previous[j], previous[i]), subtract(now[j], now[i]));
            let touching = self.radius(self.mass[i]) + self.radius(self.mass[j]);
            (touched(start, end, touching) && !passed_close((i, j))).then_some((i, j, (start, end)))
        };
        let mut hits: Vec<(usize, usize, Touch)> = nearby.par_iter().with_min_len(BATCH).filter_map(hit).collect();
        hits.extend(self.passes.iter().filter_map(|&(i, j, touch)| Some((i, j, touch?))));
        hits.sort_unstable_by_key(|&(i, j, _)| (i, j));
        hits
    }

    fn larger_first(&self, i: usize, j: usize) -> (usize, usize) {
        // Pieces of one hit are equally heavy but for the last digits, and those depend on the computer. Then the older one counts as the larger.
        let alike = (self.mass[i] / self.mass[j] - 1.0).abs() < 1e-5;
        let i_first = if alike { self.id[i] < self.id[j] } else { self.mass[i] > self.mass[j] };
        if i_first { (i, j) } else { (j, i) }
    }

    /// Slow hits merge. Fast grazing ones bounce, and the smaller body may break. Other fast ones merge into what is left, and the rest flies off
    /// in pieces (breaking.rs). Bodies with gas never break, because the rules for that are about rock and ice.
    /// A hit is grazing when the centre of the smaller body misses the larger one (Asphaug 2010, as quoted by Leinhardt & Stewart 2012,
    /// ApJ 745, 79).
    /// `start` and `end` are from one to the other, just before and after they touched.
    fn outcome(&self, i: usize, j: usize, start: Vector, end: Vector) -> Outcome {
        let path = subtract(end, start);
        if dot(start, path) >= 0.0 {
            return Outcome::Nothing; // they were already moving apart
        }
        let (radius_i, radius_j) = (self.radius(self.mass[i]), self.radius(self.mass[j]));
        let (touching, mass) = (radius_i + radius_j, self.mass[i] + self.mass[j]);

        // How far off centre they hit: 0 is head-on, 1 only just touches.
        let direction = path.map(|p| p / length(path));
        let sideways = along(start, -dot(start, direction), direction);
        let off_centre = (length(sideways) / touching).min(1.0);
        let grazing = off_centre > radius_i.max(radius_j) / touching;

        // Speed of the hit, in escape speeds: what they came with, and what they gain by falling towards each other.
        let (speed, now) = (subtract(self.velocity[j], self.velocity[i]), subtract(self.position[j], self.position[i]));
        let distance = length(now);
        let from_afar = (dot(speed, speed) - 2.0 * G * mass / distance).max(0.0);
        let real = radius_i / self.width(self.mass[i]) + radius_j / self.width(self.mass[j]);
        let escape = 2.0 * G * mass / real; // both are speeds squared
        let (big, small) = self.larger_first(i, j);
        let hit = Hit {
            masses: [self.mass[big], self.mass[small]],
            radii: [radius_i.max(radius_j), radius_i.min(radius_j)],
            off_centre,
            speed_squared: from_afar + escape,
            escape_squared: escape,
        };
        let fast = (1.0 + from_afar / escape).sqrt() > hit.apart_from();
        let can_break = self.settings.pieces > 0.0 && self.matter[i].gas + self.matter[j].gas == 0.0;
        let largest_left = if can_break { hit.largest_left() } else { mass };
        let ways = || [direction, across(direction, sideways)];

        let warmth = warmth_of_hit(self.mass[i], self.mass[j], hit.speed_squared);
        let axis = cross(across(direction, sideways), direction);
        let brought = |debris| Brought {
            spin: self.spin_of_hit(i, j, axis.map(|x| off_centre * x), from_afar),
            debris,
            speed: hit.speed_squared.sqrt(),
        };
        if grazing && !fast {
            return Outcome::Merge(warmth, brought(hit.debris()), None);
        }
        if !grazing || largest_left < hit.masses[0] {
            if largest_left < mass {
                return Outcome::Merge(warmth, brought(0.0), Some(Broken { left: largest_left, ways: ways() }));
            }
            return Outcome::Merge(warmth, brought(hit.debris()), None);
        }
        let broken = can_break.then(|| Broken { left: hit.small_one_left(), ways: ways() });
        // They slide past each other. The speed straight towards each other is gone, and turns into heat. The speed sideways stays, and is at
        // least what they need to get away. A fit to simulations of such hits (Kokubo & Genda 2010, arXiv:1003.4384).
        let warmth = warmth * (1.0 - off_centre * off_centre);
        let apart = dot(speed, now) / distance;
        if apart > 0.0 {
            return Outcome::Bounce(warmth, [0.0; 3], broken); // they have already passed
        }
        let past = along(speed, -apart / distance, now);
        let enough = (2.0 * G * mass / distance).sqrt();
        let after = past.map(|v| v * (enough / length(past)).max(1.0));
        Outcome::Bounce(warmth, subtract(speed, after), broken)
    }

    /// The merged body is at the average position and has the average velocity, where the heavier one counts for more.
    /// The two may have been turning already.
    fn merge(&mut self, big: usize, small: usize, brought: Brought) {
        self.blow_off_air(big, small);
        let mass = self.mass[big] + self.mass[small];
        if self.has_grown(small) {
            let gain = (100.0 * self.mass[small] / self.mass[big]).max(1.0);
            self.event(format!("Big impact: #{} merged into #{} and made it {gain:.0}% heavier", self.id[small], self.id[big]));
        }
        self.history.merges.push(Merger(self.time, self.id[big], self.id[small], self.mass[big], self.mass[small]));
        let share = self.mass[small] / mass;
        let (apart, speed) = (subtract(self.position[small], self.position[big]), subtract(self.velocity[small], self.velocity[big]));
        self.shake_moon(big, share * brought.speed);
        let before = self.mass[big];
        self.position[big] = along(self.position[big], share, apart);
        self.velocity[big] = along(self.velocity[big], share, speed);
        self.mass[big] = mass;
        self.moon_follows_mass(big, before);
        self.rain[big] += rain_of(self.mass[small] - self.matter[small].gas, mass);
        self.mix_heat(big, share, self.heat[small]);
        let matter = self.matter[small];
        self.matter[big] += matter;
        self.add_spin(big, self.spin[small].map(|own| along(own, 1.0, brought.spin)));
        self.form_moon(big, brought.debris);
        self.limit_spin(big);
        let more = self.air[small];
        self.air[big].inside += more.inside;
        self.air[big].out += more.out;
        self.climate[big] = None;
        self.mergers += 1;
    }

    /// The lighter body changes its speed the most.
    fn bounce(&mut self, i: usize, j: usize, change: Vector) {
        let mass = self.mass[i] + self.mass[j];
        self.velocity[i] = along(self.velocity[i], self.mass[j] / mass, change);
        self.velocity[j] = along(self.velocity[j], -self.mass[i] / mass, change);
        let speed = length(change);
        self.shake_moon(i, self.mass[j] / mass * speed);
        self.shake_moon(j, self.mass[i] / mass * speed);
        self.bounces += 1;
        for k in [i, j] {
            *self.history.bounces.entry(self.id[k]).or_default() += 1;
        }
        if self.has_grown(i) && self.has_grown(j) {
            self.event(format!("Big impact: #{} and #{} grazed and flew apart", self.id[i], self.id[j]));
        }
    }

    /// Heavy enough to be worth a message.
    pub fn has_grown(&self, i: usize) -> bool {
        self.mass[i] >= self.grown_mass
    }

    /// The closest that body `i` has been to the star in the last `years`. Near the star it moves so far in one step that it could jump right over it. So
    /// if it is on the way out, its orbit tells how close it came.
    fn closest_to_star(&self, i: usize, years: f64) -> f64 {
        let (position, velocity) = (self.position[i], self.velocity[i]);
        let distance = length(position);
        let outwards = dot(position, velocity) / distance;
        // A body that falls to the star from far away and comes out again gets slower on the way, and has needed two thirds of this distance / speed since then.
        if outwards <= 0.0 || 2.0 / 3.0 * distance / outwards > years {
            return distance;
        }
        let orbit = Orbit::new(position, velocity, self.star_mass + self.mass[i]);
        distance.min(orbit.size * (1.0 - orbit.stretch))
    }

    /// `years` is the length of the step that the inner group has just made. All others are too far out to fall in.
    pub fn fall_into_star(&mut self, years: f64) {
        for i in (0..self.count()).rev() {
            if !self.inner[i] || self.closest_to_star(i, years) >= self.settings.accrete_radius {
                continue;
            }
            let before = self.energy_and_spin_of(&[i]);
            // The star moves to the centre of mass of the two. Positions are measured from it, so all others shift.
            let share = self.mass[i] / (self.star_mass + self.mass[i]);
            let fallen = self.position[i];
            if self.has_grown(i) {
                self.event(format!("#{} fell into the star", self.id[i]));
            }
            self.history.star.push((self.time, self.id[i]));
            self.star_mass += self.mass[i];
            self.fallen += 1;
            let mut gone = vec![false; self.count()];
            gone[i] = true;
            self.remove(&gone);
            self.shift(fallen.map(|x| -share * x));
            self.changes += 1;
            let after = self.energy_and_spin_of(&[]);
            self.books.explain(before, after);
        }
    }
}

/// The direction of `sideways`, which is at right angles to `direction`. If the hit was exactly head-on, any such direction will do.
fn across(direction: Vector, sideways: Vector) -> Vector {
    let long = length(sideways);
    if long > 0.0 {
        return sideways.map(|x| x / long);
    }
    let any = cross(direction, if direction[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] });
    any.map(|x| x / length(any))
}

/// Radius in AU of a body that is not made wider. This is what the gas feels.
pub fn real_radius(mass: f64) -> f64 {
    rock_radius(mass.min(JUPITER))
}

/// In AU, for 3000 kg per cubic metre.
pub fn rock_radius(mass: f64) -> f64 {
    let suns_per_cubic_au = 3000.0 * 1.495978707e11f64.powi(3) / 1.98892e30;
    (3.0 * mass / (4.0 * PI * suns_per_cubic_au)).cbrt()
}
