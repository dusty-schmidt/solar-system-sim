// Everything that is written on the page about the run: the few lines that float over the sky, and "All numbers" in the menu.
import { APP_VERSION } from '../version.js';
import { EARTH, SETTINGS, earths } from './settings.js';

const $ = id => document.getElementById(id);

// Speeds are simulated years per second. The slider has these steps, in days, turned into years.
const DAYS = 365.25;
export const STEPS = [0.25, 1, 3, 7, 14, DAYS / 12, DAYS / 4, DAYS / 2, ...[1, 2, 5, 10, 20, 50, 100].map(years => years * DAYS)].map(days => days / DAYS);
export const FULL_SPEED = 1000; // no computer gets there, so it means: as fast as possible

const count = (n, one, many = `${one}s`) => `${n.toLocaleString('en')} ${n === 1 ? one : many}`;
const amount = (v, unit) => count(+v.toPrecision(2), unit);
const span = years => { // 0.25 is '3 months'
  const days = years * DAYS;
  return days < 0.95 ? amount(24 * days, 'hour') : days < 28 ? amount(days, 'day') : years < 0.95 ? amount(12 * years, 'month') : amount(years, 'year');
};
const lasts = seconds => seconds < 90 ? amount(seconds, 'second') : amount(seconds / 60, 'minute');

// f is the newest picture from the engine; drawn says how smoothly this device draws, or is null on the computer of the engine.
export function showReadouts(f, drawn) {
  showSpeed(f);
  if (f.m !== weighed) weigh(f); // masses change only when something happens
  showNow(f);
  showNews(f.events);
  if (!$('menu').hidden && $('numbersSection').open) showNumbers(f, drawn);
}

function showSpeed(f) {
  const full = f.pace === null && f.speed >= FULL_SPEED, speed = full && !f.playing ? f.fastest : f.actual;
  $('speedv').textContent = span(speed) + (full ? ' (full speed)' : '');
  $('yearTakes').textContent = [speed < 0.95 && `A year takes ${lasts(1 / speed)}.`, !full && speed < 0.9 * (f.pace ?? f.speed) && 'It cannot go faster now.'].filter(Boolean).join(' ');
}

function showNow(f) {
  const { giants, moons, largestEarth } = f.diag, solids = earths(f.cfg.diskMass), usual = earths(SETTINGS.diskMass.default);
  $('year').textContent = `Year ${Math.floor(f.t).toLocaleString('en')}`;
  $('counts').textContent = [count(f.n, 'body', 'bodies'), planets > 0 && count(planets, 'planet') + (giants > 0 ? ` (${count(giants, 'giant')})` : ''), moons > 0 && count(moons, 'moon'),
    `heaviest ${+largestEarth.toPrecision(2)} x Earth`].filter(Boolean).map(part => part.replaceAll(' ', '\u00a0')).join('\u00a0\u00b7 '); // lines break only between the parts
  $('boost').hidden = solids <= 1.01 * usual;
  $('boost').textContent = `Boosted: ${solids} Earth masses of solids (usual ${usual})`;
  // Takes the place of the speed bar where that is hidden: in full screen, and on devices that only watch.
  $('caption').textContent = [f.pace !== null && `cycle ${f.cycle}`, `${+f.cfg.starMass.toPrecision(2)} x Sun`, `${solids} Earth masses of solids`,
    !f.playing ? 'paused' : `${span(f.actual)} per second`, `v${APP_VERSION}`].filter(Boolean).join('  \u00b7  ');
}

// The newest event is always there; the ones before it unfold.
function showNews(events) {
  const [newest, ...older] = events.map(e => `year ${e.t.toFixed(0)}: ${e.text}`).reverse();
  $('events').firstElementChild.textContent = newest ?? 'Nothing big has happened yet';
  $('log').textContent = older.join('\n');
}

// "Where the mass is": at the start nearly all of it is in small bodies, at the end in a few planets. Bounds in Earth masses.
const SIZES = [['lighter than the Moon', 0.0123], ['Moon to Mars', 0.107], ['Mars to Earth', 1], ['Earth to Neptune', 17.1], ['heavier than Neptune', Infinity]];
let weighed = null, planets = 0;
function weigh(f) {
  weighed = f.m; planets = 0;
  const groups = SIZES.map(() => ({ bodies: 0, mass: 0 }));
  let all = 0;
  for (const m of f.m) {
    const group = groups[SIZES.findIndex(([, below]) => m / EARTH < below)];
    group.bodies++; group.mass += m; all += m;
    if (m >= f.planet) planets++;
  }
  $('sizes').querySelector('tbody').replaceChildren(...groups.map(({ bodies, mass }, k) => {
    const share = all && mass / all, bar = document.createElement('i');
    bar.style.width = `${100 * share}%`;
    return row(SIZES[k][0], bodies.toLocaleString('en'), bar, share > 0 && share < 0.01 ? '<1%' : `${Math.round(100 * share)}%`);
  }));
}
function row(...cells) {
  const tr = document.createElement('tr');
  for (const cell of cells) tr.insertCell().append(cell);
  return tr;
}

function showNumbers(f, drawn) {
  const d = f.diag, earth = mass => `${(+(mass / EARTH).toPrecision(3)).toLocaleString('en')} Earths`;
  const groups = {
    'What became of them': [['merged', d.mergers], ['bounced off', d.hitRuns], ['broke', d.broken], ['fell into the star', d.accreted], ['flung out', d.flung]],
    'Mass': [['star', `${d.starMass.toFixed(6)} Suns`], ['all bodies', earth(d.diskMass)], ['ice in them', `${(100 * d.iceMass / d.diskMass).toFixed(1)}%`], ['gas in them', earth(d.gasMass)],
      ['gas around the star', earth(d.gasLeft)], ['it fades in about', `${(+f.cfg.gasTau.toPrecision(2)).toLocaleString('en')} years`]],
    'The computing': [['energy error', d.dE.toExponential(1)], ['spin error', d.dL.toExponential(1)], ['gravity by', d.gravity], ...(drawn ? [['drawn', drawn]] : [])],
  };
  $('numbers').replaceChildren(...Object.entries(groups).flatMap(([title, lines]) => {
    const heading = document.createElement('th');
    heading.colSpan = 2; heading.textContent = title;
    const top = document.createElement('tr');
    top.append(heading);
    return [top, ...lines.map(([name, value]) => row(name, typeof value === 'number' ? value.toLocaleString('en') : value))];
  }));
}
