// Physics process interface. A process is an object:
//   { name, phase: 'drift' | 'post', step(sim, h), init?(sim), diagnostics?(sim), params?: [] }
// 'drift' processes run after the Kepler drift, before the second kick; 'post' ones run after it.
// Saved state lives in sim.state[name]. Every change to E or L must be booked with
// sim.account(name, fn) or sim.book(name, [dE, dLx, dLy, dLz]).
import { addParams } from '../params.js';
import drag from './drag.js';
import collisions from './collisions.js';
import star from './star.js';
import gas from './gas.js';
import history from './history.js';

export const PROCESSES = [collisions, star, drag, gas, history];
export function registerProcess(p) {
  if (!p.name || !['drift', 'post'].includes(p.phase) || typeof p.step !== 'function') throw new Error('Invalid process module');
  if (PROCESSES.some(q => q.name === p.name)) throw new Error(`Duplicate process: ${p.name}`);
  addParams(p.params);
  PROCESSES.push(p);
}
