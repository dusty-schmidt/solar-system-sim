import test from 'node:test';
import assert from 'node:assert/strict';
import { Sim, G, EARTH } from '../js/core/sim.js';
import { forEachNearPair } from '../js/core/encounter.js';
import { SortedOrder } from '../js/core/sweep.js';

// Stated threshold: |dE/E0| < 1e-3 through repeated close passes of a giant.
const LIMIT = 1e-3;
const body = (a, ang, m) => ({ x: a * Math.cos(ang), y: a * Math.sin(ang), m, vx: -Math.sqrt(G / a) * Math.sin(ang), vy: Math.sqrt(G / a) * Math.cos(ang) });
function worst(cfg) {
  const s = new Sim({ drag: false, gasAccretion: false, radiusInflation: 1, ...cfg },
    [body(1, 0, 300 * EARTH), body(1.07, 0.5, 6 * EARTH), body(0.93, -0.6, 6 * EARTH)]);
  let w = 0;
  for (let i = 1; i <= 10000; i++) { s.step(); if (i % 100 === 0) w = Math.max(w, Math.abs(s.diagnostics().dE)); }
  return w;
}
test('close encounters with a giant stay within the drift limit', t => {
  const on = worst({}), off = worst({ encounterMass: 1000 });
  t.diagnostic(`worst |dE/E0| with hybrid ${on.toExponential(2)}, without ${off.toExponential(2)}`);
  assert.ok(on < LIMIT, `hybrid drift ${on}`);
  assert.ok(off > LIMIT, `setup no longer provokes the error: ${off}`);
});
test('the pair sweep misses no pair that can come close', () => {
  const s = new Sim({ n: 200, seed: 9, diskMass: 150 * EARTH, encounterMass: 0 }), h = 0.02;
  for (let i = 0; i < s.n; i++) { s.vx[i] *= 1 + 0.3 * Math.sin(i); s.vy[i] *= 1 + 0.3 * Math.cos(3 * i); }
  s.m[7] = 1500 * EARTH; s.m[50] = 318 * EARTH;
  for (const thr of [0, 1, 100]) {
    s.cfg.encounterMass = thr * EARTH;
    const got = new Set(), len = i => Math.hypot(s.x[i], s.y[i], s.z[i]);
    forEachNearPair(s, 1.2, h, new SortedOrder(), (i, j) => got.add(Math.min(i, j) * s.n + Math.max(i, j)));
    let want = 0;
    for (let i = 0; i < s.n; i++) for (let j = i + 1; j < s.n; j++) {
      if (s.m[i] + s.m[j] < s.cfg.encounterMass) continue;
      const d = ['x', 'y', 'z'].map(k => s[k][j] - s[k][i]), v = ['vx', 'vy', 'vz'].map(k => s[k][j] - s[k][i]);
      const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2], t = Math.min(h, Math.max(0, -dot(d, v) / dot(v, v)));
      const rc = 3 * Math.cbrt((s.m[i] + s.m[j]) / (3 * s.M)) * (len(i) + len(j)) / 2;
      if (Math.hypot(...d.map((q, k) => q + t * v[k])) >= 1.2 * rc) continue;
      want++; assert.ok(got.has(i * s.n + j), `missed ${i},${j} at threshold ${thr}`);
    }
    assert.ok(want > 0);
  }
});

test('the kept order sorts like a full sort, also after big changes', () => {
  const order = new SortedOrder(), key = new Float64Array(300);
  let seed = 1;
  const rand = () => (seed = seed * 16807 % 2147483647) / 2147483647;
  for (let round = 0; round < 40; round++) {
    const n = round < 30 ? 300 : 250; // bodies removed later on
    for (let i = 0; i < n; i++) key[i] = round % 10 === 9 ? rand() : round ? key[i] + 0.01 * (rand() - 0.5) : Math.floor(20 * rand()) / 20;
    const want = Array.from({ length: n }, (_, i) => i).sort((a, b) => key[a] - key[b] || a - b);
    assert.deepEqual(Array.from(order.sort(n, key)), want);
  }
});
