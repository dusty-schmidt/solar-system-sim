// End-to-end check of the page in headless Chrome or Chromium: node tools/browser-check.js
// Plays a run, opens the detail window, saves, reloads and checks the phone layout. Exits 1 on any failure.
// Set CHROME to the browser's path if it is not found. Needs Node 22+ and Python 3.
import { spawn, spawnSync } from 'node:child_process';
import { APP_VERSION } from '../js/version.js';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const wait = ms => new Promise(r => setTimeout(r, ms));
const chrome = process.env.CHROME ?? ['chromium', 'google-chrome-stable', 'google-chrome', 'chromium-browser']
  .find(b => spawnSync('which', [b]).status === 0);
if (!chrome) { console.error('No Chrome or Chromium found. Set CHROME=/path/to/browser.'); process.exit(1); }

const port = 20000 + Math.floor(Math.random() * 20000), profile = mkdtempSync(join(tmpdir(), 'solar-sim-check-'));
const server = spawn('python3', [join(root, 'serve.py'), String(port)], { stdio: 'ignore' });
const flags = ['--headless=new', `--remote-debugging-port=${port + 1}`, `--user-data-dir=${profile}`, '--window-size=1300,900',
  '--enable-unsafe-webgpu', '--use-webgpu-adapter=swiftshader', '--use-angle=swiftshader', '--enable-unsafe-swiftshader']; // a software stand-in for a graphics card, used only for gpu-check.html
if (process.env.CI) flags.push('--no-sandbox');
const browser = spawn(chrome, [...flags, 'about:blank'], { stdio: 'ignore' });
const failures = [], errors = [];
const check = (ok, what) => { console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); if (!ok) failures.push(what); };

// Runs in the page before its own code: remembers the worker's latest frame and detail message.
const SPY = `const W = Worker; window.Worker = class extends W { constructor(...a) { super(...a);
  window.worker = this; this.addEventListener('message', e => { if (e.data.type === 'snapshot') window.S = e.data.snapshot; if (e.data.type === 'frame') window.F = e.data; if (e.data.type === 'detail') window.D = e.data.detail; }); } };`;
// Screen position of the heaviest body that is not hidden behind the detail window.
const HEAVIEST = `(() => { const v = document.getElementById('view'), s = Math.min(v.clientWidth, v.clientHeight) / (2.1 * F.cfg.rOut);
  const all = [...F.m.keys()].map(i => ({ id: F.id[i], m: F.m[i], x: v.clientWidth / 2 + F.pos[3 * i] * s, y: v.clientHeight / 2 - F.pos[3 * i + 1] * s }));
  return JSON.stringify(all.filter(o => o.x > 420 && o.x < v.clientWidth - 5 && o.y > 5 && o.y < v.clientHeight - 5).sort((a, b) => b.m - a.m)[0]); })()`;
// Taps the body with the given id (pointer events, as a phone sends them).
const tap = id => `(() => { const v = document.getElementById('view'), s = Math.min(v.clientWidth, v.clientHeight) / (2.1 * F.cfg.rOut), i = F.id.indexOf(${id});
  const o = { clientX: v.clientWidth / 2 + F.pos[3 * i] * s, clientY: v.clientHeight / 2 - F.pos[3 * i + 1] * s, pointerId: 1, bubbles: true };
  v.setPointerCapture = () => {}; v.dispatchEvent(new PointerEvent('pointerdown', o)); v.dispatchEvent(new PointerEvent('pointerup', o)); })()`;

try {
  let target;
  for (let i = 0; i < 240 && !target; i++) { // up to a minute: cold starts on GitHub are slow
    await wait(250);
    try { target = (await (await fetch(`http://127.0.0.1:${port + 1}/json`)).json()).find(t => t.type === 'page'); } catch { /* not up yet */ }
  }
  if (!target) throw new Error('The browser did not start');
  const ws = new WebSocket(target.webSocketDebuggerUrl), pending = new Map();
  await new Promise(r => { ws.onopen = r; });
  let seq = 0;
  ws.onmessage = e => {
    const m = JSON.parse(e.data);
    if (m.id) pending.get(m.id)(m);
    else if (/^(No available adapters|Failed to create WebGPU Context Provider)/.test(m.params?.entry?.text)) return; // no graphics card here: the page uses the processor
    else if (m.method === 'Runtime.exceptionThrown' || m.method === 'Log.entryAdded' || m.params?.type === 'error') errors.push(JSON.stringify(m.params).slice(0, 300));
  };
  const cmd = (method, params = {}) => new Promise(r => { pending.set(++seq, r); ws.send(JSON.stringify({ id: seq, method, params })); });
  const js = async expression => {
    const { result } = await cmd('Runtime.evaluate', { expression, awaitPromise: true });
    if (result.exceptionDetails) errors.push(`${expression.slice(0, 60)}: ${result.exceptionDetails.text}`);
    return result.result.value;
  };
  const text = sel => js(`document.querySelector(${JSON.stringify(sel)})?.innerText ?? ''`);
  const press = id => js(`document.getElementById('${id}').click()`);
  for (const domain of ['Runtime', 'Log', 'Page']) await cmd(`${domain}.enable`);
  await cmd('Page.addScriptToEvaluateOnNewDocument', { source: SPY });

  await cmd('Page.navigate', { url: `http://127.0.0.1:${port}/` });
  await wait(1500);
  check((await text('#status')) === 'New run', 'a new run starts');
  check((await text('#version')) === `v${APP_VERSION}`, `the page shows version ${APP_VERSION}`);
  const slider = v => js(`{ const q = document.getElementById('speed'); q.value = ${v}; q.oninput({ target: q }); }`);
  await slider(-3);
  check((await text('#speedv')) === '1 yr in 17 min', 'the slowest speed is one year in 17 minutes');
  await slider(-2); await press('play'); await wait(500);
  const x0 = await js('F.pos[0]'); await wait(300);
  check((await js('F.pos[0]')) !== x0, 'bodies move smoothly at slow speed');
  await wait(3000); await press('play'); await wait(200);
  check((await js('F.t')) >= 0.02, 'a slow run still steps forward');
  await js(`window.confirm = () => true; document.getElementById('n').value = 50; document.getElementById('particles').value = 300`);
  await press('restart'); await slider(1); await press('play'); await wait(1500); await press('play'); await wait(300);
  check((await js('F.dots.length / 3 + F.diag.particlesHitBody + F.diag.particlesHitStar')) === 300 && (await js('F.t')) > 0 && (await text('#diag')).includes('light '), 'light particles run along and are counted');
  await js(`const q = document.getElementById('speed'); q.value = 3; q.oninput({ target: q });
    document.getElementById('diskMass').value = 400; document.getElementById('n').value = 400; document.getElementById('particles').value = 0`);
  await press('restart'); await press('play');
  await wait(9000);
  await press('play'); await wait(300);
  const t = await js('F.t');
  check(t > 50 && (await js('F.cfg.diskMass * 332946')) > 399, `a 400 Earth-mass run plays (reached year ${Math.round(t)})`);
  check((await js('F.m.length')) < 400, 'bodies merge');
  const want = await js('Math.min(8, Math.max(1, navigator.hardwareConcurrency - 2))');
  check((await js('crossOriginIsolated')) && (await js('F.diag.gravity')) === `${want} cpu thread${want > 1 ? 's' : ''}`, `gravity runs on ${want} thread${want > 1 ? 's' : ''}`);

  // Presets: pick one, change it, save it under a name, find it again after a reload, delete it.
  const pick = v => js(`{ const q = document.getElementById('preset'); q.value = ${JSON.stringify(v)}; q.dispatchEvent(new Event('change')); }`);
  const type = (id, v) => js(`{ const q = document.getElementById('${id}'); q.value = ${JSON.stringify(v)}; q.dispatchEvent(new Event('input', { bubbles: true })); }`);
  const chosen = () => js("document.getElementById('preset').value"), box = id => js(`document.getElementById('${id}').value`);
  const running = await js('F.cfg.n');
  await pick('quick-giants');
  check((await box('n')) === '300' && (await box('diskMass')) === '400' && (await text('#summary')).startsWith('300 bodies') && (await js('F.cfg.n')) === running, 'a preset fills in the settings and leaves the run alone');
  await type('n', '20'); await type('seed', '9');
  check((await chosen()) === 'custom', 'changed settings count as custom');
  await js("document.getElementById('presetName').value = 'My <b>test</b>'; document.getElementById('saveForm').requestSubmit()");
  check((await chosen()) === 'my:My <b>test</b>', 'settings can be saved as a preset');
  await pick('default'); await pick('my:My <b>test</b>');
  check((await box('n')) === '20' && (await box('seed')) === '9' && (await box('diskMass')) === '400', 'a saved preset brings its settings back');
  await cmd('Page.addScriptToEvaluateOnNewDocument', { source: 'window.confirm = () => true' });

  const big = JSON.parse(await js(HEAVIEST));
  for (const type of ['mousePressed', 'mouseReleased']) await cmd('Input.dispatchMouseEvent', { type, x: big.x, y: big.y, button: 'left', clickCount: 1 });
  await wait(400);
  check((await text('#detail b')).startsWith(`#${big.id} `), 'clicking a body opens its details');
  const shares = await js('D.materials.reduce((a, m) => a + m.share, 0)');
  check(Math.abs(shares - 1) < 1e-9 && (await js('D.mergers')) > 0, 'materials add up and mergers are listed');
  check((await js("document.querySelectorAll('#detail svg path').length")) === 1, 'the growth chart is drawn');
  await js("document.querySelector('[data-s=impacts] [data-body]').click()"); await wait(300);
  check((await text('[data-s=summary]')).startsWith(`Merged into #${big.id}`), 'a merged body links back to the survivor');
  await cmd('Input.dispatchKeyEvent', { type: 'keyDown', key: 'Escape' }); await wait(100);
  check(await js("document.getElementById('detail').hidden"), 'Escape closes the details');

  await press('save'); await wait(600);
  const mergers = await js('F.diag.mergers');
  await cmd('Emulation.setDeviceMetricsOverride', { width: 390, height: 844, deviceScaleFactor: 1, mobile: true });
  await cmd('Page.reload'); await wait(1500);
  check((await text('#status')).startsWith('Loaded run at') && (await js('F.diag.mergers')) === mergers, 'the saved run comes back after a reload');
  check(await js("[...document.getElementById('preset').options].some(o => o.value === 'my:My <b>test</b>')"), 'saved presets survive a reload');
  await pick('my:My <b>test</b>'); await press('deletePreset');
  check(await js("![...document.getElementById('preset').options].some(o => o.value.startsWith('my:')) && document.getElementById('deletePreset').hidden"), 'a saved preset can be deleted');
  await js(tap(big.id)); await wait(400);
  check((await text('#detail b')).startsWith(`#${big.id} `) && (await js('D.mergers')) > 0, 'history survives the reload');
  check(await js("document.getElementById('detail').scrollWidth <= innerWidth"), 'the details fit a phone screen');
  // Auto mode: runs by itself, survives a reload, and starts a new system once this one has settled.
  await cmd('Emulation.clearDeviceMetricsOverride');
  await cmd('Page.navigate', { url: `http://127.0.0.1:${port}/?hold=1` }); await wait(1500);
  await press('auto'); await wait(1000);
  check((await js("document.getElementById('speed').disabled && F.playing")) && (await js('F.pace')) <= 0.1, 'auto mode plays at its own pace');
  await cmd('Page.reload'); await wait(1500);
  check(await js("document.getElementById('auto').checked && F.playing && F.pace !== null"), 'auto mode carries on after a reload');
  const button = JSON.parse(await js("JSON.stringify(document.getElementById('screen').getBoundingClientRect())"));
  for (const type of ['mousePressed', 'mouseReleased'])
    await cmd('Input.dispatchMouseEvent', { type, x: button.x + button.width / 2, y: button.y + button.height / 2, button: 'left', clickCount: 1 });
  await wait(800);
  check((await js("getComputedStyle(document.querySelector('aside')).display")) === 'none' && (await text('#caption')).startsWith('cycle 1'), 'full screen shows the system and a caption');
  await js('document.exitFullscreen()'); await wait(300);
  const before = await js('F.cfg.seed');
  await js("worker.postMessage({ type: 'snapshot', reason: 'checkpoint' })"); await wait(500);
  await js("worker.postMessage({ type: 'load', snapshot: { ...S, t: 40000 } })"); await wait(3000);
  check((await js('F.cfg.seed')) !== before && (await js('F.t')) < 1 && (await js('F.playing')), 'a settled system makes way for a new one');
  check((await text('#caption')).startsWith('cycle 2'), 'the cycle is counted');
  await press('auto'); await wait(300);
  check(await js("!document.getElementById('speed').disabled && F.pace === null"), 'auto mode switches off');
  // Gravity on the graphics card, worked out by Chrome's software stand-in: same shader, slower.
  await cmd('Page.navigate', { url: `http://127.0.0.1:${port}/tools/gpu-check.html?any=1&n=200&years=5&diskEarths=240&radiusInflation=500` });
  for (let i = 0; i < 120 && (await js('document.title')) !== 'done'; i++) await wait(500);
  const card = await text('#out'), off = [...card.matchAll(/([\d.e+-]+) \(largest\)/g)].map(q => +q[1]), end = JSON.parse(card.match(/\{.*\}/)?.[0] ?? '{}');
  check(off.length === 2 && off.every(q => q < 1e-4) && end.mergers > 0 && end.max_dE < 1e-6, `gravity on the graphics card agrees with the processor (${off.join(', ')}; ${end.mergers} mergers)`);
  check(errors.length === 0, `no page errors${errors.length ? `: ${errors.join(' | ')}` : ''}`);
} catch (e) {
  check(false, e.message);
} finally {
  browser.kill(); server.kill();
  await wait(300);
  rmSync(profile, { recursive: true, force: true });
}
process.exit(failures.length ? 1 : 0);
