# Roadmap (in order)
Version 1.0 (2026-12-24): an engine in Rust with gravity on the graphics card, browsers that only show it, and a code base to learn from. Next:

1. Kuiper belt: small bodies beyond the outer planets, with sensible starting orbits and a view that suits them. More kinds of moons: from the debris of a big impact, like ours.
2. An asteroid belt that a giant keeps from becoming a planet. It takes bodies nearer their real size and more years (results/NOTES.md), so either much more speed,
   or a run that starts with a giant and the belt as it was when the gas began to fade.
3. Gas accretion: a sourced model with gap opening instead of the hard mass cap.
4. Oort cloud: thousands of AU and millions of years, with passing stars and galactic tides. A separate mode, not this one.
5. 3D renderer.
6. Larger steps for outer bodies only. A larger step for everything is ruled out: the inner orbits and passes close to
   the star need the small one (results/NOTES.md, Step size).

## Known limits
Inflated radii, parametrised drag, simplified gravity of the gas, assumed ice and gas settings, one run at a time.
