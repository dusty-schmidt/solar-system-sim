// Cores above critCore take gas from a decaying reservoir. Gas arrives at the local sub-Keplerian velocity.

// Gas isolation mass: a planet can only empty the ring it can reach, 2 sqrt(3) Hill radii to each side. With the gas spread
// as 1/r out to gasExtent, a ring of width w holds left * w / gasExtent, so M = left / gasExtent * 4 sqrt(3) r (M / 3 Mstar)^(1/3).
// Solved for M. It grows as r^1.5, so giants need room far from the star. Gas flowing in from outside is ignored.
export function gasIsolationMass(r, left, starMass, gasExtent) {
  return gasExtent ? (left / gasExtent * 4 * Math.sqrt(3) * r) ** 1.5 / Math.sqrt(3 * starMass) : Infinity;
}
function accrete(s, h) {
  const c = s.cfg, st = s.state.gas, grow = [];
  for (let i = 0; i < s.n; i++) {
    if (s.m[i] - s.gas[i] < c.critCore) continue;
    const limit = Math.min(c.maxPlanet, gasIsolationMass(Math.hypot(s.x[i], s.y[i], s.z[i]), st.left, s.M, c.gasExtent));
    if (s.m[i] < limit) grow.push([i, limit]);
  }
  if (!grow.length || st.left <= 1e-9) return;
  if (!st.core) { st.core = true; s.event(`First core heavy enough to pull in gas: #${s.id[grow[0][0]]}`); }
  s.account('gas', () => {
    const [px, py, pz] = s.momentum(), sx = -px / s.M, sy = -py / s.M, sz = -pz / s.M;
    let dpx = 0, dpy = 0, dpz = 0, Mt = s.M;
    for (const [i, limit] of grow) {
      const tau = c.gasKH * (s.m[i] / c.critCore) ** -3;
      const dm = Math.min(st.left, limit - s.m[i], s.m[i] * -Math.expm1(-h / tau));
      const x = s.x[i], y = s.y[i], R = Math.hypot(x, y) || 1e-9, vg = (1 - c.eta) * Math.sqrt(s.G * s.M / R);
      const g = [sx - vg * y / R, sy + vg * x / R, sz], f = dm / (s.m[i] + dm);
      const dvx = f * (g[0] - s.vx[i]), dvy = f * (g[1] - s.vy[i]), dvz = f * (g[2] - s.vz[i]);
      const m1 = s.m[i] + dm;
      dpx += m1 * (s.vx[i] + dvx) - s.m[i] * s.vx[i];
      dpy += m1 * (s.vy[i] + dvy) - s.m[i] * s.vy[i];
      dpz += m1 * (s.vz[i] + dvz) - s.m[i] * s.vz[i];
      s.vx[i] += dvx; s.vy[i] += dvy; s.vz[i] += dvz;
      s.m[i] = m1; s.gas[i] += dm; st.left -= dm; st.taken += dm;
      if (!st.giant && s.gas[i] >= 0.5 * m1) { st.giant = true; s.event(`First gas giant: #${s.id[i]} is now mostly gas`); }
    }
    for (let i = 0; i < s.n; i++) Mt += s.m[i];
    for (let i = 0; i < s.n; i++) { s.vx[i] -= dpx / Mt; s.vy[i] -= dpy / Mt; s.vz[i] -= dpz / Mt; }
    s.particles.boost(-dpx / Mt, -dpy / Mt, -dpz / Mt);
  }, grow.map(g => g[0]));
  s.forces();
}

export default {
  name: 'gas',
  phase: 'post',
  init: s => ({ left: s.cfg.gasDiskMass, taken: 0, core: false, giant: false }),
  step(s, h) {
    s.state.gas.left *= Math.exp(-h / s.cfg.gasTau);
    const every = Math.max(1, Math.round(1 / h));
    if (s.cfg.gasAccretion && s.steps % every === 0) accrete(s, every * h);
  },
  diagnostics(s) {
    let gasMass = 0, giants = 0;
    for (let i = 0; i < s.n; i++) { gasMass += s.gas[i]; if (s.gas[i] >= 0.5 * s.m[i]) giants++; }
    return { gasMass, giants, gasTaken: s.state.gas.taken, gasLeft: s.state.gas.left };
  },
};
