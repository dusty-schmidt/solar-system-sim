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
  default: { label: 'Standard disk', config: {} },
  small: { label: 'Everything starts small', config: { n: 10000, sizeRange: 10 } }, // the heaviest has 0.8 times the mass of the Moon
  rubble: { label: 'Big bodies among rubble', config: { n: 5000, sizeRange: 10000 } },
  giants: { label: 'Gas giants', config: { diskMass: 240 * EARTH, diskSlope: 1 } },
  'quick-giants': { label: 'Gas giants, quick (300 bodies)', config: { n: 300, diskMass: 400 * EARTH, diskSlope: 1 } },
  slower: { label: 'Slower growth, closer to real', config: { radiusInflation: 10 } },
  'small-star': { label: 'Small star (half the Sun)', config: { starMass: 0.5 } },
  'big-star': { label: 'Big star (twice the Sun)', config: { starMass: 2 } },
};

// The settings that have a box, with defaults for those that are not given.
export const complete = config => Object.fromEntries(Object.keys(BOXES).map(k => [k, config[k] ?? SETTINGS[k].default]));

// Whether two runs start the same, apart from rounding.
export function sameConfig(a, b) {
  const [p, q] = [complete(a), complete(b)];
  return Object.keys(BOXES).every(k => Math.abs(p[k] - q[k]) <= 1e-6 * Math.abs(q[k]));
}
