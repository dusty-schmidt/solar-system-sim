# Sweep notes

## Current: sweep-wide-disk.csv

Current defaults: disk to 12 AU, gas 100x the solids and limited to what is near a planet, gasTau 3000, n=500, 30000 yr, seeds 1-3.

| diskEarths | giants | where (AU) | giant masses (Earth) | first giant (yr) | worst peak |dE/E0| |
|---|---|---|---|---|---|
| 30 (default) | 0 | | largest planet 1.1 to 1.3 | | 6.9e-9 |
| 240 (Heavy disk) | 1 to 2 | 2.8 to 6.1 | 293 to 354 | 1754 to 3384 | 2.5e-5 |
| 400 | 2 to 4 | 1.6 to 10.2 | 186 to 693 | 323 to 516 | 6.7e-5 |

Other stars (sweep-wide-disk-stars.csv, 240 Earth masses, 10000 yr, 2 seeds): around 0.5 Suns giants at 1.0 to 3.3 AU, around 2 Suns
at 1.9 to 6.4 AU, later and lighter. How the settings were chosen: outer-giants-explore.txt.

## Older: narrow disk (0.5 to 4.5 AU), sweep-all-pairs.csv

Setup: n=500, 30000 simulated years, diskEarths 5/60/150/300 x gasTau 1000/10000 x seeds 1-3, dt=0.01, all pairs with
close-encounter integration. 24 of 24 rows complete.

| diskEarths | peak |dE/E0| | giants per run at the end | largest body (Earth masses) |
|---|---|---|---|
| 5 | 4.7e-9 to 1.8e-8 | 0 | 0.32 to 0.40 |
| 60, gasTau 1000 | 8.5e-8 to 1.5e-6 | 0, 0, 1 | 11.8, 29.6, 162 |
| 60, gasTau 10000 | 3.7e-6 to 1.4e-5 | 1 to 2 | 329 to 332 |
| 150 | 9.6e-6 to 1.7e-4 | 2 to 4 | 354 to 394 |
| 300 | 4.4e-5 to 2.1e-4 | 3 to 5 | 400 to 1060 |

Correction to the older sweep below: 60 Earth masses with short-lived gas CAN make a giant (seed 3 did, and seed 2 had one
briefly), so "no giants" there was chance in three seeds, not a rule. With 3 seeds per row these are rough trends only.
Radii stay inflated 50x and gas accretion is not a sourced model, so masses and times are not measurements.

## Older sweeps (close-encounter threshold 3 Earth masses)

Setup for all rows: n=500, 30000 simulated years, diskEarths 5/60/150/300 x gasTau 1000/10000 x seeds 1-3.

- sweep-before-fix.csv: 18 of 24 rows from the run made before the hybrid close-encounter integrator. The six
diskEarths=5 runs were killed by an outer timeout and never recorded. Residual |dE/E0| in these 18 heavy rows ran
from 0.2% to 29%, so giant masses and timings from this file are unreliable.
- sweep-after-fix.csv: all 24 of 24 rows, recorded after the integrator fix (commit 8581a16). Complete.

Post-fix residual |dE/E0| by disk mass (excluding recorded drag, merger and gas loss):

| diskEarths | range of |dE/E0| |
|---|---|
| 5 | 6.4e-5 to 1.5e-4 |
| 60 | 5.4e-4 to 8.7e-4 |
| 150 | 4.2e-4 to 6.0e-4 |
| 300 | 3.1e-4 to 2.5e-3 |

That is roughly a hundredfold improvement on the pre-fix heavy rows. angular momentum drift stayed at or below 8e-8
throughout. Hit-and-run collisions do occur in the heavier runs (up to 10 per run); the default disk has none.

What the runs produced, post-fix:

- diskEarths=5 (the default): no giants in any seed. Largest body ended at 0.20 to 0.39 Earth masses.
- diskEarths=60, gasTau=1000 (short-lived gas): no giants. Cores reached 9.7 to 20.6 Earth masses, so the gas had
  largely gone by the time a core was big enough.
- diskEarths=60, gasTau=10000: one giant per seed, 200 to 329 Earth masses, first appearing between 12619 and 28691 yr.
- diskEarths=150: two to three giants per run, largest 359 to 392 Earth masses.
- diskEarths=300: two to four giants per run, largest 478 to 1440 Earth masses.

Still not trustworthy: absolute giant masses and formation times. Radii stay inflated 50x, gas accretion uses a
compressed timescale and a hard mass cap rather than a sourced model, and the residual energy error, though far
smaller, is still a few times larger in heavy runs than in default ones. Treat these as trends across disk mass,
not as measurements.

## Where giants end up (giant-orbits.txt)

12 runs of 40,000 yr, 4 of them without gas drag. Asked because long runs end with a few giants near the star. Most giants keep the
orbit they formed on to within about 15%; the exceptions are giants that hit or scattered each other, mostly without
drag. So they form close in and do not migrate. Drag is not the cause.

## Light particles that feed the planets (0.9.8, 2026-12-24)
240 Earth masses of solids, n=150, radiusInflation 100, no gas accretion, seeds 1-3. Heaviest body in Earth masses, seed by seed:

| Solids | 250 yr | 750 yr | 1500 yr |
|---|---|---|---|
| all 240 in the bodies | 12.8, 9.6, 8.0 | 14.4, 19.2, 11.2 | 17.6, 19.2, 12.8 |
| 120 in the bodies, 120 in 500 light particles | 5.0, 4.1, 3.6 | 9.8, 6.5, 5.9 | 13.0, 8.2, 7.8 |
| 120 in the bodies, no particles | 5.6, 4.8, 2.4 | 8.0, 6.4, 5.6 | 10.4, 10.4, 6.4 |

- By 1500 yr the bodies had swept up 25-27% of the particles, about 30 Earth masses, or a fifth of the mass in bodies.
- For the same total, planets come out smaller: the bodies start half as heavy, and the particles cannot clump. Three seeds are too few to
  say how much the food adds to the single heaviest body.

## Light particles that clump (0.9.9, 2026-12-24)
As above, with 1000 particles, 1500 yr, seeds 1-3:

| | heaviest body | swept up by bodies | new bodies from clumps | bodies at the end |
|---|---|---|---|---|
| no clumping | 11.2, 12.5, 12.4 | 28, 28, 26% | - | 90, 88, 101 |
| clumping | 11.3, 10.8, 10.2 | 32, 34, 38% | 60, 51, 51 | 117, 122, 115 |

- A first rule, that a clump needed the mass of a starting body (13 particles here), made no new body in any of the three runs:
  without pulling on each other, particles rarely meet that often. Now any clump becomes a body while there are fewer than n.
- About half of the particles are still orbiting at 1500 yr.
- Cost of clumping on the 4-core cloud machine, one thread: 7.07 to 7.21 ms per step (500 bodies, 2000 particles) and 2.68 to 3.28
  (20 bodies, 5000 particles).

## Long runs on the graphics card (0.9.11, 2026-12-24)
Bodies of all sizes, the same settings on an NVIDIA RTX 5070 Ti (tools/gpu-check.html) and on the processor (tools/experiment.js). Card / processor:

| Run | mergers | giants | peak dE/E0 | final dL/L0 |
|---|---|---|---|---|
| 1000 bodies, 240 Earth masses, 3000 yr, seed 1 | 402 / 446 | 2 / 3 | 6.4e-6 / 1.1e-6 | 6.0e-9 / 6.1e-11 |
| seed 2 | 494 / 428 | 3 / 2 | 7.1e-7 / 2.9e-6 | 5.1e-9 / 1.1e-9 |
| seed 3 | 391 / 397 | 1 / 1 | 4.8e-7 / 1.4e-6 | 6.6e-10 / 4.9e-11 |
| seed 4 | 381 / 424 | 1 / 2 | 4.6e-7 / 5.9e-7 | 1.1e-9 / 2.8e-11 |
| 2500 bodies, 30 Earth masses, 1000 yr, seed 1 | 187 / 215 | 0 / 0 | 2.1e-9 / 1.8e-9 | 5.1e-10 / 1.1e-11 |
| seed 2 | 195 / 198 | 0 / 0 | 9.9e-10 / 1.4e-9 | 3.7e-10 / 9.9e-12 |

- Energy is kept as well as on the processor. Angular momentum drifts 5 to 50 times more, probably because 32-bit pulls between two bodies do
  not cancel exactly, but stays below 1e-8.
- Single systems differ, as chaotic runs do. Averages agree (1000 bodies: 417 and 424 mergers, 7 and 8 giants). Six pairs cannot rule out a small bias, and
  no run of 30,000 yr has been made on the card yet.
