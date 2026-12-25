# Roadmap (in order)
Version 1.0 (2026-12-24): an engine in Rust with gravity on the graphics card, browsers that only show it, and a code base to learn from. Next:

1. Kuiper belt: small bodies beyond the outer planets, with sensible starting orbits and a view that suits them. More kinds of moons: from the debris of a big impact, like ours.
2. More realistic growth, on top of the growth speed-up (PHYSICS.md): a gas that also calms the orbits of planets and makes them drift inward (Tanaka & Ward 2004).
   Gas with a pull of its own may also be what empties an asteroid belt: a giant alone does not do it here (results/NOTES.md).
3. Gas accretion: a sourced model with gap opening instead of the hard mass cap.
4. Oort cloud: thousands of AU and millions of years, with passing stars and galactic tides. A separate mode, not this one.
5. 3D renderer.
6. Larger steps for outer bodies only. A larger step for everything is ruled out: the inner orbits and passes close to
   the star need the small one (results/NOTES.md, Step size).

## Known limits
Inflated radii, parametrised drag, gas without gravity, assumed ice and gas settings, one run at a time.
