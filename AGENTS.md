# AGENTS.md

Planet formation simulator: plain JavaScript modules, no build, no dependencies. Public repo; branch `main`.

- Read ARCHITECTURE.md before changing code, PHYSICS.md before changing physics. ROADMAP.md is in priority order.
- The page shows a version (js/version.js). The pre-commit hook raises it on every commit: never bump it by hand, and in a
  fresh clone run `git config core.hooksPath .githooks` first. After pushing, tell the owner the number they should see.
- Before every commit: `npm test`, `node tools/reference.js`, and for anything the page loads `node tools/browser-check.js`. A DIFF means the physics changed. Use
  `--write` only when that is intended, and say so in the commit.
- Energy error cannot show missed collisions. Judge accuracy changes on merger counts over several seeds too, and on full
  30,000 yr runs: short ones hid a problem before (results/convergence/NOTES.md).
- Label every invented number as an assumption, and give sources for the rest.
- Remove unused code, placeholders and outdated files as you find them, without asking first (owner, 2026-12-23). Say what went.
- Check UI changes in a real browser at desktop and phone width (`node tools/browser-check.js` covers the basics).
- The graphics card (js/core/gravity-gpu.js) rounds differently, so check it with tools/gpu-check.html, not with the reference cases.
- Speed work: `node tools/bench.js` before and after, run alone, and a row in results/BENCH.md. It must not change results
  (plain MATCH from the reference check).
- This is an educational codebase (owner, 2026-12-24): someone who once knew a little Python should be able to learn from it hands-on.
  Plain names, one subject per file, comments that say why, no dead code or clutter. New engine work goes in engine/ (Rust; start at engine/README.md).
