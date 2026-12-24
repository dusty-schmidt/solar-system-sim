import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { Sim } from '../js/core/sim.js';
import { PROCESSES } from '../js/core/processes/index.js';
import { makeConfig, defaults, PRESETS, EARTH, isBoosted } from '../js/core/params.js';
import { migrate, VERSION } from '../js/core/save.js';

const read = f => JSON.parse(readFileSync(new URL(`./fixtures/${f}`, import.meta.url)));
const hash = s => { const h = createHash('sha256'); for (const k of ['x', 'y', 'z', 'vx', 'vy', 'vz', 'm', 'id']) h.update(Buffer.from(Float64Array.from(s[k]).buffer)); return h.digest('hex'); };

for (const v of [1, 2, 4, 5, 6, 7, 8]) test(`real version ${v} save loads and continues exactly`, () => {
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

test('star mass sets the snow line and keeps the steps per orbit; disk mass sets the gas', () => {
  const sun = makeConfig({ starMass: 1 }), heavy = makeConfig({ starMass: 3 });
  assert.deepEqual(makeConfig(), defaults());
  assert.deepEqual(sun, makeConfig());
  assert.ok(Math.abs(heavy.dt * Math.sqrt(3) - sun.dt) < 1e-15);
  assert.ok(makeConfig({ starMass: 0.5 }).iceLine < 1 && heavy.iceLine > heavy.rOut);
  makeConfig({ starMass: 0.1 });
  assert.equal(makeConfig({ diskMass: 240 * EARTH }).gasDiskMass, 100 * 240 * EARTH);
  assert.equal(makeConfig({ diskMass: 0.05 }).gasDiskMass, 0.5); // capped at the allowed maximum
  // A value that is given wins, and a new Sim follows the same rules.
  assert.deepEqual([makeConfig({ starMass: 2, iceLine: 3, dt: 0.01 }).iceLine, makeConfig({ starMass: 2, dt: 0.01 }).dt], [3, 0.01]);
  assert.equal(new Sim({ n: 5, starMass: 2 }).cfg.iceLine, 2.7 * 4);
});

test('schema validates input and presets are marked', () => {
  assert.throws(() => makeConfig({ nope: 1 }));
  assert.throws(() => makeConfig({ dt: -1 }));
  assert.ok(!isBoosted(makeConfig(PRESETS.default.config)));
  assert.ok(isBoosted(makeConfig(PRESETS['heavy-disk'].config)));
});

test('a new process plugs into one simulation with parameters, accounting and saved state', () => {
  const toy = {
    name: 'toy', phase: 'post', params: [{ key: 'toyKick', type: 'number', default: 0, min: 0, max: 1 }],
    init: () => ({ calls: 0 }),
    step(s) { s.state.toy.calls++; if (s.cfg.toyKick) s.account('toy', () => { s.vz[0] += s.cfg.toyKick; }); },
  };
  const options = { processes: [...PROCESSES, toy] };
  const s = new Sim({ n: 20, toyKick: 1e-4 }, undefined, options);
  for (let i = 0; i < 10; i++) s.step();
  const b = Sim.deserialize(JSON.parse(JSON.stringify(s.serialize())), options);
  assert.equal(b.state.toy.calls, 10);
  assert.ok(Math.abs(s.lost.toy[0]) > 0 && Math.abs(s.diagnostics().dE) < 1e-6);
  assert.throws(() => new Sim({ n: 20, toyKick: 1e-4 })); // other simulations do not know it
  assert.throws(() => new Sim({}, undefined, { processes: [{ name: 'bad' }] }));
});

test('a collision model can add bodies (fragmentation hook)', () => {
  const split = { resolve: () => ({ apply(s, a) {
    const half = s.m[a] / 2; s.m[a] = half;
    s.addBodies([{ x: s.x[a], y: s.y[a] + 0.01, m: half, vx: s.vx[a], vy: s.vy[a] }]);
  } }) };
  const s = new Sim({ collisionModel: 'split' }, [{ x: 1, m: 2e-7, vy: 6 }, { x: 1.001, m: 2e-7, vy: 6 }], { collisionModels: { split } });
  s.collide([[0, 1]]);
  assert.equal(s.n, 3);
  assert.ok(Math.abs(s.m.reduce((p, q) => p + q) - 4e-7) < 1e-20);
  s.step();
});

test('gravity on several threads gives exactly the same run', () => {
  const run = threads => {
    const s = new Sim({ n: 320, seed: 3, rOut: 2, radiusInflation: 1500 }, undefined, { threads });
    for (let i = 0; i < 60; i++) s.step();
    assert.equal(!!s.pool, threads > 1);
    s.close();
    return [s.n, hash(s), s.ax.join()];
  };
  const one = run(1);
  assert.ok(one[0] < 320); // bodies merged, so the helpers saw a changing count
  assert.deepEqual(run(2), one);
  assert.deepEqual(run(5), one);
});
