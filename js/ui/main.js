import { Canvas2DRenderer } from './renderer.js';
import { Camera } from './camera.js';
import { APP_VERSION } from '../version.js';
import { nextConfig } from '../core/auto.js';
import { SCHEMA, PRESETS, EARTH, isBoosted, makeConfig } from '../core/params.js';
import { DetailWindow } from './detail.js';
import { readPresets, writePresets, sameConfig } from './presets.js';
import { saveCheckpoint, loadCheckpoint } from './store.js';
const $ = id => document.getElementById(id);
$('version').textContent = `v${APP_VERSION}`;
const worker = new Worker(new URL('../worker.js', import.meta.url), { type: 'module' });
const renderer = new Canvas2DRenderer($('view'));
const camera = new Camera($('view'));
const view = { camera, selected: null, follow: false, dust: true };
camera.fit(makeConfig());
let frame = null, playing = false, ready = false;

const param = k => SCHEMA.find(p => p.key === k);
const earths = m => +(m / EARTH).toPrecision(3);
const tidy = v => +v.toPrecision(6); // for the boxes: 30, not 30.000000000000004
let mine = {}; // the user's own presets
try { mine = readPresets(localStorage); } catch { /* storage blocked: only the built-in ones */ }
const presetConfig = id => id.startsWith('my:') ? mine[id.slice(3)] : PRESETS[id]?.config;
function listPresets() {
  const group = (label, options) => { const g = document.createElement('optgroup'); g.label = label; g.append(...options); return g; };
  const own = Object.keys(mine).sort((a, b) => a.localeCompare(b)).map(name => new Option(name, `my:${name}`));
  $('preset').replaceChildren(...(own.length ? [group('Your presets', own)] : []),
    group('Built in', Object.entries(PRESETS).map(([id, p]) => new Option(p.label, id))), new Option('Custom', 'custom'));
}
// Fills the boxes, and names the preset they belong to.
function showConfig(cfg) {
  for (const k of ['n', 'particles', 'seed']) $(k).value = cfg[k];
  $('sizeRange').value = tidy(cfg.sizeRange); $('particleShare').value = tidy(100 * cfg.particleShare); $('diskMass').value = tidy(cfg.diskMass / EARTH); $('starMass').value = tidy(cfg.starMass);
  showPreset(cfg);
}
function showPreset(cfg, id = [...Object.keys(mine).map(name => `my:${name}`), ...Object.keys(PRESETS)].find(k => sameConfig(cfg, presetConfig(k))) ?? 'custom') {
  $('preset').value = id; $('deletePreset').hidden = !id.startsWith('my:');
  $('summary').textContent = [`${cfg.n.toLocaleString('en')} bodies`, cfg.sizeRange === 1 ? 'all equal' : '', cfg.particles && `${cfg.particles.toLocaleString('en')} light particles`,
    `${earths(cfg.diskMass)} Earth masses of solids`, `${tidy(cfg.starMass)} x Sun`, `seed ${cfg.seed}`].filter(Boolean).join(', ');
}
// The settings in the boxes, kept within their limits; an empty box means its default. Gas, snow line and step follow.
function readForm() {
  const box = (id, lo, hi, scale = 1) => { const text = $(id).value; return Math.min(hi, Math.max(lo, text === '' ? param(id).default : text * scale)); };
  return { n: Math.round(box('n', 2, 10000)), sizeRange: box('sizeRange', 1, 10000), particles: Math.round(box('particles', 0, 5000)), particleShare: box('particleShare', 0, 0.99, 0.01),
    diskMass: box('diskMass', param('diskMass').min, param('diskMass').max, EARTH), starMass: box('starMass', 0.1, 3), seed: Math.round(box('seed', param('seed').min, param('seed').max)) };
}
function keepPresets(next) { // false if the browser refuses to store them
  try { writePresets(localStorage, next); mine = next; listPresets(); return true; }
  catch (e) { status('Presets could not be saved: ' + e.message); return false; }
}
$('preset').onchange = () => {
  const cfg = presetConfig($('preset').value);
  if (cfg) showConfig(makeConfig(cfg)); else { $('settings').open = true; showPreset(makeConfig(readForm()), 'custom'); }
};
$('settings').oninput = e => { if (e.target !== $('presetName')) showPreset(makeConfig(readForm())); };
$('saveForm').onsubmit = e => {
  e.preventDefault();
  const name = $('presetName').value.trim(), cfg = readForm();
  if (!name || (Object.hasOwn(mine, name) && !confirm(`Replace your preset "${name}"?`))) return;
  if (!keepPresets({ ...mine, [name]: cfg })) return;
  showConfig(makeConfig(cfg)); showPreset(makeConfig(cfg), `my:${name}`); $('presetName').value = ''; status(`Preset "${name}" saved`);
};
$('deletePreset').onclick = () => {
  const name = $('preset').value.slice(3), { [name]: gone, ...rest } = mine;
  if (confirm(`Delete your preset "${name}"?`) && keepPresets(rest)) { showPreset(makeConfig(readForm())); status(`Preset "${name}" deleted`); }
};
listPresets();
showConfig(makeConfig());
const status = s => { $('status').textContent = s; };
const send = m => worker.postMessage(m);
// Auto mode: { base: settings the cycles vary around, cycle: number }, or null when off. Survives reloads.
let auto = null;
try { auto = JSON.parse(localStorage.getItem('solar-sim-auto')); } catch { /* storage blocked: auto mode just starts off */ }
const holdParam = +new URLSearchParams(location.search).get('hold') || undefined; // ?hold=<seconds> a settled system stays
function saveAuto() { try { auto ? localStorage.setItem('solar-sim-auto', JSON.stringify(auto)) : localStorage.removeItem('solar-sim-auto'); } catch { /* as above */ } }
let wakeLock = null;
async function keepAwake() { // asks the computer not to blank the screen; browsers may refuse
  try { if (auto && !document.hidden) wakeLock = await navigator.wakeLock.request('screen'); else await wakeLock?.release(); } catch { /* not available */ }
}
function showAuto() {
  $('auto').checked = !!auto; $('speed').disabled = !!auto;
  send({ type: 'auto', value: !!auto, hold: holdParam });
  if (!auto) $('speedv').textContent = speedText(10 ** +$('speed').value);
  keepAwake();
}
const baseOf = cfg => ({ n: cfg.n, sizeRange: cfg.sizeRange, particles: cfg.particles, particleShare: cfg.particleShare, diskMass: cfg.diskMass, starMass: cfg.starMass });
let retry = null;
function nextCycle() {
  clearTimeout(retry); retry = null;
  if (!auto) return;
  auto.cycle++; saveAuto();
  start(nextConfig(auto.base)); setPlaying(true);
}
function select(id) { view.selected = id; if (id === null) detail.hide(); send({ type: 'select', id }); render(); }
const detail = new DetailWindow($('detail'), { onClose: () => select(null), onSelect: select });
function setPlaying(v) { playing = v; send({ type: 'play', value: v }); $('play').textContent = v ? 'Pause' : 'Play'; }
const checkpoint = () => { if (ready) send({ type: 'snapshot', reason: 'checkpoint' }); };

worker.onerror = e => status('Worker error: ' + e.message);
worker.onmessage = async ({ data: d }) => {
  if (d.type === 'frame') { frame = d; ready = true; render(); }
  else if (d.type === 'cycle-done') nextCycle();
  else if (d.type === 'detail') { if (d.detail.id === view.selected) detail.show(d.detail); }
  else if (d.type === 'loaded') { showConfig(d.cfg); camera.fit(d.cfg); status(`Loaded run at ${d.t.toFixed(1)} yr`); }
  else if (d.type === 'error') {
    setPlaying(false); status('Error: ' + d.message);
    if (auto && !retry) retry = setTimeout(nextCycle, 60000); // a screen left alone should not stay stuck
  }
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
  if (view.follow && i >= 0) camera.lookAt(frame.pos[3 * i], frame.pos[3 * i + 1]);
  renderer.draw(frame, view);
  if (frame.pace !== null && auto) $('speedv').textContent = speedText(frame.pace);
  $('caption').textContent = [auto && `cycle ${auto.cycle}`, `year ${Math.floor(frame.diag.t).toLocaleString('en')}`, `${frame.diag.n} bodies`, frame.diag.particles && `${frame.diag.particles} light particles`,
    `${+frame.cfg.starMass.toPrecision(2)} x Sun`, `${earths(frame.cfg.diskMass)} Earth masses of solids`,
    !playing ? 'paused' : frame.pace !== null && speedText(frame.pace), `v${APP_VERSION}`].filter(Boolean).join('  \u00b7  ');
  $('boost').hidden = !isBoosted(frame.cfg);
  $('boost').textContent = `BOOSTED RUN: ${earths(frame.cfg.diskMass)} Earth masses of solids (default ${earths(param('diskMass').default)})`;
  const d = frame.diag;
  $('diag').textContent = `t        ${d.t.toFixed(1)} yr\nbodies   ${d.n}${d.particles || d.particlesHitBody || d.particlesHitStar || d.newBodies ? `\nlight    ${d.particles}\n mass    ${(d.particleMass / EARTH).toPrecision(3)} Earth\n swept up ${d.particlesHitBody}\n to star  ${d.particlesHitStar}\n new bodies ${d.newBodies}` : ''}\nmergers  ${d.mergers}\nbounces  ${d.hitRuns}\ngiants   ${d.giants}\nlargest  ${d.largestEarth.toPrecision(3)} Earth\ngas left ${Math.round(d.gasLeft / EARTH)} Earth masses\nstar     ${d.starMass.toPrecision(3)} x Sun\nto star  ${d.accreted}\ngravity  ${d.gravity}\n|dE/E0|  ${Math.abs(d.dE).toExponential(2)}\n|dL/L0|  ${d.dL.toExponential(2)}`;
  $('log').textContent = frame.events.slice().reverse().map(e => `year ${e.t.toFixed(0)}: ${e.text}`).join('\n') || 'Nothing big yet';
  histogram(frame.m);
}
function histogram(m) { // mass bins relative to the lightest body: each covers 2x, or 4x, 8x... when the masses spread wider
  const c = $('hist'), g = c.getContext('2d'), bins = new Array(12).fill(0);
  let lo = Infinity; for (const v of m) lo = Math.min(lo, v);
  let hi = 0; for (const v of m) hi = Math.max(hi, v);
  const wide = Math.floor(Math.log2(hi / lo) / 12) + 1;
  for (const v of m) bins[Math.min(11, Math.floor(Math.log2(v / lo) / wide + 1e-9))]++;
  const top = Math.log(1 + Math.max(...bins));
  g.clearRect(0, 0, c.width, c.height);
  bins.forEach((n, k) => {
    const h = n ? 60 * Math.log(1 + n) / top : 0;
    g.fillStyle = '#9fd0ff'; g.fillRect(k * 19, 64 - h, 17, h);
    g.fillStyle = '#aaa'; g.font = '9px monospace'; g.fillText(short(2 ** (k * wide)), k * 19, 76);
  });
}
const short = v => v < 1000 ? String(v) : v < 1e6 ? `${Math.floor(v / 1000)}k` : `${Math.floor(v / 1e6)}M`;
function start(cfg) {
  setPlaying(false); select(null); camera.fit(makeConfig(cfg)); view.follow = $('follow').checked = false;
  showConfig(makeConfig(cfg)); ready = false;
  send({ type: 'new', cfg });
}
$('play').onclick = () => setPlaying(!playing);
// Slow speeds read better as the time one Earth year takes.
const speedText = v => v >= 1 ? `${v.toFixed(v < 10 ? 1 : 0)} yr/s max` : v > 1 / 90 ? `1 yr in ${Math.round(1 / v)} s` : `1 yr in ${Math.round(1 / v / 60)} min`;
$('speed').oninput = e => { const v = 10 ** +e.target.value; $('speedv').textContent = speedText(v); send({ type: 'speed', value: v }); };
$('restart').onclick = () => {
  if (!confirm('Start a new run? It replaces the saved one at the next save.')) return;
  const cfg = readForm();
  start(cfg);
  if (auto) { auto = { base: baseOf(cfg), cycle: 1 }; saveAuto(); setPlaying(true); }
};
$('auto').onchange = e => {
  auto = e.target.checked && frame ? { base: baseOf(frame.cfg), cycle: 1 } : null;
  saveAuto(); showAuto();
  if (auto) setPlaying(true); else send({ type: 'speed', value: 10 ** +$('speed').value });
};
// Screen view: full screen with only the system and a caption. Esc leaves it.
$('screen').onclick = () => document.documentElement.requestFullscreen().catch(e => status('Full screen failed: ' + e.message));
function fitScreen() { if (frame && document.fullscreenElement) camera.fit(frame.cfg); render(); }
document.addEventListener('fullscreenchange', () => { document.body.classList.toggle('screen', !!document.fullscreenElement); if (frame) camera.fit(frame.cfg); render(); });
$('follow').onchange = e => { view.follow = e.target.checked; render(); };
$('dust').onchange = e => { view.dust = e.target.checked; render(); };
$('gpu').onchange = e => send({ type: 'gpu', value: e.target.checked });
$('save').onclick = checkpoint;
$('export').onclick = () => send({ type: 'snapshot', reason: 'export' });
$('import').onchange = async e => {
  try { const f = e.target.files[0]; if (f) { const snapshot = JSON.parse(await f.text()); setPlaying(false); select(null); send({ type: 'load', snapshot }); } }
  catch (err) { status('Import failed: ' + err.message); }
  e.target.value = '';
};
const cv = $('view');
cv.onwheel = e => { e.preventDefault(); zoom(Math.exp(-e.deltaY * 0.001)); };
let drag = null, pinch = 0;
const touches = new Map();
const spread = () => { const [p, q] = [...touches.values()]; return Math.hypot(p.x - q.x, p.y - q.y); };
const zoom = k => { camera.zoom(k); render(); };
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
  view.follow = $('follow').checked = false; camera.pan(dx, dy); render();
};
cv.onpointercancel = e => { touches.delete(e.pointerId); drag = null; };
cv.onpointerup = e => {
  touches.delete(e.pointerId);
  const click = drag && !drag.moved; drag = null;
  if (!click || !frame) return;
  const b = cv.getBoundingClientRect();
  select(camera.pick(frame, e.clientX - b.left, e.clientY - b.top));
};
setInterval(() => { if (playing) checkpoint(); }, 10000);
document.addEventListener('visibilitychange', () => { if (document.hidden) checkpoint(); else keepAwake(); });
window.addEventListener('resize', fitScreen);
window.addEventListener('keydown', e => { if (e.key === 'Escape') select(null); });

try {
  const cp = await loadCheckpoint();
  if (cp) { send({ type: 'load', snapshot: cp }); status(`Resumed checkpoint at ${cp.t.toFixed(1)} yr`); }
  else { start(readForm()); status('New run'); }
} catch (e) { start(readForm()); status('Checkpoint unavailable: ' + e.message); }
if (auto) { showAuto(); setPlaying(true); } // carry on where it left off
