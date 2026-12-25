# Roadmap (in order)
Version 1.0 (2026-12-24): an engine in Rust with gravity on the graphics card, browsers that only show it, and a code base to learn from. Next:

1. Kuiper belt: light particles (engine/src/particles.rs) beyond the outer planets. The mechanics are ready; what is missing is
   sensible starting orbits, and a view and mode that suit them.
2. Moons. Planets catch bodies now, but the longest hold in three 600 yr heavy runs was 0.5 yr. Needs realistic
   radii near planets (at 50x inflation the Moon's orbit would lie inside the Earth), and a source: a moon-forming disk or
   energy loss during capture.
3. More realistic growth, on top of the growth speed-up (PHYSICS.md): a gas that also calms the orbits of planets and makes them drift inward (Tanaka & Ward 2004).
4. Collisions: Genda et al. 2012 hit-and-run speed (formula in arXiv:1003.4384, Eq. 3), then fragmentation, with the pieces as light particles.
5. Gas accretion: a sourced model with gap opening instead of the hard mass cap.
6. Oort cloud: thousands of AU and millions of years, with passing stars and galactic tides. A separate mode, not this one.
7. 3D renderer.
8. Larger steps for outer bodies only. A larger step for everything is ruled out: the inner orbits and passes close to
   the star need the small one (results/NOTES.md, Step size).

## Known limits
Inflated radii, parametrised drag, gas without gravity, assumed ice and gas settings, one run at a time.
