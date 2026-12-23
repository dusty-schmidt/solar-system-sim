# Sweep notes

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
