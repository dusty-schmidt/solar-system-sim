# Speed log

`node tools/bench.js`, run alone on the reference machine (Intel Core Ultra 7 270K Plus, Node 26). Milliseconds per step;
lower is better. Add a row for every change that is meant to affect speed.

| Change | default-500 | default-2000 | heavy-500 | giants |
|---|---|---|---|---|
| Baseline (v0.9.0) | 0.692 | 7.534 | 0.842 | 0.255 |
| Pair searches keep their sorted order and reuse memory (results bit-identical) | 0.539 | 6.640 | 0.613 | 0.171 |
