// usage: node tools/headless.js [--years=3000] [--preset=heavy-disk] [--threads=8] [--anyParam=value ...]
// --threads: processor cores used for gravity (default 1). It changes the speed, not the results.
import { Sim } from '../js/core/sim.js';
import { parseArgs } from './args.js';
const { years = 3000, preset, cfg, threads } = parseArgs(process.argv.slice(2), ['threads']);
const s = new Sim(cfg, undefined, { threads: Number(threads ?? 1) }), t0 = performance.now();
if (preset) console.log(`preset: ${preset.label}`);
let next = 0;
const report = () => console.log(JSON.stringify({ ...s.diagnostics(), wall_s: +((performance.now() - t0) / 1000).toFixed(1) }));
while (s.t < years - s.cfg.dt / 2) { if (s.t >= next) { report(); next += years / 10; } s.step(); }
report();
