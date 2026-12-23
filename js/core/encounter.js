// Hybrid symplectic close encounters (Chambers 1999, MNRAS 304, 793). For pairs with combined mass
// >= cfg.encounterMass, the kick keeps a fraction K(r) of the pair force; the remaining 1-K is
// integrated with the star's pull by an adaptive Runge-Kutta-Fehlberg 4(5) inside the drift.
// rcrit = 3 mutual Hill radii. Lighter pairs are treated as before.
import { keplerDrift } from './kepler.js';

const rcrit = (s, i, j) => 3 * Math.cbrt((s.m[i] + s.m[j]) / (3 * s.M)) *
  (Math.hypot(s.x[i], s.y[i], s.z[i]) + Math.hypot(s.x[j], s.y[j], s.z[j])) / 2;
export function changeover(r, rc) {
  const y = (r - 0.1 * rc) / (0.9 * rc);
  return y <= 0 ? 0 : y >= 1 ? 1 : y * y / (2 * y * y - 2 * y + 1);
}
// Calls fn(i, j) for every qualifying pair that may come within scale * rcrit in the next h years, in a
// fixed order. Sorted sweep: each body covers its straight path plus a pad, and only overlapping boxes are
// kept. It only skips work: callers still test the pairs they get exactly.
// Pads add up to at least scale * rcrit. With k = 3 cbrt(m / 3M), rcrit <= (ki + kj) (ri + rj) / 2, and
// rj <= ri + d, where d <= scale * rcrit + h (ui + uj) for a pair that matters. Solving for rcrit gives
// pad = (scale k r + q h u) / (1 - q), q = scale * kmax.
export function forEachNearPair(s, scale, h, fn) {
  const { n, x, y, z, vx, vy, vz, m } = s, thr = s.cfg.encounterMass;
  let top = 0;
  for (let i = 0; i < n; i++) if (m[i] > top) top = m[i];
  if (top < thr / 2) return; // one member of a qualifying pair has at least half the mass
  const q = scale * 3 * Math.cbrt(top / (3 * s.M));
  const lo = new Float64Array(n), hi = new Float64Array(n), ylo = new Float64Array(n), yhi = new Float64Array(n), order = new Uint32Array(n);
  for (let i = 0; i < n; i++) {
    const r = Math.sqrt(x[i] * x[i] + y[i] * y[i] + z[i] * z[i]), u = Math.sqrt(vx[i] * vx[i] + vy[i] * vy[i] + vz[i] * vz[i]);
    const pad = q < 0.9 ? (1 + 1e-9) * (scale * 3 * Math.cbrt(m[i] / (3 * s.M)) * r + q * h * u) / (1 - q) : 1e300;
    const x1 = x[i] + h * vx[i], y1 = y[i] + h * vy[i];
    lo[i] = Math.min(x[i], x1) - pad; hi[i] = Math.max(x[i], x1) + pad;
    ylo[i] = Math.min(y[i], y1) - pad; yhi[i] = Math.max(y[i], y1) + pad;
    order[i] = i;
  }
  order.sort((a, b) => lo[a] - lo[b] || a - b);
  const found = [];
  for (let a = 0; a < n; a++) {
    const p = order[a], end = hi[p], y0 = ylo[p], y1 = yhi[p], mp = m[p];
    for (let b = a + 1; b < n; b++) {
      const o = order[b];
      if (lo[o] > end) break;
      if (ylo[o] > y1 || yhi[o] < y0 || mp + m[o] < thr) continue;
      // The heavier-than-half member comes first; if both are, the lower index does.
      const i = Math.min(p, o), j = Math.max(p, o);
      found.push(m[i] >= thr / 2 ? i * n + j : j * n + i);
    }
  }
  found.sort((a, b) => a - b);
  for (const k of found) fn(Math.floor(k / n), k % n);
}
// Remove the 1-K part of close pair forces from the kick accelerations.
export function splitForces(s) {
  const e2 = s.cfg.softening ** 2;
  forEachNearPair(s, 1, 0, (i, j) => {
    const dx = s.x[j] - s.x[i], dy = s.y[j] - s.y[i], dz = s.z[j] - s.z[i], r = Math.hypot(dx, dy, dz);
    const rc = rcrit(s, i, j);
    if (r >= rc) return;
    const k = (1 - changeover(r, rc)) * s.G / (r * r + e2) ** 1.5;
    s.ax[i] -= k * s.m[j] * dx; s.ay[i] -= k * s.m[j] * dy; s.az[i] -= k * s.m[j] * dz;
    s.ax[j] += k * s.m[i] * dx; s.ay[j] += k * s.m[i] * dy; s.az[j] += k * s.m[i] * dz;
  });
}
// Fehlberg coefficients.
const A = [[], [1 / 4], [3 / 32, 9 / 32], [1932 / 2197, -7200 / 2197, 7296 / 2197], [439 / 216, -8, 3680 / 513, -845 / 4104], [-8 / 27, 2, -3544 / 2565, 1859 / 4104, -11 / 40]];
const B5 = [16 / 135, 0, 6656 / 12825, 28561 / 56430, -9 / 50, 2 / 55];
const B4 = [25 / 216, 0, 1408 / 2565, 2197 / 4104, -1 / 5, 0];

function integrate(y, deriv, h) {
  const n = y.length, k = A.map(() => new Float64Array(n)), tmp = new Float64Array(n), next = new Float64Array(n);
  let t = 0, dt = h / 4;
  for (let it = 0; t < h * (1 - 1e-12); it++) {
    if (it > 20000) throw new Error('Close-encounter integrator did not converge');
    dt = Math.min(dt, h - t);
    deriv(y, k[0]);
    for (let a = 1; a < 6; a++) {
      const row = A[a];
      for (let q = 0; q < n; q++) { let v = 0; for (let c = 0; c < a; c++) v += row[c] * k[c][q]; tmp[q] = y[q] + dt * v; }
      deriv(tmp, k[a]);
    }
    let err = 0;
    for (let q = 0; q < n; q++) {
      let d5 = 0, d4 = 0;
      for (let a = 0; a < 6; a++) { d5 += B5[a] * k[a][q]; d4 += B4[a] * k[a][q]; }
      next[q] = y[q] + dt * d5;
      err = Math.max(err, Math.abs(dt * (d5 - d4)) / (1 + Math.abs(next[q])));
    }
    if (err <= TOL || dt < h * 1e-6) { t += dt; y.set(next); }
    dt *= Math.min(4, Math.max(0.1, 0.9 * (TOL / (err || 1e-30)) ** 0.2));
  }
  return y;
}
const TOL = 1e-10;
// Replaces the plain Kepler drift: bodies with a predicted close pass are integrated together.
export function hybridDrift(s, h, mu) {
  // Union-find: only bodies that can interact this step share an adaptive step size.
  const parent = new Map();
  const root = i => { if (!parent.has(i)) parent.set(i, i); while (parent.get(i) !== i) { parent.set(i, parent.get(parent.get(i))); i = parent.get(i); } return i; };
  const links = [];
  forEachNearPair(s, 1.2, h, (i, j) => {
    const dx = s.x[j] - s.x[i], dy = s.y[j] - s.y[i], dz = s.z[j] - s.z[i];
    const vx = s.vx[j] - s.vx[i], vy = s.vy[j] - s.vy[i], vz = s.vz[j] - s.vz[i];
    const v2 = vx * vx + vy * vy + vz * vz, t = v2 > 0 ? Math.min(h, Math.max(0, -(dx * vx + dy * vy + dz * vz) / v2)) : 0;
    const rc = rcrit(s, i, j);
    if (Math.hypot(dx + t * vx, dy + t * vy, dz + t * vz) < 1.2 * rc) { links.push([i, j, rc]); parent.set(root(i), root(j)); }
  });
  const groups = new Map(), done = new Map(), e2 = s.cfg.softening ** 2;
  for (const i of [...parent.keys()].sort((a, b) => a - b)) { const r = root(i); if (!groups.has(r)) groups.set(r, []); groups.get(r).push(i); }
  for (const [r, set] of groups) {
    const at = new Map(set.map((i, q) => [i, 6 * q]));
    const pairs = links.filter(l => root(l[0]) === r).map(([i, j, rc]) => [at.get(i), at.get(j), s.m[i], s.m[j], rc]);
    const deriv = (y, d) => {
      for (let p = 0; p < y.length; p += 6) {
        const r2 = y[p] * y[p] + y[p + 1] * y[p + 1] + y[p + 2] * y[p + 2], k = -mu / (r2 * Math.sqrt(r2));
        for (let c = 0; c < 3; c++) { d[p + c] = y[p + 3 + c]; d[p + 3 + c] = k * y[p + c]; }
      }
      for (const [p, q, ma, mb, rc] of pairs) {
        const dx = y[q] - y[p], dy = y[q + 1] - y[p + 1], dz = y[q + 2] - y[p + 2], d2 = dx * dx + dy * dy + dz * dz;
        if (d2 >= rc * rc) continue;
        const k = (1 - changeover(Math.sqrt(d2), rc)) * s.G / (d2 + e2) ** 1.5;
        d[p + 3] += k * mb * dx; d[p + 4] += k * mb * dy; d[p + 5] += k * mb * dz;
        d[q + 3] -= k * ma * dx; d[q + 4] -= k * ma * dy; d[q + 5] -= k * ma * dz;
      }
    };
    const out = integrate(Float64Array.from(set.flatMap(i => [s.x[i], s.y[i], s.z[i], s.vx[i], s.vy[i], s.vz[i]])), deriv, h);
    for (const i of set) done.set(i, out.subarray(at.get(i), at.get(i) + 6));
  }
  const w = [0, 0, 0, 0, 0, 0];
  for (let i = 0; i < s.n; i++) {
    if (done.has(i)) for (let c = 0; c < 6; c++) w[c] = done.get(i)[c];
    else { w[0] = s.x[i]; w[1] = s.y[i]; w[2] = s.z[i]; w[3] = s.vx[i]; w[4] = s.vy[i]; w[5] = s.vz[i]; keplerDrift(w, mu, h); }
    s.x[i] = w[0]; s.y[i] = w[1]; s.z[i] = w[2]; s.vx[i] = w[3]; s.vy[i] = w[4]; s.vz[i] = w[5];
  }
}
