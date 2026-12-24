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
