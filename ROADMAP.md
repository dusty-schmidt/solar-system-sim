# Roadmap (in order)
Version 1.0 (2026-12-24): an engine in Rust with gravity on the graphics card, browsers that only show it, and a code base to learn from. Next:

1. Kuiper belt: small bodies beyond the outer planets, with sensible starting orbits and a view that suits them. More kinds of moons: from the debris of a big impact, like ours.
2. An asteroid belt that a giant keeps from becoming a planet. It takes bodies nearer their real size and more years (results/NOTES.md), so either much more speed,
   or a run that starts with a giant and the belt as it was when the gas began to fade.
3. Oort cloud: thousands of AU and millions of years, with passing stars and galactic tides. A separate mode, not this one.
4. 3D renderer.
5. Larger steps for outer bodies only. A larger step for everything is ruled out: the inner orbits and passes close to
   the star need the small one (results/NOTES.md, Step size). Tried in pull request 29: 2 times faster in a young disk, 1.15 times with giants.

## Known limits
Inflated radii, parametrised drag, simplified gravity of the gas, assumed ice and gas settings, one run at a time.
