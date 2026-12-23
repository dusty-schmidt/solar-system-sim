# Roadmap (in order)
1. PROPOSED: a wider disk (to about 10-15 AU) and gas accretion that depends on distance, so giants form farther out. They now
   form at 0.8-4.2 AU because the disk ends at 4.5 AU and any 10 Earth mass core gathers gas (results/giant-orbits.txt).
2. Faster gravity, with light "test particles" that feel planets but not each other. The belts need this.
3. Kuiper belt: a wider disk plus test particles beyond the outer planets.
4. Moons. Planets catch bodies now, but the longest hold in three 600 yr heavy runs was 0.5 yr. Needs realistic
   radii near planets (at 50x inflation the Moon's orbit would lie inside the Earth), and a source: a moon-forming disk or
   energy loss during capture.
5. Collisions: Genda et al. 2012 hit-and-run speed (check the formula in the PDF), then fragmentation.
6. Gas accretion: a sourced model with gap opening instead of the compressed timescale and hard mass cap; then migration.
7. Oort cloud: thousands of AU and millions of years, with passing stars and galactic tides. A separate mode, not this one.
8. 3D renderer.

Done: detail window, materials and formation history; star mass control; close-encounter integration for all pairs (results/convergence/NOTES.md). dt=0.02 loses accuracy with giants above
300 Earth masses; finding out why would allow a larger step.

## Known limits
Inflated radii, parametrised drag, gas without gravity, assumed ice and gas settings, one checkpoint slot,
background tabs throttled or discarded, custom processes need an import in the worker.
