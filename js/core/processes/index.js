// Physics process interface. A process is an object:
//   { name, phase: 'drift' | 'post', step(sim, h), init?(sim), diagnostics?(sim), params?: [] }
// 'drift' processes run after the Kepler drift, before the second kick; 'post' ones run after it.
// Saved state lives in sim.state[name]. Every change to E or L must be booked with
// sim.account(name, fn) or sim.book(name, [dE, dLx, dLy, dLz]).
// PROCESSES is the built-in list, in running order. To try another one in a single simulation:
//   new Sim(cfg, bodies, { processes: [...PROCESSES, mine] })
import drag from './drag.js';
import collisions from './collisions.js';
import star from './star.js';
import gas from './gas.js';
import history from './history.js';

export const PROCESSES = [collisions, star, drag, gas, history];
