// Body-body gravity on several threads. Results are bit-identical to the one-thread solver in solvers.js,
// whatever the number of threads: every thread computes whole rows (all pulls on one body), adding the terms in
// the same order as the one-thread loop does. That costs twice the arithmetic, so it pays from about 3 threads.
//
// The caller and the helpers share one buffer. Rows are split into chunks, and each thread claims the next free
// chunk until none is left, so a slow or missing helper only means the others do more.
//   ctrl[GEN]   bumped to wake the helpers          ctrl[NEXT]  next chunk to claim; CLOSED between calls
//   ctrl[DONE]  chunks finished                     ctrl[CHUNKS], ctrl[N]  size of the current job
const GEN = 0, NEXT = 1, DONE = 2, CHUNKS = 3, N = 4, CLOSED = 1 << 30, HEADER = 64;
const FIELDS = ['x', 'y', 'z', 'm', 'ax', 'ay', 'az'];

// Needs SharedArrayBuffer: in a browser only on pages served with cross-origin isolation headers (serve.py sends them).
export const threadsAvailable = typeof SharedArrayBuffer !== 'undefined';
const NodeWorker = typeof process !== 'undefined' && process.versions?.node ? (await import('node:worker_threads')).Worker : null;

function views(buffer, capacity) {
  const v = { ctrl: new Int32Array(buffer, 0, 8), par: new Float64Array(buffer, 32, 2) };
  FIELDS.forEach((k, q) => { v[k] = new Float64Array(buffer, HEADER + 8 * capacity * q, capacity); });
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

// Claims and computes chunks until none is left. A claim made while the job is closed is always refused.
function work(v) {
  const { ctrl, par, x, y, z, m, ax, ay, az } = v;
  for (;;) {
    const c = Atomics.add(ctrl, NEXT, 1), chunks = Atomics.load(ctrl, CHUNKS);
    if (c >= chunks) return;
    const n = Atomics.load(ctrl, N);
    rows(Math.floor(c * n / chunks), Math.floor((c + 1) * n / chunks), n, x, y, z, m, ax, ay, az, par[0], par[1]);
    Atomics.add(ctrl, DONE, 1);
    Atomics.notify(ctrl, DONE);
  }
}

// What a helper thread runs (gravity-thread.js). Never returns; the pool ends it with terminate().
export function serve({ buffer, capacity }) {
  const v = views(buffer, capacity);
  for (let seen = -1; ;) {
    Atomics.wait(v.ctrl, GEN, seen);
    seen = Atomics.load(v.ctrl, GEN);
    work(v);
  }
}

export class GravityPool {
  constructor(helpers, capacity) {
    this.capacity = capacity;
    this.chunks = 4 * (helpers + 1); // smaller than a thread's share, so fast cores take more
    const buffer = new SharedArrayBuffer(HEADER + 8 * capacity * FIELDS.length);
    this.v = views(buffer, capacity);
    Atomics.store(this.v.ctrl, NEXT, CLOSED);
    const url = new URL('./gravity-thread.js', import.meta.url);
    this.workers = Array.from({ length: helpers }, () => {
      const w = NodeWorker ? new NodeWorker(url) : new Worker(url, { type: 'module' });
      w.postMessage({ buffer, capacity });
      w.unref?.(); // Node: do not keep the program running for the helpers
      return w;
    });
  }
  // Fills s.ax, s.ay, s.az. Blocks until every chunk is done, so it must not run on a browser's page thread.
  accelerations(s) {
    const v = this.v, { ctrl } = v, n = s.n, chunks = Math.min(n, this.chunks);
    v.x.set(s.x); v.y.set(s.y); v.z.set(s.z); v.m.set(s.m);
    v.par[0] = s.G; v.par[1] = s.cfg.softening ** 2;
    Atomics.store(ctrl, N, n); Atomics.store(ctrl, CHUNKS, chunks); Atomics.store(ctrl, DONE, 0);
    Atomics.store(ctrl, NEXT, 0); // opens the job
    Atomics.add(ctrl, GEN, 1); Atomics.notify(ctrl, GEN);
    work(v);
    for (let done; (done = Atomics.load(ctrl, DONE)) < chunks;)
      if (Atomics.wait(ctrl, DONE, done, 60000) === 'timed-out') throw new Error('A gravity thread stopped responding');
    Atomics.store(ctrl, NEXT, CLOSED);
    s.ax.set(v.ax.subarray(0, n)); s.ay.set(v.ay.subarray(0, n)); s.az.set(v.az.subarray(0, n));
  }
  close() { for (const w of this.workers) w.terminate(); }
}
