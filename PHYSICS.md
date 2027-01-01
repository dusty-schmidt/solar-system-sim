# Physics and limits

What the simulation computes, what it assumes and where it is wrong. Accuracy tests: [results/NOTES.md](results/NOTES.md).

Each part can be read by itself. In this order they follow a system from its start to its end:

- **First:** [what is real, a shortcut or a guess](#real-shortcut-or-guess), and [the growth speed-up](#growth-speed-up), which explains many of the numbers further on
- **The start:** [drawing a new system](#drawing-a-new-system), [where solids and gas begin](#where-solids-and-gas-begin), [sizes of the starting bodies](#sizes-of-the-starting-bodies), [materials](#materials)
- **Motion:** [method](#method), [close to the star](#close-to-the-star), [flung out](#flung-out), [energy and spin](#energy-and-spin)
- **The gas:** [gas drag](#gas-drag), [the pull of the gas](#the-pull-of-the-gas), [how giants grow](#how-giants-grow), [what the gas looks like](#what-the-gas-looks-like), [moons that are caught](#moons)
- **Hits:** [approximations](#approximations), [bodies that break](#bodies-that-break), [moons from impacts](#moons-from-impacts)
- **What planets become:** [heat](#heat), [inside](#inside), [air](#air), [climate](#climate), [surfaces](#surfaces), [turning](#turning)
- **Longer steps at both ends:** [the early stage](#the-early-stage), [the late stage](#the-late-stage)

Units: distances in AU (1 = Earth to Sun), masses in Suns or Earths, time in years. The page shows masses in millionths of the star instead; around a star like the Sun one Earth is 3 of those.
It counts time in orbits: rounds of a body at 1 AU, so years times the square root of the star's mass (Kepler's third law). That is exact for all orbits, while no single number of years could be right for the motion and for the
[sped-up growth](#growth-speed-up) (`page/js/clock.js`).

## Real, shortcut or guess
The rule (owner, 2026-12-27): what appears comes from real physics, and what cannot be modelled well is left out. Every rule and number was checked for version 1.26, and newer ones when they were added. They fall into four groups:

| | what | which |
|---|---|---|
| Physics | follows from a law or a published formula, with nothing to choose | gravity, orbits, when bodies merge, bounce or break, gas drag, the waves and the pull of the gas, how giants grow, the gas around giants and the moons it catches, how fast hits set planets turning, how heavy the debris of a big impact is and how tides move the moon it becomes |
| Measured | a starting value taken from real disks, planets or meteorites | how much gas and solids there are and how they are spread, which elements they are made of, how warm the gas is, how long it lasts, how close to the star it begins, the wind, the sizes of the first bodies, the density of rock |
| Shortcut | not real, there because no computer could do it otherwise | the growth speed-up (bodies 50 times too wide, and all the gas does except gravity 1,000 times faster), at most 12 pieces per hit, a few thousand bodies that start as heavy as moons, 0.01 AU as the edge of the star (the Sun is half as wide), the early and late stages |
| Guess | no good source for the exact number | `blur`, how strongly the gas is stirred (0.001; disks have 0.0001 to 0.01), how gradually giants get narrower, the first small wobbles of the orbits, ice and rock equally dense, how much tides brake (`Q`), which part of the debris of an impact becomes a moon |

Each guess is marked ASSUMPTION below. The largest departure from reality by far is the growth speed-up. Chosen by hand until version 1.26 and gone since: the strength of the drag and how it changes with distance, the headwind, the density of the gas
around giants, the speed left after a bounce, and how much denser the solids are beyond the snow line. Heat, surfaces and materials have their own assumptions, listed there.

## Method
The star's pull is solved with a formula (Kepler's), and the pull of the bodies on each other is added as small pushes in between. Orbits stay
accurate with steps of 0.01 yr (0.02 in the [early stage](#the-early-stage)), and energy does not slowly drift when gas and mergers are off. The star moves too: positions are measured from the
star, velocities from the centre of mass of everything. In the literature: a democratic-heliocentric Wisdom-Holman integrator (engine/src/sim.rs).

## Close to the star
Code: [inner.rs](engine/src/inner.rs), [close_passes.rs](engine/src/close_passes.rs)

Disks begin where one round takes a few days, and a usual step is 3.7 days. So bodies near the star take short steps:
- Everything within 0.36 AU of a Sun, where a round takes fewer than 22 usual steps, belongs to the inner group, together with all that may come near it in the next step. In every usual step the inner group takes 8 short ones in most disks, and always
  enough for 10 in the shortest round: a power of two, up to 64. While it does, its bodies pull on each other, collide and break as everywhere else. Two light ones pull on each other in every 4th short step, and then 4 times as much;
  with 600 bodies or more near the star, the graphics card works out every pull in every short step.
- What the inner group and the rest do to each other changes slowly, so that comes in usual steps (Duncan, Levison & Lee 1998, AJ 116, 2067, have the same idea). The gas does its work in usual steps too.
- Every change of the inner group costs a little energy. So a body leaves it only when it is 1.2 times farther out than where it would join.
- In the late stage (below) the inner group reaches out to 0.61 AU. In the early stage (below) it reaches out to 0.57 AU, and there are 5 short steps in the shortest round, which is again 8 in a usual step.
- ASSUMPTIONS: the 1.2, the 22, and the 10 short steps. With twice as many the results did not get better (results/NOTES.md).

A heavy planet moves the star, and near the star a tiny shift means a lot: at 0.15 AU the star's pull is over 40 times stronger than at 1 AU. When giants throw a planet that far in, a step
of 0.01 yr is too long to work out orbit and star one after the other. So:
- A planet and what it does to the star itself are solved together, because Kepler's formula knows the exact answer for two bodies (engine/src/orbits.rs).
- Planets of one Earth mass or more within 0.6 AU, on orbits stretched by more than 0.3, are followed in small steps, all of them together, including how every other body moves the star meanwhile.
- The price: spin (angular momentum) used to be kept to about 1 part in a billion. With giants thrown around near the star it is now about 1 in a million, at worst 1 in 100,000. Energy, the larger
  error, gets about 7 times better in the worst case. Numbers: results/NOTES.md.
- Planets on rounder orbits are left out, because these small steps lose a little energy each time. A planet that stays near the star for a million years would slowly sink.
- The 0.6 AU is an ASSUMPTION that fits steps of 0.01 yr. Lighter bodies are not treated this way: they hardly count for the energy.
- Shortening the steps only while a planet is near the star does not work: every change of the step length adds an error of its own.

## Sizes of the starting bodies
- All sizes at once: dN/dm ~ m^-1.6 (`sizeSlope`), the slope that simulations of planetesimals forming in clumps of pebbles give
  (Simon et al. 2016, arXiv:1512.00009: 1.6 +- 0.1). So most bodies are small and most of the mass is in the big ones.
- The heaviest is 100 times the lightest (`sizeRange`, an ASSUMPTION; a real disk spans far more). Size does not depend on distance.
- With a few thousand bodies the heaviest ones start far too heavy, because they share the mass of the whole disk. By default only 26% of the mass is in bodies lighter than the Moon,
  and with a `sizeRange` of 10,000 and 5,000 bodies 15%. In the preset Everything starts small (10,000 bodies, `sizeRange` 10) it is all of it.
- Not every pull is worked out in every step (engine/src/gravity.rs). Two bodies that pass close are followed in many small steps. A heavy body, one in ten at the start,
  pulls and is pulled in every step. Two light bodies farther apart, by far the most pairs, pull on each other every 4th step (`lightPullsEvery`), and then 4 times as strongly.
  A push every few steps is how the method works anyway (Saha & Tremaine 1994, AJ 108, 1962). Checks: results/NOTES.md. Runs from before version 1.15 go on with every pull in every step.
- One kind of body, whatever its size: the same rules for gravity, collisions, gas and drag. The mass alone decides how hard it pulls. The one exception is
  a setting that saves work, `pullsFrom` (off by default until the late stage, below): two bodies that are both lighter than that do not pull on each other. A light and a heavy one
  always do, both ways, so nothing gets a push without giving one back.
- Every body pulls on every other. So small bodies calm the orbits of big ones (dynamical friction): after 50 yr
  in a crowded ring the heavy ones were clearly rounder.
- On the graphics card the pull between bodies is right to about 6 digits instead of 15. See results/NOTES.md for long runs.

## Growth speed-up
Code: [settings.rs](engine/src/settings.rs)

Real planets take millions of years. Here bodies (3000 kg/m^3) are `radiusInflation` times wider than real, 50 by default, so they hit each other more often.
This is a common trick, though research uses about 6 (Wallace & Quinn 2019, arXiv:1810.07201). One setting slows or speeds up everything together:

| `radiusInflation` | slower than default | gas fades in (`gasTau`) | a core of 10 Earths needs to pull in its first gas |
|---|---|---|---|
| 50 | 1 | 3,000 yr | 320 yr |
| 10 | 17 | 52,000 yr | 5,400 yr |
| 1 | 1,000 | 3 million yr | 320,000 yr |

- ASSUMPTION: growth goes as width^1.77. The power is chosen so that real sizes get gas that fades in 3 million years; disks live 2 to 4 million
  (Mamajek 2009, arXiv:0906.5011). Theory gives at most width^2 (Kokubo & Ida 1996). Measured without gas: results/NOTES.md.
- Drag, the cooling of gas around cores and the flow of gas onto giants are worked out for real bodies and the real pace, and then sped up as much as the fading of the gas. So over the whole life of the gas they do as much as in reality.
- The pull is softened (`softening`) over 0.00002 AU, and less for bodies under 10 times too wide: always less than their size.
- What it cannot undo: wide bodies touch where real ones would swing past and throw each other onto other orbits. So giants are not that wide (`giantWidth`): from
  10 Earths (ASSUMPTION: about where planets begin to hold a lot of gas) to ten times that, they shrink gradually to 1.3 times the width of rock, which is
  Jupiter's real size. Planets heavier than Jupiter are as large as Jupiter (Chen & Kipping 2017, arXiv:1603.08614). How gradually is an ASSUMPTION. Smaller planets stay wide, so they still fling less than real ones.

## The early stage
Code: [early.rs](engine/src/early.rs)

As long as no planet has 10 Earth masses, the steps are coarser: 0.02 years instead of 0.01, and near the star half as many short ones for each round. With 50,000 bodies that is about 1.6 times faster.
- The price is a larger error of the energy: about 2 to 5 times, which is still only a few parts in 100,000. Growth stays the same (results/NOTES.md).
- Planets above 10 Earths pull in gas, become giants and throw others around. There coarse steps made the worst errors ten times larger, so the early stage ends for good with the first of them. A light disk may never grow one. Its coarse steps last until the late stage.
- ASSUMPTION: the 10 Earths. Runs from before version 1.31 keep their finer steps.

## The late stage
Code: [late.rs](engine/src/late.rs)

The last giant collisions take millions of years: the pulls between finished planets work at their real pace, however wide the bodies are. So once the gas is gone, two short cuts start by themselves:
- Steps are 4 times longer. With fewer than 16 steps for one round this method can go wrong (Wisdom 2015, AJ 150, 127), and here 5 or 6 did: until version 1.32.2 that was what planets at 0.4 to 0.5 AU got, and
  the energy drifted. So the inner group (above) now reaches out to where a round takes 12 of the long steps, 0.61 AU for a Sun, and everything in it takes short ones, at least 10 for a round. That
  makes the energy error about 100 times smaller (results/NOTES.md). ASSUMPTION: the 12.
- Two bodies that are both lighter than 0.05 Earths no longer pull on each other. They still feel all planets, planets feel them, and they still hit each other. So the small bodies go on calming the orbits of
  the planets, but no longer stir each other.
- It begins when less than 0.01% of the gas is left and bodies of at least 0.05 Earths, about the mass of Mercury, hold half of the solids. Those bodies then do most of the stirring, because that goes as mass times mass.
  In a disk with few or heavy starting bodies that is so from the start, and only the gas is waited for: in random systems it can be gone after a few hundred years. Planets then still have to grow, and do so
  about as fast as with short steps and every pull (results/NOTES.md). In simulations about when planets hold half, the small bodies can no longer keep the orbits of planets round, and planets start
  to throw each other onto crossing orbits (Kenyon & Bromley 2006, arXiv:astro-ph/0503568). ASSUMPTIONS: the 0.01% and the 0.05 Earths.
- Bodies stay as wide as before, so collisions still come too easily, and planets fling each other less than real ones. The setting below changes that.
- Measured speed and accuracy: results/NOTES.md.

### Real size at the end
The setting `realSizeFrom` (in orbits, as on the page; 0 = never, the default) gives all bodies their real size from then on, once the late stage has begun: rock 1 times, giants 1.3 times the width of a ball of rock.
- Growth is not sped up any more then, so cooling and air are not either: from there on everything runs at its real pace. The age of the planets counts the years before it 1,000 times (in a usual run), and the ones after it once.
- Small bodies are then hardly swept up any more, and planets throw each other onto more stretched orbits. Real rocky planets took some 100 million years to finish (Raymond et al. 2009, arXiv:0905.3750), which here is days of computing or more. A trial: results/NOTES.md.
- ASSUMPTION: the moment. Let planets grow first. Shrunk too early, bodies would need as long as real ones to grow, and there would be hardly anything to see. Morishima et al. 2008 (arXiv:0806.1689) did the same at about 100,000 years.
- Auto mode waits 20 times longer before it calls such a system settled.

## The pull of the gas
Code: [gas_pull.rs](engine/src/gas_pull.rs)

The setting `gasPull` (1) makes it stronger or weaker; 0 switches it off. Runs from before version 1.11 go on without it.
- All of the gas together pulls bodies inwards. It thins out as 1 / distance, and for such a disk the answer is simple: the gas closer to the star pulls as if it were in the star, the
  rest not at all (Mestel 1963). Long orbits slowly turn from this, less and less as the gas fades. When a small body's orbit turns as fast as that of a giant, the giant's
  pushes add up. While the gas fades, the place where that happens moves through the disk ("sweeping secular resonances", Thommes et al. 2008, arXiv:0802.0541).
- A planet makes waves in the gas near it, and those pull back. They make its orbit rounder and flatter, and carry it inwards much more slowly. The formulas are fits to computer simulations of
  planets in gas (Tanaka & Ward 2004, ApJ 602, 388; Cresswell & Nelson 2008, arXiv:0811.4322). For 10 Earth masses at 5 AU: rounder within about 2,000 years, inwards within some 200,000.
- A heavy planet clears a gap in the gas and makes weaker waves (Kanagawa et al. 2018, arXiv:1805.11101). In a deep gap the waves do not make an orbit any rounder once it
  is less stretched than the gas is thick, about 0.05 (after Duffell & Chiang 2015, arXiv:1507.08667, simplified).
- ASSUMPTIONS: the gas is 0.033 times as thick as its distance at 1 AU, growing as distance^(1/4) for the Sun (Hayashi 1981). Around other stars it goes as the square root of temperature over star mass, with the temperature from the snow line: 1.26 times thicker around half a Sun, 0.79 times around two, and stirred with alpha = 0.001. The gap does not change the pull of the gas
  as a whole. Gas that would push planets outwards in some places (corotation) is left out.
- This works at its real pace, because gravity does. But growth is sped up, and so the gas is gone after 3,000 years instead of 3 million. In a usual run planets therefore hardly
  move inwards, and the giant's stirring has little time. Slower growth (`radiusInflation` 10 or less) shows more of both.

## Flung out
Code: [escapes.rs](engine/src/escapes.rs)

A body too fast for the star to hold, and 20 times farther out than the edge of the disk, is taken off the lists. Its energy and spin are booked.

## Moons
Code: [moons.rs](engine/src/moons.rs)

A planet's pull alone cannot keep a visitor: what a body gains in speed on the way in takes it out again, though some go round for years first. To stay, it has to lose energy.
- A planet that is pulling in gas has a disk of it around it, out to 0.4 Hill radii (Martin & Lubow 2011, arXiv:1012.4102). It goes round the planet, not the star, and slows
  bodies down by the same law as the gas around the star. That captures bodies, as in Suetsugu & Ohtsuki 2016 (arXiv:1604.08373).
- How dense it is follows from how much gas falls in. It lands within 1/48 of a Hill radius, because gas from farther out has too much spin (Ward & Canup 2010, AJ 140, 1168), and spreads from there, most of it into
  the planet and the rest outwards. The more slowly it spreads, the more piles up (Canup & Ward 2002, AJ 124, 3404). For a growing Jupiter that makes it a few hundred times denser than the gas around the star at a tenth of a Hill
  radius, and thousands of times closer in. Until version 1.26 this was a number chosen by hand.
- Around a light core this gas is too warm for its weak pull to form a flat disk, and it hardly turns. The formulas are rough there.
- When no more gas falls in, because the wind takes all of it, the disk is gone.
- ASSUMPTIONS: it is as warm as the gas around the star at that distance (close to a planet it is warmer, so thinner), and is stirred as much (alpha 0.001). It has no pull of its own, so it makes no waves that carry heavy moons inwards.
- The same gas makes moons sink. So early ones end in the planet, and the ones left when the gas is gone stay. Canup & Ward (2006, Nature 441, 834) explain Jupiter's moons this way. Tides,
  which move moons later on, are left out for moons that were caught.
- Visitors are rarer here than in reality, because the gas is gone sooner, and each is slowed down more strongly to make up for that. So single captures are quicker than real ones. And real ones were probably much smaller bodies.
- What counts as a moon: a body on an orbit small enough that the star cannot pull it away (Domingos et al. 2006, MNRAS 373, 1227; backwards ones may be about twice as far out),
  for at least 10 years. This is only for the page and never changes the motion.
- Moons are as much too wide as other small bodies (`radiusInflation`), so they hit each other and their planet too easily. And with a few thousand
  bodies even the lightest is a heavy one: 0.0014 Earths in the usual disk, a ninth of our Moon.

## Moons from impacts
Code: [impact_moons.rs](engine/src/impact_moons.rs)

Our Moon probably began as debris of a body like Mars that hit the young Earth off centre. A record only: it never changes the motion.
- **How much debris.** The part of the smaller body that misses the larger one flies on, and some of it ends up in orbit: 2.8 (0.1 / g)^1.25 x (what misses)^2, all as parts of the whole mass, where g is the smaller body
  (Canup 2008, Icarus 196, 518, appendix B). It was fitted to simulations of single hits and is right to within 2 times for hits 0.4 to 0.7 off centre at up to 1.4 times the escape speed, and to 0.8 at up to 1.1 times.
  Tests compare it with four of those simulations and with three by others (Nakajima et al. 2022, Nature Communications 13, 568). Outside of that range, and for bodies with less than a tenth of the mass, there is no good formula, so no moon.
  Hits so hard that pieces fly off make none either.
- **From debris to moon.** ASSUMPTION: half of it becomes one moon and the rest falls down. Simulations give 0.2 to 0.55 (Salmon & Canup 2012, arXiv:1210.0932), so moons may be up to 2 times too heavy. It forms 2.15 times as far
  out as the distance at which the planet would tear it apart (same paper), some 6 planet radii, over the equator. It takes its spin from that of the planet. For its density: ASSUMPTION: rock and ice as in the planet, no metal.
- **No moon** if all of the debris would be vapour, because its gas drags growing moonlets down: planets from 6 Earths on, and icy ones from 1 Earth on (Nakajima et al. 2022). Really that comes gradually.
- **Near the star** its pull takes much of the debris away: what is left is exp(-18.8 days / one round), a fit to simulations of rocky planets ([arXiv:2608.04512](https://arxiv.org/abs/2608.04512)). At 10 days that is 15%.
- **Tides** move the moon, with the same formula, stiffness and Q as for the star (see Turning), sped up as much as growth. A planet that turns faster than its moon goes round pushes it outwards and slows down; otherwise the moon comes down until it
  is torn apart. If both come to turn alike, they stay so, like Pluto and Charon. An Earth with a day of 5 hours and our Moon gets it to 66 Earth radii in 4.5 billion years; in reality it is at 60. Orbits count as round.
- **Later hits.** The planet gets a push and the moon does not. If the push is faster than the moon goes round, the moon is lost. In simulations of such hits a moon at 18 Earth radii mostly survived a tenth of an Earth at 1.4 times the escape speed, and
  mostly did not at 2 times (Citron et al. 2018, arXiv:1806.00506), as with this rule. A second moon from a new impact merges with the first: ASSUMPTION: always. In that paper, one or both last in about 70% of cases.
- A moon that gets half as far out as the star lets it (0.49 Hill radii, as above) is lost. Lost moons nearly always hit their planet in the end (Hansen 2022, arXiv:2210.02603), so their mass stays with it.
- **Why it is not a body like the others:** planets are 50 times too wide here, so it would be inside its own planet. Its mass is counted in that of the planet, and other bodies do not feel or hit it.
- Left out: moons lost when another planet passes close by, how fast the two turned before the hit (it matters if they turned fast), and heat from tides. A planet that starts to pull in much gas loses its moon, because the gas around it slows the moon down.
- How many planets get one: results/NOTES.md.

## Bodies that break
Code: [breaking.rs](engine/src/breaking.rs)

- What a hit does depends on its energy per kilogram, compared with the energy it takes to throw off half of the mass. The formulas come from computer simulations of single collisions
  (Leinhardt & Stewart 2012, arXiv:1106.6084), in the short form of Childs & Steffen (2022, arXiv:2201.05714): strength 1.8, and energy going with speed squared.
- Hits that graze (the centre of the smaller body misses the larger one) and are fast enough bounce; the speed that takes is about 1.1 to 1.6 escape speeds, depending on the angle and the two masses
  (Genda et al. 2012, arXiv:1003.4384). The larger body stays whole, the smaller one may break. All other hits merge into what is left of both, and the rest flies off.
- Speeds are those that bodies of real size would hit with. They are fifty times too wide, so they touch earlier, but gain the missing speed in the sum.
- The rest flies off as equal pieces, evenly spread on a circle in the plane of the hit, 1.1 times faster than they need to escape, as in those papers. They are made of the outside of what broke: see Inside.
- ASSUMPTIONS: no piece is lighter than the lightest starting body, and there are at most `pieces` (12) of them, so a run does not drown in rubble. So the lightest bodies never break, and no dust is made.
  Pieces cannot carry off more energy than the two bodies came with, so after a slow hit everything falls back.
- Bodies with gas never break: the formulas are for rock and ice.

## Heat
Code: [heat.rs](engine/src/heat.rs)

A record for the looks only: it never changes the motion. It is given in degrees above the surroundings.
- A hit turns the energy of the two bodies into heat: half their reduced mass times the speed squared, shared out over both. Heavier planets are hit faster, so they melt and small bodies do not.
  After a grazing hit only the speed that the bounce takes away counts.
- Rock also carries aluminium-26, which is radioactive (half-life 717,000 years). All of it together gives 6.9 million joules per kilogram: 1.2% of the rock is aluminium (Lodders 2003),
  52 millionths of that are aluminium-26 (Jacobsen et al. 2008), and each atom gives 3.12 MeV. It melted real planetesimals larger than about 20 km that formed in the first 2 million years
  (see the review by Lichtenberg et al. 2022, arXiv:2203.10023). That is why the disk starts out glowing.
- Ice takes heat to melt and boil, 3 million joules per kilogram, before its rock can get hot. So the icy outer bodies stay dark.
- Every body loses the same part of its heat each year. ASSUMPTION: two thirds in 1 million years for an Earth, and less time for a smaller one, in proportion to its size. In models a molten Earth takes
  a few million years to become solid (Hamano et al. 2013, Nature 497, 607). Heavier planets are not slower, because what can be seen of a giant is its top.
- Cooling is as much too fast here as growth is, or nothing would ever cool down: 1,000 times in a usual run, so an Earth glows for one or two thousand years after its last big hit.
- ASSUMPTIONS: half of the energy of a hit stays in the body. The starting bodies are molten (1,600 degrees). Gas that falls onto a giant is 1,200 degrees hot. Nothing gets hotter than 4,000, because then rock is vapour.
- What glows on the page is the heat inside, as if there were no crust on top. A real planet gets a dark crust much sooner.

## Inside
Code: [inside.rs](engine/src/inside.rs)

Metal in the middle, rock around it, then water and ice, then gas. A record as well.
- When a body melts, heavy things sink. ASSUMPTION: this has happened in every body, because all start out molten. Real icy bodies far out can stay mixed.
- When two bodies merge, their cores become one. When some of the mass flies off, the lightest goes first and metal last. That is the first of two simple rules that Marcus et al. (2010, arXiv:1007.3212) compared with
  simulations of single collisions: it keeps slightly too much of the core, within about 15%. This is one way to get a planet that is mostly metal, like Mercury.
- Layers have one density each, those of the Earth for metal and rock. That puts the edge of the core of the Earth and of Mercury about where it is.
- Left out: the magnetic field. Whether a planet has one depends on how its core stirs, which nobody can work out from its size and mix: the Earth has one and Venus, nearly its twin, has none. It also seems to matter
  little for keeping air: Earth, Mars and Venus lose about the same amounts today (Gunell et al. 2018, A&A 614, L3).

## Air
Code: [air.rs](engine/src/air.rs)

Bookkeeping only: it never changes the motion. Followed for planets with ground to stand on. Everything is sped up as much as growth is.
- Where it comes from: carbon in the rock. When rock melts it lets go of nearly all its gas (60 to 99% in Elkins-Tanton 2011, arXiv:1011.2710); here all of it. ASSUMPTION: 2% of the carbon of a planet can come out; that gives a planet
  like Venus its 92 bar. 2.2% of the gas by weight is nitrogen, as measured on Venus. Left out: gas that comes out of volcanoes after the planet has hardened, and hydrogen caught from the disk by planets without a gas envelope.
- What carries it off: light that is too violet to see. The young Sun gave 1.6e30 erg per second of it for 100 million years, then less, as age^-1.24, and a fifth of the energy goes into lifting gas (Zahnle & Catling 2017,
  arXiv:1702.03386). That works only on planets on the wrong side of a line: light = a constant times (escape speed)^4, found in the same paper from all known bodies with and without air. Here the line runs through Mars.
- Large hits blow air off: of the air on the bigger body 0.4x + 1.4x^2 - 0.8x^3, where x is (speed / escape speed) times (small mass / big mass) (Schlichting et al. 2015, arXiv:1406.6435).
- Steam rises to the top of the air, where light splits it, and its hydrogen leaves at the same rate as above. So a planet that is too hot for seas dries out. Ice without air above it turns into vapour as fast as the pressure of vapour
  over ice allows, and goes the same way.
- Sea: 37% of the water is on the ground and the rest stays in the rock, as on the Earth (Cowan & Abbot 2014, arXiv:1401.0720). It fills the lowest ground first. The heights are those of the Earth, and lower where the pull is stronger
  (same paper). ASSUMPTION: other planets have the same kind of ground. So 0.023% of water on the ground covers 71% of an Earth.

## Climate
Code: [climate.rs](engine/src/climate.rs), [climate_fits.rs](engine/src/climate_fits.rs)

How warm the ground is, and what of the water is sea, ice or steam. Worked out every 50 years for each planet, and right after every hit.
- With water and air: what comes in equals what goes out. How much heat gets out and how much light is thrown back comes from formulas that Williams & Kasting (1997, Icarus 129, 254) fitted to a detailed model of moist air.
  They hold for 190 to 370 K and up to 10 bar of carbon dioxide.
- ASSUMPTION: clouds cannot be worked out here, so every planet with seas has those of the Earth. One number, how much light ground and clouds throw back (0.3355), is chosen so that the Earth gets its 15 degrees Celsius.
- Ice begins where it is colder than -10 degrees Celsius. The poles are colder than the equator by as much as on the Earth, and ice throws back 62% of the light (North et al. 1981, Rev. Geophys. 19, 91). More ice means less heat means more ice, so
  a planet can freeze over all at once.
- Carbon dioxide: rain washes it out, more of it in the warmth and in thicker air (Haqq-Misra et al. 2016, arXiv:1605.07130), and volcanoes give it back. It settles where both are equal, if the planet has that much. Volcanoes: ASSUMPTION: as many
  for each kilogram of rock as on the Earth today.
- Nothing says at which distance seas can last. A test finds that an Earth keeps them from 0.95 to 1.73 AU; the best detailed models say 0.97 to 1.70 (Kopparapu et al. 2013, arXiv:1301.6674). A planet with little carbon freezes much closer in.
- Dry, boiled or nearly airless planets: the "grey" model of textbooks. How good a blanket the air is, and how much light it throws back, lies on a straight line between Mars and Venus (on scales where each step is ten times more).
  Steam counts as carbon dioxide. ASSUMPTION: other gases do not warm.
- Where it is very cold, carbon dioxide and at last nitrogen fall as snow until only their vapour pressure is left.

## Surfaces
Code: [surface.rs](engine/src/surface.rs)

Puts heat, air and climate together into one record per planet: temperature, air, seas and ice. The numbers beside the picture and the picture itself both come from it. It never changes the motion.
- On rock that is still hot, water is steam. ASSUMPTION: a crust keeps the heat in once the rock is 700 degrees above its surroundings, and lets all of it out above 1,200.
- The light a planet gets follows from its distance and the mass of the star: 278.3 K at 1 AU for a black ball around the Sun. ASSUMPTION: a grown-up star shines as mass^4. (The snow line belongs to the young disk and follows another rule, below.)
- Giants have clouds of ammonia, of water, or none, depending on the warmth (Sudarsky et al. 2000, arXiv:astro-ph/9910504). Those with less gas than rock and ice are blue, like Neptune. Their temperature is that of a black ball in
  the same light, and stands for the clouds.
- For the eye only: how much sea, ice and air there is comes from the numbers above, and the tilt of the axis from the hits (see Turning). But where the coasts, craters and bands lie, and the tilt of planets with much gas, are random, always the same for the same planet. Clouds are drawn over
  seas and over hot thick air.

## Turning
Code: [spin.rs](engine/src/spin.rs)

How long a day is, and how the axis is tilted. A record only: it never changes the motion.
- Two bodies that merge off centre keep their spin (angular momentum): what each had, plus reduced mass x speed x distance off centre for the hit itself. Kokubo & Genda (2010, arXiv:1003.4384) do the same, and like them this leaves
  grazing hits that bounce out, because they change little. Bodies start without spin, also as in that paper. It hardly matters, because each merger brings far more.
- Bodies are 50 times too wide here, and would be set turning far too fast. So the hit is worked out for two bodies of real size that meet at the same angle, with the speed they would have then. That is how it is decided
  whether they break, too.
- How hard a planet is to set turning follows from its layers (see Inside). For the Earth that gives its real size and 0.35 x mass x radius^2; measured is 0.33.
- Nothing can turn faster than its own pull can hold together: about 1.4 hours for an Earth. ASSUMPTION: spin beyond that leaves with a little matter from the equator, which is not followed. If the hit made a moon, that takes its share of the spin first (see Moons from impacts). After a hit that breaks a body, the rest turns as fast as before.
- Most planets end up with days of 2 to 20 hours, as in that paper. That is right for young ones: the hit that made our Moon left the Earth with a day of about 5 hours, and the Moon has slowed it down since.
- Tides of the star slow planets down, until one turn takes as long as one round and the same side always faces the star; those of a planet do the same to its moons (Gladman et al. 1996, Icarus 122, 166). The time grows
  as distance^6, so this matters close in and nowhere else: some 100,000 years for an Earth at 0.1 AU, and 100 billion at 1 AU. Sped up as much as growth. ASSUMPTIONS: stiffness 3e10 pascals and Q = 100, about right for solid rock. If Q is
  wrong by 10 times, the edge moves by only 1.5 times in distance. The spin goes straight from the old to the new one, and every orbit counts as round, so there is nothing like the three turns in two rounds of Mercury.
- **Tilts are too often near 0 or 180 degrees.** In reality hits come from all sides, and any direction of the axis is equally likely (same paper). Wide bodies touch while they are still far apart sideways, but the disk is too thin for them to be as far apart in
  height. So 32% of the axes lie within 30 degrees of the plane of the orbit, where 50% should. With bodies 15 times too wide it is 42% (results/NOTES.md). The length of the day does not suffer.
- Left out: planets with more than 2% gas. The gas brings most of their spin, and by itself would make them turn about as fast as they can. Jupiter and Saturn turn at a third of that, probably because their magnetism braked them (Batygin 2018,
  arXiv:1803.07106), and nobody can work out yet how much for a given planet. Also left out: how moons that were caught slow down their planet, how other planets make an axis sway, and what tilt and day do to the climate.

## Approximations
- On the screen the star is drawn far larger than it is, and bodies near it are shown farther out, or it would cover them (`page/js/star.js`). The engine and all numbers use the real distances.
- Bodies that go round the star more than 1.5 times per second of watching are shown going round more slowly, at most 2.5 times, or they would seem to run backwards (`page/js/whirl.js`). In a pause they are where they really are.
- Starts with planetesimals, not micron dust.
- Close encounters: a pair that comes close is moved in many small steps (Chambers 1999, engine/src/close_passes.rs).
  Hits during such a pass are looked for in every one of those steps, because the pair bends its own path; for all others, along a straight line from
  where each body was to where it is. Bodies inside 0.01 AU are absorbed by the star.
- After a grazing hit two bodies slide past each other: the speed straight towards each other is lost, the speed sideways stays, and is at least what they need to get away
  (a fit to simulations of such hits, Kokubo & Genda 2010, arXiv:1003.4384).

## Gas drag
Code: [drag.rs](engine/src/drag.rs)

- The gas slows a body down as air does a ball: force = drag coefficient x area x density x speed^2 / 2 (Adachi et al. 1976, Progress of Theoretical Physics 56, 1756). The size is the real one, not the widened one. The coefficient depends on the speed
  compared with that of sound and on how sticky the gas is, in the form given by Tanigawa et al. 2014 (arXiv:1401.4218).
- The density follows from the mass of the gas and how thick it is: 3.4e-10 g/cm^3 at 1 AU in the usual disk, and much less farther out and above the middle.
- The headwind: the pressure of the gas carries part of its weight, so it goes round slower than a body, by 0.15% at 1 AU and more farther out (45 m/s there). This follows from how warm and how spread out it is.
- What it does: bodies this large are hardly slowed down. One of 1% of an Earth with an orbit stretched by 0.01 needs about 15 million years, and 15,000 with the speed-up. Until version 1.26 it took 2,000, about seven times too fast.
- Left out: that heavy bodies hold some gas around them and so catch more wind (Inaba & Ikoma 2003), and that a gap thins out the gas for others.
- `dragStrength` (1 = real) is for trying things out.

## Energy and spin
Code: [energy.rs](engine/src/energy.rs), [check.rs](engine/src/check.rs)

Nature loses neither energy nor spin (angular momentum), so what gets lost here shows how large the errors are. The page has both under **All numbers**.
- Some things may change them: hits, drag, gas that is pulled in, bodies that fall into the star or leave. Those changes are booked, and only the rest counts as an error (engine/src/energy.rs).
- The error is a share of what there was at the start. With many bodies the sum takes seconds, so a thread of its own works it out now and then, and the page shows the last answer (engine/src/check.rs).
- Lost energy says nothing about hits that were missed. For that, count mergers over several seeds.

## Drawing a new system
Code: [draw.rs](engine/src/draw.rs)

Real disks differ enormously, so a random system and every next one in auto mode gets a star and a disk drawn from what astronomers measured. Nothing is chosen to get a certain kind of planet. The recipe is that of a
published study which grew thousands of systems in a computer (Emsenhuber et al. 2021, arXiv:2007.05562), and of Burn et al. 2021 (arXiv:2105.04596) for stars of other masses.

| what | how it is drawn | from |
|---|---|---|
| star | number falls as mass^-2.3, from 0.5 to 2 Suns; half are lighter than 0.76 | Kroupa 2001 |
| gas | half of the disks have more than 3.2% of the star's mass; two thirds lie between 1.4 and 7%, all between 0.4 and 16% | the youngest disks, Tychoniec et al. 2018 |
| elements | iron first: two thirds of the stars have between 0.6 and 1.6 times as much as the Sun. Silicon, magnesium, carbon and oxygen rise with it, oxygen only half as steeply, and each star is a little off that line | Santos et al. 2005 (iron), Bitsch & Battistini 2020 (arXiv:1911.09725), Brewer & Fischer 2016 (arXiv:1608.06286) |
| solids | follow from the elements (see [Materials](#materials)): for the mix of the Sun 0.51% of the gas as rock and metal, and 0.25% as water ice where it freezes. Ice that is vapour is left out | Lodders 2003, Oberg et al. 2011 |
| size | the gas reaches 10 AU x (gas / 0.002 Suns)^0.625, the solids half as far | Andrews et al. 2010, Ansdell et al. 2018 |
| where the disk begins | where one round takes as long as the young star needs to turn once, because its magnetism holds the gas off there: 4.7 days in the middle, 0.055 AU around a Sun; two thirds lie between 2.3 and 9.6 days | Venuti et al. 2017 |
| how long the gas lasts | like radioactive atoms: 2.5 million years on average, 1.2 for stars above 1.3 Suns | Mamajek 2009 |

- A disk counts as gone when it loses no more gas than the wind takes. From that follows how fast the gas has to fade (`gasTau`). The wind empties a very light disk sooner than some of the drawn lifetimes, and then the wind decides.
- ASSUMPTION: the limits for stars. Lighter ones are the most common of all, but not tried here yet. Heavier ones are rare.
- What the elements change: two thirds of the drawn disks are 29 to 50% ice far out, and in two thirds 29 to 35% of the rock near the star is metal. Solids are 0.6 to 1.2% of the gas. Middle values: 40%, 32% and 0.8%. Most stars near us have less carbon for their oxygen than
  the Sun, which leaves more for water. ASSUMPTIONS: all differences between stars in Bitsch & Battistini are real, though some come from the measuring, and the elements differ independently apart from these rules.
- Until version 1.28 the solids were 1.49% of the gas, half of it ice, with methane and ammonia ice, which need far more cold. Until 1.37 they were 1.06%, and every system had the same mix, 54% ice far out: all oxygen that rock does not need was taken to be in water. But much of it is in carbon
  monoxide and carbon dioxide. That leaves 33% ice for the mix of the Sun. Pluto is about a third ice (McKinnon et al. 2017). About 40% of the oxygen between the stars has not been found (Öberg & Bergin 2021, arXiv:2010.03529), so the ice may still be too much.
- Uncertain: lifetimes (Pfalzner et al. 2022, arXiv:2210.02420, argue that most disks last more than 5 million years), and the mass of young disks, because dust that has already grown into larger bodies does not show.
- How often giants come out of this: results/NOTES.md. `solar-engine survey` repeats the count.

## Where solids and gas begin
Code: [disk.rs](engine/src/disk.rs), [settings.json](engine/settings.json)

- These are the defaults, for the preset Light disk and for what a random system does not draw. The disk spans 0.055 to 12 AU, and its inner edge is where one round takes 4.7 days (see Drawing a new system). iceLine 2.7 AU; far beyond it bodies are 33% ice, which follows from the mix of the Sun (see Materials), and that ice makes the solids 1.5 times as dense there.
- None of these borders is a sharp line (engine/src/disk.rs). From 1.8 to 4 AU the ice climbs from 0 to 33% and the density to x1.5, halfway
  at 2.7. The solids fade out between 8 and 18 AU, with half left at 12, and fade in from 0.055 to 0.08 AU. One setting, `blur` (1.5, an
  ASSUMPTION), sets how wide all of these are. The width is a guess, but that they are gradual is not: the snow line moved while the bodies
  formed (Oka et al. 2011, arXiv:1106.2682), kinds of asteroids are mixed across the belt (DeMeo & Carry 2014, arXiv:1408.2787), and disks
  seen around other stars fit a fading edge better than a cut-off one (Hughes et al. 2008, arXiv:0801.4763).
- Solids: 30 Earth masses by default, close to the minimum-mass solar nebula out to 12 AU (about 29, from 7.1 and 30 g/cm^2
  at 1 AU, falling as r^-1.5; Hayashi 1981). The preset Gas giants has 240.
- How steeply the solids per area fall with distance is `diskSlope`, 1.5 by default as in Hayashi 1981. Then 7.0 of the 30 Earth masses start inside 1.5 AU (3.3 of them inside 0.5), and 10.3 inside
  the snow line; with 1, the default before version 1.13 and still that of the presets with gas giants, 2.6 (0.8) and 4.9. Until version 1.37 there was more ice far out, so these were smaller. Before version 1.30 the disk began at 0.5 AU. The gas always falls as r^-1, because the simple rule for its pull needs that.
- Gas: 100 times the solids, spread as r^-1 out to 30 AU (gasExtent), decaying as exp(-t/gasTau), 3000 yr by default.
- Star mass also moves the snow line, as mass^(2/3): 1.7 AU around half a Sun, 4.3 around two. While planets form, the gas falling onto the star warms the disk more than the starlight does, up to about 3 Suns, and that inflow goes as the mass of the
  star (Kennedy & Kenyon 2008, arXiv:0710.1065, section 6.1). Until version 1.28 it went as mass^2, which fits the light of grown-up stars: 0.7 and 10.8 AU. A heavier star also shortens the step, and disk mass sets the gas, unless
  iceLine, dt or gasDiskMass is given (engine/src/settings.rs).

## How giants grow
Code: [gas.rs](engine/src/gas.rs)

- When a core starts to pull in gas follows from how much still falls onto it. Falling rock and ice heat the gas around a core, and that heat keeps the gas from shrinking and drawing in more. A core of 10 Earths is
  heavy enough if less than 1 millionth of an Earth per year falls onto it, and the mass that is needed goes as that rain to the power 0.25 (Ikoma et al. 2000, ApJ 537, 1013: 0.2 to 0.3; ASSUMPTION: as much dust in that gas
  as between the stars). Until version 1.28 it was always 10 Earths, chosen by hand.
  - Bodies here are few and large and stand for many small ones. So the rain is an average over the time that the gas around the core takes to cool. A body that has only just come together counts as one big hit.
  - The rain is counted at the real pace: what falls in one simulated year is taken as spread over 1,000 real ones. So this depends on the growth speed-up as far as real growth is not exactly 1,000 times slower.
- After that gas comes in only as fast as it can cool: a planet becomes 2.7 times as heavy in 100 million years x (mass in Earths)^-2.5 (same paper), which is 320,000 years for 10 Earths, or 320 with the usual speed-up,
  and 1.8 million for 5. So light cores hardly get any before the gas of the disk is gone.
- How heavy a giant gets follows from the gas that flows past it (Tanaka, Murase & Tanigawa 2020, arXiv:1907.02627):
  - The gas of the disk flows to the star and fades by that. The gas that is lost in a year is what planets can catch, minus what a wind blows away.
  - A planet catches the share S / (S + F). S is the area it sweeps clean per year, 0.29 (m/M)^(4/3) / thickness^2 / gap; F is the area that the flow fills up,
    3 pi alpha thickness^2 (both in distance^2 x angle per year). `gap` says how many times thinner the gas near its orbit is. It grows with mass^2, so a heavy planet catches a smaller share.
    With the usual settings at 5 AU: 80 to 90% at 10 to 300 Earth masses, 65% at 1,000, 47% at 3,000.
  - The outermost planet comes first, and the next one gets what it lets through.
  - The wind (`gasWind`) takes 1e-9 star masses per year in a disk that lives 3 million years, the low end of what the paper uses. When only that much is lost, giants stop growing:
    in the usual disk when a third of the gas is left, after 3,300 years. A core that is ready after that stays small, like Uranus and Neptune.
  - A lone core of 12 Earths onto which nothing falls gets, in the usual disk, 2.2 Jupiter masses if it starts at once, 0.6 after 1,500 years, and next to nothing after 3,000 (results/NOTES.md).
  - ASSUMPTIONS: everything here is sped up as much as the fading of the gas. alpha is 0.001, as for the waves; for heavy planets it hardly matters, because less stirring means a deeper gap, but also a slower flow to compete with. The gas flows in at the same rate everywhere, which holds for gas that thins out as
    1 / distance. Between `gasStart` and `gasExtent`, giants can form; the gas lost to the star does not make it heavier. The gas right around a core at the start is not counted.
  - Until version 1.13 a fixed limit of 318 Earth masses did this, or the gas within reach if that was less. Older saved runs go on with the new rule.

## What the gas looks like
Code: [gas_view.rs](engine/src/gas_view.rs), [gas.js](page/js/gas.js)

For looking at only: it never changes the motion. How much gas there is at each distance comes from the rules above and two published results:
- It thins out as 1 / distance and fades with `gasTau`, everywhere at once. Its edges are as soft as those of the solids (`blur`).
- A heavy planet clears a ring around its orbit. How deep and how wide follows from its mass, how thick the gas is and how strongly it is stirred, by a fit to simulations (Kanagawa et al. 2017, arXiv:1609.02706; its corners are
  rounded here). For Jupiter at 5 AU less than 1% is left, and the ring reaches from 2.3 to 7.7 AU with its slopes. The fit was made for planets from 17 Earths to two Jupiters; outside of that it is a guess. Where gaps overlap, they are multiplied.
- The gas a planet catches does not flow on towards the star, so the disk inside its orbit gets thinner by that part: in a steady flow the amount of gas goes as the flow (Tanaka et al. 2020). This is how giants can empty the
  inner disk (Tanigawa & Tanaka 2016, arXiv:1510.06848). ASSUMPTIONS: the inner disk follows at once, and it does not fill up again when the wind takes what planets could still catch.
- The gas around a planet that is pulling it in is the disk described under [Moons](#moons), out to 0.4 Hill radii.
- Left out: the spiral waves that planets make in the gas, and streams from the disk to the planet. And the bodies do not feel the gaps and the thinner inner disk: drag and pull work with the smooth disk.
- For the eye only: real gas like this is all but invisible. Its colours show warm and cold, and its brightness goes as the amount to the power 0.3, or only the surroundings of the star could be seen. Gas around a planet has a scale of its own, and close views show less of the rest.

## Materials
Code: [mix.rs](engine/src/mix.rs), [materials.rs](engine/src/materials.rs), [giant_gas.rs](engine/src/giant_gas.rs)

- Bookkeeping only: what a body is made of never changes its motion. But the mix of the whole system decides how many solids there are and how they are spread. Each body's rock and ice are split by the disk temperature where it
  starts, T = 170 K x (snow line / distance)^(1/2) (Hayashi 1981). The snow line moves with the mass of the star (above).
- The mix: star, gas and solids come out of one cloud. Five elements differ from system to system: iron, silicon, magnesium, carbon and oxygen, each compared with the Sun (Lodders 2003). ASSUMPTION: nickel goes with iron, and sulfur, calcium and aluminium go with silicon.
- Who gets which atom: sulfur takes iron and the rest of the iron is metal. Silicon, magnesium, calcium and aluminium take the oxygen they need to become rock. Of the carbon 25% is in solid grains, 12.5% in carbon dioxide and 62.5% in carbon monoxide
  (Oberg et al. 2011, Table 1), and both gases take oxygen too. All oxygen that is left is in water. So a star with much carbon has dry planets, and one with much oxygen icy ones. Others find the same trend (Bitsch & Battistini 2020). ASSUMPTION: carbon is split like that everywhere.
- The gas: hydrogen and helium everywhere, and whatever is not frozen at that distance: steam inside the snow line, and carbon dioxide and carbon monoxide much farther out. A planet takes in gas with the mix at its own place, so a giant tells by its carbon and oxygen where it grew (Oberg et al. 2011).
  The page shows them as molecules: below 1,150 K carbon is in methane, above it in carbon monoxide (from Lodders & Fegley 2002, Icarus 155, 393, at 1 bar).
  Left out: nitrogen and noble gases, because nobody has measured how they differ between many stars; grains that drift inwards and turn into gas there; and solids that dissolve in the gas of a giant. Real giants therefore have more of everything heavy in their gas: Jupiter about 3 times the Sun.
- Carbon and sulfur: bodies near the star have far less of them than the dust between the stars, because the inner disk was much hotter at first, and what turned into gas there did not come back (Li et al. 2021,
  arXiv:2104.02702). Closest in, 3% of the carbon and 8% of the sulfur are left, which gives what the Earth has (Wang et al. 2018, arXiv:1708.08718); a test compares its six main elements. Farthest out all of it is there.
  ASSUMPTION: in between they rise together with the ice. The iron of the lost sulfide stays as metal, which counts as 11% nickel, so there is about 3% nickel instead of 2.
- Rock is not quite dry: 0.08% of it is water, the least that Piani et al. (2020, Science 369, 1110) measured in the meteorites that are most like the Earth. Runs from before version 1.22 go on without it.
- Left out: that radioactive heat dried out small icy bodies which formed early (Lichtenberg et al. 2019, arXiv:1902.04026). It would look like a snow line farther out.
