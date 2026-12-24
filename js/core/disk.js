// Starting conditions: the planetesimal disk (NOT dust). Surface density ~ r^-1, so radius is uniform in [rIn, rOut].
import { G } from './params.js';
import { diskTemperature, splitSolids } from './materials.js';
import { rng } from './rng.js';

// Returns a list of bodies { x, y, z, vx, vy, vz, m, id, ice, ...materials } for the config, in the barycentric frame.
export function makeDisk(c) {
  const R = rng(c.seed), out = [];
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
