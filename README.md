# solar-sim
Planet formation from a planetesimal disk. Plain ES modules, no build, no dependencies.

    python3 -m http.server 8765 --bind 127.0.0.1     # then open http://127.0.0.1:8765/
    node --test tests/*.test.js                      # optional, needs Node 20+
    node tools/headless.js --years=3000 --seed=1
    node tools/experiment.js --years=5000 --diskEarths=5,60 --seed=1,2,3

Stop: Ctrl+C (or kill the PID). Remove: delete this folder and the site data for 127.0.0.1:8765 (IndexedDB).

## Method
Democratic-heliocentric Wisdom-Holman: the star's pull is solved analytically (Kepler drift), so
near-circular orbits stay accurate at dt=0.01 yr; symplectic when drag and mergers are off.
The star moves consistently (barycentric velocities, heliocentric positions).

## Approximations
- Starts with planetesimals, not micron dust. The dust haze is cosmetic only.
- Radii are inflated 50x (3000 kg/m^3) so growth is visible on short runs; this speeds up accretion unrealistically.
- Close encounters: all pairs use a hybrid integrator (Chambers 1999, js/core/encounter.js); see
  results/convergence/NOTES.md for its accuracy. `encounterMass` limits it to heavier pairs. Collisions use a swept (straight-chord) test once per step. Bodies inside 0.1 AU are absorbed by the star.
- Collisions either merge or hit-and-run (see js/core/collisions.js for the rule, its sources and the assumed threshold).
  No fragmentation or spin. A bounce is an impulse along the line of centres with restitution 0.5 (assumed).
- Drag is a parametrised stopping time toward (1-eta) v_K, ~r^1.5 (radial density profile) and growing as exp(t/1000 yr).
  It is not derived from a gas model. The gas has no gravity.
- Reported drift excludes bookkept drag, merger and star-accretion changes.

## Snow line and gas accretion (ASSUMPTIONS, all in js/core/params.js)
- iceLine 2.7 AU; solid density x3 beyond it; bodies there are 50% ice. Total solid mass is unchanged (diskMass).
- Star mass (browser control, 0.1-3 Suns) also moves the snow line as mass^2 and shortens the step for heavier stars. The tools
  take --starMass alone, so set --iceLine and --dt yourself there. Above about 1.3 Suns the whole disk is inside the snow line: no ice.
- Disk now spans 0.5-4.5 AU so that the ice line lies inside it.
- critCore 10 Earth masses; envelope e-folding time 500 yr at critCore, scaling as mass^-3 (heavily compressed);
  reservoir 0.01 Msun, decaying as exp(-t/1000 yr); growth stops at 318 Earth masses (crude gap limit).
- The default solid disk is about 5 Earth masses in total, so NO core can reach 10 and no giant can form by default.
  To experiment: node tools/headless.js --years=5000 --preset=heavy-disk. In the browser pick Heavy disk and restart.
- Old (version 1) checkpoints load as pure rock with no gas and keep perfect merging.

## Stubs
Fragmentation (js/core/collisions.js), Barnes-Hut (js/core/solvers.js), 3D renderer (js/ui/renderer.js).
State vectors are already 3D.

## Background tabs
Browsers throttle or discard hidden tabs, so a run may slow or stop. It checkpoints every 10 s while
playing and when hidden (best effort), and resumes paused from the last checkpoint. One checkpoint slot:
two tabs on the same address overwrite each other.

See ARCHITECTURE.md and ROADMAP.md.
