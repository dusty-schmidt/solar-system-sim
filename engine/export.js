// Writes a starting disk for the trial engine, and compares its results with those of js/core.
//   node engine/export.js start --n=10000 start.bin
//   node engine/export.js run --steps=100 start.bin end.bin      the same run with js/core on one processor core
//   node engine/export.js compare a.bin b.bin
import { readFileSync, writeFileSync } from 'node:fs';
import { makeDisk } from '../js/core/disk.js';
import { EARTH, makeConfig, startMass } from '../js/core/params.js';
import { Sim } from '../js/core/sim.js';

const KEYS = ['x', 'y', 'z', 'vx', 'vy', 'vz', 'm', 'id'];
const [mode, ...rest] = process.argv.slice(2), files = rest.filter(a => !a.startsWith('--'));
const opt = (k, d) => Number(rest.find(a => a.startsWith(`--${k}=`))?.split('=')[1] ?? d);
const read = f => { const b = readFileSync(f); return new Float64Array(b.buffer.slice(b.byteOffset, b.byteOffset + b.length)); };
const bodies = d => Array.from({ length: d[0] }, (_, i) => Object.fromEntries(KEYS.map((k, q) => [k, d[4 + 8 * i + q]])));
const write = (f, head, list) => writeFileSync(f, new Uint8Array(Float64Array.from([list.length, ...head, ...list.flatMap(b => KEYS.map(k => b[k]))]).buffer));

if (mode === 'start') {
  const c = makeConfig({ n: opt('n', 10000), seed: opt('seed', 1), diskMass: opt('diskEarths', 30) * EARTH, rIn: opt('rIn', 0.5), rOut: opt('rOut', 12) });
  write(files[0], [c.starMass, startMass(c), 0], makeDisk(c));
} else if (mode === 'run') {
  const d = read(files[0]), s = new Sim({ n: d[0] }, bodies(d));
  s.m0 = d[2];
  for (let k = opt('steps', 100); k > 0; k--) s.step();
  const g = s.diagnostics();
  console.log(`js/core: t ${s.t.toFixed(2)} yr, ${s.n} bodies left, ${s.mergers} mergers, ${g.hitRuns} bounces, ${s.accreted} into the star, dE/E ${g.dE.toExponential(2)}, dL/L ${g.dL.toExponential(2)}`);
  write(files[1], [s.M, s.m0, s.t], Array.from(s.id, (_, i) => Object.fromEntries(KEYS.map(k => [k, s[k][i]]))));
} else {
  const [a, b] = files.map(f => new Map(bodies(read(f)).map(q => [q.id, q])));
  const both = [...a.keys()].filter(k => b.has(k)), off = both.map(k => Math.hypot(...['x', 'y', 'z'].map(q => a.get(k)[q] - b.get(k)[q]))).sort((p, q) => p - q);
  console.log(`${a.size} and ${b.size} bodies, ${both.length} in both; position differences (AU): median ${off[off.length >> 1].toExponential(1)}, 99% ${off[Math.floor(0.99 * off.length)].toExponential(1)}, largest ${off.at(-1).toExponential(1)}`);
}
