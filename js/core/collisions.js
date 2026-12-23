// Collision model interface: resolve(sim, i, j) -> {type: 'merge' | 'hit-and-run' | 'none', ...}.
// 'outcomes': an impact is grazing when b = sin(angle) > b_crit = R_big / (R_big + R_small).
// Definition: Asphaug 2010 (Chemie der Erde 70, 199), as restated by Leinhardt & Stewart 2012
// (ApJ 745, 79; https://iopscience.iop.org/article/10.1088/0004-637X/745/1/79). The formula was
// checked against a secondary quotation, not the Asphaug original.
// A grazing impact is hit-and-run if v_imp / v_esc > cfg.hitRunSpeed. The constant threshold is OUR
// ASSUMPTION: Genda, Kokubo & Ida 2012 (ApJ 744, 137) report critical speeds of about 1.09-1.57 v_esc
// in quoted cases, varying with impact angle and mass ratio. Their fitted formula is not implemented.
// v_esc uses PHYSICAL (un-inflated) radii; v_imp^2 = v_inf^2 + v_esc^2.
export const mergeModel = { name: 'merge', resolve: () => ({ type: 'merge' }) };

export function classify(vInfOverVesc, b, bCrit, threshold) {
  return b > bCrit && Math.hypot(1, vInfOverVesc) > threshold ? 'hit-and-run' : 'merge';
}

export const outcomeModel = {
  name: 'outcomes',
  resolve(s, i, j) {
    const r = [s.x[j] - s.x[i], s.y[j] - s.y[i], s.z[j] - s.z[i]];
    const r0 = [s.px[j] - s.px[i], s.py[j] - s.py[i], s.pz[j] - s.pz[i]];
    const chord = r.map((q, k) => q - r0[k]);
    // Pairs already separating at the start of the step do not collide again.
    if (r0[0] * chord[0] + r0[1] * chord[1] + r0[2] * chord[2] >= 0) return { type: 'none' };
    const v = [s.vx[j] - s.vx[i], s.vy[j] - s.vy[i], s.vz[j] - s.vz[i]];
    const d = Math.hypot(...r) || 1e-12, len = Math.hypot(...chord), u = chord.map(q => q / len);
    const Ri = s.radius(s.m[i]), Rj = s.radius(s.m[j]), M = s.m[i] + s.m[j];
    const along = r0[0] * u[0] + r0[1] * u[1] + r0[2] * u[2];
    const b = Math.min(1, Math.hypot(...r0.map((q, k) => q - along * u[k])) / (Ri + Rj));
    const vInf2 = Math.max(0, v[0] ** 2 + v[1] ** 2 + v[2] ** 2 - 2 * s.G * M / d);
    const vEsc2 = 2 * s.G * M * s.cfg.radiusInflation / (Ri + Rj);
    const type = classify(Math.sqrt(vInf2 / vEsc2), b, Math.max(Ri, Rj) / (Ri + Rj), s.cfg.hitRunSpeed);
    const vn = -(v[0] * r[0] + v[1] * r[1] + v[2] * r[2]) / d; // > 0 while still approaching
    return type === 'hit-and-run' && vn > 0 ? { type, vn, normal: r.map(q => -q / d) } : { type };
  },
};
export const fragmentationModel = { name: 'fragmentation', resolve() { throw new Error('STUB: fragmentation not implemented'); } };
export const collisionModels = { merge: mergeModel, outcomes: outcomeModel, fragmentation: fragmentationModel };
