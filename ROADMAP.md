# Roadmap (in order)
Version 1.0 (2026-12-24): an engine in Rust with gravity on the graphics card, browsers that only show it, and a code base to learn from. Next:

1. Moons. Planets catch bodies now, but the longest hold in three 600 yr heavy runs was 0.5 yr. Giants are near their real size
   since version 1.6. Needs a source: a moon-forming disk or energy loss during capture. Later the Kuiper belt: small bodies beyond the outer planets, with sensible starting orbits and a view that suits them.
2. Collisions that shatter: Genda et al. 2012 hit-and-run speed (formula in arXiv:1003.4384, Eq. 3), then fragments. With giants this keeps a belt from
   becoming a planet, as Jupiter did with the asteroids.
3. More realistic growth, on top of the growth speed-up (PHYSICS.md): a gas that also calms the orbits of planets and makes them drift inward (Tanaka & Ward 2004).
4. Gas accretion: a sourced model with gap opening instead of the hard mass cap.
5. Oort cloud: thousands of AU and millions of years, with passing stars and galactic tides. A separate mode, not this one.
6. 3D renderer.
7. Planets thrown close to the star: within about 0.15 AU the step is too long, and the energy error reaches 0.4% (results/NOTES.md).
8. Larger steps for outer bodies only. A larger step for everything is ruled out: the inner orbits and passes close to
   the star need the small one (results/NOTES.md, Step size).

## Known limits
Inflated radii, parametrised drag, gas without gravity, assumed ice and gas settings, one run at a time.
