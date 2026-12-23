import test from 'node:test';
import assert from 'node:assert/strict';
import { Sim, G, EARTH } from '../js/core/sim.js';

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
