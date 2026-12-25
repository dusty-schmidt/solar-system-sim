# What the experiments showed

All of these were made with the earlier version in JavaScript, which the engine reproduces. The full tables are in the git history, before version 0.9.21.
Runs are chaotic: single planets differ after the smallest change, so only averages can be compared.

## What grows
500 bodies, 30,000 years, three seeds each:

| Earth masses of solids | giants | where (AU) | their mass (Earths) | first one (year) | largest energy error |
|---|---|---|---|---|---|
| 30 (default) | 0 | | largest planet 1.1 to 1.3 | | 7e-9 |
| 240 (Heavy disk) | 1 to 2 | 2.8 to 6.1 | 293 to 354 | 1754 to 3384 | 2.5e-5 |
| 400 | 2 to 4 | 1.6 to 10.2 | 186 to 693 | 323 to 516 | 6.7e-5 |

- Around 0.5 Suns giants form at 1.0 to 3.3 AU, around 2 Suns at 1.9 to 6.4 AU, later and lighter (240 Earth masses, 10,000 years, two seeds).
- Giants keep the orbit they formed on to within about 15%, unless they hit or scatter each other (12 runs of 40,000 years).
- Radii are inflated and the gas rules are simple, so read these as trends and not as measurements.

## Light particles
240 Earth masses, half of them in 1,000 particles, 150 bodies, 1,500 years, three seeds: the bodies sweep up about a third of the particles, 50 to 60 new bodies form from
clumps, and about half of the particles are still in orbit. The planets come out smaller than when all solids start in bodies, because those start twice as heavy.

## Close passes
All pairs that come close are moved in small steps. With this only for pairs above 3 Earth masses, as at first, the energy error of heavy disks was a thousand times larger
(2.6e-4 instead of 1.6e-7, 150 Earth masses, 150 years, eight seeds). The number of mergers was the same.

## Seeing hits
Until version 1.3.0 a straight line over the whole step decided whether two bodies had hit each other. The new way looks at every small step of a close pass.
Counted side by side (200 bodies, 2 Earth masses between 0.8 and 1.2 AU, up to 300 years, four seeds):

| bodies too wide by | real hits | missed by the line | hits that the line made up |
|---|---|---|---|
| 50x | 342 | 0 | 8 |
| 10x | 51 | 27 | 43 |
| 3x | 20 | 20 | 18 |

So earlier runs with the usual 50x stand, but the old way was useless for narrower bodies.

## Growth speed-up
How long until some of the bodies have merged, without gas (same ring, average of four seeds). In brackets how many times longer than at 50x:

| bodies too wide by | 10% merged | 25% merged | slowdown used by the gas |
|---|---|---|---|
| 50x | 38 years | 118 | 1 |
| 25x | 138 (3.7) | 522 (4.4) | 3.4 |
| 12.5x | 300 (8) | not reached | 11.6 |
| 6.25x | more than 640 (17) | not reached | 40 |

Early growth slows down a little less than the gas does, so with narrow bodies the gas lasts somewhat too long. Later growth, in the 25x runs, slows a little more.

## Step size
Steps of 0.01 years. Twice as long is fine for disks up to 60 Earth masses, but in two of six heavy runs of 30,000 years the energy error reached 0.2% and 0.7%.
Short runs did not show this. The cause: a giant had thrown a planet onto a long orbit that passes the star at 0.14 AU, where it moves three times that distance in one step.

## Gravity on the graphics card
Six pairs of runs on the card and on the processor: 417 and 424 mergers on average with 1,000 bodies, and 7 and 8 giants in all. Energy is kept equally well. Spin
drifts 5 to 50 times more, but stays below 1e-8. Not yet tested: a bias too small for six pairs to show, and runs of 30,000 years.
