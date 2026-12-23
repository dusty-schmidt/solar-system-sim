# Solar system simulator

Watch planets form. You start with a star and a disk of a few hundred small rocky and icy bodies. Gravity does the rest:
they collide, merge and grow, and the biggest can pull in gas and become giants. It runs in your browser, with nothing to
install except Python to serve the files.

![A gas giant selected in a heavy disk, with its details window open](docs/screenshot.png)

## Run it

You need [Python 3](https://www.python.org/) and a current browser.

    git clone https://github.com/dusty-schmidt/solar-system-sim.git
    cd solar-system-sim
    python3 serve.py

Then open http://127.0.0.1:8765/ and press **Play**. On Windows, use `python` if `python3` is not found. Ctrl+C stops it.
Opening `index.html` directly does not work, because browsers block its modules without a server.

To update, run `git pull` and reload the page; the server can keep running. If you see an error right after an update, your
browser may still hold old files: clear its cached files (not site data, which holds your saved run) and reload.

## Things to try

Changes to the disk or star apply when you press **Restart from seed**.

- **Make gas giants.** Set solids to 300 Earth masses, restart, and turn the speed all the way up. The first giants usually
  appear after 100 to 300 simulated years.
- **See a quieter system.** The default disk has 5 Earth masses of solids. It grows small rocky and icy worlds, no giants.
- **Change the star.** Try 0.3 or 2 Suns. Around a star of 2 Suns, the whole disk is too warm for ice.
- **Click any body** to see what it is made of, how it grew, where its material came from and what hit it.
- **Change the seed** for a different starting disk. The same settings and seed start the same system.
- **Scroll to zoom out** (pinch on a phone) to find planets that were thrown far out.

Colours: orange is rock, blue is ice, violet is gas. Labels show mass in Earth masses (Me).

## How realistic is it?

The gravity is careful: every body pulls on every other, and energy is conserved to about 0.02% or better over 30,000 years
in our tests. The rest is simplified, so enjoy the patterns but do not trust the exact numbers:

- **Bodies collide far too easily.** They count as 50 times wider than they are, so planets form in thousands of years, not millions.
- **Gas giants form too close to the star.** The disk ends at 4.5 AU, inside Jupiter's real orbit, and cores gather gas at any distance.
- **Collisions only merge or bounce.** Nothing shatters, and there are no lasting moons yet.
- **It starts with small bodies, not dust.** The faint haze is decoration.

[PHYSICS.md](PHYSICS.md) has the methods, sources and assumptions.

## Good to know

- A run is saved in your browser every 10 seconds while it plays, and comes back paused when you return. There is one save slot, so
  two tabs overwrite each other. **Export** and **Import** keep runs as files.
- Browsers slow down or stop background tabs.
- To remove everything, delete the folder and your browser's site data for 127.0.0.1:8765.

## For developers

Plain JavaScript with no dependencies or build step. Tests and tools need Node 20 or newer:

    node --test tests/*.test.js
    node tools/reference.js
    node tools/headless.js --years=3000 --preset=heavy-disk
    node tools/experiment.js --years=5000 --diskEarths=5,60 --seed=1,2,3

[ARCHITECTURE.md](ARCHITECTURE.md) explains the code, [ROADMAP.md](ROADMAP.md) what comes next, and
[results/](results/NOTES.md) the experiments so far.

## Licence

[MIT](LICENSE): use it, change it and share it, as long as you keep the licence text.
