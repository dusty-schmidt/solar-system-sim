// Parameter sweep, one CSV row per run. Comma lists become sweep axes.
// node tools/experiment.js --years=30000 --diskEarths=5,60 --seed=1,2,3 --wall=480 --out=results/sweep.csv
import { Worker, isMainThread, parentPort, workerData } from 'node:worker_threads';
import { writeFileSync, appendFileSync, mkdirSync } from 'node:fs';
import { dirname } from 'node:path';
import { availableParallelism } from 'node:os';
import { Sim, EARTH } from '../js/core/sim.js';
import { parseArgs } from './args.js';

if (!isMainThread) {
  const { cfg, years, wall } = workerData, s = new Sim(cfg), t0 = performance.now();
  let giantAt = '', coreAt = '', last = t0, maxDE = 0;
  // distance:mass of every gas giant, e.g. 3.9:320;6.1:210 (AU, Earth masses)
  const giantList = () => Array.from(s.m.keys()).filter(i => s.gas[i] >= 0.5 * s.m[i]).map(i => [s.elements(i).a, s.m[i] / EARTH])
    .sort((p, q) => p[0] - q[0]).map(([a, m]) => `${a.toFixed(1)}:${m.toFixed(0)}`).join(';');
  const row = status => {
    const d = s.diagnostics();
    return { status, years_reached: s.t.toFixed(0), bodies: d.n, mergers: d.mergers, hit_runs: d.hitRuns, largest_earth: d.largestEarth.toPrecision(3),
      giants: d.giants, giant_au_earths: giantList(), first_core_yr: coreAt, first_giant_yr: giantAt, dE: d.dE.toExponential(2), max_dE: maxDE.toExponential(2), dL: d.dL.toExponential(2),
      wall_s: ((performance.now() - t0) / 1000).toFixed(0) };
  };
  while (s.t < years - s.cfg.dt / 2) {
    s.step();
    if (coreAt === '' && s.state.gas.core) coreAt = s.t.toFixed(0);
    if (giantAt === '' && s.state.gas.giant) giantAt = s.t.toFixed(0);
    if (s.steps % 100) continue;
    maxDE = Math.max(maxDE, Math.abs(s.diagnostics().dE)); // the final dE alone can hide a cancelled error
    const now = performance.now();
    if ((now - t0) / 1000 > wall) break;
    if (now - last > 30000) { last = now; parentPort.postMessage(row('running')); }
  }
  parentPort.postMessage(row(s.t >= years - s.cfg.dt ? 'complete' : 'wall-limit'));
} else {
  let wall = 480, out = 'results/sweep.csv', years = 5000, jobs = availableParallelism() - 2;
  const axes = {};
  for (const a of process.argv.slice(2)) {
    const [k, v] = a.slice(2).split('=');
    if (k === 'wall') wall = Number(v); else if (k === 'out') out = v; else if (k === 'years') years = Number(v);
    else if (k === 'jobs') jobs = Number(v); else axes[k] = v.split(',');
  }
  let runs = [{}];
  for (const [k, vs] of Object.entries(axes)) runs = runs.flatMap(r => vs.map(v => ({ ...r, [k]: v })));
  const queue = runs.map(r => ({ r, cfg: parseArgs(Object.entries(r).map(([k, v]) => `--${k}=${v}`)).cfg }));
  const cols = [...Object.keys(axes), 'status', 'years_reached', 'bodies', 'mergers', 'hit_runs', 'largest_earth', 'giants', 'giant_au_earths', 'first_core_yr', 'first_giant_yr', 'dE', 'max_dE', 'dL', 'wall_s'];
  mkdirSync(dirname(out), { recursive: true });
  writeFileSync(out, cols.join(',') + '\n');
  writeFileSync(out + '.progress', cols.join(',') + '\n');
  const next = () => {
    const job = queue.shift();
    if (!job) return;
    const w = new Worker(new URL(import.meta.url), { workerData: { cfg: job.cfg, years, wall } });
    w.on('message', m => {
      const row = { ...job.r, ...m }, line = cols.map(c => row[c]).join(',') + '\n';
      if (m.status === 'running') appendFileSync(out + '.progress', line); // survives a killed sweep
      else { appendFileSync(out, line); console.log(JSON.stringify(row)); }
    });
    w.on('error', e => { console.error(JSON.stringify(job.r), e.message); process.exitCode = 1; });
    w.on('exit', next);
  };
  for (let i = 0; i < Math.max(1, jobs); i++) next();
}
