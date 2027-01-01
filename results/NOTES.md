# What the experiments showed

Runs are chaotic: single planets differ after the smallest change, so only averages over several runs can be compared.

**Mind the version.** Every table belongs to the version it was made with, and later ones changed the rules. The big changes since: the usual disk is packed more towards the star (1.13), giants set their own size (1.14),
drag and gas follow from physics (1.26), solids are fewer in random systems and the snow line moves less with the star (1.29), and disks begin at 0.055 instead of 0.5 AU (1.30).
Where no version is given, a table is from the first one, in JavaScript, or from the engine before 1.13. The full tables of the first one are in the git history, before version 0.9.21.

- **What comes out:** [what grows](#what-grows), [giants in random systems](#giants-in-random-systems), [how heavy giants get](#how-heavy-giants-get), [packed towards the star](#packed-towards-the-star), [planets close to the star](#planets-close-to-the-star), [the belt next to a giant](#does-a-giant-keep-the-belt-next-to-it-from-becoming-a-planet), [moons](#moons), [bodies that break](#bodies-that-break), [how planets turn](#how-planets-turn), [moons from impacts](#moons-from-impacts)
- **Rules that were tried or changed:** [pebbles](#pebbles-tried-and-left-out), [physics instead of chosen numbers](#physics-instead-of-chosen-numbers), [growth speed-up](#growth-speed-up), [giants near their real size](#giants-near-their-real-size)
- **How exact it is:** [step size](#step-size), [close passes](#close-passes), [fewer small steps](#fewer-small-steps-in-a-close-pass), [seeing hits](#seeing-hits), [close to the star](#close-to-the-star), [many bodies near the star](#many-bodies-near-the-star), [light bodies](#light-bodies-pull-every-4th-step), [the late stage](#the-late-stage), [the graphics card](#gravity-on-the-graphics-card)

## What grows
500 bodies, 30,000 years, three seeds each:

| Earth masses of solids | giants | where (AU) | their mass (Earths) | first one (year) | largest energy error |
|---|---|---|---|---|---|
| 30 (default) | 0 | | largest planet 1.1 to 1.3 | | 7e-9 |
| 240 (preset Gas giants) | 1 to 2 | 2.8 to 6.1 | 293 to 354 | 1754 to 3384 | 2.5e-5 |
| 400 | 2 to 4 | 1.6 to 10.2 | 186 to 693 | 323 to 516 | 6.7e-5 |

- Around 0.5 Suns giants form at 1.0 to 3.3 AU, around 2 Suns at 1.9 to 6.4 AU, later and lighter (240 Earth masses, 10,000 years, two seeds).
- Giants keep the orbit they formed on to within about 15%, unless they hit or scatter each other (12 runs of 40,000 years).
- Radii are inflated and the gas rules are simple, so read these as trends and not as measurements.

## Giants in random systems
Stars and disks drawn from measurements (PHYSICS.md, Drawing a new system), grown until no more gas flows: `solar-engine survey --systems=60 --n=500`. In version 1.27 a core pulled in gas from 10 Earths on.
Since 1.28 the mass that takes follows from how much still falls onto it.

| bodies | rule | systems | with a giant |
|---|---|---|---|
| 500 | 10 Earths | 58 of the first 60 seeds | 5 (seeds 5, 37, 38, 40, 53) |
| 500 | from the rain | seeds 1 to 60 | 7 (5, 34, 37, 38, 40, 42, 53) |
| 1,500 | 10 Earths | seeds 1 to 24, 37, 38, 40 | 2 (38, 40) |
| 1,500 | from the rain | seeds 1 to 40 | 3 (34, 37, 38) |

- Every one of them had a giant within 10 AU. About a third of stars like the Sun have one between 1 and 10 AU (Winn & Petigura 2024, arXiv:2401.16451), so giants are too rare here. The study that the recipe comes from
  gets 18%, with much smaller building blocks (Emsenhuber et al. 2021).
- The new rule makes no clear difference: single systems go either way, and one run per seed cannot tell more.
- It takes a heavy disk. All giants came from the 9 of the 60 disks with more than 200 Earth masses of solids.
- Version 1.29 has 1.4 times fewer solids and a snow line that moves less with the star (PHYSICS.md). Of the 21 systems tried again with 500 bodies, among them all of the 60 with more than 100 Earth masses, 5 have a giant (34, 37, 38, 40, 53). Seeds 5 and
  42 lost theirs. The lighter 39 were not all repeated; none of them had a giant before, when they were heavier.
- With a fixed 3 Earths instead of 10, 7 of 10 of these systems made giants with 500 bodies, and 4 of 8 with 1,500. But 3 would be chosen by hand, and cores that light cool too slowly to get there while rock still falls.
- With fewer bodies each one starts heavier, and that is a head start. So compare systems only at the same number of bodies.
- 5,000 bodies: three tries, none finished within 20 minutes.
- Version 1.38 lets every system have its own makeup, and there is less ice: about a fifth fewer solids on average. The five systems from above once more, 500 bodies, giants in Jupiters @ AU. The gas is the same in both:

| seed | solids before (Earths) | giants before | solids now | ice far out | giants now |
|---|---|---|---|---|---|
| 34 | 346 | 0.9 @ 1.1, 10.9 @ 2.5, 18.7 @ 4.9, 2.1 @ 22.7, 1.6 @ 26.0, 0.2 @ 37.8 | 246 | 32% | 1.7 @ 1.1, 8.5 @ 2.7, 5.2 @ 5.3 |
| 37 | 147 | none | 116 | 32% | none |
| 38 | 591 | 1.1 @ 0.9, 7.8 @ 3.0, 0.1 @ 9.2, 1.8 @ 49.9 | 436 | 43% | none |
| 40 | 239 | none | 218 | 43% | none |
| 53 | 629 | six, 0.2 to 3.5 | 483 | 31% | 2.0 @ 31.3, 1.0 @ 31.9, 0.1 @ 36.8 |

  So giants still form, but probably more rarely than before, and they were too rare already. One run for each seed cannot say how much.

## Pebbles, tried and left out
Real cores also catch pebbles that drift inwards through the gas. A trial on the disks of version 1.29 took part of the solids as pebbles, out of the same total, and let cores catch them by published formulas: the supply from Lambrechts & Johansen 2014
(arXiv:1408.6094), the share that a planet catches from Liu & Ormel 2018 (arXiv:1803.06149) and its second part, and the mass at which it pushes them back from Bitsch et al. 2018 (arXiv:1801.02341). 500 bodies, eight heavy disks, giants in Jupiters:

| seed | solids (Earths) | no pebbles | half pebbles | 90% pebbles |
|---|---|---|---|---|
| 4 | 155 | none | none | none |
| 5 | 199 | none | 0.1, 0.6 | 4.2 |
| 9 | 119 | none | none | none |
| 36 | 154 | none | none | none |
| 37 | 138 | 1.6, 5.4 | 0.2 | not finished in 25 minutes |
| 38 | 572 | 1.0, 1.2 | none | 0.2, 0.1 |
| 40 | 232 | 0.7, 0.4 | none | 0.2, 3.1 |
| 53 | 601 | 7 giants | 8 | 7 |

- No clear change: 4 of 8 systems with a giant without pebbles, 3 with half, and 4 of the 7 that finished with 90%.
- In this table every starting body catches pebbles. But each stands for many small ones, which are too light to catch any. If only bodies that have clearly grown count, nothing is caught at all (2 systems tried): the pebbles drift past before there are any.
  So the result hangs on how to read the starting bodies, which are far too heavy for this question.
- The share of pebbles is not known either. A study that varied it found fewer giants with a mix than with pebbles or larger bodies alone (Kessler & Alibert 2023, arXiv:2304.12788).
- Worth another try once runs can start with bodies of about 0.0003 Earths, from where pebbles begin to count (Drazkowska et al. 2022, arXiv:2203.09759).

## Planets close to the star
In the engine since version 1.30 (`engine/src/inner.rs`): first what that gave, then the trial before it.

- Half as many short steps as in the trial, 8 in a usual disk. One crowded ring near the star, 27 years: an energy error of 1.5e-6 with them and 0.9e-6 with short steps for everything, and about as many mergers.
- The late stage keeps its long steps. Four planets of one Earth mass at 0.06 to 0.25 AU stayed on their orbits to 3 digits for 2,000 years, with an energy error below 1e-6.
- Three systems of 200 bodies whose gas was gone early, 15,600 years, 12,800 of them in the late stage: energy errors of 4e-6, 1e-6 and 2e-7, and spin errors below 1e-8. Version 1.29.1 had 5e-8 and 2e-7 for the first two, with no bodies near the star.
  Before it was made harder to leave the inner group than to join it, the errors were 2e-5 to 7e-5, because bodies near its edge went in and out in every round.
- A planet near the star must not be followed with the small steps of `close_passes.rs` unless its orbit is stretched: one at 0.06 AU lost 2e-8 of its energy per year that way, and sank.
- Two giants of 2,000 and 4,700 Earth masses, one of them swinging past the star at 0.05 to 0.15 AU. Every pass changes the energy by about 1e-4 up or down, as in earlier versions. The spin changes by 1e-7 a pass since the way of the star is added up
  in short steps, and by 1e-5 when it was taken from the start and the end of a usual step.
- The error that the program shows is compared with the energy at the start. A light disk that grows two such giants ends with some 200 times that much, so there 1e-2 is still only about 1e-4 of what there is.
- When many pieces of a broken planet fall into the star in one step, the books show an error of up to 1e-2 of the energy at the start. It is in the energy of the bodies that are gone, so it does not touch the rest.

- Twelve random systems (seeds 34 to 45, 500 bodies): 3 with a giant, and 4 with version 1.29.1. In the one that made the difference the heaviest planet has 28 Earth masses, just under the 30 from which the survey counts. Twelve are too few to tell this from chance.

### The trial
Most known planets sit closer to their star than the disk here begins (0.5 AU). The study that the random systems come from starts the gas where one round takes as long as the young star needs to turn once: 4.7 days in the middle,
or 0.055 AU around a Sun, and two thirds of the disks lie within a factor of 2 of those 4.7 days (Venuti et al. 2017, in Emsenhuber et al. 2021, arXiv:2007.05562). A step of 0.01 years is nearly one round there. The trial is on top of version 1.29.1 and not in the engine:
disk and gas from 0.055 AU, a star 0.01 AU wide, and 16 short steps in every usual one, either for everything or only for bodies within 0.35 AU and those that come near them (the split).

Simulated years per second on the reference machine, usual disk, first 12 to 460 years, with the live simulator running too. So compare only within the table:

| | 2,500 bodies | 10,000 |
|---|---|---|
| version 1.29.1, from 0.5 AU | 17.7 to 23.0 (3 runs) | 4.2 to 6.5 (3) |
| from 0.055 AU, short steps for everything | 0.60 (1) | not timed on a free card |
| from 0.055 AU, split | 5.9 to 7.3 (3) | 1.6 and 1.9 |
| the same with 8 short steps instead of 16 | 9.3 (1) | not timed on a free card |

- So the split costs about 3 times the speed. More than half of its time goes into the short steps, which run on the processor.
- Accuracy, 600 bodies and 40 years: energy error 1.4e-7 for the split and 4.6e-7 with short steps for everything, nearly the same planets, 20 and 25 mergers. With usual steps for everything the error was 8e-6. An earlier try with those, 2,500 bodies and the gas still
  beginning at 0.5 AU, went wrong: 2,448 bodies broke in 10 years, and the error was 3e-3.
- Four whole systems (500 bodies, 3,000 years: the usual disk and random seeds 2, 4 and 7) had 5 to 11 planets of 0.1 to 1.8 Earth masses inside 0.5 AU. But with 500 bodies the starting ones are already that heavy there, so few of them had to grow.
- Growing from small bodies: 600 of them between 0.055 and 0.5 AU, two seeds each. 10 Earth masses became about 60 bodies in 850 years, 30 of them above 0.1 Earth masses and none above 0.7. 2 Earth masses, about what the usual disk
  has there, gave one planet above 0.1 in 350 years. Then the orbits are nearly round and growth slows down. Not tested: whether later collisions make them as heavy as the planets known from other stars.
- Not tested: the late stage. Its long steps follow the innermost planet, so one at 0.1 AU would keep them from getting longer. Nor the disks that begin closer in than usual, which need even shorter steps.

## How heavy giants get
The first table under What grows is from before version 1.14, when gas growth stopped at 318 Earth masses. Since then the gas flow and the gap decide (PHYSICS.md). One core of 12 Earth masses alone, at 5 AU:

| gas at the start (Suns) | core ready at once | after 1,500 years | after 3,000 years |
|---|---|---|---|
| 0.009 (usual disk) | 2.2 Jupiters | 0.6 | 0.05 |
| 0.02 | 7.2 | 3.6 | 1.4 |
| 0.03 | 11 | 6.4 | 3.1 |
| 0.1 | 33 | 22 | 14 |

- That is up to about 35% of the gas there was. The model behind it (Tanaka et al. 2020) gives at most about 20%, because there the gas fades in another way. So the heaviest ones here are probably too heavy.
- Whole systems of 300 bodies, year 5,000 to 6,000, giants from the inside out in Jupiters. 240 Earth masses with the usual gas: 11, 30, 5.6 and 6.1, 16, 26. Under the old rule every one had 0.8 to 1.1.
  The same solids with 0.03 Suns of gas: 2.1, 6.8, 9.9. 133 Earth masses: one of 6.5. Up to 120 Earth masses (4 systems): none, because no core gets heavy enough in time.
- These heavy giants throw far more out: about 100 of the 300 bodies left in each of the first two systems, against 3 and 5 under the old rule. The energy error is larger too: 7e-3 and 2e-4, against 2e-4 and 1e-5.

## Packed towards the star
Does a disk with more material close in (`diskSlope` 1.5 instead of 1) grow more rocky planets? Version 1.12.0. "Rocky" means less than a quarter ice and less than half gas.

The default disk, 500 bodies, four seeds each, year 20,000 (nearly the same as at year 1,000):

| `diskSlope` | rocky bodies above 0.1 Earth masses inside 1.5 AU, per run | on average | their mass together | the largest |
|---|---|---|---|---|
| 1 | 2, 1, 3, 3 | 2.3 | 0.5 | 0.43 |
| 1.5 | 3, 9, 3, 6 | 5.3 | 1.4 | 0.67 |

So yes: more of them, and heavier. The mass follows what is there at the start (0.9 and 2.1 Earth masses).

A heavy disk with many giants: 500 Earth masses, 1.3 Suns, 1,000 bodies, year 3,000. Averages per run of rocky planets above 0.5 Earth masses:

| `diskSlope` | gas accretion | runs | inside 2 AU | their mass | inside the snow line (4.56 AU) | their mass |
|---|---|---|---|---|---|---|
| 1 | on | 6 | 8.0 | 21 | 12.5 | 31 |
| 1.5 | on | 6 | 4.3 | 15 (1.6 to 50) | 8.5 | 27 |
| 1 | off | 4 | 11.5 | 34 | 19.0 | 75 |
| 1.5 | off | 4 | 12.8 | 74 | 23.0 | 127 |

- Here giants decide. Without gas accretion the rocky mass inside the snow line stays level from year 300 to 3,000; with it, it falls in every run. Some planets become giants
  themselves, and some are swallowed or thrown elsewhere. How much each does was not counted.
- More material close in makes giants there, at 0.5 to 2 AU. So 1.5 does not help such a disk. That it is worse is not shown: single runs differ too much.
- One pair of runs with 5,000 bodies had 12 (slope 1) and 13 (1.5) rocky planets inside 2 AU, with 14 and 48 Earth masses.
- 1,000 to 3,000 years were enough to answer this. Try that before anything longer.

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

## Giants near their real size
300 bodies, 400 Earth masses, 6,000 years, three seeds, everything else at the defaults of version 1.6:

| giants too wide by | giants left | mergers | fell into the star | flung out for good | largest energy error |
|---|---|---|---|---|---|
| 50x, as before | 3 to 5 | 162 to 179 | 0 to 2 | 5 to 12 | 2.2e-3 |
| 1.3x (real) | 8 to 9 | 71 to 79 | 6 to 12 | 2 to 11 | 3.5e-3 |

Narrow giants swallow less than half as much, so more of them and of the small bodies stay. Many small bodies end up on long orbits, and more fall into the star. Not
more are flung out for good within this time. The largest energy errors come from planets that pass the star at about 0.15 AU or less. Version 1.10.1 improves that (Close to the star).

## Close to the star
Since version 1.10.1 heavy planets near the star are followed in small steps (PHYSICS.md). One giant of 300 Earth masses on a long orbit, another one at 20 AU, 400 years. The energy error at the end:

| closest to the star | 0.5 AU | 0.3 | 0.2 | 0.15 | 0.11 |
|---|---|---|---|---|---|
| before, steps of 0.01 yr | 3e-10 | 3e-8 | 9e-5 | 5e-3 | 3e-2 |
| before, steps of 0.0025 yr | 2e-11 | 2e-11 | 3e-11 | 3e-9 | 4e-7 |
| now, steps of 0.01 yr | 3e-5 | 2e-5 | 2e-6 | 2e-5 | 1e-5 |

A lone planet that comes no closer than 0.3 AU did better before: crossing the line at 0.6 AU leaves a small error. That one is far below what giants cause by passing each other, as the next test shows.

60 systems of five giants (100 to 500 Earth masses) that start too close together, between 1 and 2.5 AU, and throw each other around for 2,000 years:

| | middle one of the 60 | 6 of the 60 are worse than | the worst | time |
|---|---|---|---|---|
| before | 2e-4 | 6e-4 to 1e-3 | 7e-3 | 70 s |
| now | 1e-4 | 5e-4 to 7e-4 | 1e-3 | 63 s |

So the rare large errors are gone. What is left comes from the giants passing each other, not from the star.

## Does a giant keep the belt next to it from becoming a planet?
In our solar system Jupiter is thought to have done that to the asteroid belt. Here 200 bodies with 2 Earth masses in all start between 2 and 3.5 AU, with or without a giant of
318 Earth masses (Jupiter) that is there from the start. Version 1.10.1, average of four seeds. Belt means: orbits between 1 and 5 AU.

| | years | orbits stretched by | mergers | broken | largest body (Earths) | mass left in the belt |
|---|---|---|---|---|---|---|
| no giant | 20,000 | 0.026 | 97 | 0 | 0.32 | 100% |
| giant at 5.2 AU, like Jupiter | 20,000 | 0.081 | 99 | 8 | 0.35 | 100% |
| giant at 4.2 AU | 15,000 to 20,000 | 0.12 | 139 | 38 | 0.28 | 74 to 84% |

- At Jupiter's distance the giant stirs the belt (orbits three times more stretched), but the bodies merge just as much. So here it does not keep a planet from growing.
- Closer in it does more: a sixth to a quarter of the belt is gone within 20,000 years, and many bodies break. But the largest ones are not clearly smaller.
- With no giant the belt is not one planet after 20,000 years either, but still some hundred bodies. So this does not show how the two would end.
- Bodies 10 instead of 50 times too wide (two seeds, up to 20,000 years): 22 and 16 mergers without the giant, 21 and 6 with it. Too few to tell.

Since version 1.11 the gas has a pull of its own (PHYSICS.md). First that alone: 25 bodies of 0.01 Earth masses and real size between 2 and 3.5 AU, next to a Jupiter that starts on an orbit stretched by 0.05.

| gas | gas fades in | years | orbits of the bodies stretched by |
|---|---|---|---|
| does not pull | 30,000 yr | 120,000 | 0.04 |
| pulls | 30,000 yr | 120,000 | 0.08 |
| pulls | 100,000 yr | 120,000 | 0.11 |

So the gas's pull at least doubles the stirring, and more so when it fades slowly. In reality it takes some 3 million years. If the giant's own orbit is made round by the gas, much of this is lost
(0.07, only in a few narrow places), which is why it matters how giants in a gap are treated. Then the belt test again, now with this gas (as heavy as in a usual disk, 3,000 Earth masses):

| bodies too wide by | gas | runs of each kind | years | mergers without / with giant | orbits stretched by, without / with | mass lost with giant |
|---|---|---|---|---|---|---|
| 50x (200 bodies) | pulls | 4 | 20,000 | 98 / 97 | 0.03 / 0.09 | 0 |
| 10x (100 bodies) | does not | 3 | 42,500 | 15 / 10 | 0.03 / 0.08 | 2% |
| 10x (100 bodies) | pulls | 3 | 42,500 | 14 / 11 | 0.03 / 0.11 | 3% |

- With the usual wide bodies the giant still does not slow the merging down at all.
- With bodies 10 times too wide there are about a quarter fewer mergers next to a giant (6 runs of each kind: 8 to 15 against 11 to 19). That fits the idea that wide bodies merge before the
  stirring can stop them, but it is a hint and no proof, with so few runs. The pull of the gas adds stirring, but no visible difference in mergers.
- Nowhere is the belt emptied. The real one had millions of years, and bodies of real size.

## Moons
300 bodies, 400 Earth masses. Counted: how often a body stayed bound to a planet for more than 100 years. This is the experiment behind the default of `moonGas`:

| gas around giants (`moonGas`) | runs | years | held for over 100 years, in all runs together | the longest | moons at the end | mergers per run |
|---|---|---|---|---|---|---|
| none (version 1.6) | 3 | 1,100 | 4 | over 1,000 | 1 | 65 to 77 |
| 10 | 4 | 6,000 | 2 | 4,482 | 1, for 11 years | 82 to 99 |
| 30 | 4 | 6,000 | 5 | 5,166 | 1 | 93 to 100 |
| 100 | 4 | 6,000 | 15 | 3,909 | 1 | 91 to 117 |
| 300 | 4 | 6,000 | at least 25 | 1,970 | 0 | 124 to 140 |
| 1,000 | 1 | 2,500 | at least 8 | 668 | 0 | 172 |

- Giants catch a body every few years even without that gas, but nearly all are off again within a few loops.
- Denser gas holds more, but also makes moons sink faster into their planet. In thin gas the few that are caught last longest.
- After about 2,000 years hardly anything new is caught, so most giants end without a moon. Not yet tested: many thousands of bodies until the gas is gone.
- The energy error reached 5e-3 in one of these runs, where 16 bodies fell into the star, and 1.2e-2 in one on the owner's computer with 10 of them: the weakness that version 1.10.1 improves (Close to the star).

Since version 1.26 how dense that gas is follows from how fast the giant pulls in gas (PHYSICS.md, Moons), and `moonGas` is gone. The table under Physics instead of chosen numbers has the moons since then.

## Physics instead of chosen numbers
Version 1.26.0 works out the drag, the headwind, the gas around giants, how fast cores pull in gas, what a grazing hit does and how much denser the disk is beyond the snow line from published formulas. Pairs of runs
with the same seeds, 1.22.0 against 1.26.0:

| 300 bodies, 400 Earth masses, 3,500 years, four seeds | 1.22.0 | 1.26.0 |
|---|---|---|
| mergers | 142 to 154 | 157 to 283 |
| grazing hits | 9 to 16 | 25 to 106 |
| flung out for good | 36 to 51 | 21 to 40 |
| planets above 0.1 Earth masses inside 1.5 AU | 6 to 11 | 18 to 25 |
| held by a planet for over 100 years | 5 to 13 | 5 to 14 |
| the longest (years) | 580 to 2,723 | 1,942 to 3,143 |
| moons at the end, in all four | 3 | 12 |
| largest energy error | 5.3e-3 | 2.4e-3 |

- One of the new runs was stopped at year 2,823. Giants are as heavy as before.
- So giants still catch moons, now with nothing set by hand, and keep them longer. Whether they last until the gas is gone is not tested.
- Many of the grazing hits are the same two bodies again and again: two moons whose orbits cross, 75 times in one case. They are 50 times too wide, so they cannot miss each other.
- More planets close to the star, probably because less ice farther out leaves more of the same total for the inner disk (2.9 instead of 2.1 Earth masses inside 1.5 AU in the default disk).

The default disk with 300 bodies, 5,000 years, three seeds: 68 to 77 mergers before and 65 to 83 now, 3 to 8 and 7 to 9 planets above 0.1 Earth masses inside 1.5 AU, orbits stretched by 0.026 and 0.028. So the
weaker drag hardly shows: with bodies this heavy, they stir each other more than the gas calms them.

## Bodies that break
Two systems, one run each, so only a first look:

| | up to year | mergers | bounces | broken | pieces | bodies left |
|---|---|---|---|---|---|---|
| 1,200 bodies, 400 Earth masses, heaviest 1,000 times the lightest | 750 | 422 | 80 | 36 | 82 | 859 |
| the same without breaking (`pieces` = 0) | 750 | 396 | 49 | 0 | 0 | 802 |
| 400 bodies 300 times too wide (many hits in a short time) | 791 | 342 | 50 | 42 | 134 | 190 |

- Bodies break where giants have stirred up the rest. In the default disk without giants none broke in the first 460 years (500 bodies).
- Most hits throw off only one to four pieces that are heavy enough to be followed. Pieces get swept up again, so the number of bodies does not run away.
- Not yet tested: whether a giant now keeps the belt next to it from growing into a planet. That takes many bodies and several seeds.

## How planets turn
Version 1.34. 12 disks of 10 Earths from 0.5 to 2 AU, 300 bodies each, with bodies 50 and 15 times too wide. All bodies that had merged with another one:

| too wide | years | bodies | one turn, in hours: a tenth is faster, half, nine tenths | axis within 30 degrees of the plane of the orbit | backwards |
|---|---|---|---|---|---|
| 50 times | 100 | 357 | 1.4, 2.9, 12.8 | 32% | 46% |
| 15 times | 400 | 292 | 1.4, 3.1, 12.8 | 42% | 47% |
| real size, published | | | typically 2.7 | 50% | 50% |

- The published numbers are from Kokubo & Genda (2010, arXiv:1003.4384), who let planets of real size grow from larger pieces: spins of 2.35 radians per hour, or 70% of the fastest possible, and axes in all directions alike.
- **Days do not depend on the width.** So working out each hit for real sizes does its job.
- **Tilts do.** Wide bodies in a thin disk touch side by side more often than one above the other, so their axes are too often upright or upside down. With narrower bodies this gets better.
- 5 times too wide was tried as well, but would have taken too long.

## Moons from impacts
Version 1.35. 12 disks of 10 Earths from 0.5 to 2 AU without gas, bodies 50 times too wide. Our Moon has 0.0123 of the mass of the Earth.

| bodies at the start | years | planets | with a moon | mass of the moon, as part of the planet | distance, in planet radii |
|---|---|---|---|---|---|
| 300 | 1,000 | 23 | 11 | 0.0002 to 0.029 | 9 to 19 |
| 1,000 | 600 | 140 | 60 | 0.0001 to 0.030 | 7 to 17 |

- So 4 to 5 in 10 have one while planets still grow. Elser et al. (2011, arXiv:1105.4616) used the same formula for the debris on published simulations of planets, and found that about 1 in 2 planets gets a moon heavy enough to steady its axis.
- They found a system like that of the Earth and the Moon (a planet above half an Earth, a moon above half of ours) for 1 in 12 planets, and anything from 1 in 45 to 1 in 4 possible. In the runs with 300 bodies it was 7 of 23, so more than expected. Probably because planets of that size grow
  from few and heavy bodies there, so nearly every hit is a big one.
- Few were lost: with 1,000 bodies the News told of 8 torn away by later impacts and 2 pulled down by tides. All were still young: tides had 1 million years at most.

## Step size
Steps of 0.01 years. Twice as long is fine for disks up to 60 Earth masses, but in two of six heavy runs of 30,000 years the energy error reached 0.2% and 0.7%.
Short runs did not show this. The cause: a giant had thrown a planet onto a long orbit that passes the star at 0.14 AU, where it moves three times that distance in one step.

## Coarser steps until the first heavy planet
Since 1.31.0 (`engine/src/early.rs`): steps of 0.02 years instead of 0.01, and 5 short steps instead of 10 in the shortest round near the star. Against the finer steps, with the same seeds, and with typical errors of the energy:

| Systems | finer | coarser | mergers |
|---|---|---|---|
| 3 light disks, 1,500 bodies, 150 years | 9e-7 | 6e-7 | 362, 364 |
| 4 light disks, 200 bodies, 12,000 years | 9e-6 | 1e-5 | 218, 215 |
| 6 disks of 150 Earths, 700 bodies, 400 years | 5e-6 (at most 8e-6) | 2.5e-5 (at most 1e-4) | 170, 173 on average |
| 12 disks with giants, 300 bodies, 1,500 years | 2e-4 (at most 6e-4) | 3e-4 (at most 5e-3) | 180, 167 on average |

- So giants need the finer steps, and coarse ones end with the first planet of 10 Earths. Four disks of 400 Earths that got there after some hundreds of years had errors of 3e-6 to 3e-5 at the end, against 2e-6 to 1e-4 with the finer steps all the time.
- Four disks of 100 Earths with 200 bodies, for 15,000 to 18,000 years, most of them with fine steps after the first heavy planet: 4e-4, 9e-6, 2e-5 and 7e-5. The first three had 2e-5, 1e-6 and 5e-5 after 25,000 years of finer steps all the time.
  Runs of 30,000 years were not tried.
- There seem to be fewer bounces: 4,554 instead of 5,305 in 10 years with 50,000 bodies. But as many pairs meet. Two bodies that touch for longer bounce again in the next short step, and with fewer of those it is counted less often.
  Six disks of 4,000 bodies, 8 years: 446, 518 and 562 bounces with 5, 10 and 20 short steps, and 310, 310 and 322 separate meetings.

## Fewer small steps in a close pass
Since 1.13.1 a close pass is first tried as one small step, where it was always at least two. Its error limit is the same, and nearly all pass at once.
In four runs of 600 years every pass was also followed in steps at least 50 times finer: all 602 hits came out the same. Six pairs of runs of 600 years
had 972 mergers in all, against 989 before.

## Light bodies pull every 4th step
Since 1.15.0 (`lightPullsEvery`). Twelve pairs of runs of 500 to 600 years, four of each kind, every pull in every step against light pairs every 4th step:

| | mergers | orbits stretched by | largest energy error in each run |
|---|---|---|---|
| 1,000 bodies, 30 Earth masses | 301 / 304 | 0.016 / 0.017 | 3e-9 to 2e-8 / 1e-8 to 6e-8 |
| 700 bodies, 133 Earth masses between 0.3 and 3 AU | 1,998 / 2,036 | 0.079 / 0.082 | 2e-6 to 6e-6 / 1e-6 to 3e-5 |
| 600 bodies, 300 Earth masses, 0.03 Suns of gas, with giants | 679 / 666 | 0.088 / 0.085 | 4e-8 to 3e-7 / 8e-8 to 5e-7 |

- In a quiet disk the energy error is about three times larger, but still far below what giants cause.
- In a first trial with 800 bodies every 8th and every 16th step gave errors up to 10 and 40 times larger in the quiet disk, and 6 times in the inner one. Hence 4.

## Many bodies near the star
Since 1.30.3 the graphics card works out every pull between bodies near the star in every short step, if there are 600 or more, and the search for neighbors there goes by distance from the star. Twelve heavy disks (800 bodies, 500 Earth masses, 1.3 Suns, 350 years), on the processor with the same seeds:

| | mergers | bounces | broken | largest energy error |
|---|---|---|---|---|
| 1.30.2 | 3,556 | 95 | 55 | 9e-5 |
| new search | 3,520 | 81 | 39 | 1.6e-4 |
| new search, and every pull in every step (`lightPullsEvery` = 1), as on the card | 3,657 | 156 | 83 | 2.2e-4 |

- Mergers in the last row differ by 8 per run on average, and by 32 from seed to seed, so this can be chance. The bounces come in bursts: two bodies on crossing orbits hit again and again.
- With the pulls on the card there were 1,285 mergers instead of 1,226 in four more heavy disks, and 1,222 instead of 1,200 in four usual ones (2,500 bodies, 300 years). All lean the same way, by 2 to 5%. Too few runs to tell whether that is real.

## The late stage
Since 1.21.0 (`engine/src/late.rs`). Three pairs of runs of 10,000 years, starting from a copy of a system 200,000 years old: 38 planets and 3,600 small bodies, no gas. Before the pairs,
one trial of each: steps of 0.01 years with every pull made 20 years per second, steps of 0.04 without the pulls between bodies lighter than 0.1 Earths 68.

| | mergers | planets left | orbits of the small bodies stretched by | largest energy error in each run |
|---|---|---|---|---|
| 0.01 years, every pull | 155, 118, 128 | 39, 39, 40 | 0.042 | 3e-9 to 3e-7 |
| 0.04 years, no pulls between bodies under 0.1 Earths | 141, 133, 115 | 38, 39, 39 | 0.040 | 3e-7 to 4e-7 |
| 0.04 years, the same under 0.02 Earths | 99, 143, 109 | 38, 39, 41 | 0.041 | 2e-7 to 4e-6 |

- The seeds differ more from each other than the ways of working it out.
- How long a step may be with a planet close to the star: nine planets on calm orbits, no small bodies, 40,000 years, seven systems with the innermost at 0.3 to 0.7 AU. With at least 5 steps for its round
  (counted at its speed where it is closest to the star) it stayed on the same orbit to 4 digits, and the energy error was at most 1e-6. With 4 it was 1e-5, with 2 to 3 up to 4e-4.
- **That was too few with small bodies around** (1.32.2). Two rocky disks (5 Earths from 0.4 to 3 AU, about 25 planets and 70 to 95 small bodies), followed on one core. Before, only bodies within 0.36 AU took short steps, at least 5 for one round.
  Now those within 0.61 AU do, at least 10:

| energy error | usual width, disk 1, 70,000 years | usual width, disk 2, 50,000 years | real size, disk 2, 40,000 years |
|---|---|---|---|
| before | 6e-5 | 1e-5 | 2e-5 |
| now | 5e-7 | 1e-7 | 1e-7 |
| steps of 0.02 years | - | below 1e-7 | - |
| steps of 0.01 years | - | - | 4e-9 |

  It costs about 15% of the speed there, and about 25% in a random system of 2,500 bodies with many near the star. How stretched the orbits get differs too much from run to run to tell whether the old error changed it.
  The late stage used to take shorter steps when a planet came too close for them. With the larger group of bodies that take short ones, that is never needed any more, and is gone.
- Following planets near the star in small steps out to 1.5 instead of 0.6 AU made things worse: the energy then drifts by 1e-5 in 20,000 years.
- Whole systems from year 0 on the reference machine, 90 minutes each, with three runs at the same time. In both the late stage began in year 27,700, when the gas was gone:

| | up to year | years per second before / in the late stage | mergers | flung out | energy error |
|---|---|---|---|---|---|
| default, 2,500 bodies | 339,000 | 9 to 23 / 69 to 99 | 1,784 | 3 | 1.4e-6 |
| 240 Earth masses, slope 1, 2,500 bodies, two giants of 111 and 150 Earths | 261,000 | 8 to 16 / 72 to 86 | 1,943 | 95 | 2.4e-4 |

- So a million years take about three hours. Neither system had settled yet. The error with giants grows as they throw bodies close to the star; it was the same with steps of 0.01 to 0.02 up to year 154,000.
- **When it begins** (1.32.1). In random systems of 2,500 bodies two out of three start with half of their solids in bodies above 0.05 Earths, so the late stage begins as soon as the gas is gone, once in year 100 with
  2,248 bodies left. Does that spoil their growth? Pairs of runs, from the same start, with the late stage as soon as the gas is gone (year 100 or 200) or never. Eight random systems of 1,000 bodies, chosen because their gas is gone by then and bodies above 0.05 Earths
  hold only 50 to 65%, year 1,000:

| seed | 86 | 249 | 261 | 262 | 418 | 465 | 485 | 593 | together |
|---|---|---|---|---|---|---|---|---|---|
| mergers, never late | 84 | 71 | 162 | 94 | 124 | 98 | 132 | 76 | 841 |
| mergers, late at once | 76 | 74 | 171 | 85 | 123 | 80 | 117 | 73 | 799 |
| heaviest body, never late (Earths) | 0.56 | 0.39 | 0.98 | 0.47 | 0.81 | 0.68 | 0.27 | 0.63 | |
| heaviest body, late at once | 0.54 | 0.54 | 0.87 | 0.50 | 0.54 | 0.50 | 0.23 | 0.67 | |

- That is 5% fewer mergers, with a chance error of about 3%. One system followed longer, to year 6,000: 162 instead of 170. One of 2,500 bodies, year 3,000: 810 instead of 770. So no clear difference. A small one is possible, a large one is not.
- Tried and not used: counting only bodies that have clearly grown (`planet_mass`). In two small rocky disks (5 Earths out to 3 AU, 500 bodies) they held half of the solids only in years 57,800 and 45,600, with 94 and 120
  bodies left. In a random system of 500 bodies nothing had grown that much by year 31,000. Such systems would stay slow for good.
- With 10,000 light bodies (`sizeRange` 10) the late stage comes later: planets held 38% of the solids in year 41,600. Not yet tested: a system followed until it settles.

### Real size once the gas is gone
The trial behind the setting `realSizeFrom` (since 1.33.0, off by default).

Two rocky disks (5 Earths from 0.4 to 3 AU, 500 bodies at the start) grew as usual until years 57,800 and 45,600. From there each went on twice: with bodies 50 times too wide as before, and with all of them at their real size. After 400,000 more years:

| | mergers | of those, between two planets | small bodies left (Earths) | orbits of the planets stretched by |
|---|---|---|---|---|
| disk 1, 50 times too wide | 86 | 6 | 0.08 of 0.42 | 0.013 |
| disk 1, real size | 10 | 4 | 0.37 of 0.42 | 0.026 |
| disk 2, 50 times too wide | 87 | 4 | 0.08 of 0.48 | 0.014 |
| disk 2, real size | 4 | 3 | 0.48 of 0.48 | 0.045 |

(Planets: 0.05 Earths or more. The run with too wide bodies in disk 1 had the steps from before 1.32.2, the others steps of 0.02 years.)
- **What real size changes:** the small bodies stay, and planets throw each other onto more stretched orbits. The number of hits between planets hardly differs so far; two disks are too few to say more.
- Planets alone, without small bodies, at real size: 26 and 24 became 20 and 18 in a million years, with orbits stretched by 0.055 and 0.062. 50 times too wide, the 26 became 17, at 0.013.
- **The price:** a system does not get simpler, so it does not get faster. These small ones made 200 to 400 years per second on one core. Real planets like ours needed tens of millions of years to finish.
- The energy error is larger, up to 2e-4 in a million years, because close passes go much deeper.
- Also tried: real size only between planets, with small bodies as wide as before. After 200,000 years 0.22 Earths of small bodies were left in disk 2, against 0.11 to 0.13 with everything wide, and 0.48 with everything at real size.

## Gravity on the graphics card
Six pairs of runs on the card and on the processor: 417 and 424 mergers on average with 1,000 bodies, and 7 and 8 giants in all. Energy is kept equally well. Spin
drifts 5 to 50 times more, but stays below 1e-8. Not yet tested: a bias too small for six pairs to show, and runs of 30,000 years.
