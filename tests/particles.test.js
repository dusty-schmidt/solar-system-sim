import test from 'node:test';
import assert from 'node:assert/strict';
import { Sim, G, EARTH } from '../js/core/sim.js';

const steps = (s, n) => { for (let i = 0; i < n; i++) s.step(); return s; };
const circle = (a, ang, e = {}) => ({ x: a * Math.cos(ang), y: a * Math.sin(ang), vx: -Math.sqrt(G / a) * Math.sin(ang), vy: Math.sqrt(G / a) * Math.cos(ang), ...e });
const quiet = { drag: false, gasAccretion: false, radiusInflation: 1 };
const bodyState = s => ['x', 'y', 'z', 'vx', 'vy', 'vz', 'm', 'id'].map(k => s[k].join()).join('|') + JSON.stringify([s.lost, s.M]);
const particleState = s => JSON.stringify(s.particles.serialize());

test('light particles never change the bodies, not even by rounding', () => {
  // Crowded, with mergers, falls into the star, gas growth and drag.
  const cfg = { n: 120, seed: 4, rIn: 0.11, rOut: 4.5, diskMass: 200 * EARTH, critCore: 3 * EARTH, radiusInflation: 200, stopTime0: 1 };
  const without = steps(new Sim(cfg), 1500), wth = steps(new Sim({ ...cfg, particles: 400 }), 1500);
  assert.ok(without.mergers > 0 && without.accreted > 0 && without.state.gas.taken > 0);
  assert.equal(bodyState(wth), bodyState(without));
  assert.equal(wth.particles.n + wth.particles.hitBody + wth.particles.hitStar, 400);
  assert.ok(wth.particles.hitBody > 0);
});

test('a particle moves like a body of almost no mass, also through close encounters', t => {
  // The body goes through the tested body-body integrator, so this checks every part of the particle step.
  const planets = [circle(1, 0, { m: 300 * EARTH }), circle(1.6, 2, { m: 20 * EARTH })];
  const small = [circle(1.07, 0.5), circle(0.93, -0.6), circle(1.5, 1.7), circle(3, 1, { vz: 0.3 }), circle(1.02, 0.12), circle(0.985, -0.1), circle(1.61, 2.03)];
  const a = new Sim(quiet, [...planets, ...small.map(p => ({ ...p, m: 1e-25 }))]), b = new Sim(quiet, planets, { particles: small });
  let closest = Infinity, worst = 0;
  for (let i = 0; i < 300; i++) {
    a.step(); b.step();
    small.forEach((_, k) => {
      const p = b.particles, j = k + 2;
      worst = Math.max(worst, Math.hypot(a.x[j] - p.x[k], a.y[j] - p.y[k], a.z[j] - p.z[k]));
      for (const q of [0, 1]) closest = Math.min(closest, Math.hypot(b.x[q] - p.x[k], b.y[q] - p.y[k], b.z[q] - p.z[k]) / (b.elements(q).a * Math.cbrt(planets[q].m / 3)));
    });
  }
  t.diagnostic(`closest pass ${closest.toFixed(2)} Hill radii, largest difference ${worst.toExponential(1)} AU`);
  assert.ok(closest < 1, `no close encounter: ${closest}`);
  assert.ok(worst < 1e-6, `differs by ${worst} AU`);
});

test('the Jacobi constant holds next to a planet on a circular orbit', t => {
  const m = 100 * EARTH, w = Math.sqrt(G * (1 + m)), v = w / (1 + m);
  const small = Array.from({ length: 40 }, (_, k) => circle(0.8 + 0.01 * k, 1 + 0.13 * k)); // passes at all distances
  const s = new Sim(quiet, [{ x: 1, m, vy: v }], { particles: small }), e2 = s.cfg.softening ** 2;
  const jacobi = i => {
    const p = s.particles, f = m / (1 + m); // inertial frame: the star sits at -f times the planet's position
    const x = p.x[i] - f * s.x[0], y = p.y[i] - f * s.y[0];
    return 0.5 * (p.vx[i] ** 2 + p.vy[i] ** 2 + p.vz[i] ** 2) - G / Math.hypot(p.x[i], p.y[i], p.z[i])
      - G * m / Math.sqrt((p.x[i] - s.x[0]) ** 2 + (p.y[i] - s.y[0]) ** 2 + p.z[i] ** 2 + e2) - w * (x * p.vy[i] - y * p.vx[i]);
  };
  const first = small.map((_, i) => jacobi(i));
  let worst = 0;
  for (let k = 0; k < 3000 && s.particles.n === small.length; k++) { s.step(); if (k % 20 === 0) first.forEach((c, i) => { worst = Math.max(worst, Math.abs(jacobi(i) / c - 1)); }); }
  assert.equal(s.particles.n, small.length); // none removed, so the numbering held
  t.diagnostic(`largest relative change ${worst.toExponential(1)}`);
  assert.ok(worst < 1e-4, `changed by ${worst}`);
});

test('gravity on several threads gives exactly the same particles', () => {
  const run = threads => { const s = steps(new Sim({ n: 60, seed: 3, particles: 900, radiusInflation: 1000 }, undefined, { threads }), 60); assert.equal(!!s.pool, threads > 1); s.close(); return bodyState(s) + particleState(s); };
  const one = run(1);
  assert.equal(run(2), one);
  assert.equal(run(4), one);
});

test('a save keeps the particles and continues exactly', () => {
  const a = steps(new Sim({ n: 40, seed: 5, particles: 200, radiusInflation: 500 }), 200), b = Sim.deserialize(JSON.parse(JSON.stringify(a.serialize())));
  assert.equal(b.particles.n, a.particles.n);
  assert.equal(particleState(steps(b, 200)), particleState(steps(a, 200)));
  const bad = a.serialize();
  bad.particles.x.pop();
  assert.throws(() => Sim.deserialize(bad));
});

test('the search for near bodies misses nothing', () => {
  // The same run with every pair handed to the exact tests, as if there were no search.
  const make = () => {
    const s = new Sim({ n: 60, seed: 9, diskMass: 150 * EARTH, particles: 300, radiusInflation: 300 }), p = s.particles;
    for (let i = 0; i < p.n; i++) { p.vx[i] *= 1 + 0.5 * Math.sin(i); p.vy[i] *= 1 + 0.5 * Math.cos(3 * i); }
    s.m[7] = 1500 * EARTH;
    s.forces();
    return s;
  };
  const s = make(), all = make();
  all.particles.nearBodies = function (b, pad, fn) { for (let j = 0; j < b.n; j++) for (let i = 0; i < this.n; i++) fn(i, j); };
  steps(s, 300); steps(all, 300);
  assert.ok(s.particles.hitBody > 0);
  assert.equal(particleState(s), particleState(all));
});

test('falling into the star removes a particle, and a body falling in does not jolt the others', () => {
  const s = new Sim(quiet, [{ x: 0.09, y: 0.02, m: 1000 * EARTH }, circle(5, 2, { m: 300 * EARTH })], { particles: [circle(0.08, 4), circle(3, 1)] });
  // Where particle 1 is, seen from the centre of mass.
  const place = () => { const p = s.particles, last = p.n - 1; let c = 0, M = s.M; for (let i = 0; i < s.n; i++) { c += s.m[i] * s.x[i]; M += s.m[i]; } return p.x[last] - c / M; };
  const before = place();
  s.run('drift', s.cfg.dt);
  assert.equal(s.accreted, 1);
  assert.ok(Math.abs(place() - before) < 1e-14);
  steps(s, 2);
  assert.deepEqual([s.particles.n, s.particles.hitStar, s.particles.hitBody], [1, 1, 0]);
});
