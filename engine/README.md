# The engine in Rust

Calculates the planets outside the browser: gravity on the graphics card, everything else on all processor cores.
For now it is a trial that takes the same steps as `js/core`, to measure speed. The page does not use it yet.

## Try it
```
node export.js start --n=10000 disk.bin          # a starting disk of 10,000 bodies
cargo run --release -- disk.bin --steps=1000     # run it on the graphics card
```
Options: `--threads=8`, `--processor` (gravity without the card), `--out=end.bin` (save where it ended).

It prints the time per step, and "lost" energy and spin. Nature loses neither, so those should stay tiny. If you change the physics and
they jump, something broke.

## Reading the code
Start with `src/settings.rs`: change a number, run it again and see what happens. Then, in this order:

| File | What it does |
|---|---|
| `sim.rs` | the lists of bodies, and one step from start to end |
| `gravity.wgsl` | the pull of every body on every other one, as the graphics card does it |
| `gravity.rs` | the same on the processor |
| `orbits.rs` | the motion around the star |
| `collisions.rs` | merging, bouncing, falling into the star |
| `drag.rs` | the headwind from the gas |
| `pairs.rs` | finding bodies near each other without looking at every pair |
| `close_passes.rs` | bodies that pass so close that one step is too long |
| `energy.rs` | the books: is anything lost? |
| `card.rs` | sending work to the graphics card |
| `vectors.rs`, `main.rs` | arithmetic with positions; reading the options and printing the results |

If you know some Python, three things will look new:
- `let x = 5;` makes a name that cannot change. `let mut x = 5;` makes one that can.
- `&list` lends a list to a function that only reads it, `&mut list` to one that may change it. The compiler checks that nobody
  reads a list while another part changes it, which is what makes it safe to use all processor cores.
- `par_iter` is a loop shared out over the cores. `iter` is the same loop on one.

## Checking it against js/core
```
node export.js run --steps=100 disk.bin js.bin
cargo run --release -- disk.bin --steps=100 --processor --out=rust.bin
node export.js compare js.bin rust.bin
```
Both must end with the same mergers and bounces, and nearly the same positions. They cannot be identical, because the two languages round
sines and roots differently. Two runs of the engine on the processor are identical, whatever the number of threads.
