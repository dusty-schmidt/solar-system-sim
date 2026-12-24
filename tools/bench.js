// Speed benchmark: time per step for fixed cases. Run it alone, before and after a change.
//   node tools/bench.js            all cases
//   node tools/bench.js giants     one case
// Results on the reference machine are kept in results/BENCH.md.
import { readFileSync } from 'node:fs';
import { Sim } from '../js/core/sim.js';
import { PRESETS } from '../js/core/params.js';

const heavy = PRESETS['heavy-disk'].config;
const saved = name => JSON.parse(readFileSync(new URL(`../tests/fixtures/${name}`, import.meta.url)));
const CASES = {
  'default-500': { make: () => new Sim({ n: 500, seed: 1 }), steps: 1500 },
  'default-2000': { make: () => new Sim({ n: 2000, seed: 1 }), steps: 250 },
  'heavy-500': { make: () => new Sim({ n: 500, seed: 1, ...heavy }), steps: 1500 },
  // 204 bodies with two gas giants: many close encounters.
  giants: { make: () => Sim.deserialize(saved('bench-giants.json')), steps: 3000 },
};
const CHUNKS = 5; // the median chunk is reported, which ignores a slow start and stray pauses

const names = process.argv.slice(2).length ? process.argv.slice(2) : Object.keys(CASES);
console.log('case           bodies   ms/step   sim-years/s');
for (const name of names) {
  const c = CASES[name];
  if (!c) throw new Error(`Unknown case ${name}; use ${Object.keys(CASES).join(', ')}`);
  const s = c.make(), n = s.n, per = Math.ceil(c.steps / CHUNKS), times = [];
  for (let k = 0; k < CHUNKS; k++) {
    const t0 = performance.now();
    for (let i = 0; i < per; i++) s.step();
    times.push((performance.now() - t0) / per);
  }
  const ms = times.sort((a, b) => a - b)[CHUNKS >> 1];
  console.log(`${name.padEnd(14)} ${String(n).padStart(6)} ${ms.toFixed(3).padStart(9)} ${(s.cfg.dt * 1000 / ms).toFixed(1).padStart(13)}`);
}
