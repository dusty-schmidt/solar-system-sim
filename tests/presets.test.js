import test from 'node:test';
import assert from 'node:assert/strict';
import { PRESETS, EARTH, makeConfig } from '../js/core/params.js';
import { readPresets, writePresets, sameConfig } from '../js/ui/presets.js';

const storage = text => ({ text, getItem() { return this.text ?? null; }, setItem(k, v) { this.text = v; } });

test('built-in presets are valid, fit the page and differ from each other', () => {
  const all = Object.values(PRESETS).map(p => makeConfig(p.config));
  for (const c of all) assert.ok(c.n <= 10000 && c.particles <= 5000);
  all.forEach((a, i) => all.slice(i + 1).forEach(b => assert.ok(!sameConfig(a, b))));
});

test('saved presets come back, and unusable ones are skipped', () => {
  const s = storage(), mine = { n: 300, diskMass: 400 * EARTH, seed: 7 };
  assert.deepEqual(readPresets(s), {});
  writePresets(s, { mine, old: { goneSetting: 1 }, bad: { n: -5 } });
  assert.deepEqual(readPresets(s), { mine });
  assert.deepEqual(readPresets(storage('not json')), {});
});

test('settings are compared with everything that follows from them', () => {
  assert.ok(sameConfig({}, makeConfig()));
  assert.ok(sameConfig(makeConfig({ diskMass: 240 * EARTH }), PRESETS['heavy-disk'].config));
  assert.ok(!sameConfig({}, { seed: 2 }));
  assert.ok(!sameConfig({}, { iceLine: 3 }));
});
