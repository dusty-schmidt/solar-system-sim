import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { Sim, EARTH } from '../js/core/sim.js';
import { elementsOf, materialsOf, splitSolids } from '../js/core/materials.js';
import { ancestors, biography } from '../js/core/biography.js';

const sum = o => Object.values(o).reduce((a, b) => a + b, 0);
const close = (a, b, rel = 1e-9) => assert.ok(Math.abs(a - b) <= rel * Math.abs(b), `${a} != ${b}`);
const run = (cfg, steps) => { const s = new Sim(cfg); for (let i = 0; i < steps; i++) s.step(); return s; };
const giants = () => run({ n: 100, seed: 4, diskMass: 200 * EARTH, critCore: 3 * EARTH, radiusInflation: 200 }, 6000);

test('materials and elements add up to the body mass after mergers and gas growth', () => {
  const s = giants();
  assert.ok(s.mergers > 0 && s.state.gas.taken > 0);
  for (let i = 0; i < s.n; i++) {
    const m = materialsOf(s, i);
    close(sum(m), s.m[i]); close(sum(elementsOf(m)), s.m[i]);
    close(m.water + m.co2 + m.co + 1e-30, s.ice[i] + 1e-30);
  }
});
test('starting bodies plus gas account for every planet', () => {
  const s = giants(), h = s.state.history;
  for (let i = 0; i < s.n; i++) close([...ancestors(h, s.id[i])].reduce((a, q) => a + h.born[q][1], 0) + s.gas[i], s.m[i]);
  assert.equal(h.merges.length, s.mergers);
});
test('hot and cold places give different solids', () => {
  const at = T => splitSolids(1, 1, T);
  assert.ok(at(800).sulfide === 0 && at(600).sulfide > 0);
  assert.ok(at(600).organics === 0 && at(400).organics > 0);
  assert.ok(at(100).co2 === 0 && at(40).co2 > 0 && at(40).co === 0 && at(15).co > 0);
});
test('biography follows a body through growth, merging and saving', () => {
  const s = giants(), h = s.state.history, big = s.id[s.m.indexOf(Math.max(...s.m))], b = biography(s, big);
  close(b.growth.at(-1)[1], b.mass); close(b.materials.reduce((a, q) => a + q.share, 0), 1);
  close(b.zones.reduce((a, z) => a + z.mass, 0) * EARTH + s.gas[s.id.indexOf(big)], b.mass * EARTH);
  assert.ok(b.growth.every((g, k) => !k || g[0] >= b.growth[k - 1][0]));
  const [t, into, from] = h.merges[0];
  assert.deepEqual([biography(s, from).gone.into, biography(s, from).gone.t], [into, t]);
  const c = Sim.deserialize(JSON.parse(JSON.stringify(s.serialize())));
  assert.deepEqual(biography(c, big), b);
});
test('an old save has an average mix and a history that starts when it was loaded', () => {
  const s = Sim.deserialize(JSON.parse(readFileSync(new URL('./fixtures/save-v4.json', import.meta.url))));
  const b = biography(s, s.id[0]);
  assert.ok(b.estimated && b.since === s.t && b.zones === null && b.born === null);
  close(b.materials.reduce((a, q) => a + q.share, 0), 1);
  for (let i = 0; i < 300; i++) s.step();
  biography(s, s.id[0]);
});
