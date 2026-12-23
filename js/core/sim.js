// DOM-free physics core. Units: AU, solar masses, years.
// Integrator: democratic-heliocentric Wisdom-Holman (symplectic without drag/mergers),
// with hybrid close-encounter integration for massive pairs (encounter.js).
// State: q = heliocentric position (x,y,z), v = barycentric velocity (vx,vy,vz).
import { EARTH, makeConfig } from './params.js';
import { TRACKED, diskTemperature, splitSolids } from './materials.js';
import { rng } from './rng.js';
import { hybridDrift, splitForces } from './encounter.js';
import { solvers } from './solvers.js';
import { PROCESSES } from './processes/index.js';
import { collide } from './processes/collisions.js';
import { recordBirth } from './processes/history.js';
import { VERSION, migrate } from './save.js';

export const G = 4 * Math.PI ** 2;
export const DENSITY = 3000 * 1.495978707e11 ** 3 / 1.98892e30; // 3000 kg/m^3 in Msun/AU^3
export { EARTH };
const FIELDS = ['x', 'y', 'z', 'vx', 'vy', 'vz', 'm', 'id', 'ice', 'gas', ...TRACKED];

export class Sim {
  constructor(cfg = {}, bodies) {
    this.cfg = makeConfig(cfg);
    this.G = G;
    this.M = this.cfg.starMass;
    this.t = 0; this.steps = 0;
    this.log = []; this.events = []; this.mergers = 0; this.accreted = 0;
    // [E,Lx,Ly,Lz] booked per process. The first four keys keep a fixed summation order.
    this.lost = Object.fromEntries(['drag', 'collisions', 'star', 'gas', ...PROCESSES.map(p => p.name)].map(k => [k, [0, 0, 0, 0]]));
    const list = bodies ?? this.makeDisk();
    this.alloc(list.length);
    list.forEach((b, i) => { for (const k of FIELDS) this[k][i] = b[k] ?? (k === 'id' ? i + 1 : 0); });
    this.m0 = this.cfg.diskMass / this.cfg.n;
    this.px.set(this.x); this.py.set(this.y); this.pz.set(this.z);
    this.state = Object.fromEntries(PROCESSES.map(p => [p.name, p.init?.(this) ?? {}]));
    this.forces();
    this.initial = this.totals();
  }
  get solver() { return solvers[this.cfg.solver]; }
  alloc(n) {
    this.n = n;
    for (const k of [...FIELDS, 'ax', 'ay', 'az', 'px', 'py', 'pz']) this[k] = new Float64Array(n);
  }
  // Planetesimal disk (NOT dust): surface density ~ r^-1, so radius is uniform in [rIn,rOut].
  makeDisk() {
    const c = this.cfg, R = rng(c.seed), out = [];
    for (let i = 0; i < c.n; i++) {
      // Equal-mass bodies; sampling density in r is iceBoost times higher beyond the ice line.
      const ice = Math.min(c.rOut, Math.max(c.rIn, c.iceLine)), inner = ice - c.rIn, outer = c.iceBoost * (c.rOut - ice);
      const u = R() * (inner + outer), r = u < inner ? c.rIn + u : ice + (u - inner) / c.iceBoost, th = 2 * Math.PI * R();
      const m = c.diskMass / c.n;
      const v = Math.sqrt(G * c.starMass / r);
      const jr = (R() - 0.5) * 0.02, jt = (R() - 0.5) * 0.02, inc = (R() - 0.5) * 0.01;
      const cs = Math.cos(th), sn = Math.sin(th);
      const mi = r >= c.iceLine ? m * c.iceFraction : 0;
      out.push({ ice: mi, ...splitSolids(m - mi, mi, diskTemperature(r, c.iceLine)), x: r * cs, y: r * sn, z: 0, m, id: i + 1,
        vx: v * (-sn * (1 + jt) + cs * jr), vy: v * (cs * (1 + jt) + sn * jr), vz: v * inc });
    }
    // Shift velocities to the barycentric frame.
    let px = 0, py = 0, pz = 0, M = c.starMass;
    for (const b of out) { px += b.m * b.vx; py += b.m * b.vy; pz += b.m * b.vz; M += b.m; }
    for (const b of out) { b.vx -= px / M; b.vy -= py / M; b.vz -= pz / M; }
    return out;
  }
  momentum() {
    let px = 0, py = 0, pz = 0;
    for (let i = 0; i < this.n; i++) { px += this.m[i] * this.vx[i]; py += this.m[i] * this.vy[i]; pz += this.m[i] * this.vz[i]; }
    return [px, py, pz];
  }
  // [E, Lx, Ly, Lz] of the barycentric system (star included).
  totals() {
    const { n, x, y, z, vx, vy, vz, m } = this, e2 = this.cfg.softening ** 2;
    const [px, py, pz] = this.momentum();
    let E = (px * px + py * py + pz * pz) / (2 * this.M), Lx = 0, Ly = 0, Lz = 0;
    for (let i = 0; i < n; i++) {
      E += 0.5 * m[i] * (vx[i] ** 2 + vy[i] ** 2 + vz[i] ** 2) - G * this.M * m[i] / Math.hypot(x[i], y[i], z[i]);
      Lx += m[i] * (y[i] * vz[i] - z[i] * vy[i]);
      Ly += m[i] * (z[i] * vx[i] - x[i] * vz[i]);
      Lz += m[i] * (x[i] * vy[i] - y[i] * vx[i]);
      for (let j = i + 1; j < n; j++)
        E -= G * m[i] * m[j] / Math.sqrt((x[i] - x[j]) ** 2 + (y[i] - y[j]) ** 2 + (z[i] - z[j]) ** 2 + e2);
    }
    return [E, Lx, Ly, Lz];
  }
  // Relative drift after removing the changes booked by each process.
  diagnostics() {
    const now = this.totals(), i0 = this.initial, booked = Object.values(this.lost);
    const res = now.map((v, k) => booked.reduce((r, l) => r - l[k], v - i0[k]));
    let mass = 0, ice = 0, largest = 0;
    for (let i = 0; i < this.n; i++) { mass += this.m[i]; ice += this.ice[i]; largest = Math.max(largest, this.m[i]); }
    const extra = Object.assign({}, ...PROCESSES.map(p => p.diagnostics?.(this) ?? {}));
    return { t: this.t, n: this.n, mergers: this.mergers, accreted: this.accreted, starMass: this.M, diskMass: mass, iceMass: ice,
      ...extra, largestEarth: largest / EARTH,
      dE: res[0] / Math.abs(i0[0]), dL: Math.hypot(res[1], res[2], res[3]) / Math.hypot(i0[1], i0[2], i0[3]) };
  }
  book(name, delta) { const l = this.lost[name] ??= [0, 0, 0, 0]; delta.forEach((v, k) => { l[k] += v; }); }
  account(name, fn) {
    const before = this.totals();
    fn();
    this.book(name, this.totals().map((v, k) => v - before[k]));
  }
  kick(h) {
    for (let i = 0; i < this.n; i++) { this.vx[i] += h * this.ax[i]; this.vy[i] += h * this.ay[i]; this.vz[i] += h * this.az[i]; }
  }
  jump(h) {
    const [px, py, pz] = this.momentum(), k = h / this.M;
    for (let i = 0; i < this.n; i++) { this.x[i] += k * px; this.y[i] += k * py; this.z[i] += k * pz; }
  }
  drift(h) { hybridDrift(this, h, G * this.M); }
  forces() { this.solver.accelerations(this); splitForces(this); }
  step() {
    const h = this.cfg.dt;
    this.px.set(this.x); this.py.set(this.y); this.pz.set(this.z);
    this.kick(h / 2); this.jump(h / 2); this.drift(h); this.jump(h / 2);
    this.t += h; this.steps++;
    this.run('drift', h);
    this.forces();
    this.kick(h / 2);
    this.run('post', h);
  }
  run(phase, h) { for (const p of PROCESSES) if (p.phase === phase) p.step(this, h); }
  radius(m) { return this.cfg.radiusInflation * Math.cbrt(3 * m / (4 * Math.PI * DENSITY)); }
  isBig(a, b) { return Math.min(this.m[a], this.m[b]) >= 5 * this.m0; }
  collide(hits) { collide(this, hits); }
  event(text) { this.events.push({ t: this.t, text }); if (this.events.length > 40) this.events.shift(); }
  // For modules that create bodies (fragmentation). Appends, so existing indices stay valid.
  addBodies(list) {
    const keys = [...FIELDS, 'px', 'py', 'pz'], old = Object.fromEntries(keys.map(k => [k, this[k]])), n0 = this.n;
    this.alloc(n0 + list.length);
    for (const k of keys) this[k].set(old[k]);
    let id = Math.max(0, ...old.id);
    list.forEach((b, j) => {
      for (const k of FIELDS) this[k][n0 + j] = b[k] ?? (k === 'id' ? ++id : 0);
      this.px[n0 + j] = this.x[n0 + j]; this.py[n0 + j] = this.y[n0 + j]; this.pz[n0 + j] = this.z[n0 + j];
      recordBirth(this, n0 + j);
    });
  }
  record(e) { this.log.push(e); if (this.log.length > 500) this.log.shift(); }
  compact(dead) {
    if (!dead.size) return;
    let w = 0;
    for (let i = 0; i < this.n; i++) {
      if (dead.has(i)) continue;
      for (const k of [...FIELDS, 'px', 'py', 'pz']) this[k][w] = this[k][i];
      w++;
    }
    this.n = w;
    for (const k of [...FIELDS, 'ax', 'ay', 'az', 'px', 'py', 'pz']) this[k] = this[k].subarray(0, w);
  }
  // Osculating heliocentric a, e and inclination (radians).
  elements(i) {
    const [px, py, pz] = this.momentum();
    const r = [this.x[i], this.y[i], this.z[i]];
    const v = [this.vx[i] + px / this.M, this.vy[i] + py / this.M, this.vz[i] + pz / this.M];
    const mu = G * (this.M + this.m[i]), d = Math.hypot(...r), v2 = v[0] ** 2 + v[1] ** 2 + v[2] ** 2;
    const rv = r[0] * v[0] + r[1] * v[1] + r[2] * v[2];
    return { a: 1 / (2 / d - v2 / mu), e: Math.hypot(...r.map((q, k) => ((v2 - mu / d) * q - rv * v[k]) / mu)),
      inc: Math.atan2(Math.hypot(r[1] * v[2] - r[2] * v[1], r[2] * v[0] - r[0] * v[2]), r[0] * v[1] - r[1] * v[0]) };
  }
  serialize() {
    const o = { version: VERSION, cfg: this.cfg, t: this.t, steps: this.steps, M: this.M, m0: this.m0, mergers: this.mergers,
      accreted: this.accreted, lost: this.lost, initial: this.initial, log: this.log, events: this.events, state: this.state };
    for (const k of FIELDS) o[k] = Array.from(this[k]);
    return structuredClone(o);
  }
  static deserialize(save) {
    const o = migrate(save), n = o.m.length;
    if (!FIELDS.every(k => Array.isArray(o[k]) && o[k].length === n && o[k].every(Number.isFinite))) throw new Error('Corrupt snapshot');
    const s = new Sim(o.cfg, []);
    s.alloc(n);
    for (const k of FIELDS) s[k].set(o[k]);
    for (const k of ['t', 'steps', 'M', 'm0', 'mergers', 'accreted', 'initial', 'log', 'events']) s[k] = structuredClone(o[k]);
    Object.assign(s.lost, structuredClone(o.lost));
    for (const k in o.state) s.state[k] = { ...s.state[k], ...o.state[k] };
    s.px.set(s.x); s.py.set(s.y); s.pz.set(s.z);
    s.forces();
    return s;
  }
}
