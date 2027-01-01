// The controls, and the wiring between the engine, the camera, the renderer and the detail window.
// A page that only watches hides everything with the class "control". Either the engine does not let this device control the run
// (engine/src/server.rs), or someone chose "view only" on it.
import { APP_VERSION } from '../version.js';
import { Camera } from './camera.js';
import { orbitNumber, toOrbits, toYears } from './clock.js';
import { legendColors } from './colors.js';
import { DetailWindow } from './detail.js';
import { Engine } from './engine.js';
import { Gallery } from './gallery.js';
import { Motion } from './motion.js';
import { Phone } from './phone.js';
import { Renderer } from './renderer.js';
import { stretched } from './star.js';
import { Whirl } from './whirl.js';
import { PlanetList } from './planets.js';
import { FULL_SPEED, STEPS, showReadouts } from './readouts.js';
import { AGAIN, BOXES, DRAWN, PRESETS, RANDOM, SETTINGS, complete, millionths, num, sameConfig, withBoxes } from './settings.js';

const $ = id => document.getElementById(id);
const canvas = $('view'), camera = new Camera(canvas);
const view = { camera, selected: null, planets: localStorage.getItem('solar-sim-planets-view') === 'yes', following: false }; // planets: names on them, the rest dimmer; following: keep the selected one in the middle
let frame = null, arrived = null; // the picture on screen, and the newest one
let motion = null; // only on other devices, which get fewer pictures
let edited = false; // whether someone here is preparing a new run
const status = text => { $('status').textContent = text; };
let renderer;
try { renderer = new Renderer(canvas, $('names'), () => render()); } catch (e) { status(e.message); throw e; }
const tidy = v => +v.toPrecision(6); // for the boxes: 30, not 30.000000000000004
$('version').textContent = `v${APP_VERSION}`;
$('colors').style.background = legendColors();

// ---- what comes from the engine ----
let disconnected = false;
const engine = new Engine({
  async hello({ here, control }) {
    allowed = control; showControls();
    motion = here ? null : new Motion();
    if (disconnected) await lookForUpdate();
    disconnected = false;
    status('');
    if (here) bringOldPresets();
    if (view.selected !== null) engine.send({ type: 'select', id: view.selected });
  },
  lost() { disconnected = true; status('No connection to the engine. Trying again...'); },
  presets(next) { ownPresets = next.presets; listPresets(); }, // only on devices that may control the run
  gallery({ systems }) { gallery.show(systems); }, // the same
  frame(next) { arrived = next; motion?.add(next); render(); },
  detail({ detail: d }) { if (d.id === view.selected) { if (d.gone) putAway(false); detail.show(d, frame.cfg.starMass); } }, // what became of it is worth showing
  export({ t, run }) {
    const link = document.createElement('a');
    link.href = URL.createObjectURL(new Blob([JSON.stringify(run)], { type: 'application/json' }));
    link.download = `solar-sim-orbit-${orbitNumber(t, run.cfg.starMass).replaceAll(',', '')}.json`; link.click(); URL.revokeObjectURL(link.href);
  },
  error({ message }) { status(message); },
});
// The page comes from the engine, so after an update of the engine this one is the old page. Someone may be in the middle of something, so
// there is a button. Pages that only watch have nothing to lose, and take the new one by themselves.
async function lookForUpdate() {
  const [, served] = /'(.*)'/.exec(await (await fetch('version.js', { cache: 'no-store' })).text());
  if (served === APP_VERSION) return;
  if (!allowed) location.reload();
  $('update').textContent = `Refresh for v${served}`; $('update').hidden = false;
}
$('update').onclick = () => location.reload();
// "View only" is remembered in this browser, and changes nothing for other devices.
let allowed = false; // whether the engine lets this device control the run
function showControls() {
  $('viewOnly').checked = localStorage.getItem('solar-sim-view-only') === 'yes';
  $('deviceSection').hidden = !allowed;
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
// The slider has a step for each of STEPS, and one more at the end: as fast as the computer can.
let steps = STEPS.length; // how many of them this computer can keep up with
function showSlider(f) {
  const slider = $('speed'), [fastest, speed] = [f.fastest, f.speed].map(years => toOrbits(years, f.cfg.starMass));
  if (document.activeElement !== slider) { // not while someone is moving it
    while (steps > 1 && STEPS[steps - 1] > fastest) steps--;
    while (steps < STEPS.length && STEPS[steps] < 0.8 * fastest) steps++; // with a margin, so that a step does not come and go
    const nearest = STEPS.findLastIndex(v => v <= 1.2 * speed);
    slider.max = steps; slider.value = Math.min(steps, Math.max(0, f.speed >= FULL_SPEED ? steps : nearest));
  }
  slider.disabled = f.pace !== null;
}
function showRun() {
  $('play').ariaLabel = $('play').title = frame.playing ? 'Pause' : 'Play';
  $('auto').checked = frame.pace !== null;
  showSlider(frame);
  if (frame.error) status(frame.error);
  list.show(frame, view.selected);
  showReadouts(frame, motion && smoothness());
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
    if (frame) draw();
  });
}
const whirl = new Whirl();
let visible; // the picture with every body where it is shown
function draw() {
  if (view.following && !frame.id.includes(view.selected)) { putAway(false); wholeSystem(); } // it merged with another one, broke, or left
  const followable = whirl.at(frame, performance.now()); // the fastest bodies slowed down, so that the eye can follow them
  camera.move(followable, view.following ? view.selected : null);
  $('whole').hidden = detail.back.hidden = !camera.moved;
  visible = stretched(followable, camera.scale, camera.side);
  renderer.draw(visible, view);
  if (camera.flight) render();
}
const drawings = []; // when, in the last few seconds; shown under All numbers, to tell a slow phone from a slow connection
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
  draw();
  if (frame.playing) render();
}
function showPicture(next) {
  const before = frame, first = !before, other = first || next.cfg.seed !== before.cfg.seed || next.cfg.rOut !== before.cfg.rOut || next.t < before.t;
  frame = next;
  if (other) { if (!first) select(null); camera.fit(frame.cfg); if (!edited) showConfig(frame.cfg, ['custom', AGAIN].includes($('preset').value) ? AGAIN : undefined); } // another device may have started it: keep what is being filled in here
  showRun();
}

// ---- settings and presets for a new run ----
let ownPresets = {}; // by name
let filledIn = {}; // the settings that the boxes were filled with. Not all of them have a box
const presetConfig = id => id === RANDOM || id === AGAIN ? frame?.cfg ?? {} : id.startsWith('my:') ? ownPresets[id.slice(3)] : PRESETS[id]?.config;
function listPresets() {
  const group = (label, options) => { const g = document.createElement('optgroup'); g.label = label; g.append(...options); return g; };
  const chosen = $('preset').value, own = Object.keys(ownPresets).sort((a, b) => a.localeCompare(b)).map(name => new Option(name, `my:${name}`));
  $('preset').replaceChildren(new Option('A random system', RANDOM), new Option('This system again', AGAIN), ...(own.length ? [group('Your presets', own)] : []),
    group('Built in', Object.entries(PRESETS).map(([id, p]) => new Option(p.label, id))), new Option('Custom', 'custom'));
  $('preset').value = chosen;
  showPreset(readBoxes(), chosen === RANDOM || chosen === AGAIN ? chosen : undefined);
}
function showConfig(cfg, id) { // fills the boxes, and names the preset they belong to
  const all = complete(cfg);
  filledIn = cfg;
  for (const [k, { ofStar }] of Object.entries(BOXES)) $(k).value = ofStar ? +millionths(all[k], all.starMass).toPrecision(4) : tidy(all[k]);
  showPreset(cfg, id);
}
function showPreset(cfg, id = [...Object.keys(ownPresets).map(name => `my:${name}`), ...Object.keys(PRESETS)].find(k => sameConfig(cfg, presetConfig(k))) ?? (edited ? 'custom' : RANDOM)) {
  const c = complete(cfg), random = id === RANDOM;
  $('preset').value = id; $('deletePreset').hidden = !id.startsWith('my:');
  for (const k of DRAWN) $(k).disabled = random;
  $('summary').textContent = [random && 'A star and a disk drawn from the spread that astronomers measured, so every run is another kind of system', `${c.n.toLocaleString('en')} bodies`, c.sizeRange === 1 ? 'all equal' : c.sizeRange !== SETTINGS.sizeRange.default && `the biggest ${tidy(c.sizeRange).toLocaleString('en')}x as heavy as the smallest`, c.giantWidth !== SETTINGS.giantWidth.default && `giants ${tidy(c.giantWidth)}x too wide`, c.realSizeFrom && `real size from orbit ${c.realSizeFrom.toLocaleString('en')}`, c.dragStrength !== 1 && `gas drag x ${tidy(c.dragStrength)}`, c.pieces !== SETTINGS.pieces.default && (c.pieces ? `up to ${c.pieces} pieces per hit` : 'bodies never break'), c.gasPull !== SETTINGS.gasPull.default && (c.gasPull ? `pull of the gas x ${tidy(c.gasPull)}` : 'gas without gravity'),
    c.pullsFrom && `below ${num(millionths(c.pullsFrom, c.starMass))} they ignore each other`,
    ...(random ? [] : [`solids of ${num(millionths(c.diskMass, c.starMass))} millionths of the star`, `out to ${num(cfg.rOut ?? SETTINGS.rOut.default)} AU`, c.diskSlope !== SETTINGS.diskSlope.default && `packed towards the star: ${tidy(c.diskSlope)}`, c.starMass !== 1 && `star of ${num(c.starMass)} x the usual mass`, `seed ${c.seed}`]), c.radiusInflation !== SETTINGS.radiusInflation.default && `slower growth (bodies ${tidy(c.radiusInflation)}x too wide)`].filter(Boolean).join(', ');
}
function readBoxes() { // kept within their limits; an empty box means its default
  const read = (k, { whole, min, max }, scale = 1) => {
    const s = SETTINGS[k], v = $(k).value === '' ? s.default : Math.min(max ?? s.max, Math.max(min ?? s.min, $(k).value * scale));
    return whole ? Math.round(v) : v;
  };
  const star = read('starMass', BOXES.starMass);
  return withBoxes(filledIn, Object.fromEntries(Object.entries(BOXES).map(([k, box]) => [k, read(k, box, box.ofStar ? 1e-6 * star : 1)])));
}
$('preset').onchange = () => {
  const cfg = presetConfig($('preset').value);
  edited = true;
  if (cfg) showConfig(cfg, $('preset').value); else { $('settings').open = true; showPreset(readBoxes(), 'custom'); }
};
$('settings').oninput = e => { if (e.target !== $('presetName')) { edited = true; showPreset(readBoxes(), $('preset').value === RANDOM ? RANDOM : undefined); } };
$('saveForm').onsubmit = e => {
  e.preventDefault();
  const name = $('presetName').value.trim();
  if (!name || (Object.hasOwn(ownPresets, name) && !confirm(`Replace your preset "${name}"?`))) return;
  engine.send({ type: 'savePreset', name, cfg: readBoxes() }); $('presetName').value = ''; status(`Preset "${name}" saved`);
};
$('deletePreset').onclick = () => {
  const name = $('preset').value.slice(3);
  if (confirm(`Delete your preset "${name}"?`)) { engine.send({ type: 'deletePreset', name }); status(`Preset "${name}" deleted`); }
};
$('restart').onclick = () => {
  if (confirm('Start a new run? It replaces the one that is running now.')) { status(''); edited = false; engine.send({ type: 'new', cfg: readBoxes(), draw: $('preset').value === RANDOM }); }
};

// ---- controls of the run ----
$('play').onclick = () => { if (arrived) engine.send({ type: 'play', value: !arrived.playing }); };
$('speed').oninput = e => engine.send({ type: 'speed', value: +e.target.value === steps ? FULL_SPEED : toYears(STEPS[e.target.value], frame.cfg.starMass) });
$('speed').onchange = e => setTimeout(() => e.target.blur(), 1000); // so that it shows changes made elsewhere again, once the engine has answered
$('auto').onchange = e => engine.send({ type: 'auto', value: e.target.checked });
$('export').onclick = () => engine.send({ type: 'export' });
$('import').onchange = async e => {
  const file = e.target.files[0];
  if (file) { status('Loading...'); edited = false; engine.send({ type: 'load', run: await file.text() }); }
  e.target.value = '';
};

// ---- the gallery ----
const gallery = new Gallery($('kept'), {
  onOpen(id) {
    if (!confirm('Open this system? It replaces the one that is running now. To have that one back later, keep it first.')) return;
    status(''); edited = false; engine.send({ type: 'openKept', id }); openMenu(false);
  },
  onDelete(id) { if (confirm('Delete this system from the gallery for good?')) engine.send({ type: 'deleteKept', id }); },
});
$('keep').onclick = () => engine.send({ type: 'keep' });

// ---- looking around: these stay on this page ----
function select(id) {
  view.selected = id;
  if (id === null) detail.hide(); else { if (detail.away) detail.putAway(false); openMenu(false); phone.open(null); }
  if (id === null && view.following) wholeSystem(); // or the view would stay behind in the middle of nowhere
  engine.send({ type: 'select', id });
  if (frame) list.show(frame, id);
  render();
}
// Puts the details away, or brings them back. The view stays with the body.
function putAway(away) { detail.putAway(away); phone.show(); }
function closeDetails() { if (view.following && !detail.away) putAway(true); else select(null); }
function follow(on) { view.following = on; detail.follow.setAttribute('aria-pressed', on); render(); }
// Flies to the chosen body, to the widest of its close views, or with `closer` to the first one that is closer than now.
function closeUp(closer) {
  const id = view.selected, { scale } = camera, views = () => renderer.closeUps(frame, camera, id), next = closer ? views().findIndex(zoom => zoom > 1.2 * scale) : 0;
  follow(true);
  camera.flyTo(id, () => views()[next] ?? scale); // stays as close as it is if there is nothing closer
}
function wholeSystem() {
  follow(false); camera.flyTo(null, () => camera.whole(frame.cfg)); render();
  if (detail.away) select(null);
}
const list = new PlanetList($('planetRows'), id => { select(id); closeUp(false); });
const detail = new DetailWindow($('detail'), $('reopen'), {
  onClose: closeDetails, onSelect: select, onFollow: () => { follow(!view.following); if (view.following) { const { scale } = camera; camera.flyTo(view.selected, () => scale); } },
  onCloseUp: () => closeUp(true), onBack: wholeSystem,
});
$('whole').onclick = wholeSystem;
$('reopen').onclick = () => putAway(false);
function openMenu(open) {
  if (open) phone.open(null);
  $('menu').hidden = !open; $('menuButton').setAttribute('aria-expanded', open);
  phone.show();
  if (frame) showRun(); // "All numbers" is only kept up to date while it can be seen
}
$('numbersSection').ontoggle = () => { if (frame) showRun(); };
$('menuButton').onclick = () => openMenu($('menu').hidden);
$('menu').querySelector('.close').onclick = () => openMenu(false);
const phone = new Phone({ openMenu, hasDetails: () => view.selected !== null && !detail.away });
// Three of the readouts unfold. On a phone they are sheets instead. Each browser remembers which are open. The list of planets starts open where there is room for it.
for (const [id, usual] of [['planets', 'yes'], ['events', 'no'], ['sizes', 'no']]) {
  const key = `solar-sim-${id}-open`;
  const unfold = () => { $(id).open = phone.on || (localStorage.getItem(key) ?? usual) === 'yes'; };
  $(id).ontoggle = () => { if (!phone.on) localStorage.setItem(key, $(id).open ? 'yes' : 'no'); };
  phone.onChange(unfold);
}
// Full screen, with only the system and a few numbers. Esc leaves it. The computer is asked not to blank the screen meanwhile.
let wakeLock = null;
async function keepAwake() {
  try { if (document.fullscreenElement && !document.hidden) wakeLock = await navigator.wakeLock.request('screen'); else await wakeLock?.release(); } catch { /* browsers may refuse */ }
}
$('planetsView').setAttribute('aria-pressed', view.planets);
$('planetsView').onclick = () => {
  view.planets = view.selected !== null || !view.planets; // coming from a single planet, always show all
  select(null);
  $('planetsView').setAttribute('aria-pressed', view.planets); localStorage.setItem('solar-sim-planets-view', view.planets ? 'yes' : 'no');
  render();
};
$('screen').onclick = () => (document.fullscreenElement ? document.exitFullscreen() : document.documentElement.requestFullscreen()).catch(e => status(`Full screen failed: ${e.message}`));
document.addEventListener('fullscreenchange', () => { document.body.classList.toggle('screen', !!document.fullscreenElement); if (frame && !view.following) camera.fit(frame.cfg); render(); keepAwake(); });
document.addEventListener('visibilitychange', keepAwake);
new ResizeObserver(() => { if (frame && !camera.moved) camera.fit(frame.cfg); render(); }).observe(canvas); // also when a sheet opens on a phone
window.addEventListener('keydown', e => { if (e.key === 'Escape') { if ($('menu').hidden) closeDetails(); else openMenu(false); } });

// Wheel or two fingers zoom, dragging moves the view, and a click picks a body.
const zoom = factor => { camera.zoom(factor); render(); };
canvas.onwheel = e => { e.preventDefault(); zoom(Math.exp(-e.deltaY * 0.001)); };
let drag = null, pinch = 0;
const touches = new Map();
const spread = () => { const [p, q] = [...touches.values()]; return Math.hypot(p.x - q.x, p.y - q.y); };
canvas.onpointerdown = e => {
  if (!phone.on) $('speedBox').open = false; // a click next to the slider puts it away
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
  if (view.following) follow(false);
  camera.pan(dx, dy); render();
};
canvas.onpointercancel = e => { touches.delete(e.pointerId); drag = null; };
canvas.onpointerup = e => {
  touches.delete(e.pointerId);
  const click = drag && !drag.moved; drag = null;
  if (!click || !visible) return;
  const box = canvas.getBoundingClientRect();
  if (phone.tab) return phone.open(null); // the first tap beside a sheet only puts it away
  if (phone.on && !$('menu').hidden) return openMenu(false);
  const id = camera.pick(visible, e.clientX - box.left, e.clientY - box.top, renderer.drawnRadius);
  if (id === null && view.following) putAway(true); else select(id);
};
listPresets(); showConfig({});
