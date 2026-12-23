import test from 'node:test';
import assert from 'node:assert/strict';
import { Sim, G, EARTH } from '../js/core/sim.js';
import { gasIsolationMass } from '../js/core/processes/gas.js';
import { classify } from '../js/core/collisions.js';

const sum = a => a.reduce((x, y) => x + y, 0);
const near = (a, b, tol) => assert.ok(Math.abs(a - b) <= tol, `${a} != ${b}`);

test('snow line: ice only beyond it, denser solids outside, total mass unchanged', () => {
  const s = new Sim({ n: 2000, rOut: 4.5 }), c = s.cfg;
  let inner = 0, outer = 0;
  for (let i = 0; i < s.n; i++) {
    const r = Math.hypot(s.x[i], s.y[i]), out = r >= c.iceLine;
    near(s.ice[i], out ? s.m[i] * c.iceFraction : 0, 1e-18);
    out ? outer++ : inner++;
  }
  near(sum(s.m), c.diskMass, 1e-15);
  near((outer / (c.rOut - c.iceLine)) / (inner / (c.iceLine - c.rIn)), c.iceBoost, 0.3);
});

test('composition is conserved through mergers', () => {
  const s = new Sim({ n: 300, radiusInflation: 300, rIn: 2, rOut: 3.4 });
  const ice = sum(s.ice);
  for (let i = 0; i < 1500; i++) s.step();
  assert.ok(s.mergers > 0 && s.accreted === 0);
  near(sum(s.ice), ice, 1e-18);
  near(sum(s.m), s.cfg.diskMass, 1e-15);
});

const core = (over = {}) => new Sim({ drag: false, gasKH: 50, ...over },
  [{ x: 5, y: 0, m: 15 * EARTH, vx: 0, vy: Math.sqrt(G / 5) }]);

test('gas accretion: mass budget, limit and diagnostics', () => {
  const s = core(), m = s.m[0];
  for (let i = 0; i < 20000; i++) s.step();
  const d = s.diagnostics();
  assert.ok(s.gas[0] > 0.5 * s.m[0], 'became a giant');
  near(s.m[0], m + s.state.gas.taken, 1e-15);
  near(s.gas[0], s.state.gas.taken, 1e-15);
  assert.ok(s.m[0] <= s.cfg.maxPlanet * (1 + 1e-12));
  assert.ok(Math.abs(d.dE) < 1e-4 && d.dL < 1e-6, JSON.stringify(d));
  assert.ok(s.lost.gas[3] > 0, 'angular momentum gained is booked');
  assert.ok(s.events.some(e => e.text.startsWith('First gas giant')));
});

test('gas accretion cannot exceed the remaining gas; small cores get none', () => {
  const s = core({ gasDiskMass: 1e-5, gasExtent: 0 });
  for (let i = 0; i < 5000; i++) s.step();
  assert.ok(s.state.gas.taken <= 1e-5 && s.state.gas.taken > 0);
  const small = core({ critCore: 20 * EARTH });
  for (let i = 0; i < 1000; i++) small.step();
  assert.equal(small.state.gas.taken, 0);
});

test('outcome rule', () => {
  assert.equal(classify(2, 0.2, 0.5, 1.2), 'merge');       // fast, head-on
  assert.equal(classify(2, 0.9, 0.5, 1.2), 'hit-and-run'); // fast, grazing
  assert.equal(classify(0.1, 0.9, 0.5, 1.2), 'merge');     // slow, grazing
});

// Two equal bodies about to touch, offset sideways by b*(R1+R2), closing at speed v.
function pair(b, v) {
  const m = 1e-7, s = new Sim({ drag: false }, [{ x: 1, m, vy: 6 }, { x: 1, m, vy: 6 }]);
  const R = 2 * s.radius(m), dx = R * Math.sqrt(1 - b * b) * 0.9;
  s.x[1] = 1 + dx; s.y[1] = b * R; s.vx[1] = -v;
  s.px.set(s.x); s.py.set(s.y); s.px[1] = 1 + dx + v * 0.001;
  s.initial = s.totals(); // baseline after placing the bodies
  return s;
}
test('grazing fast impact bounces, conserving mass and momentum, and does not repeat', () => {
  const s = pair(0.9, 2), p = s.momentum(), v = s.vx[1];
  s.collide([[0, 1]]);
  assert.equal(s.n, 2); assert.equal(s.state.collisions.hitRuns, 1);
  assert.ok(s.vx[1] > v);
  s.momentum().forEach((q, k) => near(q, p[k], 1e-20));
  near(sum(s.m), 2e-7, 1e-20);
  const d = s.diagnostics();
  assert.ok(Math.abs(d.dE) < 1e-12 && d.dL < 1e-12);
});
test('head-on impact merges', () => {
  const s = pair(0, 2);
  s.collide([[0, 1]]);
  assert.equal(s.n, 1); assert.equal(s.mergers, 1);
});

test('version 1 checkpoint loads with defaults for new fields', () => {
  const o = new Sim({ n: 50 }).serialize();
  o.version = 1;
  delete o.state;
  o.lost.merge = o.lost.collisions; delete o.lost.collisions;
  for (const k of ['ice', 'gas', 'events', 'hitRuns', 'gasLeft', 'gasTaken', 'flags']) delete o[k];
  for (const k of ['collisionModel', 'rOut', 'iceLine', 'gasAccretion']) delete o.cfg[k];
  delete o.lost.gas;
  const s = Sim.deserialize(JSON.parse(JSON.stringify(o)));
  for (let i = 0; i < 100; i++) s.step();
  assert.equal(s.cfg.collisionModel, 'merge');
  assert.equal(sum(s.ice) + sum(s.gas), 0);
  assert.ok(Number.isFinite(s.diagnostics().dE));
});

test('gas supply limits planets near the star, but not far out', () => {
  const at = r => gasIsolationMass(r, 0.01, 1, 30) / EARTH;
  assert.ok(at(1) > 15 && at(1) < 25 && at(5.2) > 200);
  near(at(4) / at(1), 8, 1e-9); // grows as r^1.5
  assert.equal(gasIsolationMass(1, 0.01, 1, 0), Infinity);
  const grow = a => { const s = new Sim({ drag: false, gasKH: 50, gasTau: 1e6 }, [{ x: a, m: 15 * EARTH, vy: Math.sqrt(G / a) }]); for (let i = 0; i < 20000; i++) s.step(); return s.m[0] / EARTH; };
  assert.ok(grow(1) < 25 && grow(8) > 300);
});
