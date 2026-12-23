// Universal-variable Kepler drift. s = [x,y,z,vx,vy,vz], updated in place.
function stumpff(z) {
  if (z > 1e-3) { const q = Math.sqrt(z); return [(1 - Math.cos(q)) / z, (q - Math.sin(q)) / (q * z)]; }
  if (z < -1e-3) { const q = Math.sqrt(-z); return [(1 - Math.cosh(q)) / z, (Math.sinh(q) - q) / (q * -z)]; }
  return [1 / 2 - z / 24 + z * z / 720, 1 / 6 - z / 120 + z * z / 5040];
}
export function keplerDrift(s, mu, dt) {
  const [x, y, z, vx, vy, vz] = s;
  const r0 = Math.hypot(x, y, z), sm = Math.sqrt(mu);
  const rv = (x * vx + y * vy + z * vz) / sm;
  const alpha = 2 / r0 - (vx * vx + vy * vy + vz * vz) / mu;
  let X = sm * dt / r0, C = 0, S = 0, ok = false;
  // Laguerre-Conway iteration: robust for eccentric and hyperbolic orbits.
  for (let it = 0; it < 60; it++) {
    const zz = alpha * X * X;
    [C, S] = stumpff(zz);
    const F = rv * X * X * C + (1 - alpha * r0) * X * X * X * S + r0 * X - sm * dt;
    const dF = rv * X * (1 - zz * S) + (1 - alpha * r0) * X * X * C + r0;
    const ddF = rv * (1 - zz * C) + (1 - alpha * r0) * X * (1 - zz * S);
    const root = Math.sqrt(Math.abs(16 * dF * dF - 20 * F * ddF));
    const d = 5 * F / (dF + (dF < 0 ? -root : root));
    X -= d;
    if (Math.abs(d) < 1e-13 * (1 + Math.abs(X))) { ok = true; break; }
  }
  if (!ok || !Number.isFinite(X)) throw new Error('Kepler solver did not converge');
  [C, S] = stumpff(alpha * X * X);
  const f = 1 - X * X * C / r0, g = dt - X * X * X * S / sm;
  const nx = f * x + g * vx, ny = f * y + g * vy, nz = f * z + g * vz;
  const r = Math.hypot(nx, ny, nz);
  const fd = sm / (r * r0) * X * (alpha * X * X * S - 1), gd = 1 - X * X * C / r;
  s[0] = nx; s[1] = ny; s[2] = nz;
  s[3] = fd * x + gd * vx; s[4] = fd * y + gd * vy; s[5] = fd * z + gd * vz;
}
