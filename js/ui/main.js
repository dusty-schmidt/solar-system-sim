import { Canvas2DRenderer } from './renderer.js';
import { SCHEMA, PRESETS, EARTH, forDisk, forStar, isBoosted, makeConfig } from '../core/params.js';
import { DetailWindow } from './detail.js';
import { saveCheckpoint, loadCheckpoint } from './store.js';
const $ = id => document.getElementById(id);
const worker = new Worker(new URL('../worker.js', import.meta.url), { type: 'module' });
const renderer = new Canvas2DRenderer($('view'));
const view = { cx: 0, cy: 0, scale: 150, selected: null, follow: false, dust: true };
const fit = cfg => { view.cx = view.cy = 0; view.scale = Math.min($('view').clientWidth, $('view').clientHeight) / (2.1 * cfg.rOut); };
fit(makeConfig());
const MIN_ZOOM = 1; // pixels per AU; far enough out to see scattered planets
let frame = null, playing = false, ready = false;

const param = k => SCHEMA.find(p => p.key === k);
for (const [id, p] of Object.entries(PRESETS)) $('preset').add(new Option(p.label, id));
$('preset').add(new Option('Custom disk mass', 'custom'));
const earths = m => +(m / EARTH).toPrecision(3);
function showConfig(cfg) {
  $('n').value = cfg.n; $('seed').value = cfg.seed; $('diskMass').value = earths(cfg.diskMass); $('starMass').value = +cfg.starMass.toPrecision(3);
  $('preset').value = Object.keys(PRESETS).find(k => earths(makeConfig(PRESETS[k].config).diskMass) === earths(cfg.diskMass)) ?? 'custom';
}
$('preset').onchange = () => { const p = PRESETS[$('preset').value]; if (p) $('diskMass').value = earths(makeConfig(p.config).diskMass); };
$('diskMass').oninput = () => { $('preset').value = 'custom'; };
showConfig(makeConfig());
const status = s => { $('status').textContent = s; };
const send = m => worker.postMessage(m);
function select(id) { view.selected = id; if (id === null) detail.hide(); send({ type: 'select', id }); render(); }
const detail = new DetailWindow($('detail'), { onClose: () => select(null), onSelect: select });
function setPlaying(v) { playing = v; send({ type: 'play', value: v }); $('play').textContent = v ? 'Pause' : 'Play'; }
const checkpoint = () => { if (ready) send({ type: 'snapshot', reason: 'checkpoint' }); };

worker.onerror = e => status('Worker error: ' + e.message);
worker.onmessage = async ({ data: d }) => {
  if (d.type === 'frame') { frame = d; ready = true; render(); }
  else if (d.type === 'detail') { if (d.detail.id === view.selected) detail.show(d.detail); }
  else if (d.type === 'loaded') { showConfig(d.cfg); fit(d.cfg); status(`Loaded run at ${d.t.toFixed(1)} yr`); }
  else if (d.type === 'error') { setPlaying(false); status('Error: ' + d.message); }
  else if (d.reason === 'export') {
    const a = document.createElement('a');
    a.href = URL.createObjectURL(new Blob([JSON.stringify(d.snapshot)], { type: 'application/json' }));
    a.download = `solar-sim-${Math.round(d.snapshot.t)}yr.json`; a.click(); URL.revokeObjectURL(a.href);
  } else {
    try { await saveCheckpoint(d.snapshot); status(`Checkpoint saved at ${d.snapshot.t.toFixed(1)} yr`); }
    catch (e) { status('Checkpoint failed: ' + e?.message); }
  }
};
function render() {
  if (!frame) return;
  const i = view.selected === null ? -1 : frame.id.indexOf(view.selected);
  if (view.follow && i >= 0) { view.cx = frame.pos[3 * i]; view.cy = frame.pos[3 * i + 1]; }
  renderer.draw(frame, view);
  $('boost').hidden = !isBoosted(frame.cfg);
  $('boost').textContent = `BOOSTED RUN: ${earths(frame.cfg.diskMass)} Earth masses of solids (default ${earths(param('diskMass').default)})`;
  const d = frame.diag;
  $('diag').textContent = `t        ${d.t.toFixed(1)} yr\nbodies   ${d.n}\nmergers  ${d.mergers}\nbounces  ${d.hitRuns}\ngiants   ${d.giants}\nlargest  ${d.largestEarth.toPrecision(3)} Earth\ngas left ${Math.round(d.gasLeft / EARTH)} Earth masses\nstar     ${d.starMass.toPrecision(3)} x Sun\nto star  ${d.accreted}\n|dE/E0|  ${Math.abs(d.dE).toExponential(2)}\n|dL/L0|  ${d.dL.toExponential(2)}`;
  $('log').textContent = frame.events.slice().reverse().map(e => `year ${e.t.toFixed(0)}: ${e.text}`).join('\n') || 'Nothing big yet';
  histogram(frame.m);
}
function histogram(m) { // log2 mass bins relative to the lightest body
  const c = $('hist'), g = c.getContext('2d'), bins = new Array(12).fill(0);
  let lo = Infinity; for (const v of m) lo = Math.min(lo, v);
  for (const v of m) bins[Math.min(11, Math.floor(Math.log2(v / lo) + 1e-9))]++;
  const top = Math.log(1 + Math.max(...bins));
  g.clearRect(0, 0, c.width, c.height);
  bins.forEach((n, k) => {
    const h = n ? 60 * Math.log(1 + n) / top : 0;
    g.fillStyle = '#9fd0ff'; g.fillRect(k * 19, 64 - h, 17, h);
    g.fillStyle = '#aaa'; g.font = '9px monospace'; g.fillText(k < 10 ? String(2 ** k) : `${2 ** (k - 10)}k`, k * 19, 76);
  });
}
function restart() {
  const n = Math.min(2000, Math.max(2, Math.round(+$('n').value) || 500)), seed = Math.round(+$('seed').value) || 1;
  const mp = param('diskMass'), diskMass = Math.min(mp.max, Math.max(mp.min, (+$('diskMass').value || earths(mp.default)) * EARTH));
  const cfg = { ...PRESETS[$('preset').value]?.config, ...forStar(Math.min(3, Math.max(0.1, +$('starMass').value || 1))), ...forDisk(diskMass), n, seed };
  setPlaying(false); select(null); fit(makeConfig(cfg)); view.follow = $('follow').checked = false;
  showConfig(makeConfig(cfg)); ready = false;
  send({ type: 'new', cfg });
}
$('play').onclick = () => setPlaying(!playing);
$('speed').oninput = e => { const v = 10 ** +e.target.value; $('speedv').textContent = v.toFixed(v < 10 ? 1 : 0); send({ type: 'speed', value: v }); };
$('restart').onclick = () => { if (confirm('Restart? This replaces the saved checkpoint at the next save.')) restart(); };
$('follow').onchange = e => { view.follow = e.target.checked; render(); };
$('dust').onchange = e => { view.dust = e.target.checked; render(); };
$('save').onclick = checkpoint;
$('export').onclick = () => send({ type: 'snapshot', reason: 'export' });
$('import').onchange = async e => {
  try { const f = e.target.files[0]; if (f) { const snapshot = JSON.parse(await f.text()); setPlaying(false); select(null); send({ type: 'load', snapshot }); } }
  catch (err) { status('Import failed: ' + err.message); }
  e.target.value = '';
};
const cv = $('view');
cv.onwheel = e => { e.preventDefault(); view.scale = Math.min(1e5, Math.max(MIN_ZOOM, view.scale * Math.exp(-e.deltaY * 0.001))); render(); };
let drag = null, pinch = 0;
const touches = new Map();
const spread = () => { const [p, q] = [...touches.values()]; return Math.hypot(p.x - q.x, p.y - q.y); };
const zoom = k => { view.scale = Math.min(1e5, Math.max(MIN_ZOOM, view.scale * k)); render(); };
cv.onpointerdown = e => {
  touches.set(e.pointerId, { x: e.clientX, y: e.clientY }); cv.setPointerCapture(e.pointerId);
  if (touches.size === 2) { pinch = spread(); drag = null; }
  else drag = { x: e.clientX, y: e.clientY, moved: false };
};
cv.onpointermove = e => {
  if (!touches.has(e.pointerId)) return;
  touches.set(e.pointerId, { x: e.clientX, y: e.clientY });
  if (touches.size === 2) { const d = spread(); if (pinch && d) zoom(d / pinch); pinch = d; return; }
  if (!drag) return;
  const dx = e.clientX - drag.x, dy = e.clientY - drag.y;
  if (!drag.moved && Math.hypot(dx, dy) < 4) return;
  drag = { x: e.clientX, y: e.clientY, moved: true };
  view.follow = $('follow').checked = false; view.cx -= dx / view.scale; view.cy += dy / view.scale; render();
};
cv.onpointercancel = e => { touches.delete(e.pointerId); drag = null; };
cv.onpointerup = e => {
  touches.delete(e.pointerId);
  const click = drag && !drag.moved; drag = null;
  if (!click || !frame) return;
  const b = cv.getBoundingClientRect();
  let best = 100, id = null;
  for (let i = 0; i < frame.id.length; i++) {
    const d = (cv.clientWidth / 2 + (frame.pos[3 * i] - view.cx) * view.scale - (e.clientX - b.left)) ** 2 +
      (cv.clientHeight / 2 - (frame.pos[3 * i + 1] - view.cy) * view.scale - (e.clientY - b.top)) ** 2;
    if (d < best) { best = d; id = frame.id[i]; }
  }
  select(id);
};
setInterval(() => { if (playing) checkpoint(); }, 10000);
document.addEventListener('visibilitychange', () => { if (document.hidden) checkpoint(); });
window.addEventListener('resize', render);
window.addEventListener('keydown', e => { if (e.key === 'Escape') select(null); });

try {
  const cp = await loadCheckpoint();
  if (cp) { send({ type: 'load', snapshot: cp }); status(`Resumed checkpoint at ${cp.t.toFixed(1)} yr`); }
  else { restart(); status('New run'); }
} catch (e) { restart(); status('Checkpoint unavailable: ' + e.message); }
