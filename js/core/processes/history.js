// Where each body came from and how it grew. Records only; changes nothing. All of it is saved.
//   born: id -> [distance (AU), mass]       merges: [t, into, from, mass of into, mass of from]
//   growth: id -> [[t, mass]] gas growth    star: [t, id]        bounces: id -> count
// The merger list has no cap: every merger removes a body, so it stays shorter than the number of bodies.
const SAMPLE = 1.05; // new growth sample after 5% more mass
export const recordBirth = (s, i) => { s.state.history.born[s.id[i]] = [Math.hypot(s.x[i], s.y[i], s.z[i]), s.m[i]]; };
export const recordMerge = (s, i, j) => s.state.history.merges.push([s.t, s.id[i], s.id[j], s.m[i], s.m[j]]);
export function recordBounce(s, i, j) {
  const b = s.state.history.bounces;
  for (const k of [i, j]) b[s.id[k]] = (b[s.id[k]] ?? 0) + 1;
}
export const recordStar = (s, i) => s.state.history.star.push([s.t, s.id[i]]);

export default {
  name: 'history',
  phase: 'post',
  init: s => {
    const born = {};
    for (let i = 0; i < s.n; i++) born[s.id[i]] = [Math.hypot(s.x[i], s.y[i], s.z[i]), s.m[i]];
    return { since: 0, born, merges: [], growth: {}, star: [], bounces: {} };
  },
  step(s, h) {
    if (s.steps % Math.max(1, Math.round(1 / h))) return;
    const g = s.state.history.growth;
    for (let i = 0; i < s.n; i++) {
      if (!(s.gas[i] > 0)) continue;
      const list = g[s.id[i]] ??= [];
      if (!list.length || s.m[i] >= SAMPLE * list[list.length - 1][1]) list.push([s.t, s.m[i]]);
    }
  },
};
