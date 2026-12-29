// The settings a run can start with. The list with defaults and limits comes from the engine (engine/settings.json).
export const EARTH = 1 / 332946; // mass of the Earth, in Suns
// The page compares masses with the star, because that means something in every system: one is a millionth of the star's mass.
export const millionths = (mass, star) => 1e6 * mass / star;
// A number with three digits: 0.0123, 45.6, 7,890.
export const num = v => v >= 1000 ? Math.round(v).toLocaleString('en') : String(+v.toPrecision(3));
export const SETTINGS = Object.fromEntries((await (await fetch('/settings.json')).json()).map(s => [s.name, s]));

// These settings follow from another one, unless they are given too (engine/src/settings.rs).
const FOLLOWERS = { diskMass: ['gasDiskMass'], starMass: ['iceLine', 'dt', 'rIn', 'gasStart'], radiusInflation: ['gasTau', 'softening'] };

// Those that have a box on the page, with narrower limits than the engine's. Masses `ofStar` are in millionths of the star in the box.
export const BOXES = {
  n: { max: 50000, whole: true },
  diskMass: { ofStar: true },
  diskSlope: {},
  starMass: { min: 0.1, max: 3 },
  sizeRange: { max: 10000 },
  radiusInflation: { max: 50 },
  giantWidth: { max: 50 },
  realSizeFrom: { whole: true },
  dragStrength: { max: 100 },
  gasPull: { max: 10 },
  pieces: { whole: true },
  pullsFrom: { ofStar: true },
  seed: { whole: true },
};

// Starting points offered on the page. Each lists only what differs from the defaults. The heavy disks are packed less towards the star:
// more material there only makes giants where rocky planets could be (results/NOTES.md).
export const PRESETS = {
  default: { label: 'Light disk', config: {} },
  small: { label: 'Everything starts small', config: { n: 10000, sizeRange: 10 } }, // the heaviest has 0.8 times the mass of the Moon
  rubble: { label: 'Big bodies among rubble', config: { n: 5000, sizeRange: 10000 } },
  giants: { label: 'Gas giants', config: { diskMass: 240 * EARTH, diskSlope: 1 } },
  'quick-giants': { label: 'Gas giants, quick (300 bodies)', config: { n: 300, diskMass: 400 * EARTH, diskSlope: 1 } },
  slower: { label: 'Slower growth, closer to real', config: { radiusInflation: 10 } },
  'small-star': { label: 'Small star (half the usual mass)', config: { starMass: 0.5 } },
  'big-star': { label: 'Big star (twice the usual mass)', config: { starMass: 2 } },
};

// Not presets, but offered in the same list.
export const RANDOM = 'random', AGAIN = 'again';
// What decides the kind of system. For a random one the engine draws these (engine/src/draw.rs).
export const DRAWN = ['starMass', 'diskMass', 'diskSlope', 'seed'];

// The settings that have a box, with defaults for those that are not given.
export const complete = config => Object.fromEntries(Object.keys(BOXES).map(k => [k, config[k] ?? SETTINGS[k].default]));

// `config` with the changes that someone made in the boxes. What has no box, such as the size of the disk, stays, unless it follows from a change.
export function withBoxes(config, boxes) {
  const all = { ...config }, before = complete(config);
  for (const k of Object.keys(BOXES).filter(k => !same(k, before, boxes))) {
    all[k] = boxes[k];
    for (const follower of FOLLOWERS[k] ?? []) delete all[follower];
  }
  return all;
}

// Whether two runs start the same, apart from rounding. The boxes show masses with four digits.
export function sameConfig(a, b) {
  const [p, q] = [complete(a), complete(b)];
  return Object.keys(BOXES).every(k => same(k, p, q));
}
const same = (k, p, q) => Math.abs(p[k] - q[k]) <= (BOXES[k].ofStar ? 1e-3 : 1e-5) * Math.abs(q[k]);
