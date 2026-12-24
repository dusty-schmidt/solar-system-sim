// Everything the detail window shows about one body, worked out from its state and the recorded history.
import { EARTH, planetMass } from './params.js';
import { MATERIALS, diskTemperature, elementsOf, materialsOf } from './materials.js';

const BINS = 8;
function kind(m, ice, gas, big) {
  if (m < big) return 'Small body';
  if (gas >= 0.5 * m) return 'Gas giant';
  if (gas >= 0.1 * m) return 'Gas-rich planet';
  return ice >= 0.25 * (m - gas) ? 'Icy planet' : 'Rocky planet';
}
// All bodies that ended up in `id`, itself included.
export function ancestors(history, id) {
  const set = new Set([id]);
  for (let k = history.merges.length - 1; k >= 0; k--) if (set.has(history.merges[k][1])) set.add(history.merges[k][2]);
  return set;
}
export function biography(s, id) {
  const h = s.state.history, i = s.id.indexOf(id), E = m => m / EARTH;
  if (i < 0) {
    const m = h.merges.find(q => q[2] === id), f = h.star.find(q => q[1] === id);
    return { id, gone: m ? { into: m[1], t: m[0], mass: E(m[4]) } : f ? { t: f[0] } : {} };
  }
  const m = s.m[i], c = s.cfg, mat = materialsOf(s, i), el = elementsOf(mat), { a, e, inc } = s.elements(i);
  const share = o => Object.entries(o).map(([key, v]) => ({ key, share: v / m })).filter(v => v.share > 1e-6);
  const own = h.merges.filter(q => q[1] === id), family = ancestors(h, id);
  // Starting distances, by mass. Bodies from before the history began have no record.
  const width = (c.rOut - c.rIn) / BINS, zones = Array.from({ length: BINS }, (_, k) => ({ from: c.rIn + k * width, to: c.rIn + (k + 1) * width, mass: 0 }));
  let known = 0, swept = 0, sweptMass = 0;
  const zone = r => zones[Math.min(BINS - 1, Math.max(0, Math.floor((r - c.rIn) / width)))];
  for (const q of family) {
    const b = h.born[q], w = h.swept[q];
    if (w) {
      swept += w.count; sweptMass += E(w.mass);
      for (const [r, v] of Object.entries(w.from)) zone((+r + 0.5) / 4).mass += E(v);
    }
    if (!b) continue;
    zone(b[3] ?? b[0]).mass += E(b[1]); known++;
  }
  const first = h.born[id]?.[1] ?? own[0]?.[3] ?? h.growth[id]?.[0][1] ?? m;
  const growth = [[h.since, first], ...own.map(q => [q[0], q[3] + q[4]]), ...(h.growth[id] ?? []), [s.t, m]].sort((p, q) => p[0] - q[0]);
  return {
    id, kind: kind(m, s.ice[i], s.gas[i], planetMass(c)), mass: E(m), t: s.t, since: h.since, estimated: !!h.estimated,
    orbit: { a, e, inc, years: a > 0 ? Math.sqrt(a ** 3 / s.M) : null, r: Math.hypot(s.x[i], s.y[i], s.z[i]), temperature: a > 0 ? diskTemperature(a, c.iceLine) : null },
    materials: MATERIALS.map(q => ({ key: q.key, label: q.label, group: q.group, share: mat[q.key] / m })).filter(q => q.share > 1e-6),
    elements: share(el).sort((p, q) => q.share - p.share),
    born: h.born[id]?.[0] ?? null, clump: h.born[id]?.[2] ?? 0, zones: known ? zones : null, bodies: family.size, swept, sweptMass, bounces: h.bounces[id] ?? 0,
    growth: growth.map(([t, v]) => [t, E(v)]),
    impacts: own.map(q => ({ t: q[0], from: q[2], mass: E(q[4]), before: E(q[3]) })).sort((p, q) => q.mass - p.mass).slice(0, 8), mergers: own.length,
  };
}
