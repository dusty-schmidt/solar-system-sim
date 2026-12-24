# Speed log

`node tools/bench.js`, run alone on the reference machine (Intel Core Ultra 7 270K Plus, Node 26). Milliseconds per step;
lower is better. Add a row for every change that is meant to affect speed.

| Change | default-500 | default-2000 | heavy-500 | giants |
|---|---|---|---|---|
| Baseline (v0.9.0) | 0.692 | 7.534 | 0.842 | 0.255 |
| Pair searches keep their sorted order and reuse memory (results bit-identical) | 0.539 | 6.640 | 0.613 | 0.171 |
| Gravity on 8 threads (`--threads=8`; results bit-identical) | 0.329 | 3.098 | 0.413 | 0.149 |

In the browser (headless Chromium, 500 bodies, speed slider at maximum): 9.6 simulated years per second before these changes,
32.5 after. Besides the two changes above, the worker no longer rests 10 ms between slices when it is behind.

Gravity alone, microseconds per call, by thread count (the machine has 8 fast and 16 slow cores):

| Bodies | 1 | 3 | 4 | 6 | 8 | 12 | 16 |
|---|---|---|---|---|---|---|---|
| 300 | 186 | 101 | 84 | 64 | 54 | 45 | 46 |
| 500 | 514 | 266 | 209 | 162 | 134 | 96 | 86 |
| 2000 | 8166 | 4288 | 3298 | 2473 | 2239 | 1603 | 1415 |

Letting idle helper threads spin instead of sleep gained up to 20% at 500 bodies and kept their cores fully busy; not used.

Full runs with `--threads=8` (30000 yr, n=500) ended exactly as the one-thread runs in sweep-wide-disk.csv did: the default disk,
seed 1, with 288 bodies and 212 mergers in 527 s instead of 1225 s; the 240 Earth-mass disk, seed 3, with 164 bodies, 336 mergers and
two giants. Firefox 162 ran the worker at 38 simulated years per second on 8 threads, and 21.5 on one thread without the headers.

Light particles (0.9.7), measured on a slower 4-core cloud machine, so do not compare with the table at the top. Milliseconds per step:

| Case | 1 thread | 3 threads |
|---|---|---|
| light-2000 (500 bodies, 2000 light particles) | 14.6 | 8.6 |
| belt-5000 (20 bodies, 5000 light particles) | 3.1 | 3.0 |
| belt-5000 with the 5000 as ordinary bodies of almost no mass | 155 | not measured |

With hundreds of bodies most of the time goes to their pull on the particles, which the threads share. With few bodies it goes to
moving the particles along their orbits, which runs on one thread.

## Ways to do the gravity, compared (2026-12-24)

One calculation of all pulls between bodies, in milliseconds, in headless Chromium 159 on the reference machine with an NVIDIA RTX 5070 Ti,
bodies of all sizes. Second of two runs.

| Bodies | Graphics card | JavaScript, 1 core | Compiled C (WebAssembly), 1 core | Same in 32 bits | Far groups as one (tree), 1 core |
|---|---|---|---|---|---|
| 500 | 2.7 | 0.5 | 0.7 | 0.4 | 0.3 |
| 2,500 | 2.9 | 10.5 | 12.6 (6.4 in run 1) | 4.6 | 1.8 |
| 5,000 | 2.8 | 35 | 26 | 18 | 4.1 |
| 10,000 | 3.0 | - | 107 | 75 | 9.5 |
| 20,000 | 5.7 | - | 430 | 303 | 22 |
| 50,000 | 13.9 | - | - | 1875 | 64 |

- Errors against 64 bits, relative to the total pull on a body: graphics card 6e-7 in the median at 2,500 bodies, 1.8e-6 at 20,000. The tree
  (compiled, opening angle 0.4) is off by 1e-2, because the pulls from all around a disk nearly cancel; at 0.2 it is 2e-3 and three times slower.
- So: the card, and the processor below the point where the trip to the card takes longer. Compiled code gains at most 2x and would need a
  build step. The tree is fast but far less exact; it is an option for tens of thousands of bodies without a graphics card.
- Firefox 162 on Linux has WebGPU off. Switched on by hand, each calculation took 100 ms, whatever the number of bodies.

The whole page, simulated years per second at the highest speed, same machine, one 20 s run each (0.9.11; 0.9.13 gives the same within 10%):

| Bodies | Firefox, 8 threads | Chromium, 8 threads | Chromium, graphics card |
|---|---|---|---|
| 2,500 | 3.0 | 2.6 | 2.2 (0.9.13 picks the processor here) |
| 5,000 | 0.89 | 0.85 | 1.54 |
| 10,000 | 0.25 | 0.22 to 0.25 | 0.77 |

At 10,000 bodies a step on the card takes about 13 ms, and gravity is only 3 of them. The rest is orbits, close passes and collisions, on one core.

## The engine in Rust, trial (2026-12-24)

`engine/` on the reference machine, outside the browser: gravity on the RTX 5070 Ti, the rest on 8 fast cores. Milliseconds per step. A backup was running
during all runs, using about 40% of one core. The JavaScript column is js/core with the same card and 8 gravity threads, in Node 26.

| Bodies | JavaScript | Rust | of which gravity | close passes | collisions | orbits | drag |
|---|---|---|---|---|---|---|---|
| 2,500 | - | 0.88 | 0.60 | 0.13 | 0.08 | 0.02 | 0.04 |
| 5,000 | - | 1.98 | 1.23 | 0.33 | 0.18 | 0.06 | 0.11 |
| 10,000 | 10.0 to 10.3 | 3.9 | 2.3 | 0.7 | 0.35 | 0.09 | 0.22 |
| 20,000 | 34.6 | 8.0 | 4.7 | 1.6 | 0.9 | 0.17 | 0.39 |
| 50,000 | - | 21.6 | 13.6 | 4.6 | 2.4 | 0.32 | 0.80 |

- At 10,000 bodies: one core 5.2, all 24 cores 4.1. Gravity on the processor instead of the card: 12.8 on 8 cores, 10.3 on 24.
- Gravity on the card in 64 bits: 15.5 at 10,000 bodies and 320 at 50,000. So 64 bits are quicker on the processor, and this mode was removed.
- After 100 steps the card and the processor had the same bodies, with positions within 2.4e-8 AU (median 1e-11).
