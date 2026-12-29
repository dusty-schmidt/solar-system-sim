# Roadmap (in order)
Version 1.0 (2026-12-24) was an engine in Rust with gravity on the graphics card, browsers that only show it, and a code base to learn from.

Since then: slower growth on request (1.3), control from a phone (1.4), one kind of body of all sizes (1.5), giants near their real size (1.6), moons (1.7), bodies that break (1.9), the pull of the gas (1.11),
giants that set their own size (1.14), a port for watching only (1.18), planets that look like what they are (1.20), a fast late stage (1.21), metal cores, air and climate (1.22 to 1.25),
drag and gas from published formulas (1.26), random systems as measured (1.27), planets close to the star (1.30) smooth runs with up to 50,000 bodies (1.30.5) coarser steps until the first heavy planet (1.31) and a gallery of finished systems (1.32). Next:

1. Kuiper belt: small bodies beyond the outer planets, with sensible starting orbits and a view that suits them. More kinds of moons: from the debris of a big impact, like ours.
2. An asteroid belt that a giant keeps from becoming a planet. It takes bodies nearer their real size and more years (results/NOTES.md), so either much more speed,
   or a run that starts with a giant and the belt as it was when the gas began to fade.
3. Real endings: bodies at their real size once the gas is gone. Tried (results/NOTES.md, Real size once the gas is gone): it works, but small bodies are then hardly swept up any more, so a system takes tens of millions of years, which is days of computing.
4. Oort cloud: thousands of AU and millions of years, with passing stars and galactic tides. A separate mode, not this one.
5. 3D renderer.
6. Larger steps for outer bodies only. A larger step for everything is ruled out: a planet
   thrown close to the star by a giant needs the small one (results/NOTES.md, Step size). Tried in pull request 29: 2 times faster in a young disk, 1.15 times with giants. Until the first
   heavy planet, all steps are coarser since version 1.31 (engine/src/early.rs), so what is left to gain is in disks with giants.

## Known limits
- Bodies are 50 times too wide, so that they grow about 1,000 times faster. This is by far the largest departure from reality.
- It starts with bodies as heavy as moons, not with dust or pebbles. Pebbles were tried and left out (results/NOTES.md).
- Giants are too rare: roughly 1 in 10 random systems has one, and about 1 in 3 stars like the Sun (results/NOTES.md).
- Left out: random stars lighter than half a Sun, stars with a companion, tides, rings, magnetic fields, and hydrogen caught by light planets.
- Up to 50,000 bodies, and one run at a time. Others can wait in the gallery.

What is assumed and why is in PHYSICS.md.
