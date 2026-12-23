# Architecture

`js/core/` has no DOM code and runs in the browser worker and in Node.

| File | Role |
|---|---|
| core/params.js | parameter schema, presets, validation |
| core/sim.js | state arrays, Wisdom-Holman step, diagnostics, save/load |
| core/encounter.js | hybrid close-encounter integration |
| core/processes/ | physics processes run by the step loop |
| core/materials.js | materials, elements, disk temperature |
| core/biography.js | everything the detail window shows about a body |
| core/collisions.js | collision outcome models |
| core/solvers.js | gravity solvers |
| core/save.js | save version and migrations |
| worker.js, ui/ | browser front end; ui/detail.js is the detail window |
| tools/ | headless run, reference check, parameter sweep |

Step: half kick, jump, drift (Kepler, or numerical for close massive pairs), jump, `drift` processes (collisions, star), accelerations (close-pair share removed), half kick, `post` processes (drag, gas, history).

## Add a parameter
Add one entry to SCHEMA in params.js (name, units, default, range, description, kind), then read `s.cfg.name`.
It is validated, saved and accepted by the tools as `--name=value`. A UI control is added by hand.
Old saves get the default unless a migration says otherwise, so a default that changes physics needs a migration.

## Add a process
See the interface at the top of core/processes/index.js. Call `registerProcess(p)` before creating a Sim,
or add it to PROCESSES. For the browser the module must be imported by the worker.
- State: return it from `init(sim)`; it lives in `sim.state[name]` and is saved (JSON data only).
- Accounting: wrap changes in `sim.account(name, fn)` or call `sim.book(name, [dE, dLx, dLy, dLz])`.
- Order matters. A new process runs after the built-in ones of the same phase.

## Other modules
- Collision model: add to `collisionModels`; `resolve(sim, i, j)` returns `{type}` or `{apply(sim, i, j, dead)}`.
  Fragmentation can create bodies with `sim.addBodies`.
- Gravity solver: see core/solvers.js; select it with the `solver` parameter.

## Materials and history
Both are records and must never change the motion: tools/reference.js has to keep matching. Stored material fields are in
TRACKED (materials.js); silicate and water are what is left over. processes/history.js records births, mergers, bounces and gas growth.

## Saves
Bump VERSION in save.js, add `MIGRATIONS[old]`, and commit a real old save under tests/fixtures.

## Checking a refactor
`node tools/reference.js` must print MATCH for every case (exit code 1 otherwise). Counts must be equal, and
energy, momentum and gas totals must agree within 1e-10. "State differs by rounding" is not a failure: the
references were recorded on Node 26, and other versions (seen with Node 22) round some Math functions differently.
Use `--write` only for an intended physics change.
