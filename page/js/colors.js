// The colour of a body: where its solids formed, from warm and rocky close to the star to cold and icy far out.
// After a merger it lies in between, so colours out of place show how the disk gets mixed.
// The colours are chosen to be easy to read. They are not what a telescope would see.

// Distance in snow lines (1 = where bodies are half as icy as far out), and the colour there. In between, one blends into the next.
const DISK = [
  [0.18, [158, 58, 44]], [0.4, [214, 104, 52]], [0.75, [232, 166, 98]], [1.1, [232, 214, 188]],
  [1.7, [164, 210, 222]], [2.8, [96, 164, 232]], [4.5, [92, 112, 214]],
];
const GAS = [200, 120, 255];
// No two asteroids look quite the same. Each body gets a small random difference, for the eye only.
const SHIFT = 0.45; // as if it had formed up to this part nearer or farther
const DIM = 0.35; // up to this much darker

const blend = (a, b, part) => a.map((v, k) => v + (b[k] - v) * part);

function diskColor(distance) {
  const next = DISK.findIndex(([d]) => d > distance);
  if (next === 0) return DISK[0][1];
  if (next < 0) return DISK.at(-1)[1];
  const [[near, a], [far, b]] = [DISK[next - 1], DISK[next]];
  return blend(a, b, Math.log(distance / near) / Math.log(far / near));
}

// Between 0 and 1, and always the same for the same body, so that it keeps its look.
const chance = (id, which) => { const v = Math.sin(id * 12.9898 + which * 78.233) * 43758.5453; return v - Math.floor(v); };

// Red, green and blue, from 0 to 255. `origin` is in snow lines, `gasShare` the part of the mass that is gas.
export function bodyColor(id, origin, gasShare) {
  const shift = (1 + SHIFT) ** (chance(id, 1) + chance(id, 2) - 1); // two chances added up: small differences are the most common
  const light = 1 - DIM * chance(id, 3);
  const solid = diskColor(origin * shift).map(v => v * light);
  return blend(solid, GAS, gasShare).map(Math.round);
}

// The same colours as a bar for the legend, with the snow line in the middle.
export const legendColors = () => `linear-gradient(90deg, ${[0.2, 0.4, 0.7, 1, 1.6, 2.8, 4.5].map(d => `rgb(${diskColor(d).map(Math.round)})`)})`;
