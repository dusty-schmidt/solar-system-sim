# Guide to the code

For learning from it as much as for changing it. The calculating happens in `engine/`, a program in Rust. The browser only draws: `page/`.

## Try it
```
cd engine
cargo run --release                             # the engine with its page, at http://127.0.0.1:8765/
cargo run --release -- --page=../page           # the same, but after a change to the page a reload is enough
cargo run --release -- measure --steps=1000     # without a page: how long does each part of a step take?
cargo run --release -- measure --n=10000 --processor     # 10,000 bodies, without the graphics card
cargo test --release                            # is everything still right?
```
`measure` takes every setting in `engine/settings.json` as an option. It also prints the energy and spin that got lost. Nature loses
neither, so those should stay tiny. If you change the physics and they jump, something broke.

Things to change first, and what to look for:
1. Run `measure --n=300 --steps=20000` with `--radiusInflation=50`, `10` and `1`. At 1, bodies have their real size. How many mergers are left?
2. Run `measure --n=300 --diskMass=0.0012 --steps=100000` with `--giantWidth=50` and `1.3`. Do narrow giants swallow less, and fling more out?
3. In `gravity.rs`, make the pull fall with the distance instead of its square. Do orbits survive? What does `cargo test` say?
4. In `moons.rs`, let the gas around a giant turn the other way (swap the signs of `[-y, x, 0.0]` in `gas_around`, `gas.rs`; that turns the gas around the star as well). Which moons are left, and where?
5. In `collisions.rs`, let every hit bounce. Do planets still form?
6. In `heat.rs`, make `COOLING` ten times longer. How long do planets glow, and where do seas appear last?
7. In `late.rs`, make the first number of `LONGER` 40 and `STEPS_PER_ROUND` 1. How much energy gets lost in the test of the late stage now?

## Reading the engine
Everything is in `engine/src/`. Start with `settings.rs` and `sim.rs`; the other files are what one step in `sim.rs` calls. In this order:

| File | What it does |
|---|---|
| `settings.rs` | what a run starts with; the list itself is `engine/settings.json` |
| `sim.rs` | the lists of bodies, and one step from start to end |
| `gravity.rs` | the pull of every body on every other one, on the processor |
| `gravity.wgsl` | the same on the graphics card |
| `card.rs` | sending work to the graphics card and getting it back |
| `orbits.rs` | the motion around the star |
| `collisions.rs` | merging, bouncing, falling into the star |
| `breaking.rs` | hits so hard that bodies break |
| `disk.rs` | the bodies at the start |
| `escapes.rs` | bodies flung out of the system |
| `drag.rs`, `gas.rs` | how the gas slows bodies down; heavy bodies pulling gas in |
| `gas_pull.rs` | the gravity of the gas, which turns orbits, makes them rounder and moves planets |
| `planets.rs` | the list of planets for the page, and how moons move between two steps |
| `moons.rs` | the gas around giants, with which they catch moons; who is a moon of whom |
| `pairs.rs` | finding bodies near each other without looking at every pair |
| `close_passes.rs` | bodies that pass so close to each other or the star that one step is too long |
| `inner.rs` | bodies close to the star, which take several short steps in every usual one |
| `early.rs` | the early stage: coarser steps until the first heavy planet |
| `late.rs` | the late stage: when it begins, and what makes the last millions of years quick to work out |
| `energy.rs` | the books: is anything lost? |
| `check.rs` | looks at the books while the run goes on |
| `heat.rs` | how hot each body is: hits warm it, then it cools |
| `inside.rs` | the layers of a body, from the metal core to the gas on top |
| `air.rs` | where the air of a planet comes from, what carries it off, and how much of the ground water covers |
| `climate.rs`, `climate_fits.rs` | how warm the ground gets with that air, and whether water is sea, ice or steam |
| `surface.rs` | heat, air and climate put together: what a planet looks like |
| `materials.rs`, `history.rs`, `biography.rs` | what bodies are made of, what happened to them, and both for one body as shown on the page |
| `save.rs` | saving a run and loading it |
| `draw.rs` | draws the star and the disk of a new system from what astronomers measured |
| `survey.rs` | grows many systems and counts their giants, to compare with real stars |
| `show.rs` | keeps the run going at the chosen speed, and makes the pictures for the page |
| `auto.rs` | auto mode: when planets will meet, the pace that follows from it, and when to start a new system |
| `picture.rs` | what is sent to the page, and how it is packed |
| `server.rs` | sends the page and the pictures to browsers |
| `page.rs` | the files of the page, copied into the program |
| `launch.rs` | finding a free port and opening the browser |
| `main.rs`, `vectors.rs` | the options of the program; arithmetic with positions |

If you know some Python, three things will look new:
- `let x = 5;` makes a name that cannot change. `let mut x = 5;` makes one that can.
- `&list` lends a list to a function that only reads it, `&mut list` to one that may change it. The compiler checks that nobody
  reads a list while another part changes it, which is what makes it safe to use several processor cores.
- `par_iter` is a loop shared out over the cores. `iter` is the same loop on one.

## Where the work happens
- Gravity is by far the most work: with 10,000 bodies there are 50 million pairs in every step. It is the same small sum every time, which is what a
  graphics card is made for. It calculates with about 7 digits, enough for these small pushes.
- Everything else is on the processor, with about 16 digits. It is faster there: lots of different small cases, and little of each.
- The trip to the card and back takes time, so with few bodies the processor is faster at gravity too. `choose_gravity` in `show.rs` times both.
- With many bodies most of the time goes to the few in a hundred near the star, because they take 8 or 16 short steps in every usual one (`inner.rs`).
- Any card with Vulkan works, whatever the brand, and on a Mac any with Metal. Without one, the processor does it all.

On the processor a run is the same to the last digit every time, with any number of threads. On the card it is not.

## The page
The engine sends a picture 20 times a second to a browser on the same computer, and at most 5 times to other devices, which may be on a slow connection. With 10,000 bodies those get 2 or 3, and move the bodies in between by themselves. A picture is a short JSON text followed by lists of numbers; `picture.rs` packs it.

| File in `page/js/` | What it does |
|---|---|
| `index.html`, `style.css`, `phone.css` | what is on the page, how it looks, and what is different on a phone (these three are in `page/` itself) |
| `phone.js` | which sheet is open on a phone |
| `main.js` | the controls, and the wiring between the others |
| `engine.js` | the connection; unpacks the pictures |
| `readouts.js` | every number and line of text about the run |
| `settings.js` | the settings with a box on the page, and the built-in presets |
| `camera.js`, `renderer.js` | from AU to pixels and back; the drawing |
| `labels.js` | what is drawn over the bodies: names, the ring around the chosen one, orbits of moons |
| `planets.js` | the list of planets |
| `colors.js` | the colours of a body: where it formed, what it has become, and how hot it is |
| `surfaces.js` | what a planet looks like from close by: craters, seas, cloud bands, lava |
| `motion.js` | smooth motion between pictures, on other devices |
| `detail.js` | the window about one body |

For a 3D view, replace `camera.js`, `renderer.js` and `labels.js`; nothing else knows how a body gets drawn, apart from its colour.
The engine leaves out the height of the bodies above the disk, because the page does not show it; put it back in `make_picture` (`show.rs`).

Everyone can watch. Changing something takes a browser on the computer itself, or a device that comes in through Tailscale. The engine checks this (`server.rs`). A second port, meant for the public internet, never lets anyone change anything. "View only" just hides the buttons on one device.

## Changing things
- **A new file for the page:** add it to the list in `page.rs`.
- **A setting:** add it to `settings.json` and to `Settings` in `settings.rs`. If old saves lack it they get the default, or what `Sim::load` in `save.rs` fills in. If it should follow another setting, add it to `follow` in `settings.rs`.
  A box on the page is added in `page/index.html` and `page/js/settings.js`.
- **Something that happens in every step:** write it in a file of its own, and call it from `step` in `sim.rs`. If it changes energy or spin, tell the books (`energy.rs`), or it looks like an error.
  If it changes masses or removes bodies, raise `changes`, or the page keeps showing the old ones.
- **The save format:** raise `VERSION` in `save.rs` and say there what to do with older files.

## Checking a change
- `cargo test --release` replays recorded runs (`engine/tests/recorded_runs.rs`), and checks
  orbits, energy, the card against the processor, and that the number of threads makes no difference (`engine/tests/physics.rs`).
  A change to the physics that you want will make some of the recorded runs fail. Then record new ones, and say so.
- `node tools/browser-check.mjs` plays the real page in headless Chrome or Chromium, as a computer and as a phone.
- GitHub does both on Linux and Windows for every change, and on a Mac once it is in `main` (`.github/workflows/build.yml`).
