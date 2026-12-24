// Fixed-seed reference results. `node tools/reference.js [case ...]` compares; --write records all cases.
// Counts must be equal and dE, dL, gasTaken must agree within TOL. A different state hash alone is only
// reported: Math functions round differently between V8 versions (seen between Node 22 and Node 26).
import { Worker, isMainThread, parentPort, workerData } from 'node:worker_threads';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { Sim, G, EARTH } from '../js/core/sim.js';
import { PRESETS } from '../js/core/params.js';

const core = [{ x: 5, y: 0, m: 15 * EARTH, vx: 0, vy: Math.sqrt(G / 5) }];
// The narrow disk these cases were first recorded with; its crowding exercises bounces, the star and gas.
const narrow = { sizeRange: 1, rOut: 4.5, diskMass: 1.5e-5, gasTau: 1000, gasDiskMass: 0.01, gasExtent: 0 };
export const CASES = {
  default: [{ ...narrow, n: 500, seed: 1 }, 20000],
  seed2: [{ ...narrow, n: 200, seed: 2 }, 20000],
  heavy: [{ ...narrow, n: 300, seed: 3, diskMass: 60 * EARTH }, 20000],
  gas: [{ ...narrow, drag: true, gasKH: 50 }, 20000, core],
  gasDisk: [{ ...narrow, n: 100, seed: 4, diskMass: 200 * EARTH, critCore: 3 * EARTH, radiusInflation: 200 }, 5000],
  bounce: [{ ...narrow, n: 300, seed: 5, radiusInflation: 300, hitRunSpeed: 1.001 }, 5000],
  star: [{ ...narrow, n: 100, seed: 6, rIn: 0.11, stopTime0: 5 }, 5000],
  wide: [{ sizeRange: 1, n: 150, seed: 7, ...PRESETS['heavy-disk'].config, critCore: 3 * EARTH, radiusInflation: 300 }, 20000],
  light: [{ sizeRange: 1, n: 100, seed: 8, ...PRESETS['heavy-disk'].config, radiusInflation: 100, particles: 500, particleShare: 0 }, 3000],
  fed: [{ sizeRange: 1, n: 100, seed: 8, ...PRESETS['heavy-disk'].config, radiusInflation: 100, particles: 500 }, 3000],
};
export function run([cfg, steps, bodies]) {
  const s = new Sim(cfg, bodies && structuredClone(bodies));
  for (let i = 0; i < steps; i++) s.step();
  const h = createHash('sha256');
  for (const k of ['x', 'y', 'z', 'vx', 'vy', 'vz', 'm', 'id', 'ice', 'gas']) h.update(Buffer.from(Float64Array.from(s[k]).buffer));
  for (const k of s.particles.n ? ['x', 'y', 'z', 'vx', 'vy', 'vz'] : []) h.update(Buffer.from(Float64Array.from(s.particles[k]).buffer));
  const d = s.diagnostics();
  return { hash: h.digest('hex'), n: d.n, mergers: d.mergers, hitRuns: d.hitRuns, accreted: d.accreted, gasTaken: d.gasTaken, dE: d.dE, dL: d.dL,
    ...(cfg.particles && { particles: d.particles, particlesHitBody: d.particlesHitBody, particlesHitStar: d.particlesHitStar }) };
}
const TOL = 1e-10, FLOATS = ['gasTaken', 'dE', 'dL'];
export function compare(want, got) {
  const bad = Object.keys(want).filter(k => k !== 'hash' && (FLOATS.includes(k) ? !(Math.abs(got[k] - want[k]) <= TOL) : got[k] !== want[k]));
  return bad.length ? 'DIFF' : got.hash === want.hash ? 'MATCH' : 'MATCH (state differs by rounding)';
}
const inWorker = name => new Promise((resolve, reject) => {
  const w = new Worker(new URL(import.meta.url), { workerData: { referenceCase: name } });
  w.once('message', resolve); w.once('error', reject);
});
if (!isMainThread && workerData?.referenceCase) parentPort.postMessage(run(CASES[workerData.referenceCase]));
else if (isMainThread && process.argv[1]?.endsWith('reference.js')) {
  const file = new URL('../tests/reference.json', import.meta.url), args = process.argv.slice(2), write = args.includes('--write');
  const names = write || !args.length ? Object.keys(CASES) : args;
  for (const k of names) if (!CASES[k]) throw new Error(`Unknown case ${k}; use ${Object.keys(CASES).join(', ')}`);
  const got = Object.fromEntries(await Promise.all(names.map(async k => [k, await inWorker(k)])));
  if (write) { writeFileSync(file, JSON.stringify(got, null, 1)); console.log(got); }
  else {
    const want = JSON.parse(readFileSync(file));
    for (const k of names) {
      const r = compare(want[k], got[k]);
      console.log(k, r);
      if (r === 'DIFF') { console.log(' want', want[k], '\n got ', got[k]); process.exitCode = 1; }
    }
  }
}
