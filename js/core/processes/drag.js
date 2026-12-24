// Gas drag (approximation): dv/dt = -(v - v_gas)/t_s, gas azimuthal at (1-eta) v_K,
// t_s = stopTime0 (m/m0)^(1/3) r^gasPower exp(t/gasTau). Exact exponential update.
// Light particles with a mass feel the same drag.
export default {
  name: 'drag',
  phase: 'post',
  step(s, h) {
    const c = s.cfg;
    if (!c.drag) return;
    const [px, py, pz] = s.momentum(), sx = -px / s.M, sy = -py / s.M, sz = -pz / s.M;
    const diss = Math.exp(-s.t / c.gasTau);
    if (diss < 1e-8) return;
    let dpx = 0, dpy = 0, dpz = 0, dE = 0, dLx = 0, dLy = 0, dLz = 0, Mt = s.M;
    const oldV = [s.vx.slice(), s.vy.slice(), s.vz.slice()];
    for (let i = 0; i < s.n; i++) {
      const x = s.x[i], y = s.y[i], R = Math.hypot(x, y) || 1e-9, r = Math.hypot(x, y, s.z[i]);
      const vg = (1 - c.eta) * Math.sqrt(s.G * s.M / R);
      const ts = c.stopTime0 * Math.cbrt(s.m[i] / s.m0) * r ** c.gasPower / diss;
      const f = -Math.expm1(-h / ts);
      const dx = f * (-vg * y / R - (s.vx[i] - sx)), dy = f * (vg * x / R - (s.vy[i] - sy)), dz = f * -(s.vz[i] - sz);
      s.vx[i] += dx; s.vy[i] += dy; s.vz[i] += dz;
      dpx += s.m[i] * dx; dpy += s.m[i] * dy; dpz += s.m[i] * dz; Mt += s.m[i];
    }
    const p = s.particles;
    for (let i = 0; i < p.n; i++) {
      if (!p.m[i]) continue;
      const x = p.x[i], y = p.y[i], R = Math.sqrt(x * x + y * y) || 1e-9, vg = (1 - c.eta) * Math.sqrt(s.G * s.M / R);
      const f = -Math.expm1(-h / (c.stopTime0 * Math.cbrt(p.m[i] / s.m0) / diss * Math.sqrt(x * x + y * y + p.z[i] * p.z[i]) ** c.gasPower));
      p.vx[i] += f * (sx - vg * y / R - p.vx[i]); p.vy[i] += f * (sy + vg * x / R - p.vy[i]); p.vz[i] += f * (sz - p.vz[i]);
    }
    // The gas takes momentum away; re-centre on the new barycentre, then book the E and L change.
    for (let i = 0; i < s.n; i++) { s.vx[i] -= dpx / Mt; s.vy[i] -= dpy / Mt; s.vz[i] -= dpz / Mt; }
    s.particles.boost(-dpx / Mt, -dpy / Mt, -dpz / Mt);
    const [qx, qy, qz] = s.momentum();
    dE = (qx * qx + qy * qy + qz * qz - px * px - py * py - pz * pz) / (2 * s.M);
    for (let i = 0; i < s.n; i++) {
      const m = s.m[i], x = s.x[i], y = s.y[i], z = s.z[i];
      const ux = s.vx[i] - oldV[0][i], uy = s.vy[i] - oldV[1][i], uz = s.vz[i] - oldV[2][i];
      dE += 0.5 * m * (ux * (s.vx[i] + oldV[0][i]) + uy * (s.vy[i] + oldV[1][i]) + uz * (s.vz[i] + oldV[2][i]));
      dLx += m * (y * uz - z * uy); dLy += m * (z * ux - x * uz); dLz += m * (x * uy - y * ux);
    }
    s.book('drag', [dE, dLx, dLy, dLz]);
  },
};
