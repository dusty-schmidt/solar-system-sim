# AGENTS.md

Planet formation simulator: an engine in Rust (engine/) and a page that shows it (page/, plain JavaScript, no build). Public repo; branch `main`.

- Which file is for what: README.md for people who run it, GUIDE.md for people who read or change the code, PHYSICS.md for rules, sources and assumptions, results/NOTES.md for experiments,
  results/BENCH.md for speed, ROADMAP.md for what comes next. When a change makes a sentence in one of them wrong, correct it in the same update. Numbers that a run gave (years, masses, speeds) go wrong most easily.
- Read GUIDE.md before changing code, PHYSICS.md before changing physics. ROADMAP.md is in priority order.
- This is an educational codebase (owner, 2026-12-24): someone who once knew a little Python should be able to learn from it hands-on.
  Plain names, one subject per file, comments that say why, no dead code or clutter.
- The page shows a version (page/version.js). It goes up one step per update the owner gets, not per commit (owner, 2026-12-24):
  1.0.x for small tweaks and fixes, 1.x.0 for new features, x.0.0 for big overhauls. The pre-commit hook takes the small step
  by itself; for the other two, set the number by hand. In a fresh clone run `git config core.hooksPath .githooks` first, and
  `git fetch origin main` before starting an update. Tell the owner the number they should see.
- After an update that changes how the simulation behaves, start a new run on the owner's computer, with the settings of the current one, and save the
  old one to a file first (owner, 2026-12-25). After an update of the look only, the run goes on.
- Every new version on `main` is built and published for download by .github/workflows/build.yml. Macs are only tested there, not
  in pull requests: after merging, check that the release has all three files, and fix or run again what failed. Until then people
  get the version before. People who only have the README must be able to run it: keep the download a single file that needs
  nothing installed, and install.sh, install.ps1 and the README correct.
- The owner does not want to deal with git or GitHub (2026-12-24): merge your own pull request once the checks pass, and tell them in plain words what changed and which version to expect.
- Before every commit: `cargo test --release` in engine/, and for anything the page or the server touches also `node tools/browser-check.mjs`.
- Lost energy cannot show missed collisions. Judge accuracy changes on merger counts over several seeds too, and on full
  30,000 yr runs: short ones hid a problem before (results/NOTES.md).
- What appears comes from real physics. What cannot be modelled well is left out, not made up (owner, 2026-12-27). PHYSICS.md lists what is real, a shortcut or a guess.
- Label every invented number as an ASSUMPTION, and give sources for the rest.
- Remove unused code, placeholders and outdated files as you find them, without asking first (owner, 2026-12-23). Say what went.
- Check UI changes in a real browser at desktop and phone width.
- Speed work: `solar-engine measure` before and after, on the reference machine with nothing else running, and a row in results/BENCH.md.
- Gravity runs on the graphics card, and orbits, close passes and collisions on the processor, because each is fastest there (owner's choice, 2026-12-24).
