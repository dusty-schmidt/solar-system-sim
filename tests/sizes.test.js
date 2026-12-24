import test from 'node:test';
import assert from 'node:assert/strict';
import { Sim, EARTH } from '../js/core/sim.js';
import { makeConfig, planetMass, startMasses } from '../js/core/params.js';
import { splitForces } from '../js/core/encounter.js';

const sum = a => a.reduce((x, y) => x + y, 0);
const run = (s, steps) => { for (let i = 0; i < steps; i++) s.step(); return s; };

test('starting bodies come in all sizes, with the chosen range, slope and total', () => {
  const c = makeConfig({ n: 4000, sizeRange: 1000 }), m = startMasses(c);
  assert.ok(Math.abs(sum(m) / c.diskMass - 1) < 1e-12);
  assert.ok(m[0] / m.at(-1) > 800 && m[0] / m.at(-1) <= 1000);
  assert.ok(m.every((v, i) => !i || v < m[i - 1]));
  // N(> m) between two masses, against the integral of m^-1.6.
  const lo = m.at(-1), N = (a, b) => m.filter(v => v >= a * lo && v < b * lo).length, want = (a, b) => 4000 * (a ** -0.6 - b ** -0.6) / (1 - 1000 ** -0.6);
  for (const [a, b] of [[2, 4], [4, 16], [16, 64], [64, 500]]) assert.ok(Math.abs(N(a, b) - want(a, b)) < 0.02 * want(a, b) + 3, `${a}-${b}: ${N(a, b)}, ${want(a, b)}`);
  assert.ok(new Set(startMasses(makeConfig({ n: 50, sizeRange: 1 }))).size === 1);
  assert.ok(Math.abs(sum(startMasses(makeConfig({ n: 500, sizeSlope: 1 }))) / c.diskMass - 1) < 1e-12);
  // Nothing is called a planet before it has grown.
  for (const over of [{}, { diskMass: 240 * EARTH }, { n: 50 }, { sizeRange: 1 }]) { const q = makeConfig(over); assert.ok(startMasses(q)[0] < planetMass(q)); }
});

test('small bodies calm the heavy ones: their orbits stay rounder', t => {
  // Dynamical friction: energy passes from heavy bodies to light ones. It needs the pull of the small on the big.
  const s = new Sim({ n: 500, seed: 1, rIn: 1, rOut: 1.6, diskMass: 20 * EARTH, gasAccretion: false, drag: false, radiusInflation: 1 });
  run(s, 5000);
  const rms = pick => { const e = Array.from(s.m.keys()).filter(i => pick(s.m[i] / s.m0)).map(i => s.elements(i).e ** 2); return Math.sqrt(sum(e) / e.length); };
  const small = rms(q => q < 1), big = rms(q => q > 4);
  t.diagnostic(`eccentricity ${small.toFixed(4)} for small bodies, ${big.toFixed(4)} for big ones`);
  assert.ok(big < 0.85 * small);
});

test('a merger, a fall into the star and gas growth are booked as if every pair were added up', () => {
  const cfg = { n: 120, seed: 4, rIn: 0.11, rOut: 4.5, diskMass: 200 * EARTH, critCore: 3 * EARTH, radiusInflation: 200, stopTime0: 1 };
  const a = new Sim(cfg), b = new Sim(cfg), account = b.account;
  b.account = function (name, fn) { account.call(this, name, fn); };
  run(a, 1500); run(b, 1500);
  assert.ok(a.mergers > 0 && a.accreted > 0 && a.state.gas.taken > 0);
  for (const k in a.lost) a.lost[k].forEach((v, q) => assert.ok(Math.abs(v - b.lost[k][q]) < 1e-12 * Math.abs(a.initial[0]), `${k}: ${v} ${b.lost[k][q]}`));
});

// A stand-in for the graphics card that works in 64 bits, so that only the order of the step is tested here.
// The real one is tested in a browser (tools/browser-check.js, tools/gpu-check.html).
test('a step with gravity from elsewhere is the same step, also when that fails halfway', async () => {
  const cfg = { n: 80, seed: 2, rOut: 5, diskMass: 200 * EARTH, radiusInflation: 600, particles: 100 }, a = new Sim(cfg), b = new Sim(cfg);
  let calls = 0;
  const card = { async accelerations(s) { await null; if (++calls === 150) throw new Error('gone'); s.solver.accelerations(s); splitForces(s); } };
  for (let i = 0; i < 300; i++) { a.step(); await b.stepOn(card); }
  assert.equal(card.failed, 'gone');
  assert.ok(a.mergers > 0);
  assert.deepEqual(b.serialize(), a.serialize());
});
