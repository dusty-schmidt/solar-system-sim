import { recordStar } from './history.js';
// Bodies inside accreteRadius join the star.
export default {
  name: 'star',
  phase: 'drift',
  step(s) {
    for (let i = s.n - 1; i >= 0; i--) {
      if (Math.hypot(s.x[i], s.y[i], s.z[i]) >= s.cfg.accreteRadius) continue;
      s.account('star', () => {
        const f = s.m[i] / (s.M + s.m[i]), qx = f * s.x[i], qy = f * s.y[i], qz = f * s.z[i];
        s.record({ t: s.t, kind: 'star', into: 0, from: s.id[i], mass: s.m[i] });
        if (s.isBig(i, i)) s.event(`#${s.id[i]} fell into the star`);
        recordStar(s, i);
        s.M += s.m[i]; s.accreted++;
        s.compact(new Set([i]));
        for (let k = 0; k < s.n; k++) { s.x[k] -= qx; s.y[k] -= qy; s.z[k] -= qz; }
      });
    }
  },
};
