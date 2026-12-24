// Presets the user saved, kept in this browser. A preset is a name and the settings that differ from the defaults, like the
// built-in ones in core/params.js.
import { SCHEMA, makeConfig } from '../core/params.js';
const KEY = 'solar-sim-presets';

// { name: config }. Entries that this version cannot run (damaged, or with a setting that is gone) are left out.
export function readPresets(storage) {
  let saved;
  try { saved = JSON.parse(storage.getItem(KEY)); } catch { /* damaged: same as none */ }
  return Object.fromEntries(Object.entries(saved ?? {}).filter(([, cfg]) => { try { makeConfig(cfg); return true; } catch { return false; } }));
}
// Throws if the browser refuses to store it.
export const writePresets = (storage, presets) => storage.setItem(KEY, JSON.stringify(presets));

// Whether two settings, complete or partial, start the same system.
export function sameConfig(a, b) {
  const p = makeConfig(a), q = makeConfig(b);
  return SCHEMA.every(({ key, type }) => type === 'number' ? Math.abs(p[key] - q[key]) <= 1e-6 * Math.abs(q[key]) : p[key] === q[key]);
}
