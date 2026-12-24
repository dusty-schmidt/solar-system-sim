# AGENTS.md

Planet formation simulator: an engine in Rust (engine/) and a page that shows it (page/, plain JavaScript, no build). Public repo; branch `main`.

- Read GUIDE.md before changing code, PHYSICS.md before changing physics. ROADMAP.md is in priority order.
- This is an educational codebase (owner, 2026-12-24): someone who once knew a little Python should be able to learn from it hands-on.
  Plain names, one subject per file, comments that say why, no dead code or clutter.
- The page shows a version (page/version.js). The pre-commit hook raises it on every commit: never bump it by hand, and in a
  fresh clone run `git config core.hooksPath .githooks` first. After pushing, tell the owner the number they should see.
- Before every commit: `cargo test --release` in engine/, and for anything the page or the server touches also `node tools/browser-check.mjs`.
- Lost energy cannot show missed collisions. Judge accuracy changes on merger counts over several seeds too, and on full
  30,000 yr runs: short ones hid a problem before (results/NOTES.md).
- Label every invented number as an ASSUMPTION, and give sources for the rest.
- Remove unused code, placeholders and outdated files as you find them, without asking first (owner, 2026-12-23). Say what went.
- Check UI changes in a real browser at desktop and phone width.
- Speed work: `solar-engine measure` before and after, on the reference machine with nothing else running, and a row in results/BENCH.md.
- Gravity runs on the graphics card, and orbits, close passes and collisions on the processor, because each is fastest there (owner's choice, 2026-12-24).
