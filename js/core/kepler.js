// Universal-variable Kepler drift. w = [x, y, z, vx, vy, vz], updated in place.
let C = 0, S = 0; // Stumpff functions of the last call to stumpff()
function stumpff(z) {
  if (z > 1e-3) { const q = Math.sqrt(z); C = (1 - Math.cos(q)) / z; S = (q - Math.sin(q)) / (q * z); }
  else if (z < -1e-3) { const q = Math.sqrt(-z); C = (1 - Math.cosh(q)) / z; S = (Math.sinh(q) - q) / (q * -z); }
  else { C = 1 / 2 - z / 24 + z * z / 720; S = 1 / 6 - z / 120 + z * z / 5040; }
}
export function keplerDrift(w, mu, dt) {
  const x = w[0], y = w[1], z = w[2], vx = w[3], vy = w[4], vz = w[5];
  const r0 = Math.hypot(x, y, z), sm = Math.sqrt(mu);
  const rv = (x * vx + y * vy + z * vz) / sm;
  const alpha = 2 / r0 - (vx * vx + vy * vy + vz * vz) / mu;
  let X = sm * dt / r0, ok = false;
  // Laguerre-Conway iteration: robust for eccentric and hyperbolic orbits.
  for (let it = 0; it < 60; it++) {
    const zz = alpha * X * X;
    stumpff(zz);
    const F = rv * X * X * C + (1 - alpha * r0) * X * X * X * S + r0 * X - sm * dt;
    const dF = rv * X * (1 - zz * S) + (1 - alpha * r0) * X * X * C + r0;
    const ddF = rv * (1 - zz * C) + (1 - alpha * r0) * X * (1 - zz * S);
    const root = Math.sqrt(Math.abs(16 * dF * dF - 20 * F * ddF));
    const d = 5 * F / (dF + (dF < 0 ? -root : root));
    X -= d;
    if (Math.abs(d) < 1e-13 * (1 + Math.abs(X))) { ok = true; break; }
  }
  if (!ok || !Number.isFinite(X)) throw new Error('Kepler solver did not converge');
  stumpff(alpha * X * X);
  const f = 1 - X * X * C / r0, g = dt - X * X * X * S / sm;
  const nx = f * x + g * vx, ny = f * y + g * vy, nz = f * z + g * vz;
  const r = Math.hypot(nx, ny, nz);
  const fd = sm / (r * r0) * X * (alpha * X * X * S - 1), gd = 1 - X * X * C / r;
  w[0] = nx; w[1] = ny; w[2] = nz;
  w[3] = fd * x + gd * vx; w[4] = fd * y + gd * vy; w[5] = fd * z + gd * vz;
}
