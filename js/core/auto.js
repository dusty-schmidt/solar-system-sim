// Auto mode: a run left on a screen. The pace follows the collisions, and a settled system makes way for a new one.
// The numbers are choices about viewing, not physics. They were fitted to measured merger times (30, 240 and 400 Earth
// masses, n=500); whole cycles run with this code took 2.1 to 3.0 days (n=300 and 500). Nothing here changes the simulation.
export const AUTO = {
  slowest: 0.001, fastest: 0.1, // simulated years per second: one year in 17 minutes to one year in 10 seconds
  recent: 5, secondsPerMerger: 500, // each of the last few mergers gets about this much screen time
  minYears: 5000, maxYears: 40000, window: 3000, quiet: 8, // settled: under `quiet` mergers in the last `window` years
  holdSeconds: 600, // how long a settled system stays on screen
};

// merges: sim.state.history.merges, oldest first, each starting with its year.
export function pace(t, merges) {
  const past = merges.length >= AUTO.recent ? merges[merges.length - AUTO.recent][0] : 0;
  return Math.min(AUTO.fastest, Math.max(AUTO.slowest, (t - past) / (AUTO.recent * AUTO.secondsPerMerger)));
}

export function settled(t, merges) {
  if (t >= AUTO.maxYears) return true;
  if (t < AUTO.minYears) return false;
  let count = 0;
  for (let k = merges.length - 1; k >= 0 && merges[k][0] > t - AUTO.window && count < AUTO.quiet; k--) count++;
  return count < AUTO.quiet;
}

// The next system: a new random disk, with the solids up to twice and the star up to 1.25 times the base settings, or
// that much less. The base stays fixed, so cycles do not drift away from what was chosen.
export function nextConfig(base, random = Math.random) {
  const around = factor => factor ** (2 * random() - 1), clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));
  return { n: base.n, sizeRange: base.sizeRange ?? 1, particles: base.particles ?? 0, particleShare: base.particleShare ?? 0.5, seed: 1 + Math.floor(random() * 1e9),
    diskMass: clamp(base.diskMass * around(2), 1e-9, 0.05), starMass: clamp(base.starMass * around(1.25), 0.1, 3) };
}
