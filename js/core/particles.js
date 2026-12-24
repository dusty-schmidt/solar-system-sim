// Light particles: they feel the star and every body, but do not pull on anything. The cost of their gravity grows with
// bodies x particles instead of particles squared. Same step as the bodies (sim.js): half kick, jump, drift, jump, half
// kick, with the same split of close pulls (encounter.js), and the same gas drag (drag.js).
// Each stands for a small mass of solids. A body that touches one takes in its mass, momentum and materials, and so does
// the star. With cfg.clumping, particles that touch merge, and a clump becomes a full body when there is room.
// With particleShare 0 they are massless points, and the bodies move exactly as they would without them.
import { pickRadius } from './disk.js';
import { rcritFactor, changeover, integrate } from './encounter.js';
import { poolFor, pulls, reach } from './gravity-pool.js';
import { keplerDrift } from './kepler.js';
import { TRACKED, diskTemperature, splitSolids } from './materials.js';
import { particleMass } from './params.js';
import { recordClump, recordSweep } from './processes/history.js';
import { rng } from './rng.js';
import { Scratch, SortedOrder } from './sweep.js';

const STATE = ['x', 'y', 'z', 'vx', 'vy', 'vz']; // saved; positions from the star, barycentric velocities, like the bodies
const MATTER = ['m', 'ice', ...TRACKED]; // the same as for bodies
const ADDED = [...MATTER, 'count']; // count: how many of the first particles are in it
const SAVED = [...STATE, ...ADDED, 'born']; // born: starting distance (AU); of a clump, the average by mass
const TALLIES = ['hitBody', 'hitStar', 'promoted', 'bodies']; // first particles gone into bodies, the star and new bodies; new bodies
const STAYS = -1, STAR = -2, MERGED = -3, NEW = -4; // what becomes of a particle; 0 and up is the body that takes it in
const WORK = ['ax', 'ay', 'az', 'px', 'py', 'pz'];
const THREAD_MIN = 20000; // body-particle pairs from which waking the threads pays

// A ring of near-circular orbits, spread like the starting bodies (disk.js). It has its own
// random numbers, so the bodies of a seed start in the same places whatever the number of particles.
export function makeParticles(s) {
  const c = s.cfg, R = rng(c.seed ^ 0x5bd1e995), [px, py, pz] = s.momentum(), out = [];
  for (let i = 0; i < c.particles; i++) {
    const r = pickRadius(c, c.particleIn, c.particleOut, R()), th = 2 * Math.PI * R(), v = Math.sqrt(s.G * s.M / r);
    const jr = (R() - 0.5) * 0.02, jt = (R() - 0.5) * 0.02, inc = (R() - 0.5) * 0.01, cs = Math.cos(th), sn = Math.sin(th);
    out.push({ x: r * cs, y: r * sn, z: 0, // the star itself moves at -p / M
      vx: v * (-sn * (1 + jt) + cs * jr) - px / s.M, vy: v * (cs * (1 + jt) + sn * jr) - py / s.M, vz: v * inc - pz / s.M });
  }
  return out;
}

// What a mass m of solids from distance r is made of.
export function matterAt(r, m, c) {
  const ice = r >= c.iceLine ? m * c.iceFraction : 0;
  return { m, ice, ...splitSolids(m - ice, ice, diskTemperature(r, c.iceLine)) };
}

export class Particles {
  order = new SortedOrder(); pairOrder = new SortedOrder(); scratch = new Scratch();
  hitBody = 0; hitStar = 0; promoted = 0; bodies = 0;
  // list: { x, y, z, vx, vy, vz, m }; m defaults to an even share of the solids set aside in cfg.
  constructor(list = [], cfg) {
    this.n = list.length;
    for (const k of [...SAVED, ...WORK]) this[k] = new Float64Array(this.n);
    list.forEach((p, i) => { 
      for (const k of STATE) this[k][i] = p[k] ?? 0;
      this.born[i] = Math.hypot(this.x[i], this.y[i], this.z[i]); this.count[i] = 1;
      const matter = matterAt(this.born[i], p.m ?? particleMass(cfg), cfg);
      for (const k of MATTER) this[k][i] = matter[k];
    });
  }
  serialize() { return { ...Object.fromEntries(TALLIES.map(k => [k, this[k]])), ...Object.fromEntries(SAVED.map(k => [k, Array.from(this[k])])) }; }
  static deserialize(o) {
    const n = o?.x?.length;
    if (!TALLIES.every(k => Number.isInteger(o?.[k])) || !SAVED.every(k => Array.isArray(o?.[k]) && o[k].length === n && o[k].every(Number.isFinite))) throw new Error('Corrupt snapshot');
    const p = new Particles();
    p.n = n;
    for (const k of TALLIES) p[k] = o[k];
    for (const k of SAVED) p[k] = Float64Array.from(o[k]);
    for (const k of WORK) p[k] = new Float64Array(n);
    return p;
  }
  get mass() { let q = 0; for (let i = 0; i < this.n; i++) q += this.m[i]; return q; } // of all together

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

  // What happens on contact, after the drift: bodies and the star take in particles, particles merge, clumps become bodies.
  contacts(s) {
    const { n, x, y, z, m } = this, into = new Int32Array(n).fill(STAYS), radius = Float64Array.from(m, q => s.cfg.clumping ? s.radius(q) : 0);
    this.findBodies(s, radius, into);
    for (let i = 0; i < n; i++) if (into[i] === STAYS && x[i] * x[i] + y[i] * y[i] + z[i] * z[i] < s.cfg.accreteRadius ** 2) into[i] = STAR;
    if (s.cfg.clumping) this.clump(s, radius, into);
    const leaving = [];
    let gone = false, mass = 0;
    for (let i = 0; i < n; i++) {
      if (into[i] === STAYS) continue;
      gone = true;
      if (into[i] === MERGED) continue;
      leaving.push(i); mass += m[i];
      if (into[i] === STAR) this.hitStar += this.count[i]; else if (into[i] === NEW) this.promoted += this.count[i]; else this.hitBody += this.count[i];
    }
    if (mass) s.account('sweep', () => this.feed(s, leaving, into));
    if (gone) this.compact(into);
  }
  // into[i] = the body that particle i touched, by the same straight-path test as between bodies.
  findBodies(s, radius, into) {
    const { n, x, y, z, px, py, pz } = this, size = Float64Array.from(s.m, q => s.radius(q));
    let moved = 0, widest = 0;
    for (let i = 0; i < n; i++) { moved = Math.max(moved, Math.abs(x[i] - px[i])); widest = Math.max(widest, radius[i]); }
    this.nearBodies(s, j => size[j] + widest + moved + Math.abs(s.x[j] - s.px[j]), (i, j) => {
      if (into[i] === STAYS && touch(s.px[j] - px[i], s.py[j] - py[i], s.pz[j] - pz[i], s.x[j] - x[i], s.y[j] - y[i], s.z[j] - z[i], size[j] + radius[i])) into[i] = j;
    });
  }
  // All pairs [i, j], i < j, of remaining particles that touched each other, in order.
  touching(radius, into) {
    const { n, x, y, z, px, py, pz } = this, hits = [], w = this.scratch, lo = w.get('lo', n), hi = w.get('hi', n);
    for (let i = 0; i < n; i++) { lo[i] = Math.min(x[i], px[i]) - radius[i]; hi[i] = Math.max(x[i], px[i]) + radius[i]; }
    const order = this.pairOrder.sort(n, lo);
    for (let a = 0; a < n; a++) {
      const i = order[a], end = hi[i], yi = y[i], pyi = py[i], ri = radius[i];
      if (into[i] !== STAYS) continue;
      for (let b = a + 1; b < n; b++) {
        const j = order[b];
        if (lo[j] > end) break;
        const reach = ri + radius[j], dy = y[j] - yi, dp = py[j] - pyi;
        if ((dy > reach && dp > reach) || (dy < -reach && dp < -reach) || into[j] !== STAYS) continue;
        if (touch(px[j] - px[i], dp, pz[j] - pz[i], x[j] - x[i], dy, z[j] - z[i], reach)) hits.push(i < j ? [i, j] : [j, i]);
      }
    }
    return hits.sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  }
  // Merges them. The heavier of the two stays (into = STAYS) and the other is MERGED. Always a merger, never a bounce.
  clump(s, radius, into) {
    const { n, m } = this;
    for (const [a, b] of this.touching(radius, into)) {
      if (into[a] !== STAYS || into[b] !== STAYS) continue;
      const [i, j] = m[a] >= m[b] ? [a, b] : [b, a], f = m[j] / (m[i] + m[j]);
      for (const k of [...STATE, 'born']) this[k][i] += f * (this[k][j] - this[k][i]);
      for (const k of ADDED) this[k][i] += this[k][j];
      into[j] = MERGED;
    }
    // Clumps become bodies, heaviest first, while there are fewer bodies than at the start: that bounds the cost.
    const room = Math.max(0, s.cfg.n - s.n);
    if (!room) return;
    const clumps = Array.from(into.keys()).filter(i => into[i] === STAYS && this.count[i] > 1);
    for (const i of clumps.sort((a, b) => m[b] - m[a] || a - b).slice(0, room)) into[i] = NEW;
  }
  compact(into) {
    let w = 0;
    for (let i = 0; i < this.n; i++) {
      if (into[i] !== STAYS) continue;
      if (w !== i) for (const k of SAVED) this[k][w] = this[k][i];
      w++;
    }
    this.n = w;
    for (const k of [...SAVED, ...WORK]) this[k] = this[k].subarray(0, w);
  }
  // Hands each particle in the list to body into[i], to the star, or makes it a new body. The books count only the bodies and
  // the star, so this mass and momentum come from outside, as with gas (gas.js): afterwards the velocities are re-centred.
  feed(s, list, into) {
    const d = [0, 0, 0], V = ['vx', 'vy', 'vz'], X = ['x', 'y', 'z'], fresh = [];
    for (const i of list) {
      const j = into[i], m = this.m[i];
      V.forEach((k, q) => { d[q] += m * this[k][i]; });
      if (j === NEW) fresh.push(i);
      else if (j === STAR) { // the star moves to the shared centre of mass, and it is the origin
        const f = m / (s.M + m), shift = X.map(k => -f * this[k][i]);
        s.M += m;
        X.forEach((k, q) => { for (let b = 0; b < s.n; b++) s[k][b] += shift[q]; });
        this.shift(...shift);
      } else {
        const f = m / (s.m[j] + m);
        for (const k of STATE) s[k][j] += f * (this[k][i] - s[k][j]);
        for (const k of MATTER) s[k][j] += this[k][i];
        recordSweep(s, j, this.born[i], m, this.count[i]);
      }
    }
    if (fresh.length) {
      if (!this.bodies) s.event('First new body made of clumped light particles');
      this.bodies += fresh.length;
      const from = s.n;
      s.addBodies(fresh.map(i => Object.fromEntries([...STATE, ...MATTER].map(k => [k, this[k][i]]))));
      fresh.forEach((i, q) => {
        for (const k of ['px', 'py', 'pz']) s[k][from + q] = this[k][i];
        recordClump(s, from + q, this.count[i], this.born[i]);
      });
    }
    let total = s.M;
    for (let b = 0; b < s.n; b++) total += s.m[b];
    const back = d.map(p => -p / total);
    V.forEach((k, q) => { for (let b = 0; b < s.n; b++) s[k][b] += back[q]; });
    this.boost(...back);
  }
}

// Whether two things came within `reach` of each other, on straight paths from offset (ax, ay, az) to (bx, by, bz).
function touch(ax, ay, az, bx, by, bz, reach) {
  bx -= ax; by -= ay; bz -= az;
  const bb = bx * bx + by * by + bz * bz, t = bb > 0 ? Math.min(1, Math.max(0, -(ax * bx + ay * by + az * bz) / bb)) : 0;
  return (ax + t * bx) ** 2 + (ay + t * by) ** 2 + (az + t * bz) ** 2 < reach ** 2;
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
