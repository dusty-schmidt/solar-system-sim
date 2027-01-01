// Everything that is written on the page about the run: the few lines that float over the sky, and "All numbers" in the menu.
import { elementLines, makeup } from './makeup.js';
import { SETTINGS, millionths, num } from './settings.js';

const $ = id => document.getElementById(id);

// Speeds are simulated years per second. The slider has these steps, in days, turned into years.
const DAYS = 365.25;
export const STEPS = [0.25, 1, 3, 7, 14, DAYS / 12, DAYS / 4, DAYS / 2, ...[1, 2, 5, 10, 20, 50, 100].map(years => years * DAYS)].map(days => days / DAYS);
export const FULL_SPEED = 1000; // no computer gets there, so it means: as fast as possible

export const count = (n, one, many = `${one}s`) => `${n.toLocaleString('en')} ${n === 1 ? one : many}`;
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
  const wanted = f.pace ?? f.speed, full = wanted >= FULL_SPEED, speed = full && !f.playing ? f.fastest : f.actual;
  $('speedv').textContent = span(speed);
  $('autoOn').hidden = f.pace === null;
  $('yearTakes').textContent = [full && 'As fast as it can.', speed < 0.95 && `A year takes ${lasts(1 / speed)}.`, !full && speed < 0.9 * wanted && 'It cannot go faster now.'].filter(Boolean).join(' ');
}

function showNow(f) {
  const { moons, planets: { length: planets } } = f.diag;
  $('year').textContent = `Year ${Math.floor(f.t).toLocaleString('en')}`;
  $('counts').textContent = [count(f.n, 'body', 'bodies'), planets > 0 && count(planets, 'planet'), moons > 0 && count(moons, 'moon')]
    .filter(Boolean).map(part => part.replaceAll(' ', '\u00a0')).join('\u00a0\u00b7 '); // lines break only between the parts
  // Takes the place of the speed where that is hidden: in full screen, on phones, and on devices that only watch.
  $('caption').textContent = [f.pace !== null && `cycle ${f.cycle}`, f.cfg.starMass !== 1 && `star of ${+f.cfg.starMass.toPrecision(2)} x the usual mass`, makeup(f.cfg),
    !f.playing ? 'paused' : `${span(f.actual)} / s`].filter(Boolean).join('  \u00b7  ');
}

// Only seen when someone opens it. The newest comes first.
function showNews(events) {
  $('log').textContent = events.map(e => `year ${e.t.toFixed(0)}: ${e.text}`).reverse().join('\n') || 'Nothing big has happened yet.';
}

// "Masses": at the start nearly all of it is in small bodies, at the end in a few planets. Bounds in millionths of the star's mass.
const SIZES = [['under 0.1', 0.1], ['0.1 - 1', 1], ['1 - 10', 10], ['10 - 100', 100], ['over 100', Infinity]];
let weighed = null;
function weigh(f) {
  weighed = f.m;
  const groups = SIZES.map(() => ({ bodies: 0, mass: 0 }));
  let all = 0;
  for (const m of f.m) {
    const group = groups[SIZES.findIndex(([, below]) => millionths(m, f.diag.starMass) < below)];
    group.bodies++; group.mass += m; all += m;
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
  const d = f.diag, mass = m => num(millionths(m, d.starMass)), error = share => share?.toExponential(1) ?? '…'; // not checked yet
  const groups = {
    'What became of them': [['merged', d.mergers], ['bounced off', d.hitRuns], ['broke', d.broken], ['fell into the star', d.accreted], ['flung out', d.flung]],
    'Mass, in millionths of the star': [['star (1 = usual)', d.starMass.toFixed(6)], ['solids at the start', `${mass(f.cfg.diskMass)} (usual ${num(millionths(SETTINGS.diskMass.default, 1))})`], ['all bodies', mass(d.diskMass)], ['heaviest body', mass(d.largest)], ['ice in them', `${(100 * d.iceMass / d.diskMass).toFixed(1)}%`], ['gas in them', mass(d.gasMass)],
      ['gas around the star', mass(d.gasLeft)], ['it fades in about', `${(+f.cfg.gasTau.toPrecision(2)).toLocaleString('en')} years`]],
    'What it is made of (1 = usual)': elementLines(f.cfg),
    'The computing': [['energy error', error(d.dE)], ['spin error', error(d.dL)], ['gravity by', d.gravity], ...(drawn ? [['drawn', drawn]] : [])],
  };
  $('numbers').replaceChildren(...Object.entries(groups).flatMap(([title, lines]) => {
    const heading = document.createElement('th');
    heading.colSpan = 2; heading.textContent = title;
    const top = document.createElement('tr');
    top.append(heading);
    return [top, ...lines.map(([name, value]) => row(name, typeof value === 'number' ? value.toLocaleString('en') : value))];
  }));
}
