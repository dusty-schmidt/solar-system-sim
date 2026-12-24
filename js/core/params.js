// Single source of truth for parameters. kind: 'assumption' (chosen, not derived or fitted),
// 'numerical' (accuracy/cost setting), 'setup' (scenario choice). None is fitted to published data.
export const EARTH = 1 / 332946; // solar masses
export const G = 4 * Math.PI ** 2; // AU^3 / (Msun yr^2)

const num = (key, def, min, max, units, kind, desc) => ({ key, type: 'number', default: def, min, max, units, kind, desc });
const bool = (key, def, kind, desc) => ({ key, type: 'boolean', default: def, units: '', kind, desc });
const str = (key, def, kind, desc) => ({ key, type: 'string', default: def, units: '', kind, desc });

const GAS_TO_SOLIDS = 100; // usual ratio for young disks
const DISK = 30 * EARTH;

export const SCHEMA = [
  num('seed', 1, -2147483648, 4294967295, '', 'setup', 'random seed of the initial disk'),
  num('n', 2500, 1, 50000, 'bodies', 'setup', 'initial planetesimal count (UI allows 10000)'),
  num('sizeRange', 100, 1, 1e6, 'x', 'assumption', 'mass of the heaviest starting body over the lightest; 1 = all equal'),
  num('sizeSlope', 1.6, 0, 4, '', 'assumption', 'number of starting bodies per unit of mass falls as mass^-sizeSlope'),
  num('particles', 0, 0, 20000, 'particles', 'setup', 'light particles that feel the bodies but not each other (UI allows 5000)'),
  num('particleShare', 0.5, 0, 0.99, '', 'assumption', 'share of diskMass that starts in the light particles, if there are any'),
  bool('clumping', true, 'setup', 'light particles that touch merge, and clumps become full bodies while there are fewer than n'),
  num('particleIn', 0.5, 0.05, 1000, 'AU', 'setup', 'inner edge of the light particles; follows rIn unless given'),
  num('particleOut', 12, 0.1, 1000, 'AU', 'setup', 'outer edge of the light particles; follows rOut unless given'),
  num('starMass', 1, 0.05, 20, 'Msun', 'setup', 'initial star mass'),
  num('diskMass', DISK, 1e-9, 0.05, 'Msun', 'assumption', 'total solid mass'),
  num('rIn', 0.5, 0.05, 100, 'AU', 'assumption', 'disk inner edge'),
  num('rOut', 12, 0.1, 200, 'AU', 'assumption', 'disk outer edge'),
  num('dt', 0.01, 1e-5, 1, 'yr', 'numerical', 'time step; follows starMass unless given'),
  num('radiusInflation', 50, 1, 5000, 'x', 'assumption', 'collision radius multiplier; speeds up growth'),
  num('softening', 1e-4, 0, 0.1, 'AU', 'numerical', 'Plummer softening'),
  num('accreteRadius', 0.1, 0, 10, 'AU', 'numerical', 'bodies inside this join the star'),
  bool('drag', true, 'setup', 'enable gas drag'),
  num('eta', 0.002, 0, 0.5, '', 'assumption', 'gas speed is (1-eta) v_Kepler'),
  num('stopTime0', 2000, 1e-3, 1e12, 'yr', 'assumption', 'drag stopping time of an initial body at 1 AU'),
  num('gasPower', 1.5, 0, 5, '', 'assumption', 'radial exponent of stopping time'),
  num('gasTau', 3000, 1, 1e12, 'yr', 'assumption', 'gas dissipation e-folding time'),
  num('encounterMass', 0, 0, 1000, 'Msun', 'numerical', 'pairs at least this heavy (combined) get close-encounter integration; 0 = all pairs, 1000 = off'),
  str('solver', 'direct', 'numerical', 'gravity solver module'),
  str('collisionModel', 'outcomes', 'setup', 'collision module'),
  num('iceLine', 2.7, 0.1, 100, 'AU', 'assumption', 'snow line radius; follows starMass unless given'),
  num('iceBoost', 3, 0.1, 20, 'x', 'assumption', 'solid density jump at the snow line'),
  num('iceFraction', 0.5, 0, 1, '', 'assumption', 'ice mass fraction beyond the snow line'),
  bool('gasAccretion', true, 'setup', 'enable gas accretion'),
  num('critCore', 10 * EARTH, 0.01 * EARTH, 1000 * EARTH, 'Msun', 'assumption', 'core mass that starts gas accretion'),
  num('gasDiskMass', GAS_TO_SOLIDS * DISK, 0, 0.5, 'Msun', 'assumption', 'H/He reservoir; follows diskMass unless given'),
  num('gasKH', 500, 1, 1e9, 'yr', 'assumption', 'envelope e-folding time at critCore (compressed)'),
  num('maxPlanet', 318 * EARTH, EARTH, 0.1, 'Msun', 'assumption', 'gas growth stops here (crude gap limit)'),
  num('gasExtent', 30, 0, 1000, 'AU', 'assumption', 'outer radius of the gas; sets how much is near a planet. 0 = gas is available everywhere'),
  num('hitRunSpeed', 1.2, 1, 10, 'v_esc', 'assumption', 'hit-and-run speed threshold'),
  num('restitution', 0.5, 0, 1, '', 'assumption', 'normal velocity kept after a bounce'),
];

export const defaults = () => Object.fromEntries(SCHEMA.map(p => [p.key, p.default]));

// Settings that follow from another one unless they are given too.
// - Light particles start where the bodies do.
// - Gas goes with the solids, at the usual ratio.
// - Snow line 2.7 AU (M/Msun)^2 (ASSUMPTION: luminosity ~ M^4 and a thin disk; newer models, e.g. arXiv:0710.1065, find a
//   weaker dependence), and a shorter step for heavier stars so that every orbit keeps the same number of steps.
const param = key => SCHEMA.find(p => p.key === key);
const inRange = (key, v) => Math.min(param(key).max, Math.max(param(key).min, v));
const FOLLOWS = {
  particleIn: c => c.rIn,
  particleOut: c => c.rOut,
  gasDiskMass: c => inRange('gasDiskMass', GAS_TO_SOLIDS * c.diskMass),
  iceLine: c => inRange('iceLine', param('iceLine').default * c.starMass ** 2),
  dt: c => param('dt').default / Math.sqrt(Math.max(1, c.starMass)),
};

// Full config from partial input; unknown keys and out-of-range values throw. `extra` holds the parameters of
// processes that are not built in.
export function makeConfig(input = {}, extra = []) {
  const schema = [...SCHEMA, ...extra];
  for (const [k, v] of Object.entries(input)) {
    const p = schema.find(q => q.key === k);
    if (!p) throw new Error(`Unknown parameter: ${k}`);
    if (typeof v !== p.type || (p.type === 'number' && !(v >= p.min && v <= p.max))) throw new Error(`Bad value for ${k}: ${v}`);
  }
  const cfg = { ...Object.fromEntries(schema.map(p => [p.key, p.default])), ...input };
  for (const [k, follow] of Object.entries(FOLLOWS)) if (!(k in input)) cfg[k] = follow(cfg);
  return cfg;
}

// Starting points offered in the page and as --preset=name in the tools. Each lists only what differs from the defaults.
export const PRESETS = {
  default: { label: 'Default', config: {} },
  quick: { label: 'Quick look (few bodies)', config: { n: 300 } },
  'quick-giants': { label: 'Quick giants', config: { n: 300, diskMass: 400 * EARTH } },
  'heavy-disk': { label: 'Heavy disk', config: { diskMass: 240 * EARTH } },
  equal: { label: 'Equal bodies', config: { sizeRange: 1 } },
  rubble: { label: 'Light particles', config: { n: 500, particles: 2000 } },
  'small-star': { label: 'Small star', config: { starMass: 0.5 } },
  'big-star': { label: 'Big star', config: { starMass: 2 } },
  'graphics-card': { label: 'Graphics card test (10,000 bodies)', config: { n: 10000 } },
};
// Average mass of a starting body: the solids that are not in light particles, over the number of bodies.
export const particleMass = c => c.particles ? c.diskMass * c.particleShare / c.particles : 0;
export const startMass = c => c.diskMass * (c.particles ? 1 - c.particleShare : 1) / c.n;
// Masses of all starting bodies, heaviest first. Their numbers follow dN/dm ~ m^-sizeSlope between two ends sizeRange apart:
// body i sits in the middle of the i-th of n equal shares of that distribution, and the sum is scaled to the solids.
export function startMasses(c) {
  const each = startMass(c);
  if (c.sizeRange === 1) return new Float64Array(c.n).fill(each);
  const p = 1 - c.sizeSlope, R = c.sizeRange;
  const w = Float64Array.from({ length: c.n }, (_, i) => { const u = 1 - (i + 0.5) / c.n; return Math.abs(p) < 1e-9 ? R ** u : (1 + u * (R ** p - 1)) ** (1 / p); });
  const scale = each * c.n / w.reduce((a, b) => a + b, 0);
  return w.map(v => v * scale);
}
// Clearly more than anything had at the start: 5 average starting bodies and twice the heaviest.
export const grownMass = (c, each = startMass(c)) => Math.max(5 * each, 2 * startMasses(c)[0]);
// A body counts as a planet once it has grown and has about Mercury's mass.
export const planetMass = cfg => Math.max(0.05 * EARTH, grownMass(cfg));
export const isBoosted = cfg => cfg.diskMass > SCHEMA.find(p => p.key === 'diskMass').default * 1.01;
