// Where each body came from and how it grew. Records only; changes nothing. All of it is saved.
//   born: id -> [distance (AU), mass], and for a clump of light particles also [..., how many, their average starting distance]
//       merges: [t, into, from, mass of into, mass of from]
//   swept: id -> { mass, count, from: { distance: mass } } light particles taken in, by starting distance (in quarters of an AU)
//   growth: id -> [[t, mass]] growth from gas and light particles    star: [t, id]        bounces: id -> count
// The merger list has no cap: every merger removes a body, so it stays shorter than the number of bodies.
const SAMPLE = 1.05; // new growth sample after 5% more mass
export const recordBirth = (s, i) => { s.state.history.born[s.id[i]] = [Math.hypot(s.x[i], s.y[i], s.z[i]), s.m[i]]; };
export const recordMerge = (s, i, j) => s.state.history.merges.push([s.t, s.id[i], s.id[j], s.m[i], s.m[j]]);
export function recordBounce(s, i, j) {
  const b = s.state.history.bounces;
  for (const k of [i, j]) b[s.id[k]] = (b[s.id[k]] ?? 0) + 1;
}
export const recordClump = (s, i, count, from) => s.state.history.born[s.id[i]].push(count, from);
export function recordSweep(s, i, born, m, count) {
  const h = s.state.history, q = h.swept[s.id[i]] ??= { mass: 0, count: 0, from: {} }, zone = Math.floor(4 * born);
  q.mass += m; q.count += count; q.from[zone] = (q.from[zone] ?? 0) + m;
}
export const recordStar = (s, i) => s.state.history.star.push([s.t, s.id[i]]);

export default {
  name: 'history',
  phase: 'post',
  init: s => {
    const born = {};
    for (let i = 0; i < s.n; i++) born[s.id[i]] = [Math.hypot(s.x[i], s.y[i], s.z[i]), s.m[i]];
    return { since: 0, born, merges: [], growth: {}, star: [], bounces: {}, swept: {} };
  },
  step(s, h) {
    if (s.steps % Math.max(1, Math.round(1 / h))) return;
    const { growth: g, swept } = s.state.history;
    for (let i = 0; i < s.n; i++) {
      if (!(s.gas[i] > 0 || swept[s.id[i]])) continue;
      const list = g[s.id[i]] ??= [];
      if (!list.length || s.m[i] >= SAMPLE * list[list.length - 1][1]) list.push([s.t, s.m[i]]);
    }
  },
};
