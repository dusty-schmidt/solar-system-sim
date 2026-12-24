import test from 'node:test';
import assert from 'node:assert/strict';
import { AUTO, pace, settled, nextConfig } from '../js/core/auto.js';
import { makeConfig } from '../js/core/params.js';

const mergesAt = times => times.map(t => [t, 1, 2, 0, 0]);

test('the pace is slow while collisions come quickly and faster when they stop', () => {
  assert.equal(pace(0, []), AUTO.slowest);
  const busy = mergesAt([99, 99.2, 99.4, 99.6, 99.8]);
  assert.equal(pace(100, busy), AUTO.slowest);
  assert.ok(pace(200, busy) > pace(150, busy) && pace(150, busy) > AUTO.slowest);
  assert.equal(pace(30000, busy), AUTO.fastest);
});

test('a system is settled only when old and quiet, or very old', () => {
  const many = mergesAt(Array.from({ length: AUTO.quiet }, (_, k) => 6000 + k));
  assert.ok(!settled(AUTO.minYears - 1, []));
  assert.ok(settled(AUTO.minYears, []));
  assert.ok(!settled(7000, many));
  assert.ok(settled(7000, many.slice(1)));
  assert.ok(settled(6000 + AUTO.window + AUTO.quiet, many));
  assert.ok(settled(AUTO.maxYears, many));
});

test('the next system varies around the base settings and is always valid', () => {
  const base = { n: 300, particles: 1000, particleShare: 0.3, diskMass: makeConfig().diskMass, starMass: 1 };
  for (const r of [0, 0.5, 0.999999]) {
    const c = nextConfig(base, () => r);
    makeConfig(c);
    assert.deepEqual([c.n, c.particles, c.particleShare], [300, 1000, 0.3]);
    assert.ok(c.diskMass >= base.diskMass / 2 && c.diskMass <= base.diskMass * 2);
    assert.ok(c.starMass >= 0.8 && c.starMass <= 1.25);
  }
  makeConfig(nextConfig({ n: 2, diskMass: 0.05, starMass: 3 }, () => 0.999999));
});
