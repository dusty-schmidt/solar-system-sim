// The controls, and the wiring between the engine, the camera, the renderer and the detail window.
// A page that only watches hides everything with the class "control". Either the engine does not let this device control the run
// (engine/src/server.rs), or someone chose "view only" on it.
import { APP_VERSION } from '../version.js';
import { Camera } from './camera.js';
import { legendColors } from './colors.js';
import { DetailWindow } from './detail.js';
import { Engine } from './engine.js';
import { Motion } from './motion.js';
import { Renderer } from './renderer.js';
import { BOXES, EARTH, PRESETS, SETTINGS, complete, sameConfig } from './settings.js';

const $ = id => document.getElementById(id);
const canvas = $('view'), camera = new Camera(canvas);
const view = { camera, selected: null, planets: localStorage.getItem('solar-sim-planets-view') === 'yes' }; // planets: names on them, the rest dimmer
let frame = null, arrived = null; // the picture on screen, and the newest one
let motion = null; // only on other devices, which get fewer pictures
let edited = false; // whether someone here is preparing a new run
const status = text => { $('status').textContent = text; };
let renderer;
try { renderer = new Renderer(canvas, $('names'), () => render()); } catch (e) { status(e.message); throw e; }
const tidy = v => +v.toPrecision(6); // for the boxes: 30, not 30.000000000000004
const earths = m => +(m / EARTH).toPrecision(3);
$('version').textContent = `v${APP_VERSION}`;
$('colors').style.background = legendColors();

// ---- what comes from the engine ----
let disconnected = false;
const engine = new Engine({
  async hello({ here, control }) {
    allowed = control; showControls();
    motion = here ? null : new Motion();
    if (disconnected && !(await (await fetch('version.js')).text()).includes(`'${APP_VERSION}'`)) location.reload(); // it was updated
    disconnected = false;
    status(control ? '' : 'Watching. The run is controlled on the computer it runs on, and on devices in its Tailscale network.');
    if (here) bringOldPresets();
    if (view.selected !== null) select(view.selected);
  },
  lost() { disconnected = true; status('No connection to the engine. Trying again...'); },
  frame(next) { arrived = next; motion?.add(next); render(); },
  detail({ detail: d }) { if (d.id === view.selected) detail.show(d); },
  export({ t, run }) {
    const link = document.createElement('a');
    link.href = URL.createObjectURL(new Blob([JSON.stringify(run)], { type: 'application/json' }));
    link.download = `solar-sim-${Math.round(t)}yr.json`; link.click(); URL.revokeObjectURL(link.href);
  },
  error({ message }) { status(message); },
});
// "View only" is remembered in this browser, and changes nothing for other devices.
let allowed = false; // whether the engine lets this device control the run
function showControls() {
  $('viewOnly').checked = localStorage.getItem('solar-sim-view-only') === 'yes';
  $('viewOnlyLabel').hidden = !allowed;
  document.body.classList.toggle('watching', !allowed || $('viewOnly').checked);
}
$('viewOnly').onchange = e => { localStorage.setItem('solar-sim-view-only', e.target.checked ? 'yes' : 'no'); showControls(); };
// Earlier versions kept presets in the browser. Hand them to the engine, once.
function bringOldPresets() {
  const old = JSON.parse(localStorage.getItem('solar-sim-presets') ?? '{}');
  for (const [name, cfg] of Object.entries(old)) engine.send({ type: 'savePreset', name, cfg });
  localStorage.removeItem('solar-sim-presets');
}

// ---- showing the run ----
// Speeds are simulated years per second. The slider has these steps, in days, and one more at the end: as fast as the computer can.
const DAYS = 365.25, STEPS = [0.25, 1, 3, 7, 14, DAYS / 12, DAYS / 4, DAYS / 2, ...[1, 2, 5, 10, 20, 50, 100].map(years => years * DAYS)].map(days => days / DAYS);
const FULL_SPEED = 1000;
let steps = STEPS.length; // how many of them this computer can keep up with
const amount = (v, unit) => `${+v.toPrecision(2)} ${unit}${+v.toPrecision(2) === 1 ? '' : 's'}`;
const span = years => { // 0.25 is '3 months'
  const days = years * DAYS;
  return days < 0.95 ? amount(24 * days, 'hour') : days < 28 ? amount(days, 'day') : years < 0.95 ? amount(12 * years, 'month') : amount(years, 'year');
};
const lasts = seconds => seconds < 90 ? amount(seconds, 'second') : amount(seconds / 60, 'minute');
function showSpeed(f) {
  const slider = $('speed');
  if (document.activeElement !== slider) { // not while someone is moving it
    while (steps > 1 && STEPS[steps - 1] > f.fastest) steps--;
    while (steps < STEPS.length && STEPS[steps] < 0.8 * f.fastest) steps++; // with a margin, so that a step does not come and go
    const nearest = STEPS.findLastIndex(v => v <= 1.2 * f.speed);
    slider.max = steps; slider.value = Math.min(steps, Math.max(0, f.speed >= FULL_SPEED ? steps : nearest));
  }
  slider.disabled = f.pace !== null;
  const full = f.pace === null && f.speed >= FULL_SPEED, speed = full && !f.playing ? f.fastest : f.actual;
  $('speedv').textContent = span(speed) + (full ? ' (full speed)' : '');
  $('year').textContent = [speed < 0.95 && `A year takes ${lasts(1 / speed)}.`, !full && speed < 0.9 * (f.pace ?? f.speed) && 'It cannot go faster now.'].filter(Boolean).join(' ');
}
function showRun() {
  const f = frame, d = f.diag, isAuto = f.pace !== null, solids = earths(f.cfg.diskMass), usual = earths(SETTINGS.diskMass.default);
  $('play').textContent = f.playing ? 'Pause' : 'Play';
  $('auto').checked = isAuto;
  showSpeed(f);
  $('caption').textContent = [isAuto && `cycle ${f.cycle}`, `year ${Math.floor(f.t).toLocaleString('en')}`, `${f.n} bodies`,
    `${+f.cfg.starMass.toPrecision(2)} x Sun`, `${solids} Earth masses of solids`, !f.playing ? 'paused' : `${span(f.actual)} per second`, `v${APP_VERSION}`].filter(Boolean).join('  \u00b7  ');
  $('boost').hidden = solids <= 1.01 * usual;
  $('boost').textContent = `BOOSTED RUN: ${solids} Earth masses of solids (default ${usual})`;
  if (f.error) status(f.error);
  const lines = [['t', `${f.t.toFixed(1)} yr`], ['bodies', f.n]];
  lines.push(['mergers', d.mergers], ['bounces', d.hitRuns], ['broken', d.broken], ['into star', d.accreted], ['flung out', d.flung], ['star', `${d.starMass.toFixed(6)} Sun`], ['disk', `${(d.diskMass / EARTH).toPrecision(4)} Earth`],
    ['ice', `${(100 * d.iceMass / d.diskMass).toFixed(1)}%`], ['gas', `${(d.gasMass / EARTH).toPrecision(3)} Earth`], ['gas left', `${(d.gasLeft / EARTH).toPrecision(3)} Earth`], ['gas fades', `in ${(+f.cfg.gasTau.toPrecision(2)).toLocaleString('en')} yr`],
    ['giants', d.giants], ['moons', d.moons], ['largest', `${d.largestEarth.toPrecision(3)} Earth`], ['dE/E', d.dE.toExponential(1)], ['dL/L', d.dL.toExponential(1)], ['gravity', d.gravity]);
  if (motion) lines.push(['drawn', smoothness()]);
  $('diag').textContent = lines.map(([k, v]) => `${k.padEnd(11)} ${v}`).join('\n');
  $('log').textContent = f.events.slice().reverse().map(e => `year ${e.t.toFixed(0)}: ${e.text}`).join('\n') || 'Nothing big yet';
  histogram(f.m);
}
function histogram(m) { // mass bins relative to the lightest body: each covers 2x, or 4x, 8x... when the masses spread wider
  const c = $('hist'), g = c.getContext('2d'), bins = new Array(12).fill(0);
  let lo = Infinity, hi = 0;
  for (const v of m) { lo = Math.min(lo, v); hi = Math.max(hi, v); }
  const wide = Math.floor(Math.log2(hi / lo) / 12) + 1, short = v => v < 1000 ? String(v) : v < 1e6 ? `${Math.floor(v / 1000)}k` : `${Math.floor(v / 1e6)}M`;
  for (const v of m) bins[Math.min(11, Math.floor(Math.log2(v / lo) / wide + 1e-6))]++;
  const top = Math.log(1 + Math.max(...bins));
  g.clearRect(0, 0, c.width, c.height);
  bins.forEach((n, k) => {
    const h = n ? 60 * Math.log(1 + n) / top : 0;
    g.fillStyle = '#9fd0ff'; g.fillRect(k * 19, 64 - h, 17, h);
    g.fillStyle = '#aaa'; g.font = '9px monospace'; g.fillText(short(2 ** (k * wide)), k * 19, 76);
  });
}
// Draws once per refresh of the screen, however often something changes. Drawing every picture that arrives could take longer than the time
// until the next one, and then the page would fall behind and freeze.
let planned = false;
function render() {
  if (planned) return;
  planned = true;
  requestAnimationFrame(() => {
    planned = false;
    if (motion) return showMotion();
    if (arrived !== frame) showPicture(arrived);
    if (frame) renderer.draw(frame, view);
  });
}
const drawings = []; // when, in the last few seconds; shown under Diagnostics, to tell a slow phone from a slow connection
function smoothness() {
  while (drawings.length > 2 && drawings[0] < drawings.at(-1) - 5000) drawings.shift();
  if (drawings.length < 2) return '-';
  const waits = drawings.slice(1).map((v, i) => v - drawings[i]);
  return `${Math.round(1000 * waits.length / (drawings.at(-1) - drawings[0]))} per second, longest wait ${Math.round(Math.max(...waits))} ms`;
}
const REDRAW = 15; // milliseconds; more often would only drain the battery of a phone
let drawn = 0, shown = null;
function showMotion() {
  const now = performance.now();
  if (!motion.pictures.length) return;
  if (now - drawn < REDRAW) return render();
  drawings.push(now); drawn = now;
  const next = motion.at(now);
  if (next.from !== shown) { shown = next.from; showPicture(next); } else frame = next;
  renderer.draw(frame, view);
  if (frame.playing) render();
}
function showPicture(next) {
  const before = frame, first = !before, other = first || next.cfg.seed !== before.cfg.seed || next.cfg.rOut !== before.cfg.rOut || next.t < before.t;
  frame = next;
  if (first || JSON.stringify(next.presets) !== JSON.stringify(before.presets)) listPresets();
  if (other) { camera.fit(frame.cfg); if (!edited) showConfig(frame.cfg); if (!first) select(null); } // another device may have started it: keep what is being filled in here
  showRun();
}

// ---- settings and presets for a new run ----
const presetConfig = id => id.startsWith('my:') ? frame?.presets[id.slice(3)] : PRESETS[id]?.config;
function listPresets() {
  const group = (label, options) => { const g = document.createElement('optgroup'); g.label = label; g.append(...options); return g; };
  const chosen = $('preset').value, own = Object.keys(frame?.presets ?? {}).sort((a, b) => a.localeCompare(b)).map(name => new Option(name, `my:${name}`));
  $('preset').replaceChildren(...(own.length ? [group('Your presets', own)] : []),
    group('Built in', Object.entries(PRESETS).map(([id, p]) => new Option(p.label, id))), new Option('Custom', 'custom'));
  $('preset').value = chosen;
  showPreset(readBoxes());
}
function showConfig(cfg) { // fills the boxes, and names the preset they belong to
  const all = complete(cfg);
  for (const [k, { scale = 1 }] of Object.entries(BOXES)) $(k).value = tidy(all[k] / scale);
  showPreset(cfg);
}
function showPreset(cfg, id = [...Object.keys(frame?.presets ?? {}).map(name => `my:${name}`), ...Object.keys(PRESETS)].find(k => sameConfig(cfg, presetConfig(k))) ?? 'custom') {
  const c = complete(cfg);
  $('preset').value = id; $('deletePreset').hidden = !id.startsWith('my:');
  $('summary').textContent = [`${c.n.toLocaleString('en')} bodies`, c.sizeRange === 1 ? 'all equal' : '', c.giantWidth !== SETTINGS.giantWidth.default && `giants ${tidy(c.giantWidth)}x too wide`, c.dragStrength !== 1 && `gas drag x ${tidy(c.dragStrength)}`, c.pieces !== SETTINGS.pieces.default && (c.pieces ? `up to ${c.pieces} pieces per hit` : 'bodies never break'), c.moonGas !== SETTINGS.moonGas.default && `gas around giants ${tidy(c.moonGas)}`,
    c.pullsFrom && `below ${earths(c.pullsFrom)} Earth masses they ignore each other`,
    `${earths(c.diskMass)} Earth masses of solids`, `${tidy(c.starMass)} x Sun`, c.radiusInflation !== SETTINGS.radiusInflation.default && `slower growth (bodies ${tidy(c.radiusInflation)}x too wide)`, `seed ${c.seed}`].filter(Boolean).join(', ');
}
function readBoxes() { // kept within their limits; an empty box means its default
  return Object.fromEntries(Object.entries(BOXES).map(([k, { scale = 1, whole, min, max }]) => {
    const s = SETTINGS[k], v = $(k).value === '' ? s.default : Math.min(max ?? s.max, Math.max(min ?? s.min, $(k).value * scale));
    return [k, whole ? Math.round(v) : v];
  }));
}
$('preset').onchange = () => {
  const cfg = presetConfig($('preset').value);
  edited = true;
  if (cfg) showConfig(cfg); else { $('settings').open = true; showPreset(readBoxes(), 'custom'); }
};
$('settings').oninput = e => { if (e.target !== $('presetName')) { edited = true; showPreset(readBoxes()); } };
$('saveForm').onsubmit = e => {
  e.preventDefault();
  const name = $('presetName').value.trim();
  if (!name || (Object.hasOwn(frame.presets, name) && !confirm(`Replace your preset "${name}"?`))) return;
  engine.send({ type: 'savePreset', name, cfg: readBoxes() }); $('presetName').value = ''; status(`Preset "${name}" saved`);
};
$('deletePreset').onclick = () => {
  const name = $('preset').value.slice(3);
  if (confirm(`Delete your preset "${name}"?`)) { engine.send({ type: 'deletePreset', name }); status(`Preset "${name}" deleted`); }
};
$('restart').onclick = () => {
  if (confirm('Start a new run? It replaces the one that is running now.')) { status(''); edited = false; engine.send({ type: 'new', cfg: readBoxes() }); }
};

// ---- controls of the run ----
$('play').onclick = () => { if (arrived) engine.send({ type: 'play', value: !arrived.playing }); };
$('speed').oninput = e => engine.send({ type: 'speed', value: +e.target.value === steps ? FULL_SPEED : STEPS[e.target.value] });
$('speed').onchange = e => setTimeout(() => e.target.blur(), 1000); // so that it shows changes made elsewhere again, once the engine has answered
$('auto').onchange = e => engine.send({ type: 'auto', value: e.target.checked });
$('export').onclick = () => engine.send({ type: 'export' });
$('import').onchange = async e => {
  const file = e.target.files[0];
  if (file) { status('Loading...'); edited = false; engine.send({ type: 'load', run: await file.text() }); }
  e.target.value = '';
};

// ---- looking around: these stay on this page ----
function select(id) { view.selected = id; if (id === null) detail.hide(); engine.send({ type: 'select', id }); render(); }
const detail = new DetailWindow($('detail'), { onClose: () => select(null), onSelect: select });
// Full screen, with only the system and a caption. Esc leaves it. The computer is asked not to blank the screen meanwhile.
let wakeLock = null;
async function keepAwake() {
  try { if (document.fullscreenElement && !document.hidden) wakeLock = await navigator.wakeLock.request('screen'); else await wakeLock?.release(); } catch { /* browsers may refuse */ }
}
$('planetsView').checked = view.planets;
$('planetsView').onchange = e => { view.planets = e.target.checked; localStorage.setItem('solar-sim-planets-view', view.planets ? 'yes' : 'no'); render(); };
$('screen').onclick = () => document.documentElement.requestFullscreen().catch(e => status(`Full screen failed: ${e.message}`));
document.addEventListener('fullscreenchange', () => { document.body.classList.toggle('screen', !!document.fullscreenElement); if (frame) camera.fit(frame.cfg); render(); keepAwake(); });
document.addEventListener('visibilitychange', keepAwake);
window.addEventListener('resize', () => { if (frame && document.fullscreenElement) camera.fit(frame.cfg); render(); });
window.addEventListener('keydown', e => { if (e.key === 'Escape') select(null); });

// Wheel or two fingers zoom, dragging moves the view, and a click picks a body.
const zoom = factor => { camera.zoom(factor); render(); };
canvas.onwheel = e => { e.preventDefault(); zoom(Math.exp(-e.deltaY * 0.001)); };
let drag = null, pinch = 0;
const touches = new Map();
const spread = () => { const [p, q] = [...touches.values()]; return Math.hypot(p.x - q.x, p.y - q.y); };
canvas.onpointerdown = e => {
  touches.set(e.pointerId, { x: e.clientX, y: e.clientY }); canvas.setPointerCapture(e.pointerId);
  if (touches.size === 2) { pinch = spread(); drag = null; }
  else drag = { x: e.clientX, y: e.clientY, moved: false };
};
canvas.onpointermove = e => {
  if (!touches.has(e.pointerId)) return;
  touches.set(e.pointerId, { x: e.clientX, y: e.clientY });
  if (touches.size === 2) { const d = spread(); if (pinch && d) zoom(d / pinch); pinch = d; return; }
  if (!drag) return;
  const dx = e.clientX - drag.x, dy = e.clientY - drag.y;
  if (!drag.moved && Math.hypot(dx, dy) < 4) return;
  drag = { x: e.clientX, y: e.clientY, moved: true };
  camera.pan(dx, dy); render();
};
canvas.onpointercancel = e => { touches.delete(e.pointerId); drag = null; };
canvas.onpointerup = e => {
  touches.delete(e.pointerId);
  const click = drag && !drag.moved; drag = null;
  if (!click || !frame) return;
  const box = canvas.getBoundingClientRect();
  select(camera.pick(frame, e.clientX - box.left, e.clientY - box.top));
};
listPresets(); showConfig({});
