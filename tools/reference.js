// Fixed-seed reference results. `node tools/reference.js --write` records; without it, compares.
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { Sim, G, EARTH } from '../js/core/sim.js';

const core = [{ x: 5, y: 0, m: 15 * EARTH, vx: 0, vy: Math.sqrt(G / 5) }];
export const CASES = {
  default: [{ n: 500, seed: 1 }, 20000],
  seed2: [{ n: 200, seed: 2 }, 20000],
  heavy: [{ n: 300, seed: 3, diskMass: 60 * EARTH }, 20000],
  gas: [{ drag: true, gasKH: 50 }, 20000, core],
  gasDisk: [{ n: 100, seed: 4, diskMass: 200 * EARTH, critCore: 3 * EARTH, radiusInflation: 200 }, 5000],
  bounce: [{ n: 300, seed: 5, radiusInflation: 300, hitRunSpeed: 1.001 }, 5000],
  star: [{ n: 100, seed: 6, rIn: 0.11, stopTime0: 5 }, 5000],
};
export function run([cfg, steps, bodies]) {
  const s = new Sim(cfg, bodies && structuredClone(bodies));
  for (let i = 0; i < steps; i++) s.step();
  const h = createHash('sha256');
  for (const k of ['x', 'y', 'z', 'vx', 'vy', 'vz', 'm', 'id', 'ice', 'gas']) h.update(Buffer.from(Float64Array.from(s[k]).buffer));
  const d = s.diagnostics();
  return { hash: h.digest('hex'), n: d.n, mergers: d.mergers, hitRuns: d.hitRuns, accreted: d.accreted, gasTaken: d.gasTaken, dE: d.dE, dL: d.dL };
}
if (process.argv[1].endsWith('reference.js')) {
  const file = new URL('../tests/reference.json', import.meta.url);
  const got = Object.fromEntries(Object.entries(CASES).map(([k, c]) => [k, run(c)]));
  if (process.argv[2] === '--write') { writeFileSync(file, JSON.stringify(got, null, 1)); console.log(got); }
  else {
    const want = JSON.parse(readFileSync(file));
    for (const k of Object.keys(CASES)) console.log(k, JSON.stringify(got[k]) === JSON.stringify(want[k]) ? 'MATCH' : 'DIFF ' + JSON.stringify([want[k], got[k]]));
  }
}
