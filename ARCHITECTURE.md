# Architecture

`js/core/` has no DOM code and runs in the browser worker and in Node.

| File | Role |
|---|---|
| core/params.js | parameter schema, presets, validation, and the settings that follow from others |
| core/sim.js | state arrays, Wisdom-Holman step, diagnostics, save/load |
| core/disk.js | starting conditions: the planetesimal disk |
| core/particles.js | light particles: pulled by the star and the bodies, pulling on nothing; they clump, feed bodies and become bodies |
| core/encounter.js | hybrid close-encounter integration |
| core/sweep.js | shared helpers for the sorted pair searches |
| core/solvers.js, gravity-pool.js, gravity-thread.js | gravity between bodies and on light particles, on one thread or several |
| core/gravity-gpu.js | the same gravity on the graphics card (WebGPU), and the test for whether it is faster |
| core/processes/ | physics processes run by the step loop |
| core/materials.js | materials, elements, disk temperature |
| core/biography.js | everything the detail window shows about a body |
| core/collisions.js | collision outcome models |
| core/save.js | save version and migrations |
| core/auto.js | auto mode: pace, when a system is settled, the next system's settings |
| worker.js | runs the simulation off the page thread and sends views of it to the page |
| ui/main.js | controls, saving, and the wiring between worker, camera, renderer and detail window |
| ui/presets.js | the user's own presets, kept in the browser |
| ui/camera.js | AU to pixels and back: fit, zoom, pan, picking |
| ui/renderer.js, ui/detail.js | drawing the view; the detail window |
| tools/ | headless run, reference check, parameter sweep, speed benchmark, browser check |

Step: half kick, jump, drift (Kepler, or numerical for close pairs), jump, `drift` processes (collisions, star), accelerations (close-pair share removed), half kick, `post` processes (drag, gas, history).

## Speed
Measure before and after with `node tools/bench.js` and add a row to results/BENCH.md. Where the time goes:
body-body gravity (all pairs, grows with the square of the body count), then the close-encounter search and integration, then the collision search.

- **Gravity threads.** `new Sim(cfg, bodies, { threads: 8 })` or `--threads=8` in tools/headless.js and tools/bench.js. Results are
  bit-identical for any thread count (gravity-pool.js explains how), so references and saves do not depend on the machine.
  The default is 1; the browser worker uses up to 8 and leaves two cores free. In a browser it needs the page to be
  cross-origin isolated, which serve.py arranges; otherwise the simulation runs on one thread. Call `sim.close()` to end the threads.
  tools/experiment.js runs one simulation per core instead, which is better for sweeps.
- **Graphics card.** `await sim.stepOn(gpu)` is `step()` with gravity from gravity-gpu.js. The worker uses it when the browser offers a real
  card and `gpuIsFaster` measured it to be faster, again whenever the number of bodies has changed by a fifth. A trip to the card takes 2 to 3 ms
  however few bodies there are. Only the pull between bodies is worked out there, in 32 bits; orbits, close passes and the books stay on
  the processor in 64. Such a run is not bit-identical to one on the processor, so tests and references never use the card.
  If the card fails, the processor finishes the step. WebGPU needs https or localhost.
- **Booking** a merger, a fall into the star or gas growth: give `account` the bodies it touches, or it adds up every pair, twice.
- **Pair searches** keep their sorted order between steps and reuse their arrays (sweep.js). `sim.scratch` holds this working
  memory; it is never saved.
- A change that is only meant to make things faster must leave `node tools/reference.js` at plain MATCH.

## Light particles
`sim.particles` (core/particles.js) takes the same step as the bodies. `cfg.particles` starts a ring of them between `particleIn`
and `particleOut`; `new Sim(cfg, bodies, { particles: [{ x, y, z, vx, vy, vz }] })` starts them anywhere (position from the star,
barycentric velocity, as for bodies).
- `cfg.particleShare` of the solids is in them; `sim.particles.m` holds the mass of each and `count` how many first particles it is made of. Energy and momentum books count only the
  bodies and the star, so what a body sweeps up, or a clump that becomes a body, is booked as coming from outside (`feed`), as gas is.
- With a share of 0 they must never change the bodies, not even by rounding (tests/particles.test.js).
- A process that moves the origin (the star) must call `s.particles.shift(...)`, and one that changes the velocity frame must call
  `s.particles.boost(...)`, as star.js, drag.js and gas.js do. Otherwise the particles get a kick that does not exist.

## Add a parameter
Add one entry to SCHEMA in params.js (name, units, default, range, description, kind), then read `s.cfg.name`.
It is validated, saved and accepted by the tools as `--name=value`. A UI control is added by hand.
Old saves get the default unless a migration says otherwise, so a default that changes physics needs a migration.
If its value should follow another setting unless given (as gas mass follows disk mass), add it to FOLLOWS in params.js.
That rule lives in the core, so the browser, the tools and tests all get the same result.

## Add a process
See the interface at the top of core/processes/index.js. Add it to PROCESSES, or try it in one simulation with
`new Sim(cfg, bodies, { processes: [...PROCESSES, mine] })` (pass the same options to `Sim.deserialize`).
- State: return it from `init(sim)`; it lives in `sim.state[name]` and is saved (JSON data only).
- Accounting: wrap changes in `sim.account(name, fn)` or call `sim.book(name, [dE, dLx, dLy, dLz])`.
- Order matters: processes of the same phase run in list order.

## Other modules
- Collision model: add to `collisionModels` in collisions.js, or pass `{ collisionModels: { name: model } }` to one Sim;
  `resolve(sim, i, j)` returns `{type}` or `{apply(sim, i, j, dead)}`. Fragmentation can create bodies with `sim.addBodies`.
- Gravity solver: see core/solvers.js; select it with the `solver` parameter.
- Another view (3D): the worker sends frames `{ t, pos (x, y, z per body), dots (x, y, z per light particle), dotSize, m, id, ice, gas, cfg, diag, events }` about 20 times a
  second. Replace ui/camera.js and ui/renderer.js; main.js only calls `camera.fit/zoom/pan/lookAt/pick` and `renderer.draw(frame, view)`.

## Materials and history
Both are records and must never change the motion: tools/reference.js has to keep matching. Stored material fields are in
TRACKED (materials.js); silicate and water are what is left over. processes/history.js records births, mergers, bounces and gas growth.

## Saves
Bump VERSION in save.js, add `MIGRATIONS[old]`, and commit a real old save under tests/fixtures.

## Checking a change
- `npm test` (or `node --test tests/*.test.js`): unit tests, including old saves and thread counts.
- `node tools/reference.js` must print MATCH for every case (exit code 1 otherwise). Counts must be equal, and
  energy, momentum and gas totals must agree within 1e-10. "State differs by rounding" is not a failure: the
  references were recorded on Node 26, and other versions (seen with Node 22) round some Math functions differently.
  Use `--write` only for an intended physics change.
- `node tools/browser-check.js`: plays the real page in headless Chrome or Chromium, at desktop and phone size.
- `tools/gpu-check.html` in a browser: whole runs on the graphics card, to compare with the same ones from tools/experiment.js.
- `node tools/bench.js`: speed.
