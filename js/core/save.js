// Versioned save format. MIGRATIONS[v] turns a version v save into version v+1.
import { TRACKED, splitSolids } from './materials.js';
import { matterAt } from './particles.js';
import { defaults } from './params.js';
export const VERSION = 9;

export const MIGRATIONS = {
  // v1: no composition or gas. Bodies are plain solids and keep perfect merging.
  1: o => {
    const d = defaults(), cfg = { collisionModel: 'merge', rOut: 2.5, gasTau: 1000, gasDiskMass: 0.01, ...o.cfg };
    return { ...o, version: 2, cfg, ice: o.m.map(() => 0), gas: o.m.map(() => 0),
      lost: { gas: [0, 0, 0, 0], ...o.lost }, events: [], hitRuns: 0, gasTaken: 0, flags: {},
      gasLeft: (cfg.gasDiskMass ?? d.gasDiskMass) * Math.exp(-o.t / (cfg.gasTau ?? d.gasTau)) };
  },
  // v2: process state was stored in top-level fields.
  2: ({ hitRuns, gasLeft, gasTaken, flags, lost, ...o }) => ({
    ...o, version: 3,
    lost: { drag: lost.drag, collisions: lost.merge, star: lost.star, gas: lost.gas },
    state: { collisions: { hitRuns }, gas: { left: gasLeft, taken: gasTaken, core: !!flags.core, giant: !!flags.giant } },
  }),
  // v3: no close-encounter integration. Old runs keep the physics they were made with.
  3: o => ({ ...o, version: 4, cfg: { encounterMass: 1000, ...o.cfg } }),
  // v4: no materials or history. Rock gets the average mix and ice is water (170 K); history starts at this point.
  4: o => {
    const parts = o.m.map((m, i) => splitSolids(m - o.gas[i] - o.ice[i], o.ice[i], 170));
    return { ...o, version: 5, ...Object.fromEntries(TRACKED.map(k => [k, parts.map(p => p[k])])),
      state: { ...o.state, history: { since: o.t, estimated: true } } };
  },
  // v5: gas was available everywhere, at any distance from the star.
  5: o => ({ ...o, version: 6, cfg: { gasExtent: 0, ...o.cfg } }),
  // v6: no light particles.
  6: o => ({ ...o, version: 7, particles: { mass: 0, hitBody: 0, hitStar: 0, x: [], y: [], z: [], vx: [], vy: [], vz: [], born: [] } }),
  // v7: light particles were points of equal mass that did not clump.
  7: ({ particles: { mass, ...p }, ...o }) => {
    const parts = p.born.map(r => matterAt(r, mass, o.cfg));
    return { ...o, version: 8, cfg: { clumping: false, ...o.cfg }, particles: { ...p, promoted: 0, bodies: 0, count: p.born.map(() => 1),
      ...Object.fromEntries(['m', 'ice', ...TRACKED].map(k => [k, parts.map(q => q[k])])) } };
  },
  // v8: all starting bodies had the same mass.
  8: o => ({ ...o, version: 9, cfg: { sizeRange: 1, ...o.cfg } }),
};

export function migrate(save) {
  let o = save;
  if (!Number.isInteger(o?.version) || o.version < 1 || o.version > VERSION || !Array.isArray(o.m)) throw new Error('Unsupported snapshot');
  while (o.version < VERSION) o = MIGRATIONS[o.version](o);
  return o;
}
