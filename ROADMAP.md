# Roadmap (in order)
1. Version 1.0 (owner, 2026-12-24): the display we had, with the calculating done by a Rust engine that has gravity on the graphics card, and a
   clean code base to learn from. Built; what is left is that the owner tries it and calls it 1.0.
2. Kuiper belt: light particles (engine/src/particles.rs) beyond the outer planets. The mechanics are ready; what is missing is
   sensible starting orbits, and a view and mode that suit them.
3. Moons. Planets catch bodies now, but the longest hold in three 600 yr heavy runs was 0.5 yr. Needs realistic
   radii near planets (at 50x inflation the Moon's orbit would lie inside the Earth), and a source: a moon-forming disk or
   energy loss during capture.
4. Collisions: Genda et al. 2012 hit-and-run speed (check the formula in the PDF), then fragmentation.
5. Gas accretion: a sourced model with gap opening instead of the compressed timescale and hard mass cap; then migration.
6. Oort cloud: thousands of AU and millions of years, with passing stars and galactic tides. A separate mode, not this one.
7. 3D renderer.
8. Larger steps for outer bodies only. A larger step for everything is ruled out: the inner orbits and passes close to
   the star need the small one (results/NOTES.md, Step size).

## Known limits
Inflated radii, parametrised drag, gas without gravity, assumed ice and gas settings, one run at a time.
