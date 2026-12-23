# Roadmap (in order)
1. Planet detail window with a formation history (where its material came from, mergers, growth over time). Needs per-body
   history in the core and in saves.
2. More materials than rock/ice/gas: iron, silicates, water, carbon compounds, other ices, H/He, set by the temperature
   where each body starts. Feeds the detail window. Changes the save format, so do it together with 1.
3. Faster gravity, with light "test particles" that feel planets but not each other. The belts need this.
4. Kuiper belt: a wider disk plus test particles beyond the outer planets.
5. Moons. Planets catch bodies now, but the longest hold in three 600 yr heavy runs was 0.5 yr. Needs realistic
   radii near planets (at 50x inflation the Moon's orbit would lie inside the Earth), and a source: a moon-forming disk or
   energy loss during capture.
6. Collisions: Genda et al. 2012 hit-and-run speed (check the formula in the PDF), then fragmentation.
7. Gas accretion: a sourced model with gap opening instead of the compressed timescale and hard mass cap; then migration.
8. Oort cloud: thousands of AU and millions of years, with passing stars and galactic tides. A separate mode, not this one.
9. 3D renderer.

Done: close-encounter integration for all pairs (results/convergence/NOTES.md). dt=0.02 loses accuracy with giants above
300 Earth masses; finding out why would allow a larger step.

## Known limits
Inflated radii, parametrised drag, gas without gravity, assumed ice and gas settings, one checkpoint slot,
background tabs throttled or discarded, custom processes need an import in the worker.
