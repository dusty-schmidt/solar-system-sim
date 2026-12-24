import { Sim } from './core/sim.js';
import { biography } from './core/biography.js';
import { AUTO, pace, settled } from './core/auto.js';
// Gravity threads: leave two cores for the page and the rest of the computer. One thread without shared memory.
const threads = Math.min(8, Math.max(1, (navigator.hardwareConcurrency || 2) - 2));
let sim = null, playing = false, speed = 5, lastPost = 0, lastDiag = 0, lastDetail = 0, diag = null, follow = null;

function post(force) {
  const now = performance.now();
  if (!sim || (!force && now - lastPost < 50)) return;
  lastPost = now;
  if (force || !diag || now - lastDiag > 1000) { diag = sim.diagnostics(); lastDiag = now; }
  const n = sim.n, pos = new Float32Array(3 * n), m = new Float64Array(sim.m), id = new Uint32Array(sim.id), ice = new Float64Array(sim.ice), gas = new Float64Array(sim.gas);
  // At slow speeds a step comes only every few seconds, so the view moves each body along its velocity in between.
  // Drawing only: the simulation is not touched.
  const ahead = Math.min(owed, sim.cfg.dt), [px, py, pz] = sim.momentum();
  for (let i = 0; i < n; i++) {
    pos[3 * i] = sim.x[i] + ahead * (sim.vx[i] + px / sim.M);
    pos[3 * i + 1] = sim.y[i] + ahead * (sim.vy[i] + py / sim.M);
    pos[3 * i + 2] = sim.z[i] + ahead * (sim.vz[i] + pz / sim.M);
  }
  const p = sim.particles, dots = new Float32Array(3 * p.n), dotSize = Float32Array.from(p.count, Math.cbrt);
  for (let i = 0; i < p.n; i++) {
    dots[3 * i] = p.x[i] + ahead * (p.vx[i] + px / sim.M);
    dots[3 * i + 1] = p.y[i] + ahead * (p.vy[i] + py / sim.M);
    dots[3 * i + 2] = p.z[i] + ahead * (p.vz[i] + pz / sim.M);
  }
  postMessage({ type: 'frame', t: sim.t, pos, dots, dotSize, m, id, diag: { ...diag, t: sim.t, n, particles: p.n, threads: sim.pool ? threads : 1 }, ice, gas, cfg: sim.cfg, events: sim.events.slice(-12), playing, pace: auto ? rate : null }, [pos.buffer, m.buffer, id.buffer, ice.buffer, gas.buffer, dots.buffer, dotSize.buffer]);
  if (follow !== null && (force || now - lastDetail > 1000)) { lastDetail = now; postMessage({ type: 'detail', detail: biography(sim, follow) }); }
}
function fail(e) { playing = false; postMessage({ type: 'error', message: e.message }); }
// Auto mode sets its own pace and says when the system has settled (core/auto.js).
let auto = false, hold = AUTO.holdSeconds, settledSince = null;
function autoRate(now) {
  if (settledSince === null && settled(sim.t, sim.state.history.merges)) settledSince = now;
  if (settledSince === null) return pace(sim.t, sim.state.history.merges);
  if (now - settledSince >= 1000 * hold) { playing = false; postMessage({ type: 'cycle-done' }); }
  return AUTO.slowest;
}
let rate = speed; // what is in use: the slider, or auto mode's pace
// speed = simulated years per wall second (upper bound; limited by CPU).
let last = performance.now(), owed = 0;
function loop() {
  const now = performance.now(), elapsed = Math.min(0.1, (now - last) / 1000);
  last = now;
  try {
    if (sim && playing) {
      rate = auto ? autoRate(now) : speed;
      owed += rate * elapsed;
      const end = now + 25; // short enough to send 20 views a second
      while (owed >= sim.cfg.dt && performance.now() < end) { sim.step(); owed -= sim.cfg.dt; }
      owed = Math.min(owed, Math.max(rate * 0.1, 2 * sim.cfg.dt)); // drop a backlog, but always let a whole step build up
      post(false);
    }
  } catch (e) { fail(e); }
  // Behind schedule: go on at once, after any waiting messages. Otherwise sleep a little.
  if (sim && playing && owed >= sim.cfg.dt) again.port2.postMessage(0); else setTimeout(loop, 10);
}
const again = new MessageChannel();
again.port1.onmessage = loop;
onmessage = ({ data: d }) => {
  try {
    if (d.type === 'new') { sim?.close(); sim = new Sim(d.cfg, undefined, { threads }); owed = 0; diag = null; settledSince = null; }
    else if (d.type === 'load') { const loaded = Sim.deserialize(d.snapshot, { threads }); sim?.close(); sim = loaded; owed = 0; diag = null; settledSince = null; postMessage({ type: 'loaded', t: sim.t, cfg: sim.cfg }); }
    else if (d.type === 'play') playing = d.value;
    else if (d.type === 'speed') speed = d.value;
    else if (d.type === 'auto') { auto = d.value; hold = d.hold ?? AUTO.holdSeconds; settledSince = null; rate = auto && sim ? pace(sim.t, sim.state.history.merges) : speed; }
    else if (d.type === 'select') follow = d.id;
    else if (d.type === 'snapshot') { if (sim) postMessage({ type: 'snapshot', reason: d.reason, snapshot: sim.serialize() }); return; }
    post(true);
  } catch (e) { fail(e); }
};
loop();
