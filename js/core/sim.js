// DOM-free physics core. Units: AU, solar masses, years.
// Integrator: democratic-heliocentric Wisdom-Holman (symplectic without drag/mergers),
// with hybrid close-encounter integration for massive pairs (encounter.js).
// State: q = heliocentric position (x,y,z), v = barycentric velocity (vx,vy,vz).
import { EARTH, G, defaults, grownMass, makeConfig, startMass } from './params.js';
import { TRACKED } from './materials.js';
import { makeDisk } from './disk.js';
import { hybridDrift, splitForces } from './encounter.js';
import { Particles, makeParticles } from './particles.js';
import { solvers } from './solvers.js';
import { PROCESSES } from './processes/index.js';
import { collide } from './processes/collisions.js';
import { collisionModels } from './collisions.js';
import { recordBirth } from './processes/history.js';
import { VERSION, migrate } from './save.js';

export const DENSITY = 3000 * 1.495978707e11 ** 3 / 1.98892e30; // 3000 kg/m^3 in Msun/AU^3
export { EARTH, G };
const FIELDS = ['x', 'y', 'z', 'vx', 'vy', 'vz', 'm', 'id', 'ice', 'gas', ...TRACKED];

export class Sim {
  // options: threads - gravity threads to use (default 1; results do not depend on it, call close() when done);
  //          particles - light particles { x, y, z, vx, vy, vz } to use instead of the ring set by cfg.particles;
  //          processes, collisionModels - extra modules for this simulation only (see ARCHITECTURE.md).
  constructor(cfg = {}, bodies, options = {}) {
    this.threads = options.threads ?? 1;
    this.processes = options.processes ?? PROCESSES;
    for (const p of this.processes) if (!p.name || !['drift', 'post'].includes(p.phase) || typeof p.step !== 'function') throw new Error('Invalid process module');
    this.collisionModels = { ...collisionModels, ...options.collisionModels };
    this.cfg = makeConfig(cfg, this.processes.flatMap(p => p.params ?? []));
    this.G = G;
    this.M = this.cfg.starMass;
    this.t = 0; this.steps = 0;
    this.events = []; this.mergers = 0; this.accreted = 0;
    this.scratch = {}; // working memory of the step, never saved
    // [E,Lx,Ly,Lz] booked per process. The first four keys keep a fixed summation order.
    this.lost = Object.fromEntries(['drag', 'collisions', 'star', 'gas', ...this.processes.map(p => p.name)].map(k => [k, [0, 0, 0, 0]]));
    const list = bodies ?? makeDisk(this.cfg);
    this.alloc(list.length);
    list.forEach((b, i) => { for (const k of FIELDS) this[k][i] = b[k] ?? (k === 'id' ? i + 1 : 0); });
    this.m0 = startMass(this.cfg); this.grown = grownMass(this.cfg);
    this.px.set(this.x); this.py.set(this.y); this.pz.set(this.z);
    this.particles = new Particles(options.particles ?? makeParticles(this), this.cfg);
    this.state = Object.fromEntries(this.processes.map(p => [p.name, p.init?.(this) ?? {}]));
    this.forces();
    this.initial = this.totals();
  }
  get solver() { return solvers[this.cfg.solver]; }
  close() { this.pool?.close(); this.pool = null; }
  alloc(n) {
    this.n = n;
    for (const k of [...FIELDS, 'ax', 'ay', 'az', 'px', 'py', 'pz']) this[k] = new Float64Array(n);
  }
  momentum() {
    let px = 0, py = 0, pz = 0;
    for (let i = 0; i < this.n; i++) { px += this.m[i] * this.vx[i]; py += this.m[i] * this.vy[i]; pz += this.m[i] * this.vz[i]; }
    return [px, py, pz];
  }
  // [E, Lx, Ly, Lz] of the barycentric system (star included). With `only`, a list of indices, the pull between two
  // bodies counts only if one of them is on it: enough to see what a change to those bodies does, in much less time.
  totals(only) {
    const { n, x, y, z, vx, vy, vz, m } = this, e2 = this.cfg.softening ** 2;
    const [px, py, pz] = this.momentum();
    let E = (px * px + py * py + pz * pz) / (2 * this.M), Lx = 0, Ly = 0, Lz = 0;
    for (let i = 0; i < n; i++) {
      E += 0.5 * m[i] * (vx[i] ** 2 + vy[i] ** 2 + vz[i] ** 2) - G * this.M * m[i] / Math.hypot(x[i], y[i], z[i]);
      Lx += m[i] * (y[i] * vz[i] - z[i] * vy[i]);
      Ly += m[i] * (z[i] * vx[i] - x[i] * vz[i]);
      Lz += m[i] * (x[i] * vy[i] - y[i] * vx[i]);
      for (let j = only ? n : i + 1; j < n; j++)
        E -= G * m[i] * m[j] / Math.sqrt((x[i] - x[j]) ** 2 + (y[i] - y[j]) ** 2 + (z[i] - z[j]) ** 2 + e2);
    }
    if (only) {
      const listed = new Uint8Array(n);
      for (const i of only) {
        listed[i] = 1;
        for (let j = 0; j < n; j++)
          if (!listed[j]) E -= G * m[i] * m[j] / Math.sqrt((x[i] - x[j]) ** 2 + (y[i] - y[j]) ** 2 + (z[i] - z[j]) ** 2 + e2);
      }
    }
    return [E, Lx, Ly, Lz];
  }
  // Relative drift after removing the changes booked by each process.
  diagnostics() {
    const now = this.totals(), i0 = this.initial, booked = Object.values(this.lost);
    const res = now.map((v, k) => booked.reduce((r, l) => r - l[k], v - i0[k]));
    let mass = 0, ice = 0, largest = 0;
    for (let i = 0; i < this.n; i++) { mass += this.m[i]; ice += this.ice[i]; largest = Math.max(largest, this.m[i]); }
    const extra = Object.assign({}, ...this.processes.map(p => p.diagnostics?.(this) ?? {}));
    return { t: this.t, n: this.n, particles: this.particles.n, particlesHitBody: this.particles.hitBody, particlesHitStar: this.particles.hitStar, particleMass: this.particles.mass, newBodies: this.particles.bodies, mergers: this.mergers, accreted: this.accreted, starMass: this.M, diskMass: mass, iceMass: ice,
      ...extra, largestEarth: largest / EARTH,
      dE: res[0] / Math.abs(i0[0]), dL: Math.hypot(res[1], res[2], res[3]) / Math.hypot(i0[1], i0[2], i0[3]) };
  }
  book(name, delta) { const l = this.lost[name] ??= [0, 0, 0, 0]; delta.forEach((v, k) => { l[k] += v; }); }
  // Books what fn changes. `touched` lists the bodies it may change, remove or split, if that is known: then the cost grows with
  // the number of bodies and not with its square. Bodies that fn adds are found by their new numbers.
  account(name, fn, touched) {
    const ids = touched && new Set(touched.map(i => this.id[i])), all = touched && new Set(this.id);
    const before = this.totals(touched);
    fn();
    const now = touched && Array.from(this.id.keys()).filter(i => ids.has(this.id[i]) || !all.has(this.id[i]));
    this.book(name, this.totals(now).map((v, k) => v - before[k]));
  }
  kick(h) {
    for (let i = 0; i < this.n; i++) { this.vx[i] += h * this.ax[i]; this.vy[i] += h * this.ay[i]; this.vz[i] += h * this.az[i]; }
    this.particles.kick(h);
  }
  jump(h) {
    const [px, py, pz] = this.momentum(), k = h / this.M;
    for (let i = 0; i < this.n; i++) { this.x[i] += k * px; this.y[i] += k * py; this.z[i] += k * pz; }
    this.particles.shift(k * px, k * py, k * pz);
  }
  drift(h) {
    const mu = G * this.M, p = this.particles;
    if (p.n) p.beforeDrift(this);
    hybridDrift(this, h, mu);
    if (p.n) p.drift(this, h, mu);
  }
  forces() { this.solver.accelerations(this); splitForces(this); this.particles.forces(this); }
  step() { this.advance(); this.forces(); this.settle(); }
  // The same step with gravity from the graphics card (gravity-gpu.js), which answers later. Leave the simulation alone until
  // then. If the card fails, the processor finishes the step and gpu.failed says why.
  async stepOn(gpu) {
    this.advance();
    try { await gpu.accelerations(this); this.particles.forces(this); } catch (e) { gpu.failed = e.message; this.forces(); }
    this.settle();
  }
  advance() { // up to the point where the pulls at the new positions are needed
    const h = this.cfg.dt;
    this.px.set(this.x); this.py.set(this.y); this.pz.set(this.z); this.particles.begin();
    this.kick(h / 2); this.jump(h / 2); this.drift(h); this.jump(h / 2);
    this.t += h; this.steps++;
    if (this.particles.n) this.particles.contacts(this);
    this.run('drift', h);
  }
  settle() {
    const h = this.cfg.dt;
    this.kick(h / 2);
    this.run('post', h);
  }
  run(phase, h) { for (const p of this.processes) if (p.phase === phase) p.step(this, h); }
  radius(m) { return this.cfg.radiusInflation * Math.cbrt(3 * m / (4 * Math.PI * DENSITY)); }
  isBig(a, b) { return Math.min(this.m[a], this.m[b]) >= this.grown; }
  collide(hits) { collide(this, hits); }
  event(text) { this.events.push({ t: this.t, text }); if (this.events.length > 40) this.events.shift(); }
  // For modules that create bodies (fragmentation, clumps of light particles). Appends, so existing indices stay valid.
  addBodies(list) {
    const keys = [...FIELDS, 'px', 'py', 'pz'], old = Object.fromEntries(keys.map(k => [k, this[k]])), n0 = this.n;
    this.alloc(n0 + list.length);
    for (const k of keys) this[k].set(old[k]);
    // Never the number of a body that is gone: its history is kept.
    const h = this.state.history;
    let id = 0;
    for (const q of [old.id, Object.keys(h.born), ...h.merges.map(r => [r[1], r[2]]), h.star.map(r => r[1])]) for (const v of q) id = Math.max(id, +v);
    list.forEach((b, j) => {
      for (const k of FIELDS) this[k][n0 + j] = b[k] ?? (k === 'id' ? ++id : 0);
      this.px[n0 + j] = this.x[n0 + j]; this.py[n0 + j] = this.y[n0 + j]; this.pz[n0 + j] = this.z[n0 + j];
      recordBirth(this, n0 + j);
    });
  }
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
      accreted: this.accreted, lost: this.lost, initial: this.initial, events: this.events, state: this.state, particles: this.particles.serialize() };
    for (const k of FIELDS) o[k] = Array.from(this[k]);
    return structuredClone(o);
  }
  static deserialize(save, options) {
    const o = migrate(save), n = o.m.length;
    if (!FIELDS.every(k => Array.isArray(o[k]) && o[k].length === n && o[k].every(Number.isFinite))) throw new Error('Corrupt snapshot');
    const s = new Sim({ ...defaults(), ...o.cfg }, [], { ...options, particles: [] }); // a setting missing from a save gets the default, as it always has
    s.alloc(n);
    for (const k of FIELDS) s[k].set(o[k]);
    for (const k of ['t', 'steps', 'M', 'm0', 'mergers', 'accreted', 'initial', 'events']) s[k] = structuredClone(o[k]);
    s.grown = grownMass(s.cfg, s.m0);
    Object.assign(s.lost, structuredClone(o.lost));
    for (const k in o.state) s.state[k] = { ...s.state[k], ...o.state[k] };
    s.particles = Particles.deserialize(o.particles);
    s.px.set(s.x); s.py.set(s.y); s.pz.set(s.z);
    s.forces();
    return s;
  }
}
