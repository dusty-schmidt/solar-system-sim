// Detects touching pairs and applies the configured collision model (../collisions.js).
import { collisionModels } from '../collisions.js';
import { EARTH } from '../params.js';
import { TRACKED } from '../materials.js';
import { recordBounce, recordMerge } from './history.js';

// Swept test: closest approach along the straight chord of this step (prevents tunnelling).
function detect(s) {
  const { n, x, y, z, px, py, pz, m } = s, hits = [];
  const rad = new Float64Array(n), lo = new Float64Array(n), hi = new Float64Array(n);
  for (let i = 0; i < n; i++) rad[i] = s.radius(m[i]);
  for (let i = 0; i < n; i++) { lo[i] = Math.min(x[i], px[i]) - rad[i]; hi[i] = Math.max(x[i], px[i]) + rad[i]; }
  const order = Array.from({ length: n }, (_, i) => i).sort((a, b) => lo[a] - lo[b] || a - b);
  for (let a = 0; a < n; a++) {
    const i = order[a];
    for (let b = a + 1; b < n && lo[order[b]] <= hi[i]; b++) {
      const j = order[b];
      const ax = px[j] - px[i], ay = py[j] - py[i], az = pz[j] - pz[i];
      const bx = x[j] - x[i] - ax, by = y[j] - y[i] - ay, bz = z[j] - z[i] - az;
      const bb = bx * bx + by * by + bz * bz;
      const t = bb > 0 ? Math.min(1, Math.max(0, -(ax * bx + ay * by + az * bz) / bb)) : 0;
      if ((ax + t * bx) ** 2 + (ay + t * by) ** 2 + (az + t * bz) ** 2 < (rad[i] + rad[j]) ** 2) hits.push([Math.min(i, j), Math.max(i, j)]);
    }
  }
  return hits.sort((a, b) => a[0] - b[0] || a[1] - b[1]);
}

function merge(s, a, b, dead) {
  const [i, j] = s.m[a] >= s.m[b] ? [a, b] : [b, a];
  const M = s.m[i] + s.m[j], wi = s.m[i] / M, wj = s.m[j] / M;
  if (s.isBig(i, j)) s.event(`Big impact: #${s.id[j]} merged into #${s.id[i]}, now ${+(M / EARTH).toPrecision(2)} Earth masses`);
  for (const k of ['x', 'y', 'z', 'vx', 'vy', 'vz']) s[k][i] = wi * s[k][i] + wj * s[k][j];
  s.record({ t: s.t, kind: 'merge', into: s.id[i], from: s.id[j], mass: M });
  recordMerge(s, i, j);
  for (const k of TRACKED) s[k][i] += s[k][j];
  s.m[i] = M; s.ice[i] += s.ice[j]; s.gas[i] += s.gas[j]; dead.add(j); s.mergers++;
}

// Momentum-conserving bounce: the normal relative velocity is reversed and damped.
function hitAndRun(s, i, j, o) {
  s.state.collisions.hitRuns++;
  recordBounce(s, i, j);
  s.record({ t: s.t, kind: 'hitrun', into: s.id[i], from: s.id[j] });
  if (s.isBig(i, j)) s.event(`Big impact: #${s.id[i]} and #${s.id[j]} grazed and flew apart`);
  if (!o.normal) return; // already passed each other within this step
  const M = s.m[i] + s.m[j], J = (1 + s.cfg.restitution) * o.vn;
  ['vx', 'vy', 'vz'].forEach((k, d) => {
    s[k][i] += s.m[j] / M * J * o.normal[d];
    s[k][j] -= s.m[i] / M * J * o.normal[d];
  });
}

export function collide(s, hits) {
  const model = collisionModels[s.cfg.collisionModel];
  if (!model) throw new Error(`Unknown collision model: ${s.cfg.collisionModel}`);
  s.account('collisions', () => {
    const dead = new Set();
    for (const [a, b] of hits) {
      if (dead.has(a) || dead.has(b)) continue;
      const o = model.resolve(s, a, b);
      if (o.apply) o.apply(s, a, b, dead); // custom outcomes, e.g. fragmentation
      else if (o.type === 'merge') merge(s, a, b, dead);
      else if (o.type === 'hit-and-run') hitAndRun(s, a, b, o);
    }
    s.compact(dead);
  });
}

export default {
  name: 'collisions',
  phase: 'drift',
  init: () => ({ hitRuns: 0 }),
  step(s) { const hits = detect(s); if (hits.length) collide(s, hits); },
  diagnostics: s => ({ hitRuns: s.state.collisions.hitRuns }),
};
