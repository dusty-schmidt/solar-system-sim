# Physics and limits

What the simulation computes, what it assumes and where it is wrong. Accuracy tests: results/NOTES.md.

## Method
The star's pull is solved with a formula (Kepler's), and the pull of the bodies on each other is added as small pushes in between. Orbits stay
accurate with steps of 0.01 yr, and energy does not slowly drift when gas and mergers are off. The star moves too: positions are measured from the
star, velocities from the centre of mass of everything. In the literature: a democratic-heliocentric Wisdom-Holman integrator (engine/src/sim.rs).

## Sizes of the starting bodies
- All sizes at once: dN/dm ~ m^-1.6 (`sizeSlope`), the slope that simulations of planetesimals forming in clumps of pebbles give
  (Simon et al. 2016, arXiv:1512.00009: 1.6 +- 0.1). So most bodies are small and most of the mass is in the big ones.
- The heaviest is 100 times the lightest (`sizeRange`, an ASSUMPTION; a real disk spans far more). Size does not depend on distance.
- Every body pulls on every other, whatever its size. So small bodies calm the orbits of big ones (dynamical friction): after 50 yr
  in a crowded ring the heavy ones were clearly rounder.
- On the graphics card the pull between bodies is right to about 6 digits instead of 15. See results/NOTES.md for long runs.

## Growth speed-up (engine/src/settings.rs)
Real planets take millions of years. Here bodies (3000 kg/m^3) are `radiusInflation` times wider than real, 50 by default, so they hit each other more often.
This is a common trick, though research uses about 6 (Wallace & Quinn 2019, arXiv:1810.07201). One setting slows or speeds up everything together:

| `radiusInflation` | slower than default | gas fades in (`gasTau`) | drag, 1 AU (`stopTime0`) | gas growth at 10 Earths (`gasKH`) |
|---|---|---|---|---|
| 50 | 1 | 3,000 yr | 2,000 yr | 500 yr |
| 10 | 17 | 52,000 yr | 35,000 yr | 8,600 yr |
| 1 | 1,000 | 3 million yr | 2 million yr | 500,000 yr |

- ASSUMPTION: growth goes as width^1.77. The power is chosen so that real sizes get gas that fades in 3 million years; disks live 2 to 4 million
  (Mamajek 2009, arXiv:0906.5011). Theory gives at most width^2 (Kokubo & Ida 1996). Measured without gas: results/NOTES.md.
- The other two then end up near real values too: a core of 10 Earth masses takes about 300,000 yr to pull in gas (Ikoma et al. 2000, ApJ 537, 1013,
  with 1 cm^2/g of grain opacity), and drag alone stops the average starting body in 5 to 20 million (own estimate from Adachi et al. 1976), so drag is still too strong.
- The pull is softened (`softening`) over a distance that shrinks with the bodies, always less than their size.
- What it cannot undo: wide bodies touch where real ones would swing past and throw each other onto other orbits. Only narrower bodies help.

## Approximations
- Starts with planetesimals, not micron dust.
- Close encounters: a pair that comes close is moved in many small steps (Chambers 1999, engine/src/close_passes.rs).
  Hits during such a pass are looked for in every one of those steps, because the pair bends its own path; for all others, along a straight line from
  where each body was to where it is. Bodies inside 0.1 AU are absorbed by the star.
- Collisions either merge or hit-and-run (see engine/src/collisions.rs for the rule, its sources and the assumed threshold).
  No fragmentation or spin. A bounce is an impulse along the line of centres with restitution 0.5 (assumed).
- Drag is a parametrised stopping time toward (1-eta) v_K, ~r^1.5 (radial density profile) and growing as the gas fades, exp(t/gasTau).
  It is not derived from a gas model. The gas has no gravity.
- Reported drift excludes bookkept drag, merger and star-accretion changes.

## Light particles (engine/src/particles.rs), off by default
- Small solids, pulled by the star and by every body. Their own pull is left out: they do not feel each other, and bodies do not feel
  them until they touch. So the slowing and rounding of planet orbits by small bodies (dynamical friction) is missing.
- Particles that touch each other merge (`clumping`). Size follows from mass as for bodies, inflated radius included. They always
  merge and never bounce or break. Without their own gravity they do not draw each other in, so they meet less often than real ones would.
- A clump of two or more becomes a full body, with its own gravity, as soon as there are fewer than n bodies (heaviest clump first).
  Until then it stays a light particle. The limit is about speed, not physics: a run never has more bodies than it started with.
- `particleShare` of the solids (default half, an ASSUMPTION) starts in them, split evenly; the starting bodies hold the rest. With
  a share of 0 they are massless test particles and change nothing.
- A body that touches one (inflated radii, always a merger) takes in its mass, momentum, and the rock and ice of the distance where it
  started. So does the star, within 0.1 AU. The change in energy and angular momentum is booked as `sweep`.
- Close passes are integrated with the same split as between bodies. The body's path during the step is a polynomial of degree 5
  through its start and end. Against the body-body integrator, with a body of 1e-25 Suns in the particle's place, positions agree within
  1e-7 AU over 3 years, including a pass at 0.17 Hill radii.
- Gas drag is the same as for a body of a particle's mass.

## Snow line and gas accretion (ASSUMPTIONS, all in engine/settings.json)
- The disk spans 0.5-12 AU. iceLine 2.7 AU; solid density x3 far beyond it; bodies there are 50% ice.
- None of these borders is a sharp line (engine/src/disk.rs). From 1.8 to 4 AU the ice climbs from 0 to 50% and the density to x3, halfway
  at 2.7. The solids fade out between 8 and 18 AU, with half left at 12, and fade in from 0.5 to 0.75 AU. One setting, `blur` (1.5, an
  ASSUMPTION), sets how wide all of these are. The width is a guess, but that they are gradual is not: the snow line moved while the bodies
  formed (Oka et al. 2011, arXiv:1106.2682), kinds of asteroids are mixed across the belt (DeMeo & Carry 2014, arXiv:1408.2787), and disks
  seen around other stars fit a fading edge better than a cut-off one (Hughes et al. 2008, arXiv:0801.4763).
- Solids: 30 Earth masses by default, close to the minimum-mass solar nebula out to 12 AU (about 29, from 7.1 and 30 g/cm^2
  at 1 AU, falling as r^-1.5; Hayashi 1981). The disk here falls as r^-1. The Heavy disk preset has 240.
- Gas: 100 times the solids, spread as r^-1 out to 30 AU (gasExtent), decaying as exp(-t/gasTau), 3000 yr by default.
- Star mass also moves the snow line as mass^2 and shortens the step for heavier stars, and disk mass sets the gas, unless
  iceLine, dt or gasDiskMass is given (engine/src/settings.rs). Above about 2.1 Suns nearly all of the disk is inside the snow line: little ice.
- Gas accretion starts at a core of 10 Earth masses (critCore), with an envelope e-folding time of 500 yr there by default, scaling as
  mass^-3. It stops at the lower of 318 Earth masses (crude gap limit) and the gas isolation mass: the gas
  within 2 sqrt(3) Hill radii of the orbit. That is about 20 Earth masses at 1 AU and 250 at 5.2 AU for 0.01 Msun of
  gas, and falls as the gas disperses. Gas flowing in from farther out is ignored.

## Materials (engine/src/materials.rs)
- Bookkeeping only: it never changes the motion. Each body's rock and ice are split by the disk temperature where it
  starts, T = 280 K L^(1/4) r^(-1/2) (Hayashi 1981), which is 170 K at the 2.7 AU snow line.
- Abundances: Lodders 2003 (rock, metal, gas) and Oberg et al. 2011, Table 1 (carbon, ices). Combining them is an assumption.
- Around one Sun the whole inner disk is cool enough for every rock material, so rocky planets share one mix. Its 9% carbon
  is far more than the real Earth has: carbon loss in a hotter early disk is not modelled.
