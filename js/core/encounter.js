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
function forEachPair(s, fn) {
  const thr = s.cfg.encounterMass;
  for (let i = 0; i < s.n; i++) {
    if (s.m[i] < thr / 2) continue; // one member of a qualifying pair has at least half the mass
    for (let j = 0; j < s.n; j++) {
      if (j === i || s.m[i] + s.m[j] < thr || (s.m[j] >= thr / 2 && j < i)) continue;
      fn(i, j);
    }
  }
}
// Remove the 1-K part of close pair forces from the kick accelerations.
export function splitForces(s) {
  const e2 = s.cfg.softening ** 2;
  forEachPair(s, (i, j) => {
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
  forEachPair(s, (i, j) => {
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
