// The colours of bodies. A small body shows where its solids formed, from warm and rocky close to the star to cold and icy far out, so colours
// out of place show how the disk gets mixed. A planet shows what became of it: rock, sea, ice or clouds. Whatever is hot enough glows.
// The engine says what a surface is like (engine/src/surface.rs). The colours for it are chosen here, after the planets we know.

// Distance in snow lines (1 = where bodies are half as icy as far out), and the colour there. In between, one blends into the next.
const DISK = [
  [0.18, [158, 58, 44]], [0.4, [214, 104, 52]], [0.75, [232, 166, 98]], [1.1, [232, 214, 188]],
  [1.7, [164, 210, 222]], [2.8, [96, 164, 232]], [4.5, [92, 112, 214]],
];
// No two bodies look quite the same. Each gets a small random difference, for the eye only.
const SHIFT = 0.45; // as if it had formed up to this part nearer or farther
const DIM = 0.35; // up to this much darker

// What glowing rock looks like, in degrees above its surroundings: nothing at first, then dark red, orange and yellow. Really it would be nearly white in the
// end, but then a molten planet looks like a star.
export const HOT = [[700, [40, 6, 4]], [1000, [128, 22, 8]], [1500, [206, 58, 14]], [2200, [238, 104, 26]], [3000, [248, 146, 46]], [4000, [255, 190, 84]]];
export const GLOWS = [650, 1250]; // from the first on it begins to shine through, from the second on nothing else is seen

// Two colours for each kind of ground. Every planet lies somewhere between them.
const BARE = [[122, 114, 108], [178, 156, 132]]; // without air: Mercury and the Moon
const DESERT = [[176, 88, 50], [208, 150, 98]]; // thin air: rust, as on Mars
const LAND = [[112, 104, 70], [168, 132, 88]]; // thick air
const VEIL = [[206, 160, 92], [232, 212, 168]]; // hot and under clouds that never open: Venus
const HAZE = [[196, 128, 58], [222, 168, 88]]; // thick air where it is very cold: Titan
export const SEA = [22, 66, 122], ICE = [226, 236, 246], DIRTY_ICE = [172, 138, 114]; // clean as on Europa, or covered in tar as on Pluto
// Clouds of giants, by their temperature in kelvin (Sudarsky et al. 2000): methane haze, ammonia, water, none, and dark hot gas.
const CLOUDS = [[60, [86, 130, 214]], [78, [150, 190, 208]], [95, [222, 200, 152]], [130, [212, 160, 112]], [180, [228, 206, 178]], [230, [232, 234, 238]], [320, [196, 212, 234]], [450, [62, 104, 186]], [900, [66, 60, 92]]];
const SMALL_GIANT = [[72, 118, 206], [142, 206, 214]]; // less gas than rock and ice, and cold: Neptune and Uranus

const blend = (a, b, part) => a.map((v, k) => v + (b[k] - v) * part);
export const rise = (x, from, to) => { const t = Math.min(1, Math.max(0, (x - from) / (to - from))); return t * t * (3 - 2 * t); };
// The colour at `x` in a list of [x, colour], blended from the two next to it.
function along(list, x) {
  const next = list.findIndex(([at]) => at > x);
  if (next === 0) return list[0][1];
  if (next < 0) return list.at(-1)[1];
  const [[near, a], [far, b]] = [list[next - 1], list[next]];
  return blend(a, b, Math.log(x / near) / Math.log(far / near));
}

// Between 0 and 1, and always the same for the same body, so that it keeps its look.
export const chance = (id, which) => { const v = Math.sin(id * 12.9898 + which * 78.233) * 43758.5453; return v - Math.floor(v); };

// How much of a body is gas to look at: a little is enough to hide the ground.
export const gassy = share => rise(share, 0.01, 0.05);
// How far the clouds have closed: over ground so hot that the seas have boiled away, or as haze where it is very cold.
const hazy = temperature => 1 - rise(temperature, 95, 135);
export const veiled = (air, temperature) => rise(air, 0.6, 1) * Math.max(rise(temperature, 340, 420), hazy(temperature));
// How much tar is on the ice, from 0 to 1. `own` is the number that makes a planet's pattern its own.
export const dirt = own => (own * 13.7) % 1;

// The ground of a planet, or the clouds if it is a giant, without sea, ice and glow.
function ground(id, gas, temperature, air) {
  const own = chance(id, 4);
  const cold = 1 - rise(temperature, 100, 180);
  const clouds = blend(along(CLOUDS, temperature * (0.9 + 0.2 * own)), blend(...SMALL_GIANT, own), cold * (1 - rise(gas, 0.4, 0.6)));
  const dry = blend(blend(...BARE, own), blend(...DESERT, own), rise(air, 0.05, 0.3));
  const land = blend(blend(dry, blend(...LAND, own), rise(air, 0.5, 0.9)), blend(blend(...VEIL, own), blend(...HAZE, own), hazy(temperature)), veiled(air, temperature));
  return blend(land, clouds, gassy(gas));
}

// The colours of body `i` in picture `f`: of its ground, and of all of it together as seen from afar. Red, green and blue from 0 to 255.
// `planet` goes from 0 for a small body to 1 for a planet.
export function bodyColors(f, i, planet) {
  const id = f.id[i], gas = f.gas[i] / f.m[i], [air, sea, ice] = [f.air[i] / 255, f.sea[i] / 255, f.ice[i] / 255], glow = 100 * f.glow[i];
  const shift = (1 + SHIFT) ** (chance(id, 1) + chance(id, 2) - 1); // two chances added up: small differences are the most common
  const small = along(DISK, f.origin[i] / f.cfg.iceLine * shift).map(v => v * (1 - DIM * chance(id, 3)));
  const land = planet > 0 ? blend(small, ground(id, gas, 10 * f.temperature[i], air), planet) : small;
  const cover = planet * (1 - gassy(gas));
  const seen = cover * (1 - veiled(air, 10 * f.temperature[i])), frozen = blend(ICE, DIRTY_ICE, 0.6 * dirt(chance(id, 5)));
  const cool = blend(blend(blend(land, SEA, 0.8 * sea * seen), [255, 255, 255], 0.25 * sea * seen), frozen, 0.85 * ice * seen); // white for the clouds over the sea
  return { land, all: blend(cool, along(HOT, Math.max(1, glow)), rise(glow, ...GLOWS)) };
}

// The colours of the small bodies as a bar for the legend, with the snow line in the middle.
export const legendColors = () => `linear-gradient(90deg, ${[0.2, 0.4, 0.7, 1, 1.6, 2.8, 4.5].map(d => `rgb(${along(DISK, d).map(Math.round)})`)})`;
