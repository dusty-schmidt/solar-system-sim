# Roadmap (in order)
1. PROPOSED, needs the owner's approval: default encounterMass 0 (all pairs) and dt 0.02, then rerun the 30000 yr sweep
   and references. Evidence: results/convergence/NOTES.md. The pair scan is already fast enough for it.
2. Replace the constant hit-and-run threshold with the Genda et al. 2012 fitted critical speed (check the formula in the PDF).
3. Gas accretion: replace the compressed timescale and hard mass cap with a sourced model and gap opening.
4. Barnes-Hut or GPU gravity for larger N.
5. Fragmentation.
6. Migration (type I/II) as a new process.
7. 3D renderer.

## Known limits
Inflated radii, parametrised drag, gas without gravity, assumed ice and gas settings, one checkpoint slot,
background tabs throttled or discarded, custom processes need an import in the worker.
