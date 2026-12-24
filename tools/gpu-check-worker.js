// One simulation of gpu-check.html.
import { Sim, EARTH } from '../js/core/sim.js';
import { GpuGravity } from '../js/core/gravity-gpu.js';
import { parseArgs } from './args.js';

const q = new URLSearchParams(location.search), any = q.get('any'), wall = Number(q.get('wall') ?? 3600);
q.delete('any'); q.delete('wall');
const { cfg, years = 10 } = parseArgs([...q].map(([k, v]) => `--${k}=${v}`)), s = new Sim(cfg);
const gpu = await GpuGravity.create({ anyAdapter: !!any });
if (!gpu) throw new Error('No graphics card');

// The pulls on every body, compared with the processor's: largest and median relative difference.
async function difference() {
  await gpu.accelerations(s);
  const got = ['ax', 'ay', 'az'].map(k => s[k].slice());
  s.forces();
  const d = Array.from(s.m, (_, i) => Math.hypot(s.ax[i] - got[0][i], s.ay[i] - got[1][i], s.az[i] - got[2][i]) / Math.hypot(s.ax[i], s.ay[i], s.az[i])).sort((a, b) => a - b);
  return `${s.n} pulls differ from the processor's by ${d[d.length >> 1].toExponential(1)} (median), ${d.at(-1).toExponential(1)} (largest)`;
}
postMessage(`${gpu.name}: ${await difference()}`);
const t0 = performance.now();
let max = 0, last = t0;
while (s.t < years - s.cfg.dt / 2 && performance.now() - t0 < 1000 * wall) {
  await s.stepOn(gpu);
  if (gpu.failed) throw new Error(gpu.failed);
  if (s.steps % 100) continue;
  max = Math.max(max, Math.abs(s.diagnostics().dE));
  if (performance.now() - last > 60000) { last = performance.now(); postMessage(`year ${s.t.toFixed(0)}`); }
}
const d = s.diagnostics();
postMessage(JSON.stringify({ years: +s.t.toFixed(0), bodies: d.n, mergers: d.mergers, hitRuns: d.hitRuns, largestEarth: +d.largestEarth.toPrecision(3), giants: d.giants,
  dE: +d.dE.toExponential(2), max_dE: +max.toExponential(2), dL: +d.dL.toExponential(2), msPerStep: +((performance.now() - t0) / s.steps).toFixed(2) }));
postMessage(await difference());
postMessage('end');
