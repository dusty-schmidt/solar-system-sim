# Speed log

Milliseconds per step; lower is better. Reference machine: Intel Core Ultra 7 270K Plus (8 fast and 16 slower cores), NVIDIA RTX 5070 Ti.
Measured with `solar-engine measure --steps=1000 --n=...`. Add a row for every change that is meant to affect speed.

| Version | 2,500 bodies | 10,000 | 20,000 | 50,000 |
|---|---|---|---|---|
| Earlier version, in the browser, with the card (0.9.16) | - | 13 | - | - |
| Same calculations outside the browser (Node) | - | 10.0 to 10.3 | 34.6 | - |
| Rust, first trial | 0.88 | 3.9 | 8.0 | 21.6 |
| Rust, each sum on the card split into 16 parts | 0.38 | 1.75 | 5.1 | 16.9 |

A backup was running during the Rust runs, using about 40% of one core. At 10,000 bodies the last row is 5.7 simulated years per second; the browser version reached 0.77.
Of the 1.75 ms, gravity takes 0.57, close passes 0.53, collisions 0.32, drag 0.14 and orbits 0.07.

## What the parts are for
A graphics card has thousands of small workers. With one sum per body, 10,000 bodies keep only some of them busy. So each sum is split, and the parts are added at the end:

| Parts | 1 | 2 | 4 | 8 | 16 | 32 |
|---|---|---|---|---|---|---|
| 2,500 bodies | 0.93 | 0.59 | 0.47 | 0.41 | 0.38 | 0.40 |
| 10,000 | 3.79 | 2.55 | 2.01 | 1.90 | 1.75 | 1.77 |
| 50,000 | 22.0 | 19.2 | 17.8 | 17.0 | 16.9 | 16.6 |

## Tried and not used
- **All cores instead of the 8 fast ones:** 4.1 instead of 3.9 in the trial. The fast ones wait for the slow ones.
- **Gravity on the processor:** 12.7 at 10,000 bodies.
- **Gravity on the card with 16 digits instead of 7:** 15.5 at 10,000 bodies and 320 at 50,000, slower than on the processor.
- **Treating far-away groups as one body (a tree):** 9.5 for gravity at 10,000 bodies, on one core. Its error is 1%, against 0.0001% on the card, because
  the pulls from all around a disk nearly cancel. An option for tens of thousands of bodies without a card.
