// Speed benchmark: time per step for fixed cases. Run it alone, before and after a change.
//   node tools/bench.js            all cases
//   node tools/bench.js giants     one case
//   node tools/bench.js --threads=8   gravity on 8 threads (the results of a run do not change)
// Results on the reference machine are kept in results/BENCH.md.
import { readFileSync } from 'node:fs';
import { Sim } from '../js/core/sim.js';
import { PRESETS } from '../js/core/params.js';

const heavy = PRESETS['heavy-disk'].config;
const saved = name => JSON.parse(readFileSync(new URL(`../tests/fixtures/${name}`, import.meta.url)));
const CASES = {
  'default-500': { make: threads => new Sim({ n: 500, seed: 1 }, undefined, { threads }), steps: 1500 },
  'default-2000': { make: threads => new Sim({ n: 2000, seed: 1 }, undefined, { threads }), steps: 250 },
  'heavy-500': { make: threads => new Sim({ n: 500, seed: 1, ...heavy }, undefined, { threads }), steps: 1500 },
  'light-2000': { make: threads => new Sim({ n: 500, seed: 1, particles: 2000 }, undefined, { threads }), steps: 500 },
  // A late system: few bodies, many light particles.
  'belt-5000': { make: threads => new Sim({ n: 20, seed: 1, particles: 5000 }, undefined, { threads }), steps: 500 },
  // 204 bodies with two gas giants: many close encounters.
  giants: { make: threads => Sim.deserialize(saved('bench-giants.json'), { threads }), steps: 3000 },
};
const CHUNKS = 5; // the median chunk is reported, which ignores a slow start and stray pauses

const args = process.argv.slice(2), threads = Number(args.find(a => a.startsWith('--threads='))?.slice(10) ?? 1);
const names = args.filter(a => !a.startsWith('--')).length ? args.filter(a => !a.startsWith('--')) : Object.keys(CASES);
console.log(`gravity threads: ${threads}`);
console.log('case           bodies   ms/step   sim-years/s');
for (const name of names) {
  const c = CASES[name];
  if (!c) throw new Error(`Unknown case ${name}; use ${Object.keys(CASES).join(', ')}`);
  const s = c.make(threads), n = s.n, per = Math.ceil(c.steps / CHUNKS), times = [];
  for (let k = 0; k < CHUNKS; k++) {
    const t0 = performance.now();
    for (let i = 0; i < per; i++) s.step();
    times.push((performance.now() - t0) / per);
  }
  const ms = times.sort((a, b) => a - b)[CHUNKS >> 1];
  console.log(`${name.padEnd(14)} ${String(n).padStart(6)} ${ms.toFixed(3).padStart(9)} ${(s.cfg.dt * 1000 / ms).toFixed(1).padStart(13)}`);
}
