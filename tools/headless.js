// usage: node tools/headless.js [years] [n] [seed] [solid disk mass in Earths]
import { Sim } from '../js/core/sim.js';
const [years = 3000, n = 500, seed = 1, solidEarths = 0] = process.argv.slice(2).map(Number);
const s = new Sim({ n, seed, ...(solidEarths && { diskMass: solidEarths / 332946 }) }), t0 = performance.now();
let next = 0;
const report = () => console.log(JSON.stringify({ ...s.diagnostics(), wall_s: +((performance.now() - t0) / 1000).toFixed(1) }));
while (s.t < years - s.cfg.dt / 2) { if (s.t >= next) { report(); next += years / 10; } s.step(); }
report();
