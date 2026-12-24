# Convergence and speed study (roadmap item 1)

n=500, gasTau=1000, Node 26. encounterMass is in Msun in the CSVs (3 Earth masses = 9.01e-6).
wall_s comes from parallel runs; the 40 yr, 300 yr threshold and 1000 yr files predate the final pair-scan speed-up.

## Threshold and time step, 8 seeds, 150 yr (threshold-dt-150yr.csv)

Mean and standard error for mergers; median and worst peak |dE/E0|.

| Disk | threshold | dt | mergers | median | worst |
|---|---|---|---|---|---|
| 5 Earth | 3 Earth (old default) | 0.01 | 13.0 +- 1.3 | 1.0e-6 | 1.6e-6 |
| 5 Earth | 0 (all pairs) | 0.01 | 13.3 +- 0.9 | 3.1e-9 | 9.6e-9 |
| 5 Earth | 0 | 0.02 | 13.5 +- 1.1 | 4.5e-9 | 3.3e-8 |
| 150 Earth | 3 (old default) | 0.01 | 188.9 +- 5.3 | 2.6e-4 | 3.1e-4 |
| 150 Earth | 0 | 0.01 | 189.3 +- 6.6 | 1.6e-7 | 2.6e-7 |
| 150 Earth | 0 | 0.02 | 193.9 +- 4.6 | 1.5e-7 | 4.1e-7 |

Merger counts matter because missed collisions would not show up in dE.

Through giant formation (300 Earth, 300 yr, 8 seeds, threshold 0, dt-300yr-giants.csv): mergers 314.5 +- 7.2 at
dt=0.01 and 325.4 +- 7.3 at 0.02; worst error 7.3e-6 and 5.7e-6. At threshold 3, dt=0.01, three seeds gave 3.4-4.6e-4.

## Findings

- Most of the energy error in heavy runs comes from pairs below the 3 Earth mass threshold.
- Use 0, not a fixed small threshold. Starting bodies are 0.3 and 0.6 Earth masses in the 150 and 300 Earth disks, so
  the "0.1 Earth" CSV rows already meant all pairs. In lighter disks or at larger n, 0.1 would exclude pairs.
- Few-body check without drag or gas (3 bodies of 0.1 Earth, 100 yr, dt=0.01, 8 phases): median error 1.5e-3 at
  threshold 3, 1.0e-8 at 0. With 1 Earth mass bodies the worst case at threshold 3 was 0.21.
- At threshold 3 a smaller dt helps far less: 0.0025 only reaches 1.8-1.9e-5 at 40 yr.
- Changeover radius with a time-step term, max(3 mutual Hill radii, 0.4 dt v_Kepler): about 2-6 times less error at
  threshold 0 in the heavy disk, not needed so far, NOT in the code. Secondary sources attribute it to Chambers 1999; paper not checked.
- Speed, one run at a time, 60 yr: old default settings vs threshold 0 with dt=0.02: 5 Earth 3.1 s vs 2.1 s,
  150 Earth 2.5 s vs 2.4 s. Before the sorted sweep, threshold 0 cost 12 times more (17.1 s vs 1.4 s for 1500 steps).

## Decision: threshold 0, dt stays 0.01

Full 30000 yr sweep at dt=0.02 (sweep-dt0.02-30000yr.csv): fine up to 150 Earth masses (peak error at most 1.0e-4), but
two of six 300 Earth runs peaked at 2.0e-3 and 7.3e-3. At dt=0.01 the same 300 Earth disk with gasTau=1000 stayed
within 1.8e-4. Short runs did not show this. For disks up to 60 Earth masses `--dt=0.02` is a good way to halve run time.

## Limits

Runs are chaotic: individual planets do not converge, only statistics can be compared. Not tested with these settings:
n=2000, orbits near the 0.1 AU inner cutoff. Rows marked wall-limit in dt-1000yr.csv stopped early.

## Why dt=0.02 loses accuracy (2026-12-23)

Narrow 300 Earth-mass disk, n=500, 30000 yr, seeds 1-3, gasTau 1000 and 10000, dt=0.02. Each run was replayed step by step
around every jump in the energy error.

- The largest errors (peak 0.73%) came from one 3 Earth-mass planet that a 1050 Earth-mass giant had thrown onto an orbit with
  a=0.40 AU, e=0.64, closest approach 0.14 AU. Every pass by the star changed the energy error by about 3e-4, up or down. At
  that distance the planet moves 22 AU/yr, so one step covers three times its distance from the star.
- A changed close-encounter distance (adding a speed term to the 3 Hill radii) did not help: peaks 1.0e-4 to 7.2e-3, as before.
- Letting everything inside 0.3 AU join the star (accreteRadius 0.3 instead of 0.1) lowered the peaks to 6.4e-5 - 1.4e-3 from
  2.3e-4 - 7.3e-3. Better, but four of six runs stayed above 3e-4.
- So the rest is plain resolution: at dt=0.02 an orbit at 0.5 AU gets 18 steps and one at 0.33 AU gets 9, next to giants of up
  to three Jupiter masses.

Conclusion: dt=0.01 stays. A larger step for the whole system is not available while bodies orbit inside about 1 AU. The way
to gain speed here is to give only the inner bodies small steps (individual or block time steps), or to integrate passes
close to the star numerically, as Levison & Duncan 2000 (AJ 120, 2117) do. Both are real integrator work.
