// How large the star is drawn, and how the bodies near it make room for that.
// At true scale the star would be a tenth of a pixel wide. Drawn large enough to see, it would cover the planets closest to it. So the picture is stretched
// there: the nearer a body is to the star, the farther it is moved outwards. Only on the screen: the engine, and every number on the page, keep the real distances.

// The star grows and shrinks with the zoom, and takes a part of the empty middle of the disk. From far away that is too small to see, and the star is larger.
// Far zoomed in it grows more slowly than the distances around it, and gets close to its true size.
const STAR = 0.62; // its radius, as part of the empty middle
const SMALLEST_STAR = 8, STAR_PART = 0.014; // but at least this in page pixels, and at least this part of the shorter side of the view
const COVERS = 22; // up to this radius in page pixels it may be wider than the empty middle
const SLOWER = 30; // from this radius on, in page pixels, it grows only as the square root of the zoom
const WIDE = 0.5; // AU. The other bodies are drawn as large as if the empty middle were at least this wide
const slower = r => r < SLOWER ? r : Math.sqrt(r * SLOWER);

// The star radius that the sizes of all bodies follow. `scale` is the zoom in pixels per AU, `side` the shorter side of the view in pixels.
export const sizeOfAll = (rIn, scale, side) => slower(Math.max(SMALLEST_STAR, STAR_PART * side, STAR * Math.max(rIn, WIDE) * scale));
// The radius of the star itself, in page pixels.
export const starRadius = (rIn, scale, side) => Math.min(sizeOfAll(rIn, scale, side), Math.max(COVERS, slower(STAR * rIn * scale)));

const CLEAR = 1.5; // no body is shown nearer than this to the middle of the star, in star radii

// How many times farther out something at x, y is shown. Its distance and the clear space around the star are the two short sides of a right triangle, and
// the long side is where it is shown. So the order stays the same, a body ten clear spaces out moves by half a percent, and no crowd piles up at the edge,
// because every ring of the disk keeps its area.
function stretch(x, y, clear) {
  const square = x * x + y * y; // of its distance. Math.hypot would take much longer, and with 50,000 bodies a phone feels that
  return square > 0 ? Math.sqrt(1 + clear * clear / square) : 1;
}
export const clearSpace = (f, scale, side) => CLEAR * starRadius(f.cfg.rIn, scale, side) / scale; // in AU

// Moons move along with their planet, or they would end up beside the orbits that are drawn around it. For each moon its place in the lists, and its planet's.
let last = {};
export function moonsOf(f) {
  if (last.id !== f.id || last.diag !== f.diag) {
    const place = new Map(f.diag.planets.flatMap(planet => [planet.id, ...planet.moons.map(moon => moon.id)]).map(id => [id, -1]));
    if (f.diag.planets.some(planet => planet.moons.length)) f.id.forEach((id, i) => { if (place.has(id)) place.set(id, i); });
    const moons = new Map(f.diag.planets.flatMap(planet => planet.moons.map(moon => [place.get(moon.id), place.get(planet.id)])).filter(pair => Math.min(...pair) >= 0));
    last = { id: f.id, diag: f.diag, moons };
  }
  return last.moons;
}

// Where body `i` of picture `f` is shown, in AU.
export function shownAt(f, i, scale, side) {
  const planet = moonsOf(f).get(i) ?? i, x = f.pos[2 * planet], y = f.pos[2 * planet + 1], more = stretch(x, y, clearSpace(f, scale, side)) - 1;
  return [f.pos[2 * i] + more * x, f.pos[2 * i + 1] + more * y];
}

// The picture with every body where it is shown.
export function stretched(f, scale, side) {
  const pos = new Float32Array(f.pos.length), clear = clearSpace(f, scale, side);
  for (let i = 0; i < pos.length; i += 2) {
    const times = stretch(f.pos[i], f.pos[i + 1], clear);
    pos[i] = times * f.pos[i]; pos[i + 1] = times * f.pos[i + 1];
  }
  for (const i of moonsOf(f).keys()) pos.set(shownAt(f, i, scale, side), 2 * i);
  return { ...f, pos };
}
