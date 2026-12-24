# Solar system simulator

Watch planets form. You start with a star and a disk of 2,500 rocky and icy bodies of all sizes. Gravity does the rest:
they collide, merge and grow, and the biggest can pull in gas and become giants. It runs in your browser, with nothing to
install except Python to serve the files.

![A rocky planet and its details window, with a gas giant (violet) farther out](docs/screenshot.png)

## Run it

You need [Python 3](https://www.python.org/) and a current browser.

    git clone https://github.com/dusty-schmidt/solar-system-sim.git
    cd solar-system-sim
    python3 serve.py

Then open http://127.0.0.1:8765/ and press **Play**. On Windows, use `python` if `python3` is not found. Ctrl+C stops it.
Opening `index.html` directly does not work, because browsers block its modules without a server.

On Linux with systemd you can instead run it in the background and close the terminal. Once, from the folder:

    ln -s "$PWD/bin/solar-system-sim" ~/.local/bin/

Then type `solar-system-sim` anywhere: it starts the server if needed, prints the link and opens it in Firefox.
`solar-system-sim stop` stops it, and `solar-system-sim help` lists the rest.

To update, run `git pull` and reload the page; the server can keep running. The version in the top corner of the side panel
tells you which one you are seeing. If you see an error right after an update, your
browser may still hold old files: clear its cached files (not site data, which holds your saved run) and reload.

## Things to try

Pick a preset under **New run** and press **Start this run**, then **Play**. To make your own, open **Change settings**, set what you want,
type a name and press **Save preset**. Your presets are listed first, and stay in this browser at this address. Saving under the same name replaces one.

- **Make gas giants.** Pick the Quick giants preset (400 Earth masses, 300 bodies) and turn the speed all the way up. The first
  giants usually appear after a few hundred simulated years. The Heavy disk preset (240) makes fewer, and takes 2,000 to 3,000.
- **Grow Earths.** The default disk has 30 Earth masses of solids, about what the young solar system had out to 12 AU. It
  makes rocky and icy worlds up to about Earth's mass, no giants.
- **Change the star.** Try the Small star and Big star presets. Around 0.5 Suns the ice line, and the giants, sit much closer in. Around 2 Suns only the outer edge is icy.
- **Click any body** to see what it is made of, how it grew, where its material came from and what hit it.
- **Leave it on a screen.** Tick **auto mode**, then press **Full screen** (Esc leaves it). The pace follows the action: down to
  one Earth year every 17 minutes while bodies collide, up to one every 10 seconds when it is quiet. After two to three days,
  once the system has settled, a new one starts, with the solids and star varied around the settings you began with. It
  carries on after a reload; after a reboot, start `serve.py` and open the page again. The slowest setting of the speed slider
  is also one year in 17 minutes.
- **Change the mix of sizes.** The heaviest starting body has 100 times the mass of the lightest. The Equal bodies preset makes them all the same; set it
  higher for a few big ones among rubble. Small bodies pull too, only more weakly.
- **Add even smaller stuff.** Pick the Light particles preset. They are rubble that pulls on nothing, drawn as grey dots, and hold
  half of the solids unless you change the percentage. Planets grow by sweeping them up; click one to see how much it has taken.
  They feel the planets but not each other, so thousands are cheap. Those that touch clump together, and
  clumps become bodies of their own, with their own gravity, as mergers make room for them. At 0% they weigh nothing
  and only show where gravity pushes things.
- **Change the seed** for a different starting disk. The same settings and seed start the same system.
- **Scroll to zoom out** (pinch on a phone) to find planets that were thrown far out.

Colours: orange is rock, blue is ice, violet is gas. Labels show mass in Earth masses (Me).

## How realistic is it?

The gravity is careful: every body pulls on every other, and energy is conserved to about 0.01% or better over 30,000 years
in our tests. The rest is simplified, so enjoy the patterns but do not trust the exact numbers:

- **Bodies collide far too easily.** They count as 50 times wider than they are, so planets form in thousands of years, not millions.
- **Giants depend on simple rules.** They form near and beyond the ice line, as expected, but their exact masses and distances
  follow from assumptions about how much gas a planet can reach.
- **Collisions only merge or bounce.** Nothing shatters, and there are no lasting moons yet.
- **It starts with small bodies, not dust.** The faint haze is decoration.

[PHYSICS.md](PHYSICS.md) has the methods, sources and assumptions.

## Good to know

- A run is saved in your browser every 10 seconds while it plays, and comes back paused when you return. There is one save slot, so
  two tabs overwrite each other. **Export** and **Import** keep runs as files.
- Browsers slow down or stop background tabs.
- It uses up to 8 processor cores to go faster, when started with `serve.py` as above. The **Diagnostics** list shows how
  many (`gravity`). The results are exactly the same on any number of cores.
- From about 5,000 bodies a graphics card is faster still, and is used by itself where the browser allows it. **Use Chromium or Chrome for
  that**, at http://127.0.0.1:8765/ on the computer itself. Firefox on Linux has it switched off. Runs on the card keep energy as
  well, but are not repeatable to the last digit; untick the box in the side panel if you need that.
- To remove everything, delete the folder and your browser's site data for 127.0.0.1:8765.

## For developers

Plain JavaScript with no dependencies or build step. Tests and tools need Node 22 or newer:

    npm test                        # unit tests
    node tools/reference.js         # fixed runs must still give the same results
    node tools/browser-check.js     # plays the real page in headless Chrome or Chromium
    node tools/bench.js --threads=8 # speed
    node tools/headless.js --years=3000 --preset=heavy-disk --threads=8
    node tools/experiment.js --years=5000 --diskEarths=30,240 --seed=1,2,3

[ARCHITECTURE.md](ARCHITECTURE.md) explains the code, [ROADMAP.md](ROADMAP.md) what comes next, and
[results/](results/NOTES.md) the experiments so far.

## Licence

[MIT](LICENSE): use it, change it and share it, as long as you keep the licence text.
