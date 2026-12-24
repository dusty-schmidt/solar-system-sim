// Light particles: they feel the star and every body, but not each other, and pull on nothing. The bodies move
// exactly as they would without them, and the cost grows with bodies x particles instead of particles squared.
// Same step as the bodies (sim.js): half kick, jump, drift, jump, half kick, with the same split of close pulls
// (encounter.js). No gas drag. A particle that touches a body or enters accreteRadius is removed; it has no mass to add.
import { rcritFactor, changeover, integrate } from './encounter.js';
import { poolFor, pulls, reach } from './gravity-pool.js';
import { keplerDrift } from './kepler.js';
import { rng } from './rng.js';
import { SortedOrder } from './sweep.js';

const STATE = ['x', 'y', 'z', 'vx', 'vy', 'vz']; // saved; positions from the star, barycentric velocities, like the bodies
const WORK = ['ax', 'ay', 'az', 'px', 'py', 'pz'];
const THREAD_MIN = 20000; // body-particle pairs from which waking the threads pays

// A ring of near-circular orbits, spread like the starting bodies (disk.js) but without the snow line jump. It has
// its own random numbers, so the bodies of a seed do not depend on the number of particles.
export function makeParticles(s) {
  const c = s.cfg, R = rng(c.seed ^ 0x5bd1e995), [px, py, pz] = s.momentum(), out = [];
  for (let i = 0; i < c.particles; i++) {
    const r = c.particleIn + (c.particleOut - c.particleIn) * R(), th = 2 * Math.PI * R(), v = Math.sqrt(s.G * s.M / r);
    const jr = (R() - 0.5) * 0.02, jt = (R() - 0.5) * 0.02, inc = (R() - 0.5) * 0.01, cs = Math.cos(th), sn = Math.sin(th);
    out.push({ x: r * cs, y: r * sn, z: 0, // the star itself moves at -p / M
      vx: v * (-sn * (1 + jt) + cs * jr) - px / s.M, vy: v * (cs * (1 + jt) + sn * jr) - py / s.M, vz: v * inc - pz / s.M });
  }
  return out;
}

export class Particles {
  order = new SortedOrder();
  hitBody = 0; hitStar = 0; // how many are gone
  constructor(list = []) {
    this.n = list.length;
    for (const k of [...STATE, ...WORK]) this[k] = new Float64Array(this.n);
    list.forEach((p, i) => { for (const k of STATE) this[k][i] = p[k] ?? 0; });
  }
  serialize() { return { hitBody: this.hitBody, hitStar: this.hitStar, ...Object.fromEntries(STATE.map(k => [k, Array.from(this[k])])) }; }
  static deserialize(o) {
    const n = o?.x?.length;
    if (!STATE.every(k => Array.isArray(o?.[k]) && o[k].length === n && o[k].every(Number.isFinite))) throw new Error('Corrupt snapshot');
    const p = new Particles();
    p.n = n; p.hitBody = o.hitBody; p.hitStar = o.hitStar;
    for (const k of STATE) p[k] = Float64Array.from(o[k]);
    for (const k of WORK) p[k] = new Float64Array(n);
    return p;
  }

  // Pull of every body on every particle, without the close share that the drift handles.
  forces(s) {
    if (!this.n) return;
    if (s.threads > 1 && s.n * this.n >= THREAD_MIN) {
      const pool = poolFor(s);
      if (pool) return pool.particleAccelerations(s);
    }
    const near = new Float64Array(s.n), r = new Float64Array(s.n);
    reach(s, near, r);
    pulls(0, this.n, s.n, s, near, r, this, s.G, s.cfg.softening ** 2);
  }
  begin() { this.px.set(this.x); this.py.set(this.y); this.pz.set(this.z); }
  kick(h) { for (let i = 0; i < this.n; i++) { this.vx[i] += h * this.ax[i]; this.vy[i] += h * this.ay[i]; this.vz[i] += h * this.az[i]; } }
  // For everything that moves the origin (the star) or the velocity frame of the bodies.
  shift(dx, dy, dz) { for (let i = 0; i < this.n; i++) { this.x[i] += dx; this.y[i] += dy; this.z[i] += dz; } }
  boost(dx, dy, dz) { for (let i = 0; i < this.n; i++) { this.vx[i] += dx; this.vy[i] += dy; this.vz[i] += dz; } }

  // Calls fn(particle, body) for every pair closer than pad(body) along x.
  nearBodies(s, pad, fn) {
    const { n, x } = this, order = this.order.sort(n, x);
    for (let j = 0; j < s.n; j++) {
      const d = pad(j), from = s.x[j] - d, to = s.x[j] + d;
      let lo = 0, hi = n;
      while (lo < hi) { const mid = (lo + hi) >> 1; if (x[order[mid]] < from) lo = mid + 1; else hi = mid; }
      for (; lo < n && x[order[lo]] <= to; lo++) fn(order[lo], j);
    }
  }
  // Remembers where the bodies are before their drift.
  beforeDrift(s) { this.start = Object.fromEntries(STATE.map(k => [k, s[k].slice()])); }
  // Moves the particles over the same time as the bodies, which have already moved. A particle about to pass close to
  // some bodies is integrated on its own, along the paths those bodies took; the rest follow Kepler orbits.
  drift(s, h, mu) {
    const { n, x, y, z, vx, vy, vz, start: b } = this, w = new Float64Array(6), close = new Map();
    let fastest = 0;
    for (let i = 0; i < n; i++) fastest = Math.max(fastest, vx[i] * vx[i] + vy[i] * vy[i] + vz[i] * vz[i]);
    fastest = Math.sqrt(fastest);
    const factor = Float64Array.from(s.m, m => m >= s.cfg.encounterMass ? rcritFactor(m, s.M) : 0);
    // Near means within 1.2 rcrit at some time in the step. rcrit = f (rp + rj) and rp <= rj + pad give this pad.
    const now = { n: s.n, x: b.x }, dist = Float64Array.from(b.x, (q, j) => Math.hypot(q, b.y[j], b.z[j]));
    this.nearBodies(now, j => {
      const f = factor[j], q = 1.2 * f;
      if (!f) return -1;
      if (q > 0.9) return Infinity;
      return (1 + 1e-9) * (2 * q * dist[j] + h * (fastest + Math.hypot(b.vx[j], b.vy[j], b.vz[j]))) / (1 - q);
    }, (i, j) => {
      const dx = b.x[j] - x[i], dy = b.y[j] - y[i], dz = b.z[j] - z[i], ux = b.vx[j] - vx[i], uy = b.vy[j] - vy[i], uz = b.vz[j] - vz[i];
      const u2 = ux * ux + uy * uy + uz * uz, t = u2 > 0 ? Math.min(h, Math.max(0, -(dx * ux + dy * uy + dz * uz) / u2)) : 0;
      const rc = factor[j] * (Math.sqrt(x[i] * x[i] + y[i] * y[i] + z[i] * z[i]) + dist[j]);
      if ((dx + t * ux) ** 2 + (dy + t * uy) ** 2 + (dz + t * uz) ** 2 >= (1.2 * rc) ** 2) return;
      if (!close.has(i)) close.set(i, []);
      close.get(i).push([j, rc]);
    });
    const paths = new Map(), e2 = s.cfg.softening ** 2;
    for (let i = 0; i < n; i++) {
      w[0] = x[i]; w[1] = y[i]; w[2] = z[i]; w[3] = vx[i]; w[4] = vy[i]; w[5] = vz[i];
      const near = close.get(i);
      if (!near) keplerDrift(w, mu, h);
      else {
        const pull = near.map(([j, rc]) => {
          if (!paths.has(j)) paths.set(j, path(s, b, j, h, mu));
          return [paths.get(j), rc, s.G * s.m[j]];
        });
        integrate(w, (q, d, t) => {
          const r2 = q[0] * q[0] + q[1] * q[1] + q[2] * q[2], k = -mu / (r2 * Math.sqrt(r2)), u = t / h;
          d[0] = q[3]; d[1] = q[4]; d[2] = q[5]; d[3] = k * q[0]; d[4] = k * q[1]; d[5] = k * q[2];
          for (const [c, rc, gm] of pull) {
            const dx = at(c, 0, u) - q[0], dy = at(c, 6, u) - q[1], dz = at(c, 12, u) - q[2], d2 = dx * dx + dy * dy + dz * dz;
            if (d2 >= rc * rc) continue;
            const g = (1 - changeover(Math.sqrt(d2), rc)) * gm / (d2 + e2) ** 1.5;
            d[3] += g * dx; d[4] += g * dy; d[5] += g * dz;
          }
        }, h);
      }
      x[i] = w[0]; y[i] = w[1]; z[i] = w[2]; vx[i] = w[3]; vy[i] = w[4]; vz[i] = w[5];
    }
  }

  // Removes particles that touched a body (the same straight-path test as between bodies) or fell into the star.
  absorb(s) {
    const { n, x, y, z, px, py, pz } = this, gone = new Uint8Array(n);
    let moved = 0;
    for (let i = 0; i < n; i++) moved = Math.max(moved, Math.abs(x[i] - px[i]));
    const radius = Float64Array.from(s.m, m => s.radius(m));
    this.nearBodies(s, j => radius[j] + moved + Math.abs(s.x[j] - s.px[j]), (i, j) => {
      const ax = s.px[j] - px[i], ay = s.py[j] - py[i], az = s.pz[j] - pz[i];
      const bx = s.x[j] - x[i] - ax, by = s.y[j] - y[i] - ay, bz = s.z[j] - z[i] - az, bb = bx * bx + by * by + bz * bz;
      const t = bb > 0 ? Math.min(1, Math.max(0, -(ax * bx + ay * by + az * bz) / bb)) : 0;
      if ((ax + t * bx) ** 2 + (ay + t * by) ** 2 + (az + t * bz) ** 2 < radius[j] ** 2) gone[i] = 1;
    });
    let w = 0;
    for (let i = 0; i < n; i++) {
      if (gone[i]) { this.hitBody++; continue; }
      if (x[i] * x[i] + y[i] * y[i] + z[i] * z[i] < s.cfg.accreteRadius ** 2) { this.hitStar++; continue; }
      if (w !== i) for (const k of STATE) this[k][w] = this[k][i];
      w++;
    }
    if (w === n) return;
    this.n = w;
    for (const k of [...STATE, ...WORK]) this[k] = this[k].subarray(0, w);
  }
}

// The way body j went during the drift, as one polynomial of degree 5 per axis. It has the right position, velocity and
// pull of the star at both ends. On an orbit of 100 steps it is off by about 1e-12 of the distance.
function path(s, b, j, h, mu) {
  const c = new Float64Array(18), pull = (o) => -mu / Math.hypot(o.x[j], o.y[j], o.z[j]) ** 3, k0 = pull(b), k1 = pull(s);
  ['x', 'y', 'z'].forEach((q, d) => {
    const c0 = b[q][j], c1 = h * b['v' + q][j], c2 = h * h * k0 * c0 / 2;
    const D = s[q][j] - c0 - c1 - c2, V = h * s['v' + q][j] - c1 - 2 * c2, A = h * h * k1 * s[q][j] - 2 * c2;
    c.set([c0, c1, c2, 10 * D - 4 * V + A / 2, -15 * D + 7 * V - A, 6 * D - 3 * V + A / 2], 6 * d);
  });
  return c;
}
const at = (c, o, u) => c[o] + u * (c[o + 1] + u * (c[o + 2] + u * (c[o + 3] + u * (c[o + 4] + u * c[o + 5]))));
