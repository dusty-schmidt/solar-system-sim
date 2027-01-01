# Solar system simulator

Watch planets form. You start with a star and a disk of 2,500 rocky and icy bodies of all sizes. Gravity does the rest:
they collide, merge and grow, and the biggest can pull in gas and become giants. 
An engine written in Rust does the calculating, with gravity on the graphics card if there is one. You watch in a browser, on as many devices as you like.
The code is meant to be learned from: [GUIDE.md](GUIDE.md) is the way in.

![A disk of rubble grows into planets, and the view flies to a molten planet, a world with seas, and a gas giant with moons](docs/demo.webp)

## Run it

One command in a terminal installs it. Nothing else is needed. On a Mac or Linux:

    curl -fsSL https://raw.githubusercontent.com/dusty-schmidt/solar-system-sim/main/install.sh | sh

On Windows, in PowerShell:

    irm https://raw.githubusercontent.com/dusty-schmidt/solar-system-sim/main/install.ps1 | iex

Then type `solar-system-sim`. It opens in your browser: press **Play**. Keep the terminal open while you use it. To stop, press Ctrl+C there: that saves
the run, and the next start goes on from it. (If you just close the window on Windows, you can lose up to the last 5 minutes.)

To update, stop it and run the same command again. Your run and your presets are kept. The version is at the bottom right, next to a link
to this repository. A page that was open during the update shows a **Refresh** button there.

It works on PCs with an Intel or AMD processor and on all Macs. The system has to be Windows 10, macOS 11, or a Linux from about 2022 (such as Ubuntu 22.04),
or newer. For anything else, such as a Raspberry Pi, build it yourself.

To see what the commands do first, read [install.sh](install.sh) or [install.ps1](install.ps1). You can also download the program by hand, for
[Windows](https://github.com/dusty-schmidt/solar-system-sim/releases/latest/download/solar-system-sim-windows.zip), [Mac](https://github.com/dusty-schmidt/solar-system-sim/releases/latest/download/solar-system-sim-mac.zip) or [Linux](https://github.com/dusty-schmidt/solar-system-sim/releases/latest/download/solar-system-sim-linux.tar.gz). Windows and Mac then
warn about an unknown developer: click **More info > Run anyway**, or **System Settings > Privacy & Security > Open Anyway**.

## Build it yourself

Do this to change the code, or to get a version made for exactly your processor. You need [Rust](https://rustup.rs), from that site because the one that
comes with Linux is often too old. On Windows its installer also offers to install the Visual Studio build tools: say yes. Then:

    git clone https://github.com/dusty-schmidt/solar-system-sim.git
    cd solar-system-sim/engine
    cargo run --release

The first start takes a few minutes, because everything is built.

On Linux with systemd it can also run in the background, so that you can close the terminal. Once, from the `solar-system-sim` folder:

    ln -s "$PWD/bin/solar-system-sim" ~/.local/bin/

Then type `solar-system-sim` anywhere: it starts the engine if needed, prints the link and opens it in Firefox.
`solar-system-sim stop` stops it, and `solar-system-sim help` lists the rest.

To update, run `git pull` and start it again (`solar-system-sim restart`). The run goes on where it was, and open pages reload by themselves.

## Watch and control from other devices

The engine only answers to the computer it runs on. To let your own devices in, use [Tailscale](https://tailscale.com):

    tailscale serve --bg --http=8765 http://127.0.0.1:8765

Then open `http://NAME-OF-THE-COMPUTER:8765/` on a phone or another computer. They all show the same run, and each of them can control it.
If two change something, the last one counts, and the others see it right away. Tick **view only on this device** (in the menu, under Files and this device) on a screen that should only watch.

This goes for everyone you let into your Tailscale network.

## Show it to friends

A second port shows the same run to people who can only watch: the engine ignores whatever else they ask for, no matter who they say they are.
`bin/solar-system-sim` always opens it, 10 above the usual one. With the download, start it with `--public-port=8775`.
It only answers to this computer too, until you put it on the public internet with [Tailscale Funnel](https://tailscale.com/docs/features/tailscale-funnel):

    tailscale funnel --bg --https=443 http://127.0.0.1:8775

This prints the link to share. **Never point Funnel at 8765**, the port for yourself. Good to know before you start:

- The link holds the name of your computer and of your Tailscale network. Both also end up in a public list of certificates, for good.
- Friends see what you do as it happens: new runs, pauses, changes of speed. They do not see the names of your presets.
- At most 30 can watch at once, and together they get up to 2 MB per second. With more viewers, pictures come less often.
- `tailscale funnel --https=443 off` takes it off the internet.

## Things to try

Open the **Menu** and press **Start this run**, then **Play**. Every new run is **A random system**: its star, its disk and the elements they are made of are drawn from the spread that astronomers measured,
so you don't know what will grow. **This system again** repeats the one you see, and there are presets for certain kinds. To make your own, open **Change settings**, set what you want,
type a name and press **Save preset**. Your presets come right after those two. Saving under the same name replaces one.

- **Make gas giants.** Random systems have them now and then, mostly in heavy disks. To be sure, pick the preset Gas giants, quick (300 bodies), tap the speed at the top right, and turn it all the way up. The first
  giants usually appear after 100 to 300 orbits. The preset Gas giants (2,500 bodies in a lighter disk) makes fewer, and takes longer.
- **Watch the gas go.** The haze is the gas of the disk. Start Gas giants, quick, and a dark ring opens around each giant, the gas inside it thins out, and some gathers around the giant itself. What is left fades away.
- **Play with gravity.** Under Change settings, **Gravity and size** holds how wide bodies and giants are, how strongly the gas calms orbits, and which bodies pull on each
  other. Giants near their real size swallow about half as much as wide ones, and stir up the rest. **All numbers** in the menu counts what is flung out for good.
- **Catch moons.** Giants that pull in gas have a disk of it around them. It slows down bodies that fly through, so a giant can keep some as moons. Start Gas giants, quick, and watch
  for "is now a moon of" under **News** at the bottom left. Click the giant in the list to see them go around it, and press **Zoom in** for the inner ones. The faster a giant grows, the denser that gas is.
- **Watch a moon being made.** When two rocky planets hit each other off centre and not too fast, some debris stays in orbit and becomes a moon, which is probably how ours formed. The News says "became a moon of", and in the list the planet shows one moon.
  Click it to fly there. Tides push most such moons slowly outwards, and a later big impact can tear one away. Planets above 6 Earths (18 on the page) get none. The preset Light disk is a good start.
- **Break things.** A hit that is fast enough breaks bodies, and the pieces go on as bodies of their own. It takes giants that stir up the others. **All numbers** in the menu counts the bodies that broke, and the details of a
  piece say where it came from. **Pieces per hit** (Gravity and size) set to 0 turns it off.
- **Grow small planets.** The preset Light disk has solids of 90 millionths of the star's mass, about what the young solar system had out to 12 AU. It
  makes rocky and icy worlds of up to a few millionths, and no giants. The Earth weighs 3.
- **Move material towards the star.** Under Change settings, change **packed towards the star**. The usual 1.5 is the estimate for our own solar system. With 1, about a third as much
  starts inside 1.5 AU, where rocky planets grow. In a heavy disk, more material there mostly makes giants.
- **Look close to the star.** The disk begins where one round takes a few days, as around most real young stars. Planets grow there first. Zoom in on the star, and turn the speed almost all the way down to see them go round.
- **Use many bodies.** Under Change settings, up to 50,000. More of them start smaller, which is closer to reality, but takes more work: see [How fast is it?](#how-fast-is-it)
- **Grow planets more slowly.** Bodies are 50 times too wide, which makes planets grow about 1,000 times faster than in reality. The
  Slower growth preset makes them 10 times too wide instead, and the gas lasts 17 times longer to match. Give them an hour or more at full speed.
- **Wait for the last big collisions.** Once the gas is gone and heavy bodies hold half of the material, the late stage begins, and the News says so. In the Light disk that takes about 30,000 orbits, in a random system anything from a few hundred up. From then on
  the orbits go by several times faster, and in a million of them, some hours at full speed, planets disturb each other's orbits and the last ones collide.
- **Let a system end at a realistic pace.** Under Change settings, Gravity and size, set **real size from orbit** to 50,000 or so. Once the gas is gone, all bodies then shrink to their real size, and nothing is sped up any more. Big collisions
  become rare, and it takes millions of orbits, so this is for a computer that may run for days.
- **Change the star.** Try the Small star and Big star presets. Ice begins at 2.7 AU around a star like the Sun, at 1.7 around one of half that mass, and at 4.3 around one of twice the mass. A heavy star also pulls harder, so everything goes round faster.
- **Fly to a planet.** Click it in the list at the left. The view goes close enough to look at it and its moons, and stays with it while it goes around the star.
  Close its details, or click the empty sky, to see more of it; the button with its name brings them back. Dragging the view lets go of it. **Whole system** or the round button at the top right brings you back. To follow a body from farther away, click it in the sky and press **Follow**.
- **On a phone** the same things are behind the tabs at the bottom: Speed, Planets, News, Masses and Menu. Tap the sky to put a sheet away. Turn the phone and the sheet moves beside the sky.
- **Click any body** to see what it is made of, how it grew, where its material came from and what hit it.
- **Leave it on a screen.** Tap the speed at the top right and tick **auto**, then press the full screen button at the top right (it also leaves full screen). A system
  grows up as fast as the computer can go. In the late stage it races through the quiet times and slows down whenever two planets
  are about to hit or just miss each other. When no planets have merged for a long time, the system has settled, and after ten quiet minutes a new one starts, with
  a star and disk drawn anew and the number of bodies you began with. The finished one is kept in the gallery. It goes on without a page open, and carries on where it was when you start the engine again. The speed slider
  goes even slower: one orbit in 17 minutes.
- **Look back at finished systems.** **Gallery** in the menu holds every system that has settled, whether auto mode was on or not, with a small picture of its planets from the star outwards.
  Click one to open it: it goes on from where it was, at half an orbit per second. That replaces the system that is running and switches auto mode off, so press **Keep this system now** first if you want to come back to it.
  That button works at any moment, also for a system that is still growing.
- **Change the mix of sizes.** The biggest starting body has 100 times the mass of the smallest. Under Change settings, 1 makes them all equal, and
  a higher number gives a few big ones among rubble. Small bodies pull too, only more weakly.
- **Grow every planet from scratch.** In the preset Everything starts small all 10,000 bodies start light. **Masses**, at the bottom right, shows how the mass moves
  into larger bodies.
- **Give some a head start.** The preset Big bodies among rubble has 5,000 bodies, and the biggest has 10,000 times the mass of the smallest. All follow the same
  rules: they pull on each other, collide and grow, and the heavier ones pull harder. With tens of thousands of bodies you can save work by
  letting the small ones ignore each other: under Change settings, fill in below which mass.
- **Change the seed** for a different starting disk. The same settings and seed start the same system.
- **Scroll to zoom out** (pinch on a phone) to find planets that were thrown far out.

Colours of small bodies show where their material formed: red and orange close to the star, where it is all rock, through pale around the ice line, to blue
far out, where half of it is ice. Bodies that merge get a colour in between, so an odd one out has travelled. Small differences between neighbours are only there to look natural.

Hot bodies glow, from dark red to yellow. The inner disk starts molten and calms down, and a big hit melts a planet again. Once it has cooled, you see what it has become: bare rock with craters,
a desert, a world under hot clouds, one with seas, a frozen one, or a giant with bands of clouds. That follows from its mass, its distance from the star and the water it was built with. Click a planet to see it from close by.

**Planets**, at the left, lists every planet from the star outwards, with its mass, its distance and its number of moons. **Show all** names them all in the sky and dims everything else.
Masses are compared with the star, because that means something in any system: 1 is a millionth of the star's mass. In our own solar system the Earth is 3 and Jupiter nearly 1,000.
Distances are in AU: 1 is as far as the Earth is from the Sun.

**Time** is counted in orbits. One orbit is the time in which a body at 1 AU from the star goes round it once. It is not called a year, because two things run at a different pace here: bodies go round the star as often as real ones,
but planets grow about 1,000 times faster than real ones. A planet that is there at orbit 1,000 would really have taken about a million. Around a star like the Sun an orbit lasts a year, around a heavier one less.
Where the page does say days or years, as for one round of a planet, they are ordinary ones.

**Masses**, at the bottom right, unfolds into a small table that sorts all bodies by mass and shows which share of the total mass each group holds. At the start
nearly everything is in small bodies. As they merge, the bars move down to the heavy groups.

## How realistic is it?

The gravity is careful: every body pulls on every other, and in our tests the energy stays the same to about 0.001% without giants. Heavy giants that throw each other
around cost more, mostly less than 0.1% and at worst nearly 1%. The rest is simplified, so enjoy the patterns but do not trust the exact numbers:

- **Bodies collide far too easily.** They count as 50 times wider than they are, so planets form in thousands of orbits, not millions.
- **Giants depend on simple rules.** They form near and beyond the ice line, as expected, but their exact masses and distances
  follow from estimates of how much gas flows past a planet. In random systems they are rarer than around real stars.
- **Collisions follow simple rules.** Bodies merge, bounce or break into a few pieces, and giants rarely keep their moons for long.
- **It starts with small bodies, not dust.** How dust and pebbles grow into those is not simulated.

[PHYSICS.md](PHYSICS.md) has the methods, sources and assumptions.

## How fast is it?

At full speed, for a young disk around a star like the Sun, on a fast desktop computer (Intel Core Ultra 7, NVIDIA RTX 5070 Ti):

| bodies | orbits per second |
|---|---|
| 2,500 | 10 |
| 10,000 | 3.4 |
| 20,000 | 2 |
| 50,000 | 0.7 |

These were measured while another run used the same computer, so on a free one it is somewhat faster. It speeds up as bodies merge, and several times more in the late stage. So the usual 2,500 bodies need an hour or less to use up the gas, and some hours more for a million orbits. [results/BENCH.md](results/BENCH.md) has the details.

## Good to know

- The run goes on when you close the page. It is saved every 5 minutes, and when you stop the engine. **Export** and **Import** (in the menu, under Files and this device) keep runs as files.
- A body counts as a planet once it weighs about as much as Mercury (0.15 on the page, around a star like the Sun) and clearly more than any body did at the start. With few bodies in a heavy disk that takes a while.
- There is one run at a time. Starting a new one replaces it, unless you keep it in the gallery first.
- The gallery never deletes anything by itself. A system in it is a file in the folder `gallery`, next to the run. One that began with 300 bodies takes about 0.1 MB, and with more bodies it is larger.
- Any graphics card with Vulkan will do, and so will the one in a Mac. Without one the processor does everything: fine up to a few thousand bodies. With few bodies the processor is faster
  anyway, so the engine times both and picks. **All numbers** in the menu shows which one is at work (`gravity by`).
- Runs on the processor are the same to the last digit every time. Runs on the card keep energy as well, but are not repeatable.
- To remove everything, delete the program (`~/.local/bin/solar-system-sim`, on Windows the folder `%LOCALAPPDATA%\Programs\solar-system-sim`) and the
  folder `.local/share/solar-system-sim` in your home folder, where the run, the gallery and your presets are kept.
- If another program uses port 8765, the simulator takes the next free one. The terminal shows the address.

## For developers

- [GUIDE.md](GUIDE.md) explains the code, and what to try changing first.
- [PHYSICS.md](PHYSICS.md) has the rules, their sources, and what is assumed.
- [ROADMAP.md](ROADMAP.md) says what comes next.
- [results/NOTES.md](results/NOTES.md) has the experiments so far, and [results/BENCH.md](results/BENCH.md) the speed.
- [AGENTS.md](AGENTS.md) has the working rules, for people and for coding agents.

## Licence

[MIT](LICENSE): use it, change it and share it, as long as you keep the licence text.
