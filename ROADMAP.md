# Roadmap (in order)
1. Version 1.0: mechanics and speed, before any new feature.
   - Done: gravity on several cores, faster pair searches, settings rules in the core, benchmark and browser check.
   - Larger steps for outer bodies only. A larger step for everything is ruled out: the inner orbits and passes close to
     the star need the small one (results/convergence/NOTES.md, last section).
   - Light "test particles" that feel planets but not each other. The belts need this.
   - Automatic tests on GitHub (the workflow file is written; pushing it needs a token with the `workflow` scope).
2. Kuiper belt: test particles beyond the outer planets.
3. Moons. Planets catch bodies now, but the longest hold in three 600 yr heavy runs was 0.5 yr. Needs realistic
   radii near planets (at 50x inflation the Moon's orbit would lie inside the Earth), and a source: a moon-forming disk or
   energy loss during capture.
4. Collisions: Genda et al. 2012 hit-and-run speed (check the formula in the PDF), then fragmentation.
5. Gas accretion: a sourced model with gap opening instead of the compressed timescale and hard mass cap; then migration.
6. Oort cloud: thousands of AU and millions of years, with passing stars and galactic tides. A separate mode, not this one.
7. 3D renderer.

Done earlier: wider disk and local gas supply, so giants form near and beyond the ice line; detail window, materials and formation history; star mass control; close-encounter integration for all pairs (results/convergence/NOTES.md).

## Known limits
Inflated radii, parametrised drag, gas without gravity, assumed ice and gas settings, one checkpoint slot,
background tabs throttled or discarded, custom processes need an import in the worker.
