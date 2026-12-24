import { changeover, rcritFactor } from './encounter.js';

// Gravity on several threads: between bodies, and from bodies on light particles (particles.js).
// Results are bit-identical to one thread, whatever the number of threads: every thread computes whole rows (all pulls on one body), adding the
// terms in the same order as the one-thread loop in solvers.js does. Between bodies that costs twice the arithmetic, so it pays from about 3 threads.
//
// The caller and the helpers share one buffer. Rows are split into chunks, and each thread claims the next free
// chunk until none is left, so a slow or missing helper only means the others do more.
//   ctrl[GEN]   bumped to wake the helpers          ctrl[NEXT]  next chunk to claim; CLOSED between calls
//   ctrl[DONE]  chunks finished                     ctrl[CHUNKS], ctrl[N], ctrl[P]  chunks, bodies and particles of the job
//   P is 0 for gravity between bodies.
const GEN = 0, NEXT = 1, DONE = 2, CHUNKS = 3, N = 4, P = 5, CLOSED = 1 << 30, HEADER = 64;
const FIELDS = ['x', 'y', 'z', 'm', 'ax', 'ay', 'az', 'near', 'r'], PARTICLE_FIELDS = ['x', 'y', 'z', 'ax', 'ay', 'az'];

// Needs SharedArrayBuffer: in a browser only on pages served with cross-origin isolation headers (serve.py sends them).
export const threadsAvailable = typeof SharedArrayBuffer !== 'undefined';
const NodeWorker = typeof process !== 'undefined' && process.versions?.node ? (await import('node:worker_threads')).Worker : null;

function views(buffer, capacity, particles) {
  const v = { ctrl: new Int32Array(buffer, 0, 8), par: new Float64Array(buffer, 32, 2) };
  FIELDS.forEach((k, q) => { v[k] = new Float64Array(buffer, HEADER + 8 * capacity * q, capacity); });
  v.particles = Object.fromEntries(PARTICLE_FIELDS.map((k, q) => [k, new Float64Array(buffer, HEADER + 8 * (capacity * FIELDS.length + particles * q), particles)]));
  return v;
}

// Accelerations of bodies from..to-1. The j < i terms repeat what the one-thread loop subtracts as reactions.
function rows(from, to, n, x, y, z, m, ax, ay, az, G, e2) {
  for (let i = from; i < to; i++) {
    const xi = x[i], yi = y[i], zi = z[i];
    let rx = 0, ry = 0, rz = 0, sx = 0, sy = 0, sz = 0;
    for (let j = 0; j < i; j++) {
      const dx = xi - x[j], dy = yi - y[j], dz = zi - z[j];
      const r2 = dx * dx + dy * dy + dz * dz + e2;
      const k = G / (r2 * Math.sqrt(r2));
      rx -= k * m[j] * dx; ry -= k * m[j] * dy; rz -= k * m[j] * dz;
    }
    for (let j = i + 1; j < n; j++) {
      const dx = x[j] - xi, dy = y[j] - yi, dz = z[j] - zi;
      const r2 = dx * dx + dy * dy + dz * dz + e2;
      const k = G / (r2 * Math.sqrt(r2));
      sx += k * m[j] * dx; sy += k * m[j] * dy; sz += k * m[j] * dz;
    }
    ax[i] = rx + sx; ay[i] = ry + sy; az[i] = rz + sz;
  }
}

// Per body: near, the factor f in rcrit = f (r_particle + r_body), or 0 if its pull is never split; and r, its distance.
export function reach(s, near, r) {
  for (let j = 0; j < s.n; j++) {
    near[j] = s.m[j] >= s.cfg.encounterMass ? rcritFactor(s.m[j], s.M) : 0;
    r[j] = Math.hypot(s.x[j], s.y[j], s.z[j]);
  }
}

// Accelerations of particles from..to-1 by the n bodies in b. Each depends on nothing but the bodies, so any split gives
// the same result. near and r come from reach().
export function pulls(from, to, n, b, near, r, p, G, e2) {
  const { x, y, z, m } = b, { x: qx, y: qy, z: qz, ax, ay, az } = p;
  for (let i = from; i < to; i++) {
    const xi = qx[i], yi = qy[i], zi = qz[i], ri = Math.sqrt(xi * xi + yi * yi + zi * zi);
    let sx = 0, sy = 0, sz = 0;
    for (let j = 0; j < n; j++) {
      const dx = x[j] - xi, dy = y[j] - yi, dz = z[j] - zi, d2 = dx * dx + dy * dy + dz * dz, r2 = d2 + e2, rc = near[j] * (ri + r[j]);
      let k = G * m[j] / (r2 * Math.sqrt(r2));
      if (d2 < rc * rc) k *= changeover(Math.sqrt(d2), rc);
      sx += k * dx; sy += k * dy; sz += k * dz;
    }
    ax[i] = sx; ay[i] = sy; az[i] = sz;
  }
}

// Claims and computes chunks until none is left. A claim made while the job is closed is always refused.
function work(v) {
  const { ctrl, par, x, y, z, m, ax, ay, az } = v;
  for (;;) {
    const c = Atomics.add(ctrl, NEXT, 1), chunks = Atomics.load(ctrl, CHUNKS);
    if (c >= chunks) return;
    const n = Atomics.load(ctrl, N), p = Atomics.load(ctrl, P);
    if (p) pulls(Math.floor(c * p / chunks), Math.floor((c + 1) * p / chunks), n, v, v.near, v.r, v.particles, par[0], par[1]);
    else rows(Math.floor(c * n / chunks), Math.floor((c + 1) * n / chunks), n, x, y, z, m, ax, ay, az, par[0], par[1]);
    Atomics.add(ctrl, DONE, 1);
    Atomics.notify(ctrl, DONE);
  }
}

// What a helper thread runs (gravity-thread.js). Never returns; the pool ends it with terminate().
export function serve({ buffer, capacity, particles }) {
  const v = views(buffer, capacity, particles);
  for (let seen = -1; ;) {
    Atomics.wait(v.ctrl, GEN, seen);
    seen = Atomics.load(v.ctrl, GEN);
    work(v);
  }
}

// The simulation's pool, made when first needed and again when it has become too small. Null without shared memory.
export function poolFor(s) {
  if (!threadsAvailable) return null;
  if (s.pool && (s.pool.capacity < s.n || s.pool.particles < s.particles.n)) s.close();
  return s.pool ??= new GravityPool(s.threads - 1, s.n, s.particles.n);
}

class GravityPool {
  constructor(helpers, capacity, particles) {
    this.capacity = capacity; this.particles = particles;
    this.chunks = 4 * (helpers + 1); // smaller than a thread's share, so fast cores take more
    const buffer = new SharedArrayBuffer(HEADER + 8 * (capacity * FIELDS.length + particles * PARTICLE_FIELDS.length));
    this.v = views(buffer, capacity, particles);
    Atomics.store(this.v.ctrl, NEXT, CLOSED);
    const url = new URL('./gravity-thread.js', import.meta.url);
    this.workers = Array.from({ length: helpers }, () => {
      const w = NodeWorker ? new NodeWorker(url) : new Worker(url, { type: 'module' });
      w.postMessage({ buffer, capacity, particles });
      w.unref?.(); // Node: do not keep the program running for the helpers
      return w;
    });
  }
  // Runs one job on all threads. Blocks until every chunk is done, so it must not run on a browser's page thread.
  run(s, particles) {
    const v = this.v, { ctrl } = v, n = s.n, chunks = Math.min(particles || n, this.chunks);
    v.x.set(s.x); v.y.set(s.y); v.z.set(s.z); v.m.set(s.m);
    v.par[0] = s.G; v.par[1] = s.cfg.softening ** 2;
    Atomics.store(ctrl, N, n); Atomics.store(ctrl, P, particles); Atomics.store(ctrl, CHUNKS, chunks); Atomics.store(ctrl, DONE, 0);
    Atomics.store(ctrl, NEXT, 0); // opens the job
    Atomics.add(ctrl, GEN, 1); Atomics.notify(ctrl, GEN);
    work(v);
    for (let done; (done = Atomics.load(ctrl, DONE)) < chunks;)
      if (Atomics.wait(ctrl, DONE, done, 60000) === 'timed-out') throw new Error('A gravity thread stopped responding');
    Atomics.store(ctrl, NEXT, CLOSED);
  }
  accelerations(s) { // fills s.ax, s.ay, s.az
    this.run(s, 0);
    for (const k of ['ax', 'ay', 'az']) s[k].set(this.v[k].subarray(0, s.n));
  }
  particleAccelerations(s) { // fills the same arrays of s.particles
    const p = s.particles, v = this.v.particles;
    for (const k of ['x', 'y', 'z']) v[k].set(p[k]);
    reach(s, this.v.near, this.v.r);
    this.run(s, p.n);
    for (const k of ['ax', 'ay', 'az']) p[k].set(v[k].subarray(0, p.n));
  }
  close() { for (const w of this.workers) w.terminate(); }
}
