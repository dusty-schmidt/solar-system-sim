import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { Sim } from '../js/core/sim.js';
import { registerProcess } from '../js/core/processes/index.js';
import { collisionModels } from '../js/core/collisions.js';
import { makeConfig, PRESETS, forStar, isBoosted } from '../js/core/params.js';
import { migrate, VERSION } from '../js/core/save.js';

const read = f => JSON.parse(readFileSync(new URL(`./fixtures/${f}`, import.meta.url)));
const hash = s => { const h = createHash('sha256'); for (const k of ['x', 'y', 'z', 'vx', 'vy', 'vz', 'm', 'id']) h.update(Buffer.from(Float64Array.from(s[k]).buffer)); return h.digest('hex'); };

for (const v of [1, 2, 4, 5]) test(`real version ${v} save loads and continues exactly`, () => {
  const save = read(`save-v${v}.json`), want = read(`save-v${v}.expected.json`);
  assert.equal(save.version, v);
  assert.equal(migrate(save).version, VERSION);
  const s = Sim.deserialize(save);
  for (let i = 0; i < want.steps; i++) s.step();
  assert.equal(s.n, want.n);
  assert.equal(hash(s), want.hash);
});

test('newer or malformed saves are rejected', () => {
  assert.throws(() => Sim.deserialize({ version: VERSION + 1, m: [] }));
  assert.throws(() => Sim.deserialize({ version: 1 }));
});

test('star mass sets the snow line and keeps the steps per orbit', () => {
  const sun = makeConfig(forStar(1)), heavy = makeConfig(forStar(3));
  assert.deepEqual(sun, makeConfig());
  assert.ok(Math.abs(heavy.dt * Math.sqrt(3) - sun.dt) < 1e-15);
  assert.ok(makeConfig(forStar(0.5)).iceLine < 1 && heavy.iceLine > heavy.rOut);
  makeConfig(forStar(0.1));
});

test('schema validates input and presets are marked', () => {
  assert.throws(() => makeConfig({ nope: 1 }));
  assert.throws(() => makeConfig({ dt: -1 }));
  assert.ok(!isBoosted(makeConfig(PRESETS.default.config)));
  assert.ok(isBoosted(makeConfig(PRESETS['heavy-disk'].config)));
});

test('a new process plugs in with parameters, accounting and saved state', () => {
  registerProcess({
    name: 'toy', phase: 'post', params: [{ key: 'toyKick', type: 'number', default: 0, min: 0, max: 1 }],
    init: () => ({ calls: 0 }),
    step(s) { s.state.toy.calls++; if (s.cfg.toyKick) s.account('toy', () => { s.vz[0] += s.cfg.toyKick; }); },
  });
  const s = new Sim({ n: 20, toyKick: 1e-4 });
  for (let i = 0; i < 10; i++) s.step();
  const b = Sim.deserialize(JSON.parse(JSON.stringify(s.serialize())));
  assert.equal(b.state.toy.calls, 10);
  assert.ok(Math.abs(s.lost.toy[0]) > 0 && Math.abs(s.diagnostics().dE) < 1e-6);
});

test('a collision model can add bodies (fragmentation hook)', () => {
  collisionModels.split = { resolve: () => ({ apply(s, a) {
    const half = s.m[a] / 2; s.m[a] = half;
    s.addBodies([{ x: s.x[a], y: s.y[a] + 0.01, m: half, vx: s.vx[a], vy: s.vy[a] }]);
  } }) };
  const s = new Sim({ collisionModel: 'split' }, [{ x: 1, m: 2e-7, vy: 6 }, { x: 1.001, m: 2e-7, vy: 6 }]);
  s.collide([[0, 1]]);
  assert.equal(s.n, 3);
  assert.ok(Math.abs(s.m.reduce((p, q) => p + q) - 4e-7) < 1e-20);
  s.step();
});
