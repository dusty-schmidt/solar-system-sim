import { Sim } from './core/sim.js';
import { biography } from './core/biography.js';
let sim = null, playing = false, speed = 5, lastPost = 0, lastDiag = 0, lastDetail = 0, diag = null, follow = null;

function post(force) {
  const now = performance.now();
  if (!sim || (!force && now - lastPost < 50)) return;
  lastPost = now;
  if (force || !diag || now - lastDiag > 1000) { diag = sim.diagnostics(); lastDiag = now; }
  const n = sim.n, pos = new Float32Array(3 * n), m = new Float64Array(sim.m), id = new Uint32Array(sim.id), ice = new Float64Array(sim.ice), gas = new Float64Array(sim.gas);
  for (let i = 0; i < n; i++) { pos[3 * i] = sim.x[i]; pos[3 * i + 1] = sim.y[i]; pos[3 * i + 2] = sim.z[i]; }
  postMessage({ type: 'frame', t: sim.t, pos, m, id, diag: { ...diag, t: sim.t, n }, ice, gas, cfg: sim.cfg, events: sim.events.slice(-12), playing }, [pos.buffer, m.buffer, id.buffer, ice.buffer, gas.buffer]);
  if (follow !== null && (force || now - lastDetail > 1000)) { lastDetail = now; postMessage({ type: 'detail', detail: biography(sim, follow) }); }
}
function fail(e) { playing = false; postMessage({ type: 'error', message: e.message }); }
// speed = simulated years per wall second (upper bound; limited by CPU).
let last = performance.now(), owed = 0;
function loop() {
  const now = performance.now(), elapsed = Math.min(0.1, (now - last) / 1000);
  last = now;
  try {
    if (sim && playing) {
      owed += speed * elapsed;
      const end = now + 40;
      while (owed >= sim.cfg.dt && performance.now() < end) { sim.step(); owed -= sim.cfg.dt; }
      owed = Math.min(owed, speed * 0.1);
      post(false);
    }
  } catch (e) { fail(e); }
  setTimeout(loop, 10);
}
onmessage = ({ data: d }) => {
  try {
    if (d.type === 'new') { sim = new Sim(d.cfg); owed = 0; diag = null; }
    else if (d.type === 'load') { sim = Sim.deserialize(d.snapshot); owed = 0; diag = null; postMessage({ type: 'loaded', t: sim.t, cfg: sim.cfg }); }
    else if (d.type === 'play') playing = d.value;
    else if (d.type === 'speed') speed = d.value;
    else if (d.type === 'select') follow = d.id;
    else if (d.type === 'snapshot') { if (sim) postMessage({ type: 'snapshot', reason: d.reason, snapshot: sim.serialize() }); return; }
    post(true);
  } catch (e) { fail(e); }
};
loop();
