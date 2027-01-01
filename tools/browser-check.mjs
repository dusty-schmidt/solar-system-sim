// Tries the page in headless Chrome or Chromium, together with the real engine: node tools/browser-check.mjs
// Needs Node 22+ and a built engine (cargo build --release in engine/). Set CHROME to the browser's path if it is not found,
// and ENGINE to try another copy of the engine.
import { spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, rmSync } from 'node:fs';
import { connect, createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { APP_VERSION } from '../page/version.js';

const engineFile = process.env.ENGINE ?? fileURLToPath(new URL('../engine/target/release/solar-engine', import.meta.url));
const chrome = process.env.CHROME ?? ['chromium', 'google-chrome-stable', 'google-chrome', 'chromium-browser'].find(b => spawnSync('which', [b]).status === 0);
if (!chrome) { console.error('No Chrome or Chromium found. Set CHROME=/path/to/browser.'); process.exit(1); }
if (!existsSync(engineFile)) { console.error('The engine is not built yet. Run: cd engine && cargo build --release'); process.exit(1); }

const port = 20000 + Math.floor(Math.random() * 20000), folder = mkdtempSync(join(tmpdir(), 'solar-sim-check-'));
const HERE = `http://127.0.0.1:${port}/`, AWAY = `http://127.0.0.1:${port + 3}/`; // the public port, as from a friend's phone
const TAILSCALE = `http://localhost:${port + 2}/`; // and as from the owner's phone
const startEngine = () => spawn(engineFile, [`--port=${port}`, `--public-port=${port + 3}`, `--data=${join(folder, 'data')}`, '--no-open', '--processor', '--threads=2'], { stdio: 'inherit' });
let engine = startEngine();
const browser = spawn(chrome, ['--headless=new', '--no-sandbox', '--enable-unsafe-swiftshader', `--remote-debugging-port=${port + 1}`, `--user-data-dir=${join(folder, 'browser')}`, '--window-size=1300,900', 'about:blank'], { stdio: 'ignore' });

// Stands in for `tailscale serve`: passes everything on, and adds who is asking to the start of each connection.
const tailscale = createServer(visitor => {
  const inside = connect(port, '127.0.0.1');
  visitor.once('data', first => {
    inside.write(first.toString('latin1').replace('\r\n', '\r\nX-Forwarded-For: 100.1.2.3\r\nTailscale-User-Login: someone@example.com\r\n'), 'latin1');
    visitor.pipe(inside);
  });
  inside.pipe(visitor);
  for (const [one, other] of [[visitor, inside], [inside, visitor]]) one.on('error', () => other.destroy()).on('close', () => other.destroy());
}).listen(port + 2, '127.0.0.1');

const wait = ms => new Promise(r => setTimeout(r, ms));
const failures = [], errors = [];
const check = (ok, what) => { console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); if (!ok) failures.push(what); };

// Runs in the page before its own code. Remembers the newest picture (F) and details (D), and answers yes to every question.
const SPY = `window.confirm = () => true; const parse = JSON.parse; JSON.parse = (...a) => {
  const m = parse(...a); if (m?.type === 'frame') { window.F = m; window.pictures = (window.pictures ?? 0) + 1; } if (m?.type === 'detail') window.D = m.detail; if (m?.type === 'presets') window.P = m.presets; if (m?.type === 'gallery') window.G = m.systems; return m; };`;

// One browser tab, controlled through Chrome's debugging connection.
async function openTab(url, phone = false) {
  const target = await (await fetch(`http://127.0.0.1:${port + 1}/json/new?about:blank`, { method: 'PUT' })).json();
  const socket = new WebSocket(target.webSocketDebuggerUrl), pending = new Map();
  await new Promise(r => { socket.onopen = r; });
  socket.onmessage = e => {
    const m = JSON.parse(e.data), text = JSON.stringify(m.params ?? '');
    if (m.id) pending.get(m.id)(m);
    else if (/ERR_CONNECTION_REFUSED|favicon/.test(text)) return; // the engine is stopped on purpose below
    else if (/CONTEXT_LOST_WEBGL/.test(text)) return; // can happen to any page, which then draws again: tried below
    else if (/GPU stall due to ReadPixels/.test(text)) return; // Chrome without a screen copies every drawing back from its imitated graphics chip
    else if (m.method === 'Runtime.exceptionThrown' || m.method === 'Log.entryAdded' || m.params?.type === 'error') errors.push(text.slice(0, 300));
  };
  let last = 0;
  const send = (method, params = {}) => new Promise(r => { pending.set(++last, r); socket.send(JSON.stringify({ id: last, method, params })); });
  const js = async expression => {
    const { result } = await send('Runtime.evaluate', { expression, awaitPromise: true });
    if (result.exceptionDetails) errors.push(`${expression.slice(0, 60)}: ${result.exceptionDetails.exception?.description ?? result.exceptionDetails.text}`);
    return result.result.value;
  };
  const tab = {
    send, js,
    text: sel => js(`document.querySelector(${JSON.stringify(sel)})?.innerText ?? ''`),
    press: id => js(`document.getElementById('${id}').click()`),
    type: (id, v) => js(`{ const q = document.getElementById('${id}'); q.value = ${JSON.stringify(v)}; q.dispatchEvent(new Event('input', { bubbles: true })); }`),
    choose: v => js(`{ const q = document.getElementById('preset'); q.value = ${JSON.stringify(v)}; q.dispatchEvent(new Event('change')); }`),
    value: id => js(`document.getElementById('${id}').value`),
    async until(condition, seconds = 10) { // checks ten times a second whether something has become true
      for (let i = 0; i < 10 * seconds; i++) { if (await js(`Boolean(${condition})`)) return true; await wait(100); }
      return false;
    },
    async click(x, y) { for (const type of ['mousePressed', 'mouseReleased']) await send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1 }); },
  };
  for (const domain of ['Runtime', 'Log', 'Page']) await send(`${domain}.enable`);
  await send('Page.addScriptToEvaluateOnNewDocument', { source: SPY });
  if (phone) await send('Emulation.setDeviceMetricsOverride', { width: 390, height: 844, deviceScaleFactor: 1, mobile: true });
  await send('Page.navigate', { url });
  await tab.until("window.F && document.getElementById('clock').textContent"); // a slow computer shows the first picture a while after it came in
  return tab;
}

try {
  for (let i = 0; i < 240; i++) { // up to a minute: cold starts on GitHub are slow
    try { await fetch(`http://127.0.0.1:${port + 1}/json`); await fetch(HERE); break; } catch { await wait(250); }
  }
  const main = await openTab(HERE);
  check((await main.text('#version')) === `v${APP_VERSION}` && (await main.js('F.n')) === 2500, 'a new run is ready');
  await main.type('speed', '0');
  check(await main.until("document.getElementById('speedv').innerText === '0.001 orbits' && document.getElementById('orbitTakes').textContent === 'An orbit takes 17 minutes.'"), 'at the slowest speed an orbit takes 17 minutes');
  await main.type('speed', '1'); await main.press('play');
  check(await main.until('F.playing && F.t >= 0.01', 20), 'a slow run still steps forward');

  // The engine has time to spare at this speed, but must not send more pictures than the page can draw.
  const perSecond = async () => { await main.js('window.pictures = 0'); await wait(2000); return (await main.js('window.pictures')) / 2; };
  const calm = await perSecond();
  check(calm > 10 && calm < 25, `about 20 pictures come in per second (${calm})`);
  await main.js(`{ const q = document.getElementById('speed'); let k = 0; window.moving = setInterval(() => { for (let i = 0; i < 8; i++) { q.value = k++ % 5; q.dispatchEvent(new Event('input', { bubbles: true })); } }, 4); }`);
  const moving = await perSecond();
  await main.js('clearInterval(moving)');
  check(moving > 10 && moving < 25, `also while the speed slider moves (${moving})`);

  // Presets: pick one, change it, save it under a name, find it again after a restart of the engine, delete it.
  await main.choose('quick-giants');
  check((await main.value('n')) === '300' && (await main.value('diskMass')) === '1201' && (await main.js('F.cfg.n')) === 2500, 'a preset fills in the settings and leaves the run alone');
  await main.choose('small');
  check((await main.value('sizeRange')) === '10' && (await main.text('#summary')).includes('the biggest 10x as heavy as the smallest'), 'the mix of sizes is one number');
  await main.choose('slower');
  check((await main.value('radiusInflation')) === '10' && (await main.text('#summary')).includes('10x too wide'), 'growth can be slowed down');
  await main.type('realSizeFrom', '50000');
  check((await main.text('#summary')).includes('real size from orbit 50,000'), 'bodies can shrink to their real size at the end');
  await main.choose('quick-giants');
  await main.type('pullsFrom', '0.1');
  check((await main.value('preset')) === 'custom', 'changed settings count as custom');
  await main.js("document.getElementById('presetName').value = 'My <b>test</b>'; document.getElementById('saveForm').requestSubmit()");
  check(await main.until("document.getElementById('preset').value === 'my:My <b>test</b>'"), 'settings can be saved as a preset');
  await main.press('restart'); await main.type('speed', '99');
  check(await main.until('F.cfg.n === 300 && F.diag.mergers > 20 && F.n < 300 && F.t > 20', 40), 'a run with a heavy disk plays, and bodies merge');
  await main.js("document.getElementById('speed').blur()");
  check(await main.until("document.getElementById('orbitTakes').textContent.startsWith('As fast as it can.') && F.actual < 100 && Math.abs(F.actual / F.fastest - 1) < 0.5"), 'the page shows the speed that is really reached');

  // A friend who comes in through the public port sees the same run, but cannot change it.
  const phone = await openTab(AWAY, true);
  check(await phone.until("document.body.classList.contains('watching') && F.cfg.n === 300 && F.t > 20"), "a friend's phone shows the same run");
  check(await phone.js("[...document.querySelectorAll('.control button, .control input, #viewOnly')].every(e => e.offsetParent === null)"), 'it has no controls, nor a switch for them');
  check((await main.js('G && Object.keys(P).length')) === 1 && await phone.js('window.P === undefined && window.G === undefined'), "and it is not told the owner's presets, nor what is in the gallery");
  await phone.js('window.pictures = 0'); await wait(2000);
  const few = (await phone.js('window.pictures')) / 2;
  check(few >= 2 && few <= 6, `it gets about 5 pictures per second, to spare mobile internet (${few})`);
  await phone.press('play'); await wait(500);
  check(await phone.js('F.playing'), 'the engine refuses its requests');
  await main.press('play');
  check(await phone.until('!F.playing'), 'pausing on the computer pauses it everywhere');

  // The owner's phone controls the run too, unless it is set to view only.
  const own = await openTab(TAILSCALE, true), hidden = "document.getElementById('play').offsetParent === null";
  check(await own.until("document.getElementById('play').offsetParent && document.getElementById('play').ariaLabel === 'Play'"), "the owner's phone has the controls");
  check(await own.js("document.documentElement.scrollWidth <= innerWidth && document.getElementById('menu').scrollWidth <= innerWidth"), 'and they fit on its screen');
  check(await own.js("{ const clock = document.getElementById('clock'), before = clock.innerText; clock.innerText = 'Orbit 1,234,567'; document.body.style.zoom = 1.4; const fits = clock.scrollWidth <= clock.clientWidth && clock.getBoundingClientRect().right <= document.getElementById('icons').getBoundingClientRect().left; document.body.style.zoom = ''; clock.innerText = before; fits; }"), 'a large number of orbits does not end up behind the buttons, also with large letters');
  check(await own.js("{ const slider = document.getElementById('speed'), away = !slider.checkVisibility(); document.querySelector('[data-opens=speedBox]').click(); const r = document.querySelector('.popup').getBoundingClientRect(); const fits = r.left >= 0 && r.right <= innerWidth && slider.checkVisibility(); document.querySelector('[data-opens=speedBox]').click(); away && fits && !slider.checkVisibility(); }"), 'the speed slider is tucked away, and fits when it is opened');
  // The layout for phones: every tab opens its own sheet, and the sky ends where the sheet begins.
  check(await own.js(`(async () => {
    const parts = ['speedBox', 'planets', 'events', 'sizes', 'menu'], shown = () => parts.filter(id => document.getElementById(id).checkVisibility()), good = [];
    // Its heading alone is 43 high, and one line of text, such as when there is no news yet, adds about 18.
    for (const id of parts) {
      document.querySelector('[data-opens=' + id + ']').click();
      const sheet = document.getElementById(id).getBoundingClientRect(), sky = document.getElementById('sky').getBoundingClientRect(), bar = document.querySelector('#tabs button').getBoundingClientRect();
      good.push(shown().every(other => other === id) && sheet.height > 50 && sheet.height < 0.7 * innerHeight && sheet.left === 0 && sheet.right === innerWidth && Math.abs(sheet.top - sky.bottom) < 1 && Math.abs(sheet.bottom - bar.top) < 1);
    }
    document.querySelector('[data-opens=menu]').click();
    // A sheet is only as high as its contents: with many planets it reaches its limit, with one it is lower.
    const rows = document.getElementById('planetRows'), row = () => { const b = document.createElement('button'); b.textContent = '#0'; return b; };
    document.querySelector('[data-opens=planets]').click();
    const heights = []; for (const many of [1, 60]) { rows.replaceChildren(...Array.from({ length: many }, row)); heights.push(document.getElementById('planets').offsetHeight); }
    rows.replaceChildren(); document.querySelector('[data-opens=planets]').click();
    good.push(heights[0] < 0.3 * innerHeight && heights[1] > 0.4 * innerHeight && heights[1] < 0.5 * innerHeight);
    return good.every(Boolean) && shown().length === 0 && document.body.scrollWidth <= innerWidth && [...document.querySelectorAll('#tabs button')].every(b => b.scrollWidth <= b.clientWidth); })()`), 'on a phone each tab opens one sheet under the sky, no higher than it needs to be');
  await own.press('menuButton');
  check(await own.js("[...document.querySelectorAll('#menu > details')].every(e => { e.open = true; const m = document.getElementById('menu'); return m.offsetParent === null && m.offsetHeight > 0 && m.scrollWidth <= innerWidth && document.querySelectorAll('#menu > details[open]').length === 1; })"), 'the menu fits on it too, with one section open at a time');
  await own.press('menuButton');
  check(await own.js("document.getElementById('menu').hidden"), 'and closes again');
  await main.type('n', '77');
  await own.press('play');
  check(await main.until('F.playing') && await own.until("document.getElementById('play').ariaLabel === 'Pause'"), 'its Play button starts the run for everyone');
  await own.type('speed', '3');
  await main.send('Page.bringToFront'); // a tab in the background does not draw
  check(await main.until("document.getElementById('speedv').innerText === '0.02 orbits'"), 'its speed slider works, and the computer shows the new speed');
  await own.send('Page.bringToFront');
  await own.press('viewOnly');
  check(await own.js(hidden) && !(await main.js(hidden)), 'view only hides the controls there and nowhere else');
  await own.send('Page.reload'); await wait(500); await own.until('window.F');
  check(await own.js(hidden), 'it is remembered');
  await own.press('viewOnly');
  check(!(await own.js(hidden)), 'and can be switched off');
  const seed = await main.js('F.cfg.seed');
  await own.choose('quick-giants'); await own.type('pullsFrom', '0.1'); await own.type('seed', String(seed + 1));
  await own.type('dragStrength', '0'); // The gas brakes nothing, so planets hardly ever catch moons. The checks below need one without.
  await own.press('restart');
  await main.send('Page.bringToFront');
  check(await main.until(`F.cfg.seed === ${seed + 1}`) && await main.js("new Promise(r => requestAnimationFrame(() => requestAnimationFrame(() => r(true))))") && (await main.value('n')) === '77', 'a run started there leaves the settings being typed on the computer alone');
  await main.type('speed', '99');
  check(await main.until('F.diag.mergers > 20 && F.n < 300 && F.t > 20 && F.diag.planets.some(p => !p.moons.length)', 40), 'and that run plays, until there is a planet to look at below');
  await main.js("document.getElementById('speed').blur()");
  await own.press('play');
  check(await main.until('!F.playing'), 'the phone can pause it as well');

  // The graphics chip can be taken away, also while the run is paused.
  await main.send('Page.bringToFront');
  await main.js(`{ const gl = document.getElementById('view').getContext('webgl'), chip = gl.getExtension('WEBGL_lose_context'), draw = gl.drawElements;
    gl.drawElements = function (...a) { draw.apply(this, a); window.drewAgain ||= this.getError() === 0 && a[1] > 100; };
    chip.loseContext(); setTimeout(() => chip.restoreContext(), 200); }`);
  check(await main.until('window.drewAgain'), 'after losing the graphics chip the page draws again');

  // What floats over the sky, and the numbers in the menu.
  check(await main.js("document.getElementById('clock').innerText === `Orbit ${Math.floor(F.t * Math.sqrt(F.cfg.starMass)).toLocaleString('en')}` && document.getElementById('counts').innerText.startsWith(`${F.n}\\u00a0bodies`)"), 'the clock and the number of bodies float over the sky');
  check(await main.js("import('/js/clock.js').then(({ toOrbits, toYears, orbitNumber }) => toOrbits(100, 1) === 100 && toOrbits(100, 0.25) === 50 && toYears(50, 0.25) === 100 && orbitNumber(1000, 4) === '2,000')"), 'around a heavier star an orbit takes less time');
  check(await main.js("[...document.querySelectorAll('#sizes tbody tr')].reduce((a, r) => a + Number(r.cells[1].textContent.replaceAll(',', '')), 0) === F.n && Math.abs([...document.querySelectorAll('#sizes tbody i')].reduce((a, i) => a + parseFloat(i.style.width), 0) - 100) < 0.01"), 'every body is in one of the sizes, and their shares of the mass add up');
  await main.press('menuButton'); await main.js("document.getElementById('numbersSection').open = true");
  check(await main.until("[...document.querySelectorAll('#numbers tr')].some(r => r.innerText.startsWith('merged') && Number(r.cells[1].innerText) === F.diag.mergers)"), 'all numbers are in the menu, also during a pause');
  check(await main.js("['iron', 'silicon', 'magnesium', 'carbon', 'oxygen'].every(name => [...document.querySelectorAll('#numbers tr')].some(r => r.cells[0].innerText === name && Number(r.cells[1].innerText) > 0))"), 'and so is what the system is made of');
  check(await main.js("import('/js/makeup.js').then(({ makeup }) => { const usual = { iron: 1, silicon: 1, magnesium: 1, carbon: 1, oxygen: 1, iceFraction: 0.33 }; return makeup(usual) === '' && makeup({ ...usual, iron: 2, iceFraction: 0.1 }) === 'large metal cores, little ice'; })"), 'an unusual mix is put into words');

  // Names appear only in the planets view.
  const named = `(() => { const names = document.getElementById('names'), copy = new OffscreenCanvas(names.width, names.height).getContext('2d');
    copy.drawImage(names, 0, 0); return copy.getImageData(0, 0, names.width, names.height).data.some(v => v); })()`;
  check(!(await main.js(named)), 'planets have no names at first');
  await main.press('planetsView');
  check(await main.until(named), 'the planets view names them');
  await main.press('planetsView');
  check(await main.until(`!${named}`), 'and they go away again');

  // The list of planets: choosing one there, following it, and going back.
  // One without moons: the view of a planet with moons shows those too, from farther away.
  const planet = await main.js('F.diag.planets.find(p => !p.moons.length)?.id');
  // Found by its name, because planets can change places in the list while the run plays.
  const row = `[...document.querySelectorAll('#planetRows button')].find(b => b.querySelector('.name').textContent === '#${planet}')`;
  check(await main.js("F.diag.planets.length > 0 && document.querySelectorAll('#planetRows button').length === F.diag.planets.length"), 'every planet is in the list');
  await main.js(`${row}.click()`);
  check(await main.until(`document.querySelector('#detail b').innerText.startsWith('#${planet} ') && ${row}.ariaPressed === 'true' && ${named}`), 'a click in the list opens the details of that planet and marks it in the sky');
  check(await main.js(`import('/js/labels.js').then(({ highlighted }) => { const f = { ...F, id: [${planet}] }, lit = highlighted(f, { selected: ${planet}, planets: false }); return lit.has(${planet}) && lit.size < F.n && highlighted(f, { selected: null, planets: false }) === null; })`), 'only that planet stands out from the rest');
  // Where the red ring around the chosen planet is, compared with the middle of the sky, in pixels.
  const offCentre = `(() => { const names = document.getElementById('names'), copy = new OffscreenCanvas(names.width, names.height).getContext('2d');
    copy.drawImage(names, 0, 0); const { data } = copy.getImageData(0, 0, names.width, names.height), xs = [], ys = [];
    for (let i = 0; i < data.length; i += 4) if (data[i] > 200 && data[i + 1] < 120 && data[i + 3] > 200) { xs.push(i / 4 % names.width); ys.push(Math.floor(i / 4 / names.width)); }
    return !xs.length ? Infinity : Math.hypot((Math.min(...xs) + Math.max(...xs) - names.width) / 2, (Math.min(...ys) + Math.max(...ys) - names.height) / 2); })()`;
  // A click in the list flies to the planet. From that close it needs no ring, and its name stands to the right of a large disk.
  const lookedAt = `(() => { const names = document.getElementById('names'), copy = new OffscreenCanvas(names.width, names.height).getContext('2d');
    copy.drawImage(names, 0, 0); const { data } = copy.getImageData(0, 0, names.width, names.height), xs = [], ys = [];
    for (let i = 0; i < data.length; i += 4) if (data[i + 3] > 200) { xs.push(i / 4 % names.width); ys.push(Math.floor(i / 4 / names.width)); }
    const right = Math.min(...xs) - names.width / 2, down = (Math.min(...ys) + Math.max(...ys) - names.height) / 2;
    return right > 40 && right < 160 && Math.abs(down) < 15; })()`;
  check(await main.until(lookedAt), 'and flies to it, close enough to look at');
  const year = await main.js('F.t');
  // Slowly, and not for long: in more time the planet could still catch a moon, whose orbit is then drawn as well.
  await main.type('speed', '8'); // an orbit per second
  await main.press('play'); await main.until(`F.t > ${year} + 0.2`); await main.press('play'); await main.until('!F.playing');
  await main.type('speed', '99'); await main.js("document.getElementById('speed').blur()");
  check(await main.until(lookedAt), 'where it stays in the middle while it goes around the star');
  await main.js("document.querySelector('#detail .close').click()"); await wait(1500);
  check(await main.js(`document.getElementById('detail').hidden && !document.getElementById('reopen').hidden && ${lookedAt}`), 'closing its details stays with the planet');
  await main.press('reopen');
  check(await main.js("!document.getElementById('detail').hidden && document.getElementById('reopen').hidden"), 'and the button with its name brings them back');
  await main.press('whole');
  check(await main.until(`document.getElementById('whole').hidden && ${offCentre} > 5`), 'one button brings the whole system back');
  await main.js("document.querySelector('#detail .follow').click()");
  check(await main.until(`${offCentre} < 3`), 'Follow keeps it in the middle without going closer');
  await main.js("document.querySelector('#detail .close').click()"); await main.press('whole');
  check(await main.until(`document.getElementById('reopen').hidden && document.getElementById('detail').hidden && document.getElementById('whole').hidden && !${named}`), 'with its details closed, that button also lets go of the planet');
  // A young system has dozens of planets. Copies of a row make a long list here.
  check(await main.js(`{ const rows = document.getElementById('planetRows'), copies = Array.from({ length: 60 }, () => rows.appendChild(${row}.cloneNode(true)));
    const fits = rows.scrollHeight > rows.clientHeight && document.getElementById('planets').getBoundingClientRect().bottom >= rows.getBoundingClientRect().bottom && rows.getBoundingClientRect().bottom < document.getElementById('events').getBoundingClientRect().top;
    copies.forEach(copy => copy.remove()); fits; }`), 'a long list of planets scrolls and stays clear of the news');
  // Moons take long to catch, so this one is made up: its orbit appears only from close by.
  check(await main.js(`Promise.all([import('/js/labels.js'), import('/js/camera.js')]).then(([{ drawLabels }, { Camera }]) => {
    const f = { id: [1, 2], m: [9, 1], pos: [0, 0, 0.01, 0], diag: { planets: [{ id: 1, moons: [{ id: 2, a: 0.01, e: 0, nearest: 0 }] }] } };
    const drawn = scale => { const g = new OffscreenCanvas(200, 200).getContext('2d'), camera = new Camera({ clientWidth: 200, clientHeight: 200 }); camera.scale = scale;
      drawLabels(g, f, { camera, selected: null, planets: false }, 200, 200, () => 5, null); return g.getImageData(100, 100 - 0.01 * scale - 1, 1, 3).data.some(v => v); };
    return drawn(5000) && !drawn(100); })`), 'the orbits of moons show up once the view is close enough');

  // Nor does every run make a moon by an impact in time. Seen from above, this one's orbit is half as wide as it is long, and the moon passes behind the planet.
  check(await main.js(`Promise.all([import('/js/labels.js'), import('/js/camera.js')]).then(([{ drawLabels }, { Camera }]) => {
    const seen = (angle, x, y) => { const g = new OffscreenCanvas(200, 200).getContext('2d'), camera = new Camera({ clientWidth: 200, clientHeight: 200 }); camera.scale = 8000;
      const moon = { id: null, made: 5, mass: 0.02, a: 0.01, e: 0, nearest: 0, height: 0.5, along: 0, angle };
      const f = { id: [1], m: [3], pos: [0, 0], diag: { planets: [{ id: 1, mass: 3, moons: [moon] }] } };
      drawLabels(g, f, { camera, selected: null, planets: false }, 200, 200, () => 45, null); return g.getImageData(x, y, 1, 1).data[3] === 255; };
    return seen(0, 180, 100) && seen(Math.PI / 2, 100, 60) && !seen(-Math.PI / 2, 100, 140); })`), 'a moon made by an impact goes round its planet, and behind it');

  // The gas: bright near the star, dark in a gap, gone when there is none, and gathered around a planet.
  check(await main.js(`Promise.all([import('/js/renderer.js'), import('/js/camera.js')]).then(([{ Renderer }, { Camera }]) => {
    const canvas = document.createElement('canvas'), size = { clientWidth: 200, clientHeight: 200 }; canvas.width = canvas.height = 200;
    const { gas, gl } = new Renderer(canvas, document.createElement('canvas'), () => {}), camera = new Camera(size); camera.scale = 5;
    const bright = (left, x) => { // at x AU from the star, with this part of the gas left, a gap from 8 to 12 AU and a planet at 10
      const amounts = Float32Array.from({ length: 64 }, (_, k) => { const r = 0.05 * 400 ** (k / 63); return r > 8 && r < 12 ? 0 : left * 400 / r; });
      const f = { id: [1], pos: [0, 10], cfg: { iceLine: 2.7, rIn: 0.05 }, gasAt: { star: { from: 0.05, to: 20, rings: 64, amounts }, planets: [{ id: 1, from: 0.01, to: 1, rings: 4, amounts: Float32Array.of(1e6, 1e5, 1e4, 0) }] } };
      gl.clear(gl.COLOR_BUFFER_BIT); gas.draw(f, camera, [0.05, 0.05], 200);
      const pixel = new Uint8Array(4); gl.readPixels(100 + (x === 'planet' ? 0 : 5 * x), x === 'planet' ? 150 : 100, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixel); return pixel[0] + pixel[1] + pixel[2]; };
    const sky = bright(0, 5), good = bright(1, 5) > bright(1, 15) && bright(1, 15) > sky + 20 && bright(0.01, 5) < bright(1, 5) && Math.abs(bright(1, 10) - sky) < 4 && bright(1, 'planet') > sky + 20;
    gl.getExtension('WEBGL_lose_context').loseContext(); return good; })`), 'gas is bright near the star, fades, leaves gaps, and gathers around a planet');

  // The details of a body.
  await main.js("document.getElementById('settings').open = false");
  // The page shows bodies near the star farther out than they are, so it is asked where this one is shown.
  const heaviest = `import('/js/star.js').then(({ stretched }) => { const v = document.getElementById('view'), s = Math.min(v.clientWidth, v.clientHeight) / (2.6 * F.cfg.rOut), shown = stretched({ ...F, id: E.bodies.id, pos: E.pos }, s, Math.min(v.clientWidth, v.clientHeight));
    const all = [...window.E.bodies.m.keys()].map(i => ({ id: E.bodies.id[i], m: E.bodies.m[i], x: v.clientWidth / 2 + shown.pos[2 * i] * s, y: v.clientHeight / 2 - shown.pos[2 * i + 1] * s }));
    return JSON.stringify(all.sort((a, b) => b.m - a.m)[0]); })`;
  const near = `import('/js/star.js').then(({ shownAt, stretched, starRadius }) => {
    const f = { cfg: { rIn: 0.05 }, id: [1, 2, 3, 4], pos: [0.05, 0, 0.051, 0, 0, 0.2, 30, 0], diag: { planets: [{ id: 1, moons: [{ id: 2 }] }] } };
    return [5, 40, 400, 4000].every(scale => { const { pos } = stretched(f, scale, 400), star = starRadius(0.05, scale, 400) / scale;
      return pos[0] > 1.4 * star && pos[5] > pos[0] && Math.abs(pos[2] - pos[0] - 0.001) < 1e-6 && Math.abs(pos[6] / 30 - 1) < 0.01 && [0, 1, 2, 3].every(i => Math.hypot(pos[2 * i] - shownAt(f, i, scale, 400)[0], pos[2 * i + 1] - shownAt(f, i, scale, 400)[1]) < 1e-5); }); })`;
  // 30 pictures a second at a quarter of a year per second: a body at 0.05 AU gets three quarters of a round further from one to the next.
  const forwards = `import('/js/whirl.js').then(({ Whirl }) => {
    const whirl = new Whirl(), orbits = [0.05, 0.06, 1], id = [1, 2, 3], angles = [];
    let year = 0, now = 0, good = true;
    const step = (speed, playing = true) => { year += speed / 30; now += 1000 / 30;
      const pos = orbits.flatMap(a => { const angle = 2 * Math.PI * year / a ** 1.5; return [a * Math.cos(angle), a * Math.sin(angle)]; });
      const seen = whirl.at({ id, pos, shown: year, playing, cfg: { seed: 1, starMass: 1 }, diag: { planets: [] } }, now).pos;
      return id.map((_, i) => ({ angle: Math.atan2(seen[2 * i + 1], seen[2 * i]), off: Math.hypot(seen[2 * i] - pos[2 * i], seen[2 * i + 1] - pos[2 * i + 1]), r: Math.hypot(seen[2 * i], seen[2 * i + 1]) })); };
    const turned = (a, b) => (b - a + 4 * Math.PI) % (2 * Math.PI);
    step(0.25);
    let before = step(0.25);
    for (let k = 0; k < 90; k++) { const after = step(0.25), [a, b] = [0, 1].map(i => turned(before[i].angle, after[i].angle));
      good &&= a > b - 1e-3 && b > 0.1 && a < 0.8 && after[2].off < 1e-6 && Math.abs(after[0].r - 0.05) < 1e-4; before = after; }
    for (let k = 0; k < 90; k++) { const after = step(0.002); good &&= [0, 1].every(i => turned(before[i].angle, after[i].angle) < 0.8); before = after; }
    good &&= before.every(body => body.off < 1e-6); // caught up
    for (let k = 0; k < 9; k++) step(0.25);
    return good && step(0.25, false).every(body => body.off < 1e-6); })`;
  check(await main.js(forwards), 'bodies too fast for the eye go round forwards, and are in their real places when it is slow or paused');
  check(await main.js(near), 'at every zoom bodies near the star are shown clear of it, in the right order, and moons stay with their planet');
  // Ask the engine directly for a picture, to know where the bodies are.
  const peek = `new Promise(done => { import('/js/engine.js').then(({ Engine }) => { const none = () => {};
    const link = new Engine({ hello: none, lost: none, presets: none, gallery: none, detail: none, error: none, frame: f => { window.E = { bodies: f, pos: f.pos }; link.on.frame = none; link.socket.onclose = none; link.socket.close(); done(); } }); }); })`;
  // A browser does not redraw a page in the background. After a few redraws the bodies are where the newest picture has them, and can be clicked.
  const drawnAgain = 'new Promise(done => { let left = 5; const next = () => left-- ? requestAnimationFrame(next) : done(); next(); })';
  for (const [tab, name] of [[main, 'the computer'], [phone, 'a phone']]) {
    await tab.send('Page.bringToFront');
    await tab.js(drawnAgain);
    await tab.js(peek);
    const big = JSON.parse(await tab.js(heaviest));
    check(await tab.js('E.bodies.origin.length === E.bodies.m.length && E.bodies.origin.every(d => d >= F.cfg.rIn && d <= F.cfg.rOut * F.cfg.blur)'), 'every body has a place where it formed, for its colour');
    check(await tab.js("['glow', 'temperature', 'air', 'sea', 'ice'].every(k => E.bodies[k].length === E.bodies.m.length) && E.bodies.glow.some(v => v > 0)"), 'the engine tells how hot bodies are and what their surface is like');
    await tab.click(big.x, big.y);
    check(await tab.until(`!document.getElementById('detail').hidden && document.querySelector('#detail b').innerText.startsWith('#${big.id} ')`), `clicking a body on ${name} opens its details`);
    check(await tab.js("document.getElementById('menuButton').click(); const away = document.getElementById('detail').offsetHeight === 0; document.getElementById('menuButton').click(); away && document.getElementById('detail').offsetHeight > 0"), 'the menu goes before them, and they come back');
    check(await tab.js('Math.abs(D.materials.reduce((a, m) => a + m.share, 0) - 1) < 1e-9 && D.mergers > 0'), 'materials add up and mergers are listed');
    check(await tab.js("document.getElementById('detail').scrollWidth <= innerWidth && document.querySelectorAll('#detail svg path').length === 1"), 'the growth chart is drawn and everything fits');
    check(await tab.js("!!D.turning.unknown === !document.querySelector('[data-s=summary] .tiles').innerText.includes('One turn') && (D.turning.unknown || D.turning.days > 0.04)"), 'and how it turns, if that is known');
    // Catching a moon and breaking a body take long, so these are made up.
    check(await tab.js(`import('/js/detail.js').then(({ DetailWindow }) => {
      const box = document.createElement('div'), moon = { id: 7, mass: 0.02, a: 0.01, e: 0.2, nearest: 1, days: 9, x: 0.008, y: 0, backwards: true, since: 40 }, made = { ...moon, id: null, made: 12, height: -0.5, along: 1, angle: 2 };
      new DetailWindow(box, document.createElement('button'), { onClose() {}, onSelect() {} }).show({ ...D, moons: [moon, made], moonOf: moon, pieceOf: { id: 9, t: 12 }, breaks: 2 }, 1);
      return box.querySelectorAll('[data-s=moons] ellipse').length === 2 && /impact at orbit 12 became this moon/.test(box.textContent) && /9, backwards/.test(box.textContent) && /Moon of #7/.test(box.textContent) && /A piece of #9/.test(box.textContent) && /broke off 2 times/.test(box.textContent) && !/NaN|undefined/.test(box.innerHTML); })`), 'moons are drawn and listed, and a piece says where it came from');
    await tab.js("document.querySelector('[data-s=impacts] [data-body]').click()");
    check(await tab.until(`document.querySelector('[data-s=summary]').innerText.startsWith('Merged into #${big.id}')`), 'a merged body links back to the survivor');
    await tab.js("document.querySelector('#detail .close').click()");
    check(await tab.js("document.getElementById('detail').hidden"), 'the details can be closed');
  }

  await main.send('Page.bringToFront');
  // Everything survives a restart of the engine, and the pages connect again by themselves.
  const before = await main.js('JSON.stringify([F.t, F.n, F.diag.mergers])');
  engine.kill('SIGTERM'); await new Promise(r => engine.on('exit', r));
  check(await main.until("document.getElementById('status').innerText.startsWith('No connection')"), 'the page says when the engine is gone');
  await main.js("F = null; const load = window.fetch; window.fetch = (name, ...rest) => name === 'version.js' ? Promise.resolve(new Response(\"export const APP_VERSION = '99.0.0';\")) : load(name, ...rest)");
  engine = startEngine();
  check((await main.until('F')) && (await main.js('JSON.stringify([F.t, F.n, F.diag.mergers])')) === before, 'the run comes back after a restart');
  check(await main.until("document.getElementById('update').offsetHeight > 0 && document.getElementById('update').innerText === 'Refresh for v99.0.0'"), 'a page from before an update offers to refresh');
  await main.press('update'); await wait(500);
  check((await main.until('window.F')) && await main.js("document.getElementById('update').hidden"), 'and is the new page after that');
  check(await phone.until(`F.t === ${JSON.parse(before)[0]}`), 'the phone connects again too');
  await main.choose('my:My <b>test</b>');
  check((await main.value('n')) === '300' && (await main.value('pullsFrom')) === '0.1', 'so do saved presets');
  await main.press('deletePreset');
  check(await main.until("![...document.getElementById('preset').options].some(o => o.value.startsWith('my:'))"), 'a saved preset can be deleted');

  // A run saved to a file and loaded again.
  await main.js("URL.createObjectURL = blob => { window.saved = blob.text(); return '#'; }"); await main.press('export');
  check(await main.until('window.saved'), 'a run can be saved to a file');
  // A new system with a drawn star and disk, and the same one once more.
  const system = 'JSON.stringify([F.cfg.starMass, F.cfg.diskMass, F.cfg.rOut, F.cfg.gasDiskMass, F.cfg.gasTau, F.cfg.seed])';
  await main.choose('random'); await main.type('n', '200');
  check(await main.js("document.getElementById('starMass').disabled && !document.getElementById('n').disabled"), 'a random system leaves the star to chance, but not the number of bodies');
  await main.press('restart');
  // The page shows a new run a moment after it has come in. Until then "This system again" would still be the one before.
  await main.until("F.cfg.n === 200 && Math.abs(document.getElementById('starMass').value / F.cfg.starMass - 1) < 1e-5");
  const drawn = await main.js(system);
  check(await main.js('F.cfg.starMass !== 1 && F.cfg.rOut !== 12') && (await main.value('preset')) === 'random', `its star and disk are drawn (${drawn})`);
  await main.choose('again'); await main.js('F = null'); await main.press('restart'); await main.until('F');
  check((await main.js(system)) === drawn, 'the same system can be started again');
  check((await main.value('preset')) === 'again', 'and it stays chosen');
  await main.type('diskMass', '900'); await main.press('restart'); await main.until('Math.abs(F.cfg.diskMass / F.cfg.starMass - 9e-4) < 1e-7');
  check(await main.js(`F.cfg.rOut === ${JSON.parse(drawn)[2]} && Math.abs(F.cfg.gasDiskMass / F.cfg.diskMass - 100) < 1e-6`), 'or with one change');
  await main.choose('default'); await main.press('restart'); await main.until('F.cfg.pullsFrom === 0 && F.cfg.rOut === 12');
  await main.js(`saved.then(text => { const files = new DataTransfer(); files.items.add(new File([text], 'run.json'));
    const box = document.getElementById('import'); box.files = files.files; box.dispatchEvent(new Event('change')); })`);
  check((await main.until('F.cfg.pullsFrom > 0')) && (await main.js('JSON.stringify([F.t, F.n, F.diag.mergers])')) === before, 'and loaded again');

  // The gallery: keep this system, start another one, and go back.
  await main.press('keep');
  check(await main.until("document.querySelectorAll('.kept').length === 1") && await main.js("document.querySelectorAll('.kept svg circle').length === 1 + F.diag.planets.filter(p => p.a !== null).length && document.querySelector('.kept .open').innerText.includes('kept by hand') && !/NaN|undefined/.test(document.querySelector('.kept').innerHTML)"), 'a system can be kept in the gallery, with a picture of its planets');
  await main.choose('default'); await main.press('restart'); await main.until('F.cfg.pullsFrom === 0');
  await main.js("document.querySelector('.kept .open').click()");
  check(await main.until(`F.cfg.pullsFrom > 0 && F.playing && F.speed === 0.5 && F.t >= ${JSON.parse(before)[0]}`), 'opened again it goes on from there, slowly enough to watch');
  await main.js("document.querySelector('.kept .delete').click()");
  check(await main.until("document.getElementById('kept').innerText === 'Nothing yet.'"), 'and it can be deleted');

  await main.press('auto');
  check(await main.until("document.getElementById('speed').disabled && F.playing && F.pace === 1000 && F.actual > 1"), 'auto mode plays at its own pace');
  const button = JSON.parse(await main.js("{ const b = document.getElementById('screen'); JSON.stringify(b.getBoundingClientRect()) }"));
  await main.click(button.x + button.width / 2, button.y + button.height / 2);
  check(await main.until("['pace', 'menuButton', 'about', 'planets', 'events', 'sizes'].every(id => getComputedStyle(document.getElementById(id)).display === 'none') && document.getElementById('caption').innerText.startsWith('cycle 1') && document.getElementById('clock').offsetHeight > 0"), 'full screen shows the system, the clock and a caption');
  await main.press('screen');
  check(await main.until("!document.fullscreenElement && document.getElementById('pace').offsetHeight > 0"), 'the same button leaves full screen');
  await main.press('auto');
  check(await main.until("!document.getElementById('speed').disabled && F.pace === null"), 'auto mode switches off');
  check(errors.length === 0, `no page errors${errors.length ? `: ${errors.join(' | ')}` : ''}`);
} catch (e) {
  check(false, e.stack);
} finally {
  browser.kill(); engine.kill('SIGTERM'); tailscale.close();
  await wait(500);
  rmSync(folder, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 }); // Windows lets go of the files a little later
}
process.exit(failures.length ? 1 : 0);
