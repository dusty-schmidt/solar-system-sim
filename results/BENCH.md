# Speed log

Milliseconds per step; lower is better. Reference machine: Intel Core Ultra 7 270K Plus (8 fast and 16 slower cores), NVIDIA RTX 5070 Ti.
Measured with `solar-engine measure --steps=1000 --n=...`. Add a row for every change that is meant to affect speed.
Simulated years per second are 10 divided by these numbers, for a star like the Sun: 11 for 2,500 bodies, 3 for 10,000, 1.6 for 20,000 and 0.45 for 50,000 in version 1.30.4. That is for a young disk; it speeds up as bodies merge.

| Version | 2,500 bodies | 10,000 | 20,000 | 50,000 |
|---|---|---|---|---|
| Earlier version, in the browser, with the card (0.9.16) | - | 13 | - | - |
| Same calculations outside the browser (Node) | - | 10.0 to 10.3 | 34.6 | - |
| Rust, first trial | 0.88 | 3.9 | 8.0 | 21.6 |
| Rust, each sum on the card split into 16 parts | 0.38 | 1.75 | 5.1 | 16.9 |
| Complete engine (0.9.21) | 0.44 | 2.05 | - | 19.1 |
| One kind of particle, narrow giants (1.6.0) | 0.56 | 2.13 | 5.5 | 18.0 |
| Moons, planets view (1.8.1) | 0.44 | 2.23 | - | - |
| Planets near the star in small steps (1.10.1) | 0.50 | 2.27 | - | - |
| Grid search, during the card's work (1.13.1) | 0.36 | 1.44 | 4.0 | - |
| Light bodies pull every 4th step, collisions from the list of close passes (1.15.0) | 0.29 | 1.12 | 2.8 | 8.9 |
| Gas drag from the real gas (1.26.0) | 0.29 | 1.14 | - | - |
| Disks begin at 0.055 AU, short steps near the star (1.30.0) | 0.96 | 3.85 | - | - |
| Many bodies near the star go faster (1.30.3) | 0.94 | 3.84 | 8.9 | 29.0 |
| Less bookkeeping for hits (1.30.4) | 0.89 | 3.18 | 6.4 | 22.4 |
| 1.6.0 with `pullsFrom` = 1e-8 | - | - | 4.5 | 11.6 |

- For 1.31.0 (coarser steps until the first heavy planet) time per step says little, because a step is twice as long. Simulated years per second, in turns with the version before, while a live run went on beside them:
  10.1 instead of 6.4 at 2,500 bodies, 3.42 instead of 1.89 at 10,000, 1.96 instead of 1.15 at 20,000, and 0.71 instead of 0.43 at 50,000.
  Only making the steps longer gave 0.57 instead of 0.48 at 50,000, because most of the time goes to the bodies near the star.
- For 1.30.4 the version before was timed in turns with it: 0.95, 3.84, 8.8 and 28.9. Mergers, bounces and broken bodies were exactly the same at every size.
- For 1.30.3 the version before was timed in the same hour: 0.92, 3.86, 10.1 and 50.1 (the 50.1 is 1.30.0). So it only pays with many bodies. At 50,000 the 4,200 bodies near the star took 32 ms of the 50.
  Averaged over the first 40 years, in which 3,000 of the 50,000 bodies disappear, a step took 20.2.
- For 1.30.0 the version before (1.29.1) was timed in turns with it: 0.39 and 1.49, on a slower day than the row of 1.26.0. So a step takes about 2.5 times as long, and 2.2 times over the first 100 years (0.85 instead of 0.39 at 2,500 bodies). These are not the same
  disks: the new ones reach ten times closer to the star. At 10,000 bodies gravity went from 0.67 to 1.92, collisions from 0.05 to 0.32 and orbits from 0.08 to 0.25.
- For 1.26.0 the version before it was compared with (1.22.0) was timed in the same minutes: 0.29 and 1.13. A heavy disk of 5,000 bodies: 1.03 before, 1.01 after. So the new formulas cost nothing that shows.
- For 1.10.1 the version before was timed in the same hour: 0.57 at 2,500 bodies and 2.13 at 10,000. So it is about 6% slower at 10,000, all of it in the close passes.
- For 1.15.0 the version before (1.14.1) was timed in the same minutes: 0.36, 1.42, 4.05 and 14.5 (the 50,000 with a slightly earlier build of 1.15.0). A heavy disk of 5,000 bodies went from 1.01 to 0.93.
  At 10,000 bodies most of the gain comes from the collisions (0.25 to 0.04). Pulling every 4th step pays off with more bodies: with few, the search for nearby bodies takes longer than the card.
- For 1.13.1 the version before (1.13.0) was timed in the same minutes, both on the 8 fast cores: 0.46, 2.05 and 5.33. A heavy disk (5,000 bodies, 500 Earth masses,
  1.3 Suns) went from 1.25 to 1.01. At 10,000 bodies, close passes now take 0.26, gravity 0.59, collisions 0.25, gas 0.20 and orbits 0.08.
- The two trials were pinned to the 8 fast cores (`taskset -c 0-7`), and the row of the complete engine (0.9.21) was not, with more other programs running. So the step up to that one is not a like-for-like comparison.
- The row with `pullsFrom` has not been measured again since 1.6.0. With it, the pulls near the star stay on the processor (since 1.30.3), so it may save less now, or nothing.
- With `pullsFrom` there were fewer mergers in the 10 years measured: 29 instead of 34, and 57 instead of 76. One short run each cannot show whether that is more than chance.
- In 0.9.21, of the 2.05 ms at 10,000 bodies, close passes take 0.72, gravity 0.61, collisions 0.37, gas 0.15 and orbits 0.13.
- The whole page at 10,000 bodies and the highest speed, in version 1.0: 4.5 simulated years per second, against 0.77 in the browser version. It gets 19 pictures per second.

## What the parts are for
A graphics card has thousands of small workers. With one sum per body, 10,000 bodies keep only some of them busy. So each sum is split, and the parts are added at the end:

| Parts | 1 | 2 | 4 | 8 | 16 | 32 |
|---|---|---|---|---|---|---|
| 2,500 bodies | 0.93 | 0.59 | 0.47 | 0.41 | 0.38 | 0.40 |
| 10,000 | 3.79 | 2.55 | 2.01 | 1.90 | 1.75 | 1.77 |
| 50,000 | 22.0 | 19.2 | 17.8 | 17.0 | 16.9 | 16.6 |

## Tried and not used
- **Longer steps for light bodies far from the star:** 8 times as long made a young disk about 2 times faster, but a disk with giants only 1.15 times (both against 1.11.0),
  because everything near a giant needs the short steps. While several giants grew, the energy error was about 3 times larger. The trial is in pull request 29.
- **All cores instead of the 8 fast ones:** 4.1 instead of 3.9 in the trial. The fast ones wait for the slow ones.
- **Gravity on the processor:** 12.7 at 10,000 bodies.
- **Gravity on the card with 16 digits instead of 7:** 15.5 at 10,000 bodies and 320 at 50,000, slower than on the processor.
- **Treating far-away groups as one body (a tree):** 9.5 for gravity at 10,000 bodies, on one core. Its error is 1%, against 0.0001% on the card, because
  the pulls from all around a disk nearly cancel. An option for tens of thousands of bodies without a card.
- **The same on the card, with 50,000 bodies:** 48.7 instead of 49.3 for the whole step. Waiting for the card fell from 2.6 to 0.3, but making the groups took 1.8. The error was typically 0.02%, and 4% for the worst body. The trial is in pull request 60.
- **Rings near the star, with 8, 4 and 2 short steps:** slower at every size: 38.4 instead of 29.1 at 50,000 bodies, 4.49 instead of 3.80 at 10,000. A body that may meet one of a finer ring must go along with it, so twice as many
  take the shortest steps as need them, and each ring needs its own search for neighbors and its own trip to the card. The trial is in pull request 62.
