// Gravity between the bodies, on the graphics card. This is not Rust but WGSL, a language for graphics cards.
// The card runs `main` thousands of times at the same time. It has more workers than there are bodies, so the sum for each body
// is split into PARTS, and `add_parts` puts them together.
//
// It works with 32-bit numbers, good to about 7 digits. To lose nothing when two positions are subtracted, each comes in two
// parts: a whole number of cells of 1/1024 AU, and the small rest.

const PARTS = 16u; // must match card.rs

// Of the `count` bodies, the first are heavy and feel all others. The pull between two that are not heavy counts `light_weight` times, which is
// 0 in most steps. The first `inner` do not feel each other here, but in short steps (inner.rs). Those from `pulling` on never pull on each other (Ranks in gravity.rs).
struct Settings { count: u32, heavy: u32, pulling: u32, inner: u32, G: f32, softening_squared: f32, light_weight: f32 }
struct Body {
  cell: vec3<i32>,
  near: f32,      // its part in the distance at which a pass counts as close
  rest: vec3<f32>,
  mass: f32,
  from_star: f32,
}

@group(0) @binding(0) var<uniform> settings: Settings;
@group(0) @binding(1) var<storage, read> bodies: array<Body>;
@group(0) @binding(2) var<storage, read_write> pulls: array<vec4<f32>>;
@group(0) @binding(3) var<storage, read_write> parts: array<vec4<f32>>;

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
  let i = id.x;
  if (i >= settings.count) { return; }
  let me = bodies[i];
  let part = id.y;
  var sum = vec3<f32>(0.0);
  var others = settings.heavy;
  if (i < settings.heavy || (settings.light_weight > 0.0 && i < settings.pulling)) { others = settings.count; }
  else if (settings.light_weight > 0.0) { others = settings.pulling; }
  let start = select(0u, settings.inner, i < settings.inner);
  others -= min(start, others);
  let weight = select(settings.light_weight, 1.0, i < settings.heavy);
  for (var j = start + part * others / PARTS; j < start + (part + 1u) * others / PARTS; j++) {
    let other = bodies[j];
    let apart = vec3<f32>(other.cell - me.cell) / 1024.0 + (other.rest - me.rest);
    let squared = dot(apart, apart);
    let softened = squared + settings.softening_squared;
    // Newton: mass / distance^2. It is distance^3 here because `apart` is itself as long as the distance.
    var strength = select(weight, 1.0, j < settings.heavy) * other.mass / (softened * sqrt(softened));

    let from_star = me.from_star + other.from_star;
    let at_most = (me.near + other.near) * from_star; // quick to work out, and never less than the close distance
    if (squared < at_most * at_most) {
      if (i == j) { continue; }
      strength *= far_share(sqrt(squared), me.near, other.near, from_star);
    }
    sum += strength * apart;
  }
  parts[PARTS * i + part] = vec4<f32>(sum, 0.0);
}

@compute @workgroup_size(64)
fn add_parts(@builtin(global_invocation_id) id: vec3<u32>) {
  let i = id.x;
  if (i >= settings.count) { return; }
  var sum = vec4<f32>(0.0);
  for (var part = 0u; part < PARTS; part++) { sum += parts[PARTS * i + part]; }
  pulls[i] = settings.G * sum;
}

// The part of the pull that is not left to close_passes.rs: 1 - close_share() in gravity.rs.
fn far_share(distance: f32, near_a: f32, near_b: f32, from_star: f32) -> f32 {
  // The close distance is cube_root(near_a^3 + near_b^3) * from_star. There is no cube root here, so improve a guess 3 times.
  let larger = max(near_a, near_b);
  if (larger == 0.0) { return 1.0; }
  let ratio = min(near_a, near_b) / larger;
  let cube = 1.0 + ratio * ratio * ratio;
  var root = 1.13;
  for (var k = 0; k < 3; k++) { root = (2.0 * root + cube / (root * root)) / 3.0; }

  let y = (distance / (root * larger * from_star) - 0.1) / 0.9;
  if (y <= 0.0) { return 0.0; }
  if (y >= 1.0) { return 1.0; }
  return y * y / (2.0 * y * y - 2.0 * y + 1.0);
}
