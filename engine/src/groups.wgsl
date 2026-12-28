// Trial: gravity with far bodies in groups. It follows gravity.wgsl and uses what is defined there.
// The groups stand in the order in which one would open them: after a group come the groups inside it, and `skip` is where to go on if it is not opened.
struct Group {
  cell: vec3<i32>,
  radius: f32,
  rest: vec3<f32>,
  mass: f32,
  near: f32,
  from_star: f32,
  skip: u32,
  first: u32,
  spread: vec4<f32>,  // xx yy zz xy
  spread2: vec2<f32>, // xz yz
  bodies: u32,        // 0 if it holds smaller groups
  unused: u32,
}
@group(0) @binding(4) var<storage, read> groups: array<Group>;

// settings.inner: bodies that do not feel each other here. settings.heavy: the first group that is not made of them. settings.pulling: number of groups.
// settings.light_weight: the opening angle.
@compute @workgroup_size(64)
fn with_groups(@builtin(global_invocation_id) id: vec3<u32>) {
  let i = id.x;
  if (i >= settings.count) { return; }
  let me = bodies[i];
  var sum = vec3<f32>(0.0);
  var g = select(0u, settings.heavy, i < settings.inner);
  while (g < settings.pulling) {
    let group = groups[g];
    let d = vec3<f32>(group.cell - me.cell) / 1024.0 + (group.rest - me.rest);
    let squared = dot(d, d);
    let close = group.radius + (me.near + group.near) * (me.from_star + group.from_star);
    let least = max(group.radius / settings.light_weight, close);
    if (squared > least * least) {
      let i2 = 1.0 / (squared + settings.softening_squared);
      let i3 = i2 * sqrt(i2);
      let s = group.spread;
      let s2 = group.spread2;
      let sd = vec3<f32>(s.x * d.x + s.w * d.y + s2.x * d.z, s.w * d.x + s.y * d.y + s2.y * d.z, s2.x * d.x + s2.y * d.y + s.z * d.z);
      sum += i3 * ((group.mass + i2 * (7.5 * dot(d, sd) * i2 - 1.5 * (s.x + s.y + s.z))) * d - 3.0 * i2 * sd);
      g = group.skip;
    } else if (group.bodies == 0u) {
      g += 1u;
    } else {
      for (var j = group.first; j < group.first + group.bodies; j++) {
        let other = bodies[j];
        let apart = vec3<f32>(other.cell - me.cell) / 1024.0 + (other.rest - me.rest);
        let squared = dot(apart, apart);
        let softened = squared + settings.softening_squared;
        var strength = other.mass / (softened * sqrt(softened));
        let from_star = me.from_star + other.from_star;
        let at_most = (me.near + other.near) * from_star;
        if (squared < at_most * at_most) {
          if (i == j) { continue; }
          strength *= far_share(sqrt(squared), me.near, other.near, from_star);
        }
        sum += strength * apart;
      }
      g = group.skip;
    }
  }
  pulls[i] = vec4<f32>(settings.G * sum, 0.0);
}
