// DOM-free physics core. Units: AU, solar masses, years.
// Integrator: democratic-heliocentric Wisdom-Holman (symplectic without drag/mergers).
// State: q = heliocentric position (x,y,z), v = barycentric velocity (vx,vy,vz).
import { rng } from './rng.js';
import { keplerDrift } from './kepler.js';
import { solvers } from './solvers.js';
import { collisionModels } from './collisions.js';

export const G = 4 * Math.PI ** 2;
export const DENSITY = 3000 * 1.495978707e11 ** 3 / 1.98892e30; // 3000 kg/m^3 in Msun/AU^3
export const EARTH = 1 / 332946; // solar masses
export const DEFAULTS = {
  seed: 1, n: 500, starMass: 1, diskMass: 1.5e-5, rIn: 0.5, rOut: 4.5, dt: 0.01,
  radiusInflation: 50, softening: 1e-4, accreteRadius: 0.1,
  drag: true, eta: 0.002, stopTime0: 2000, gasPower: 1.5, gasTau: 1000,
  solver: 'direct', collisionModel: 'outcomes',
  // ASSUMPTIONS (not derived or fitted):
  iceLine: 2.7, iceBoost: 3, iceFraction: 0.5, // AU; solid density jump; ice mass fraction beyond the line
  gasAccretion: true, critCore: 10 * EARTH, gasDiskMass: 0.01, // H/He reservoir, Msun; also decays with gasTau
  gasKH: 500, maxPlanet: 318 * EARTH, // envelope e-folding time at critCore (compressed), yr; crude gap limit
  hitRunSpeed: 1.2, restitution: 0.5,
};
const FIELDS = ['x', 'y', 'z', 'vx', 'vy', 'vz', 'm', 'id', 'ice', 'gas'];

export class Sim {
  constructor(cfg = {}, bodies) {
    this.cfg = { ...DEFAULTS, ...cfg };
    this.G = G;
    this.M = this.cfg.starMass;
    this.t = 0; this.steps = 0;
    this.log = []; this.events = []; this.mergers = 0; this.accreted = 0; this.hitRuns = 0;
    this.gasLeft = this.cfg.gasDiskMass; this.gasTaken = 0; this.flags = {};
    this.lost = { drag: [0, 0, 0, 0], merge: [0, 0, 0, 0], star: [0, 0, 0, 0], gas: [0, 0, 0, 0] }; // [E,Lx,Ly,Lz]
    const list = bodies ?? this.makeDisk();
    this.alloc(list.length);
    list.forEach((b, i) => { for (const k of FIELDS) this[k][i] = b[k] ?? (k === 'id' ? i + 1 : 0); });
    this.m0 = this.cfg.diskMass / this.cfg.n;
    this.px.set(this.x); this.py.set(this.y); this.pz.set(this.z);
    this.solver.accelerations(this);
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
      out.push({ ice: r >= c.iceLine ? m * c.iceFraction : 0, x: r * cs, y: r * sn, z: 0, m, id: i + 1,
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
  // Relative drift after removing the bookkept drag / merger / star-accretion changes.
  diagnostics() {
    const now = this.totals(), i0 = this.initial, { drag, merge, star, gas } = this.lost;
    const res = now.map((v, k) => v - i0[k] - drag[k] - merge[k] - star[k] - gas[k]);
    let mass = 0, ice = 0, gasM = 0, giants = 0, largest = 0;
    for (let i = 0; i < this.n; i++) {
      mass += this.m[i]; ice += this.ice[i]; gasM += this.gas[i]; largest = Math.max(largest, this.m[i]);
      if (this.gas[i] >= 0.5 * this.m[i]) giants++;
    }
    return { t: this.t, n: this.n, mergers: this.mergers, accreted: this.accreted, starMass: this.M, diskMass: mass, iceMass: ice, gasMass: gasM, gasTaken: this.gasTaken, gasLeft: this.gasLeft, giants, hitRuns: this.hitRuns,
      largestEarth: largest / EARTH,
      dE: res[0] / Math.abs(i0[0]), dL: Math.hypot(res[1], res[2], res[3]) / Math.hypot(i0[1], i0[2], i0[3]) };
  }
  kick(h) {
    for (let i = 0; i < this.n; i++) { this.vx[i] += h * this.ax[i]; this.vy[i] += h * this.ay[i]; this.vz[i] += h * this.az[i]; }
  }
  jump(h) {
    const [px, py, pz] = this.momentum(), k = h / this.M;
    for (let i = 0; i < this.n; i++) { this.x[i] += k * px; this.y[i] += k * py; this.z[i] += k * pz; }
  }
  drift(h) {
    const s = [0, 0, 0, 0, 0, 0], mu = G * this.M;
    for (let i = 0; i < this.n; i++) {
      s[0] = this.x[i]; s[1] = this.y[i]; s[2] = this.z[i]; s[3] = this.vx[i]; s[4] = this.vy[i]; s[5] = this.vz[i];
      keplerDrift(s, mu, h);
      this.x[i] = s[0]; this.y[i] = s[1]; this.z[i] = s[2]; this.vx[i] = s[3]; this.vy[i] = s[4]; this.vz[i] = s[5];
    }
  }
  step() {
    const h = this.cfg.dt;
    this.px.set(this.x); this.py.set(this.y); this.pz.set(this.z);
    this.kick(h / 2); this.jump(h / 2); this.drift(h); this.jump(h / 2);
    this.t += h; this.steps++;
    const hits = this.detect();
    if (hits.length) this.collide(hits);
    this.accreteStar();
    this.solver.accelerations(this);
    this.kick(h / 2);
    if (this.cfg.drag) this.applyDrag(h);
    this.gasLeft *= Math.exp(-h / this.cfg.gasTau);
    if (this.cfg.gasAccretion && this.steps % Math.max(1, Math.round(1 / h)) === 0) this.accreteGas(Math.max(1, Math.round(1 / h)) * h);
  }
  // Swept test: closest approach along the straight chord of this step (prevents tunnelling).
  detect() {
    const { n, x, y, z, px, py, pz, m } = this, hits = [];
    const rad = new Float64Array(n);
    let rmax = 0;
    for (let i = 0; i < n; i++) { rad[i] = this.radius(m[i]); rmax = Math.max(rmax, rad[i]); }
    // Broad phase: sort by x, with each body's swept x-interval.
    const lo = new Float64Array(n), hi = new Float64Array(n);
    for (let i = 0; i < n; i++) { lo[i] = Math.min(x[i], px[i]) - rad[i]; hi[i] = Math.max(x[i], px[i]) + rad[i]; }
    const order = Array.from({ length: n }, (_, i) => i).sort((a, b) => lo[a] - lo[b] || a - b);
    for (let a = 0; a < n; a++) {
      const i = order[a];
      for (let b = a + 1; b < n && lo[order[b]] <= hi[i]; b++) {
        const j = order[b];
        const ax = px[j] - px[i], ay = py[j] - py[i], az = pz[j] - pz[i];
        const bx = x[j] - x[i] - ax, by = y[j] - y[i] - ay, bz = z[j] - z[i] - az;
        const bb = bx * bx + by * by + bz * bz;
        const s = bb > 0 ? Math.min(1, Math.max(0, -(ax * bx + ay * by + az * bz) / bb)) : 0;
        const d2 = (ax + s * bx) ** 2 + (ay + s * by) ** 2 + (az + s * bz) ** 2;
        if (d2 < (rad[i] + rad[j]) ** 2) hits.push([Math.min(i, j), Math.max(i, j)]);
      }
    }
    return hits.sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  }
  radius(m) { return this.cfg.radiusInflation * Math.cbrt(3 * m / (4 * Math.PI * DENSITY)); }
  collide(hits) {
    const before = this.totals(), dead = new Set(), model = collisionModels[this.cfg.collisionModel];
    for (const [a, b] of hits) {
      if (dead.has(a) || dead.has(b)) continue;
      const o = model.resolve(this, a, b);
      if (o.type === 'merge') this.merge(a, b, dead);
      else if (o.type === 'hit-and-run') this.hitAndRun(a, b, o);
    }
    this.compact(dead);
    this.totals().forEach((v, k) => { this.lost.merge[k] += v - before[k]; });
  }
  isBig(a, b) { return Math.min(this.m[a], this.m[b]) >= 5 * this.m0; }
  merge(a, b, dead) {
    const [i, j] = this.m[a] >= this.m[b] ? [a, b] : [b, a];
    const M = this.m[i] + this.m[j], wi = this.m[i] / M, wj = this.m[j] / M;
    if (this.isBig(i, j)) this.event(`Big impact: #${this.id[j]} merged into #${this.id[i]}, now ${(M / EARTH).toPrecision(2)} Earth masses`);
    for (const k of ['x', 'y', 'z', 'vx', 'vy', 'vz']) this[k][i] = wi * this[k][i] + wj * this[k][j];
    this.record({ t: this.t, kind: 'merge', into: this.id[i], from: this.id[j], mass: M });
    this.m[i] = M; this.ice[i] += this.ice[j]; this.gas[i] += this.gas[j]; dead.add(j); this.mergers++;
  }
  // Momentum-conserving bounce: the normal relative velocity is reversed and damped.
  hitAndRun(i, j, o) {
    this.hitRuns++;
    this.record({ t: this.t, kind: 'hitrun', into: this.id[i], from: this.id[j] });
    if (this.isBig(i, j)) this.event(`Big impact: #${this.id[i]} and #${this.id[j]} grazed and flew apart`);
    if (!o.normal) return; // already passed each other within this step
    const M = this.m[i] + this.m[j], J = (1 + this.cfg.restitution) * o.vn;
    ['vx', 'vy', 'vz'].forEach((k, d) => {
      this[k][i] += this.m[j] / M * J * o.normal[d];
      this[k][j] -= this.m[i] / M * J * o.normal[d];
    });
  }
  // Cores above critCore take gas from the reservoir. Gas arrives with the local sub-Keplerian velocity.
  accreteGas(h) {
    const c = this.cfg, grow = [];
    for (let i = 0; i < this.n; i++) if (this.m[i] - this.gas[i] >= c.critCore && this.m[i] < c.maxPlanet) grow.push(i);
    if (!grow.length || this.gasLeft <= 1e-9) return;
    if (!this.flags.core) { this.flags.core = true; this.event(`First core heavy enough to pull in gas: #${this.id[grow[0]]}`); }
    const before = this.totals(), [px, py, pz] = this.momentum(), sx = -px / this.M, sy = -py / this.M, sz = -pz / this.M;
    let dpx = 0, dpy = 0, dpz = 0, Mt = this.M;
    for (const i of grow) {
      const tau = c.gasKH * (this.m[i] / c.critCore) ** -3;
      const dm = Math.min(this.gasLeft, c.maxPlanet - this.m[i], this.m[i] * -Math.expm1(-h / tau));
      const x = this.x[i], y = this.y[i], R = Math.hypot(x, y) || 1e-9, vg = (1 - c.eta) * Math.sqrt(G * this.M / R);
      const g = [sx - vg * y / R, sy + vg * x / R, sz], f = dm / (this.m[i] + dm);
      const dvx = f * (g[0] - this.vx[i]), dvy = f * (g[1] - this.vy[i]), dvz = f * (g[2] - this.vz[i]);
      const m1 = this.m[i] + dm;
      dpx += m1 * (this.vx[i] + dvx) - this.m[i] * this.vx[i];
      dpy += m1 * (this.vy[i] + dvy) - this.m[i] * this.vy[i];
      dpz += m1 * (this.vz[i] + dvz) - this.m[i] * this.vz[i];
      this.vx[i] += dvx; this.vy[i] += dvy; this.vz[i] += dvz;
      this.m[i] = m1; this.gas[i] += dm; this.gasLeft -= dm; this.gasTaken += dm;
      if (!this.flags.giant && this.gas[i] >= 0.5 * m1) { this.flags.giant = true; this.event(`First gas giant: #${this.id[i]} is now mostly gas`); }
    }
    for (let i = 0; i < this.n; i++) Mt += this.m[i];
    for (let i = 0; i < this.n; i++) { this.vx[i] -= dpx / Mt; this.vy[i] -= dpy / Mt; this.vz[i] -= dpz / Mt; }
    this.totals().forEach((v, k) => { this.lost.gas[k] += v - before[k]; });
    this.solver.accelerations(this);
  }
  event(text) { this.events.push({ t: this.t, text }); if (this.events.length > 40) this.events.shift(); }
  accreteStar() {
    let before = null;
    for (let i = this.n - 1; i >= 0; i--) {
      if (Math.hypot(this.x[i], this.y[i], this.z[i]) >= this.cfg.accreteRadius) continue;
      before = this.totals();
      const f = this.m[i] / (this.M + this.m[i]), qx = f * this.x[i], qy = f * this.y[i], qz = f * this.z[i];
      this.record({ t: this.t, kind: 'star', into: 0, from: this.id[i], mass: this.m[i] });
      if (this.isBig(i, i)) this.event(`#${this.id[i]} fell into the star`);
      this.M += this.m[i]; this.accreted++;
      this.compact(new Set([i]));
      for (let k = 0; k < this.n; k++) { this.x[k] -= qx; this.y[k] -= qy; this.z[k] -= qz; }
      this.totals().forEach((v, k) => { this.lost.star[k] += v - before[k]; });
    }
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
  // Gas drag (approximation): dv/dt = -(v - v_gas)/t_s, gas azimuthal at (1-eta) v_K,
  // t_s = stopTime0 (m/m0)^(1/3) r^gasPower exp(t/gasTau). Exact exponential update.
  applyDrag(h) {
    const c = this.cfg, [px, py, pz] = this.momentum(), sx = -px / this.M, sy = -py / this.M, sz = -pz / this.M;
    const diss = Math.exp(-this.t / c.gasTau);
    if (diss < 1e-8) return;
    let dpx = 0, dpy = 0, dpz = 0, dE = 0, dLx = 0, dLy = 0, dLz = 0, Mt = this.M;
    const oldV = [this.vx.slice(), this.vy.slice(), this.vz.slice()];
    for (let i = 0; i < this.n; i++) {
      const x = this.x[i], y = this.y[i], R = Math.hypot(x, y) || 1e-9, r = Math.hypot(x, y, this.z[i]);
      const vg = (1 - c.eta) * Math.sqrt(G * this.M / R);
      const ts = c.stopTime0 * Math.cbrt(this.m[i] / this.m0) * r ** c.gasPower / diss;
      const f = -Math.expm1(-h / ts);
      const dx = f * (-vg * y / R - (this.vx[i] - sx)), dy = f * (vg * x / R - (this.vy[i] - sy)), dz = f * -(this.vz[i] - sz);
      this.vx[i] += dx; this.vy[i] += dy; this.vz[i] += dz;
      dpx += this.m[i] * dx; dpy += this.m[i] * dy; dpz += this.m[i] * dz; Mt += this.m[i];
    }
    // The gas takes momentum away; re-centre on the new barycentre, then book the E and L change.
    for (let i = 0; i < this.n; i++) { this.vx[i] -= dpx / Mt; this.vy[i] -= dpy / Mt; this.vz[i] -= dpz / Mt; }
    const [qx, qy, qz] = this.momentum();
    dE = (qx * qx + qy * qy + qz * qz - px * px - py * py - pz * pz) / (2 * this.M);
    for (let i = 0; i < this.n; i++) {
      const m = this.m[i], x = this.x[i], y = this.y[i], z = this.z[i];
      const ux = this.vx[i] - oldV[0][i], uy = this.vy[i] - oldV[1][i], uz = this.vz[i] - oldV[2][i];
      dE += 0.5 * m * (ux * (this.vx[i] + oldV[0][i]) + uy * (this.vy[i] + oldV[1][i]) + uz * (this.vz[i] + oldV[2][i]));
      dLx += m * (y * uz - z * uy); dLy += m * (z * ux - x * uz); dLz += m * (x * uy - y * ux);
    }
    [dE, dLx, dLy, dLz].forEach((v, k) => { this.lost.drag[k] += v; });
  }
  // Osculating heliocentric a and e.
  elements(i) {
    const [px, py, pz] = this.momentum();
    const r = [this.x[i], this.y[i], this.z[i]];
    const v = [this.vx[i] + px / this.M, this.vy[i] + py / this.M, this.vz[i] + pz / this.M];
    const mu = G * (this.M + this.m[i]), d = Math.hypot(...r), v2 = v[0] ** 2 + v[1] ** 2 + v[2] ** 2;
    const rv = r[0] * v[0] + r[1] * v[1] + r[2] * v[2];
    return { a: 1 / (2 / d - v2 / mu), e: Math.hypot(...r.map((q, k) => ((v2 - mu / d) * q - rv * v[k]) / mu)) };
  }
  serialize() {
    const o = { version: 2, events: this.events, hitRuns: this.hitRuns, gasLeft: this.gasLeft, gasTaken: this.gasTaken, flags: this.flags, cfg: this.cfg, t: this.t, steps: this.steps, M: this.M, m0: this.m0, mergers: this.mergers,
      accreted: this.accreted, lost: this.lost, initial: this.initial, log: this.log };
    for (const k of FIELDS) o[k] = Array.from(this[k]);
    return structuredClone(o);
  }
  static deserialize(o) {
    if (o?.version !== 1 && o?.version !== 2) throw new Error('Unsupported snapshot');
    // Version 1 had no composition or gas: its bodies were plain solids, and it keeps perfect merging.
    if (o.version === 1 && Array.isArray(o.m)) o = { ...o, ice: o.m.map(() => 0), gas: o.m.map(() => 0),
      cfg: { collisionModel: 'merge', rOut: 2.5, ...o.cfg }, lost: { gas: [0, 0, 0, 0], ...o.lost },
      events: [], hitRuns: 0, gasTaken: 0, flags: {},
      gasLeft: (o.cfg?.gasDiskMass ?? DEFAULTS.gasDiskMass) * Math.exp(-o.t / (o.cfg?.gasTau ?? DEFAULTS.gasTau)) };
    const n = o.m?.length;
    if (!FIELDS.every(k => Array.isArray(o[k]) && o[k].length === n && o[k].every(Number.isFinite))) throw new Error('Corrupt snapshot');
    const s = new Sim(o.cfg, []);
    s.alloc(n);
    for (const k of FIELDS) s[k].set(o[k]);
    Object.assign(s, structuredClone({ t: o.t, steps: o.steps, M: o.M, m0: o.m0, mergers: o.mergers,
      accreted: o.accreted, lost: o.lost, initial: o.initial, log: o.log,
      events: o.events, hitRuns: o.hitRuns, gasLeft: o.gasLeft, gasTaken: o.gasTaken, flags: o.flags }));
    s.px.set(s.x); s.py.set(s.y); s.pz.set(s.z);
    s.solver.accelerations(s);
    return s;
  }
}
