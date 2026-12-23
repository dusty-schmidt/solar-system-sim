// Versioned save format. MIGRATIONS[v] turns a version v save into version v+1.
import { defaults } from './params.js';
export const VERSION = 4;

export const MIGRATIONS = {
  // v1: no composition or gas. Bodies are plain solids and keep perfect merging.
  1: o => {
    const d = defaults(), cfg = { collisionModel: 'merge', rOut: 2.5, ...o.cfg };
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
};

export function migrate(save) {
  let o = save;
  if (!Number.isInteger(o?.version) || o.version < 1 || o.version > VERSION || !Array.isArray(o.m)) throw new Error('Unsupported snapshot');
  while (o.version < VERSION) o = MIGRATIONS[o.version](o);
  return o;
}
