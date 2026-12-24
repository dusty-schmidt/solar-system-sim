// Gravity solver interface: accelerations(sim) fills sim.ax/ay/az with body-body terms only.
// (The star is handled analytically by the Kepler drift and the jump step.)
import { GravityPool, threadsAvailable } from './gravity-pool.js';

// Below this many bodies one thread is faster than waking the others (measured: results/BENCH.md).
const THREAD_MIN = 150;

export const directSolver = {
  name: 'direct',
  accelerations(s) {
    if (s.threads > 1 && s.n >= THREAD_MIN && threadsAvailable) {
      if (s.pool && s.pool.capacity < s.n) { s.pool.close(); s.pool = null; }
      s.pool ??= new GravityPool(s.threads - 1, s.n);
      return s.pool.accelerations(s);
    }
    const { n, x, y, z, m, ax, ay, az, G } = s, e2 = s.cfg.softening ** 2;
    ax.fill(0); ay.fill(0); az.fill(0);
    for (let i = 0; i < n; i++) {
      const xi = x[i], yi = y[i], zi = z[i], mi = m[i];
      let sx = 0, sy = 0, sz = 0;
      for (let j = i + 1; j < n; j++) {
        const dx = x[j] - xi, dy = y[j] - yi, dz = z[j] - zi;
        const r2 = dx * dx + dy * dy + dz * dz + e2;
        const k = G / (r2 * Math.sqrt(r2));
        sx += k * m[j] * dx; sy += k * m[j] * dy; sz += k * m[j] * dz;
        ax[j] -= k * mi * dx; ay[j] -= k * mi * dy; az[j] -= k * mi * dz;
      }
      ax[i] += sx; ay[i] += sy; az[i] += sz;
    }
  },
};
export const solvers = { direct: directSolver };
