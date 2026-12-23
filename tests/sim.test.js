import test from 'node:test';
import assert from 'node:assert/strict';
import { Sim, G } from '../js/core/sim.js';

const one = (over = {}, m = 1e-6) => new Sim({ drag: false, dt: 0.01, ...over },
  [{ x: 1, y: 0, z: 0, m, vx: 0, vy: Math.sqrt(G * (1 + m)) / (1 + m), vz: 0 }]);

test('two-body orbit over 1000 periods', () => {
  const s = one();
  for (let i = 0; i < 100000; i++) s.step();
  const { a, e } = s.elements(0), d = s.diagnostics();
  assert.ok(Math.abs(a - 1) < 1e-5, `a=${a}`);
  assert.ok(e < 1e-4, `e=${e}`);
  assert.ok(Math.abs(d.dE) < 1e-7 && d.dL < 1e-9, JSON.stringify(d));
});

test('merger conserves mass and momentum', () => {
  const s = new Sim({ drag: false, collisionModel: 'merge' }, [
    { x: 1, m: 2e-6, vy: 6.3, vx: 0.1 }, { x: 1.0001, m: 1e-6, vy: 6.2, vz: 0.05 }]);
  const p = s.momentum();
  s.collide([[0, 1]]);
  assert.equal(s.n, 1);
  assert.ok(Math.abs(s.m[0] - 3e-6) < 1e-18);
  s.momentum().forEach((v, k) => assert.ok(Math.abs(v - p[k]) < 1e-18));
  const d = s.diagnostics();
  assert.ok(Math.abs(d.dE) < 1e-12 && d.dL < 1e-12);
});

test('crowded disk: mergers happen and mass is conserved', () => {
  const s = new Sim({ n: 200, seed: 3, radiusInflation: 300, drag: false });
  for (let i = 0; i < 2000; i++) s.step();
  const d = s.diagnostics();
  assert.ok(d.mergers > 0);
  assert.equal(s.n, 200 - d.mergers - d.accreted);
  assert.ok(Math.abs(d.diskMass + d.starMass - 1 - s.cfg.diskMass) < 1e-12);
  assert.ok(Math.abs(d.dE) < 1e-4 && d.dL < 1e-6, JSON.stringify(d));
});

test('drag causes inward drift and is bookkept', () => {
  const s = one({ drag: true, eta: 0.005, stopTime0: 50, gasTau: 1e9 });
  for (let i = 0; i < 10000; i++) s.step();
  assert.ok(s.elements(0).a < 0.995, `a=${s.elements(0).a}`);
  assert.ok(Math.abs(s.diagnostics().dE) < 1e-6);
});

test('same seed is deterministic, other seed differs', () => {
  const run = seed => { const s = new Sim({ n: 100, seed, radiusInflation: 200 }); for (let i = 0; i < 300; i++) s.step(); return JSON.stringify(s.serialize()); };
  assert.equal(run(7), run(7));
  assert.notEqual(run(7), run(8));
});

test('checkpoint round-trip continues identically', () => {
  const a = new Sim({ n: 100, seed: 5, radiusInflation: 200 });
  for (let i = 0; i < 300; i++) a.step();
  const b = Sim.deserialize(JSON.parse(JSON.stringify(a.serialize())));
  for (let i = 0; i < 300; i++) { a.step(); b.step(); }
  assert.deepEqual(b.serialize(), a.serialize());
  assert.throws(() => Sim.deserialize({ version: 1 }));
});
