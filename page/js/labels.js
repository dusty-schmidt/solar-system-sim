// What is drawn over the bodies: a ring around the chosen one, names, and the orbits of moons. And which bodies stand out from the rest.

// The bodies that stand out: the chosen one with its moons, or in the planets view all planets with theirs. Null if nothing is singled out.
export function highlighted(f, { selected, planets }) {
  const family = p => [p.id, ...p.moons.map(moon => moon.id)];
  if (selected !== null && f.id.includes(selected)) return new Set(f.diag.planets.filter(p => family(p).includes(selected)).flatMap(family).concat(selected));
  return planets ? new Set(f.diag.planets.flatMap(family)) : null;
}

const SMALLEST_NAMED = 30; // radius in page pixels of the orbit from which on a moon gets a name
const RINGED = 25; // a chosen body larger than this needs no ring to be found
const GAP = 4; // pixels that an orbit has to be clear of its planet to be drawn

// `radius(i)` is how large body i is drawn, in page pixels. `lit` comes from highlighted().
export function drawLabels(g, f, { camera, selected, planets }, w, h, radius, lit) {
  const place = i => [camera.x(f.pos[2 * i]), camera.y(f.pos[2 * i + 1])];
  const seen = ([x, y], margin = 0) => x > -margin && x < w + margin && y > -margin && y < h + margin;
  const named = [];
  for (const planet of f.diag.planets) {
    const i = f.id.indexOf(planet.id);
    if (i < 0) continue; // the list is up to a second older than the picture
    const middle = place(i);
    if (planets || planet.id === selected) named.push(i);
    for (const moon of planet.moons) {
      const size = moon.a * camera.scale;
      if (size < radius(i) + GAP || !seen(middle, 2 * size)) continue;
      if (moon.id === null) { drawMade(g, middle, radius(i), moon, { size, angle: f.made?.get(planet.id) ?? moon.angle, r: radius(i) * Math.cbrt(moon.mass / planet.mass), star: Math.atan2(f.pos[2 * i + 1], -f.pos[2 * i]) }); continue; }
      drawOrbit(g, middle, moon, camera.scale);
      const k = size < SMALLEST_NAMED ? -1 : f.id.indexOf(moon.id);
      if (k >= 0) named.push(k);
    }
  }
  const chosen = selected === null ? -1 : f.id.indexOf(selected);
  if (chosen >= 0 && radius(chosen) < RINGED) { g.strokeStyle = '#ff4d6d'; g.lineWidth = 2; g.beginPath(); g.arc(...place(chosen), radius(chosen) + 4, 0, 7); g.stroke(); }

  // The names, the heaviest first. One that would cover another moves to a free side if there is one.
  const used = [];
  g.font = '11px monospace'; g.fillStyle = '#fff';
  for (const i of named.sort((a, b) => f.m[b] - f.m[a])) {
    const [x, y] = place(i);
    if (!seen([x, y])) continue;
    const text = `#${f.id[i]}`, tw = g.measureText(text).width, r = radius(i) + 2;
    const spots = [[x + r, y - 4], [x - r - tw, y - 4], [x - tw / 2, y - r - 3], [x - tw / 2, y + r + 9]].filter(([u]) => u >= 0 && u + tw <= w);
    const spot = spots.find(([u, v]) => !used.some(([p, q, t]) => u < p + t + 4 && p < u + tw + 4 && Math.abs(v - q) < 12)) ?? spots[0];
    if (!spot) continue;
    used.push([...spot, tw]);
    g.globalAlpha = lit && !lit.has(f.id[i]) ? 0.4 : 1;
    g.fillText(text, ...spot);
  }
  g.globalAlpha = 1;
}

// A moon made by a hit, on its orbit. It is not among the bodies, so it is drawn here: grey rock, light on the side of the star. Its orbit is a circle, but tilted,
// so from above it looks narrower, and half of it lies behind the planet. `size` is that of the orbit, `r` that of the moon, `star` the direction to the star.
function drawMade(g, [x, y], planet, { height, along }, { size, angle, r, star }) {
  const line = (from, to) => { g.beginPath(); g.ellipse(x, y, size, size * Math.abs(height), -along, from, to); g.stroke(); };
  // Across, the moon goes the other way if it goes round backwards. It is in front of the planet in the first half of its way round.
  const [far, wide] = [size * Math.cos(angle), size * Math.sin(angle) * height], behind = Math.sin(angle) < 0;
  const u = x + far * Math.cos(along) - wide * Math.sin(along), v = y - far * Math.sin(along) - wide * Math.cos(along);
  const moon = () => { for (const [color, half] of [['#4a4845', Math.PI], ['#c4c0b8', Math.PI / 2]]) { g.fillStyle = color; g.beginPath(); g.arc(u, v, Math.max(1.5, r), star - half, star + half); g.fill(); } };
  const front = height < 0 ? [0, Math.PI] : [Math.PI, 2 * Math.PI]; // on the screen angles run the other way
  g.save(); g.strokeStyle = '#9aa3bd80'; g.lineWidth = 1;
  line(...front);
  if (!behind) moon();
  g.beginPath(); g.rect(0, 0, g.canvas.width, g.canvas.height); g.arc(x, y, planet, 0, 7); g.clip('evenodd'); // what lies behind ends at the edge of the planet
  line(front[1], front[1] + Math.PI);
  if (behind) moon();
  g.restore();
}

// An ellipse with the planet in one of its two focal points. `nearest` is the direction of the moon's closest point; on the screen y points down.
function drawOrbit(g, [x, y], { a, e, nearest }, scale) {
  const [size, away] = [a * scale, a * e * scale];
  g.strokeStyle = '#9aa3bd80'; g.lineWidth = 1;
  g.beginPath();
  g.ellipse(x - away * Math.cos(nearest), y + away * Math.sin(nearest), size, size * Math.sqrt(1 - e * e), -nearest, 0, 7);
  g.stroke();
}
