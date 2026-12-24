import test from 'node:test';
import assert from 'node:assert/strict';
import { Sim, G, EARTH } from '../js/core/sim.js';
import { rng } from '../js/core/rng.js';
import { biography } from '../js/core/biography.js';

const steps = (s, n) => { for (let i = 0; i < n; i++) s.step(); return s; };
const circle = (a, ang, e = {}) => ({ x: a * Math.cos(ang), y: a * Math.sin(ang), vx: -Math.sqrt(G / a) * Math.sin(ang), vy: Math.sqrt(G / a) * Math.cos(ang), ...e });
const quiet = { drag: false, gasAccretion: false, radiusInflation: 1 };
const bodyState = s => ['x', 'y', 'z', 'vx', 'vy', 'vz', 'm', 'id'].map(k => s[k].join()).join('|') + JSON.stringify([s.lost, s.M]);
const particleState = s => JSON.stringify(s.particles.serialize());

test('massless light particles never change the bodies, not even by rounding', () => {
  // Crowded, with mergers, falls into the star, gas growth and drag.
  const cfg = { n: 120, seed: 4, rIn: 0.11, rOut: 4.5, diskMass: 200 * EARTH, critCore: 3 * EARTH, radiusInflation: 200, stopTime0: 1 };
  const without = steps(new Sim(cfg), 1500), wth = steps(new Sim({ ...cfg, particles: 400, particleShare: 0 }), 1500);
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

const sum = a => a.reduce((x, y) => x + y, 0);
const heavy = { gasAccretion: false, n: 80, seed: 6, rOut: 4, diskMass: 200 * EARTH, radiusInflation: 300, particles: 400 };

test('bodies grow by sweeping up particles: mass, ice and materials all add up', () => {
  const s = new Sim(heavy), c = s.cfg;
  const inParticles = () => sum(s.particles.ice);
  assert.ok(Math.abs(sum(s.m) + s.particles.mass - c.diskMass) < 1e-15);
  assert.ok(Math.abs(sum(s.m) / c.diskMass - 0.5) < 1e-12);
  const ice = sum(s.ice) + inParticles();
  steps(s, 1500);
  const d = s.diagnostics(), h = s.state.history;
  assert.ok(d.particlesHitBody > 20 && s.accreted === 0 && d.particlesHitStar === 0);
  assert.ok(Math.abs(sum(s.m) + d.particleMass - c.diskMass) < 1e-15);
  assert.ok(Math.abs(sum(s.ice) + inParticles() - ice) < 1e-15);
  assert.equal(sum(Object.values(h.swept).map(q => q.count)), d.particlesHitBody);
  assert.equal(sum(s.particles.count) + d.particlesHitBody + s.particles.promoted, 400);
  // What is booked is what changed: nothing else drifts, and the centre of mass stays at rest.
  assert.ok(Math.abs(d.dE) < 1e-4 && d.dL < 1e-9, JSON.stringify(d));
  // The details of every body still account for all its mass.
  for (const id of s.id) {
    const b = biography(s, id), m = s.m[s.id.indexOf(id)] / EARTH;
    assert.ok(Math.abs(sum(b.zones.map(z => z.mass)) / m - 1) < 1e-9);
    assert.ok(Math.abs(sum(b.materials.map(q => q.share)) - 1) < 1e-9);
  }
});

test('taking in particles conserves momentum, for a body and for the star', () => {
  const s = new Sim({ ...quiet, diskMass: 100 * EARTH, n: 1, particles: 2 }, [circle(1, 0, { m: 10 * EARTH }), circle(4, 2, { m: 30 * EARTH })],
    { particles: [circle(1.0000001, 0, { vx: 3 }), circle(0.05, 1, { vz: 2 }), circle(9, 3)] }), p = s.particles, m = p.m[0];
  // Everything in one resting frame. The origin and frame move, so compare differences between the untouched body and particle
  // with the centre of mass of all: star, bodies and particles.
  const state = () => {
    const [px, py, pz] = s.momentum(), P = [px, py, pz], out = [];
    ['x', 'y', 'z'].forEach((k, q) => {
      const M = s.M + sum(s.m) + m * p.n;
      const centre = (sum(Array.from(s.m, (v, i) => v * s[k][i])) + m * sum(p[k])) / M;
      const drift = m * sum(p['v' + k]) / M; // star and bodies together have none
      out.push(s[k][1] - centre, p[k][p.n - 1] - centre, s['v' + k][1] - drift, p['v' + k][p.n - 1] - drift, -P[q] / s.M - drift);
    });
    return out;
  };
  const before = state(), mass = s.M + sum(s.m) + m * p.n;
  p.contacts(s);
  assert.deepEqual([p.n, p.hitBody, p.hitStar], [1, 1, 1]);
  const after = state();
  assert.ok(Math.abs(s.M + sum(s.m) + m * p.n - mass) < 1e-15);
  // The star itself speeds up by what it took in; everything else keeps its place and speed.
  after.forEach((v, i) => { if (i % 5 < 4) assert.ok(Math.abs(v - before[i]) < 1e-12, `${i}: ${before[i]} -> ${v}`); });
});

test('particles feel the same gas drag as a body of their mass', () => {
  const cfg = { stopTime0: 5, eta: 0.05, gasAccretion: false, n: 1, diskMass: 1e-9, particles: 1 }; // half in the body, half in the particle
  const s = steps(new Sim(cfg, [circle(1, 0, { m: 5e-10 })], { particles: [circle(1, Math.PI)] }), 500), p = s.particles;
  const r = Math.hypot(s.x[0], s.y[0]);
  assert.ok(r < 0.95);
  assert.ok(Math.abs(Math.hypot(p.x[0], p.y[0]) - r) < 1e-6);
});

// Many particles in a narrow, crowded ring, so that they meet often.
const crowd = { n: 200, particleShare: 0.9, seed: 3, rIn: 2, rOut: 3.4, diskMass: 100 * EARTH, radiusInflation: 400, particles: 600, gasAccretion: false };

test('particles clump and clumps become bodies: nothing is lost and histories stay apart', () => {
  const s = new Sim(crowd), c = s.cfg, p = s.particles, KEYS = ['m', 'ice', 'metal', 'sulfide', 'oxides', 'organics', 'co2', 'co'];
  const all = () => KEYS.map(k => sum(s[k]) + sum(p[k])), before = all(), ids = new Set(s.id);
  let largest = 0;
  for (let i = 0; i < 1500; i++) { s.step(); assert.ok(s.n <= c.n); largest = Math.max(largest, ...p.count); for (const id of s.id) ids.add(id); }
  const d = s.diagnostics(), h = s.state.history;
  assert.ok(largest > 1 && d.newBodies > 3 && s.mergers > 0, JSON.stringify(d));
  assert.ok(d.accreted + d.particlesHitStar === 0);
  all().forEach((v, k) => assert.ok(Math.abs(v - before[k]) < 1e-15, KEYS[k]));
  assert.equal(sum(p.count) + p.hitBody + p.promoted, 600);
  assert.ok(Math.abs(d.dE) < 1e-4 && d.dL < 1e-9, JSON.stringify(d));
  // Every new body has a number of its own, never that of a body that is gone.
  assert.equal(ids.size, 200 + d.newBodies);
  assert.equal(Object.keys(h.born).length, ids.size);
  assert.equal(sum(Object.values(h.born).map(b => b[2] ?? 0)), p.promoted);
  for (const id of s.id) {
    const b = biography(s, id), m = s.m[s.id.indexOf(id)] / EARTH;
    assert.ok(Math.abs(sum(b.zones.map(z => z.mass)) / m - 1) < 1e-9);
    assert.ok(Math.abs(sum(b.materials.map(q => q.share)) - 1) < 1e-9);
  }
  // A save in the middle of it continues exactly.
  const t = Sim.deserialize(JSON.parse(JSON.stringify(s.serialize())));
  steps(s, 200); steps(t, 200);
  assert.equal(bodyState(t) + particleState(t), bodyState(s) + particleState(s));
});

test('the search finds every pair of particles that touches, and no other', () => {
  const s = new Sim({ n: 1, particles: 300 }), p = s.particles, R = rng(5), box = q => q * (R() - 0.5);
  let found = 0;
  for (let round = 0; round < 40; round++) {
    p.px.forEach((_, i) => { for (const k of ['x', 'y', 'z']) { p['p' + k][i] = box(2); p[k][i] = p['p' + k][i] + box(round % 4 ? 0.1 : 1); } });
    const radius = Float64Array.from(p.m, () => 0.05 * R() ** 2), into = new Int32Array(p.n).fill(-1), want = [];
    into[7] = 0; // already taken in by a body
    for (let a = 0; a < p.n; a++) for (let b = a + 1; b < p.n; b++) {
      if (a === 7 || b === 7) continue;
      const d = ['x', 'y', 'z'].map(k => p['p' + k][b] - p['p' + k][a]), v = ['x', 'y', 'z'].map((k, q) => p[k][b] - p[k][a] - d[q]);
      const t = Math.min(1, Math.max(0, -sum(d.map((q, k) => q * v[k])) / sum(v.map(q => q * q))));
      if (Math.hypot(...d.map((q, k) => q + t * v[k])) < radius[a] + radius[b]) want.push([a, b]);
    }
    assert.deepEqual(p.touching(radius, into), want);
    found += want.length;
  }
  assert.ok(found > 100, `${found}`);
});

test('without clumping, particles pass through each other', () => {
  const s = steps(new Sim({ ...crowd, clumping: false }), 1000);
  assert.ok(s.particles.count.every(c => c === 1) && s.particles.bodies === 0);
});
