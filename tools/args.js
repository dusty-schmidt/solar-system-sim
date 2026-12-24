// --key=value arguments, checked against the parameter schema. diskEarths is diskMass in Earth masses.
// Disk mass also sets the gas, and star mass the snow line and step, unless those are given too (params.js).
import { SCHEMA, PRESETS, EARTH, makeConfig } from '../js/core/params.js';
export function parseArgs(argv, extra = []) {
  const out = { cfg: {} };
  for (const a of argv) {
    const [, k, v] = a.match(/^--([\w-]+)=(.*)$/) ?? [];
    if (!k) throw new Error(`Expected --key=value, got ${a}`);
    if (k === 'preset') { out.preset = PRESETS[v]; if (!out.preset) throw new Error(`Unknown preset ${v}`); }
    else if (k === 'years' || extra.includes(k)) out[k] = k === 'out' ? v : k === 'years' ? Number(v) : v;
    else if (k === 'diskEarths') out.cfg.diskMass = Number(v) * EARTH;
    else { const type = SCHEMA.find(p => p.key === k)?.type; out.cfg[k] = type === 'number' ? Number(v) : type === 'boolean' ? v === 'true' : v; }
  }
  out.cfg = makeConfig({ ...out.preset?.config, ...out.cfg });
  return out;
}
