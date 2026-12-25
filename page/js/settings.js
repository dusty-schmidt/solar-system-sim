// The settings a run can start with. The list with defaults and limits comes from the engine (engine/settings.json).
export const EARTH = 1 / 332946; // mass of the Earth, in Suns
export const earths = m => +(m / EARTH).toPrecision(3); // a mass in Suns, as a number to show
export const SETTINGS = Object.fromEntries((await (await fetch('/settings.json')).json()).map(s => [s.name, s]));

// Those that have a box on the page. `scale` turns the number in the box into the engine's units; the page has narrower limits.
export const BOXES = {
  n: { max: 50000, whole: true },
  diskMass: { scale: EARTH },
  diskSlope: {},
  starMass: { min: 0.1, max: 3 },
  sizeRange: { max: 10000 },
  radiusInflation: { max: 50 },
  giantWidth: { max: 50 },
  dragStrength: { max: 100 },
  moonGas: { max: 1000 },
  gasPull: { max: 10 },
  pieces: { whole: true },
  pullsFrom: { scale: EARTH },
  seed: { whole: true },
};

// Starting points offered on the page. Each lists only what differs from the defaults. The heavy disks are packed less towards the star:
// more material there only makes giants where rocky planets could be (results/NOTES.md).
export const PRESETS = {
  default: { label: 'Default', config: {} },
  quick: { label: 'Quick look (few bodies)', config: { n: 300 } },
  'quick-giants': { label: 'Quick giants', config: { n: 300, diskMass: 400 * EARTH, diskSlope: 1 } },
  slower: { label: 'Slower growth, closer to real', config: { radiusInflation: 10 } },
  'slower-giants': { label: 'Slower growth, heavy disk', config: { radiusInflation: 10, diskMass: 240 * EARTH, diskSlope: 1 } },
  'heavy-disk': { label: 'Heavy disk', config: { diskMass: 240 * EARTH, diskSlope: 1 } },
  crowd: { label: 'Crowd (10,000 bodies)', config: { n: 10000 } },
  equal: { label: 'Equal bodies', config: { sizeRange: 1 } },
  rubble: { label: 'Planets among rubble (5,000 bodies)', config: { n: 5000, sizeRange: 10000 } },
  'small-star': { label: 'Small star', config: { starMass: 0.5 } },
  'big-star': { label: 'Big star', config: { starMass: 2 } },
};

// The settings that have a box, with defaults for those that are not given.
export const complete = config => Object.fromEntries(Object.keys(BOXES).map(k => [k, config[k] ?? SETTINGS[k].default]));

// Whether two runs start the same, apart from rounding.
export function sameConfig(a, b) {
  const [p, q] = [complete(a), complete(b)];
  return Object.keys(BOXES).every(k => Math.abs(p[k] - q[k]) <= 1e-6 * Math.abs(q[k]));
}
