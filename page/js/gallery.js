// The gallery in the menu: systems that were kept, the newest first, each with a small picture of its planets. They come from engine/src/gallery.rs.
import { bodyColors } from './colors.js';
import { makeup } from './makeup.js';
import { orbitNumber } from './clock.js';
import { count } from './readouts.js';

// The pictures all have the same scale, so that systems can be compared: distances from the star from NEAR to FAR, in AU, every
// tenfold taking up the same room, and dots that grow with the mass of the planet.
const WIDTH = 240, HEIGHT = 34, STAR = 12, NEAR = 0.03, FAR = 60, MARKS = [0.1, 1, 10];
const across = a => STAR + 8 + (WIDTH - STAR - 20) * Math.log(Math.min(FAR, Math.max(NEAR, a)) / NEAR) / Math.log(FAR / NEAR);
const dot = mass => Math.min(9, 1.2 + 0.6 * Math.cbrt(mass)); // of the planet's mass in millionths of the star, so its volume, as if all were equally dense

export class Gallery {
  // el: where the rows go. onOpen, onDelete: called with the id of a system.
  constructor(el, { onOpen, onDelete }) { this.el = el; this.onOpen = onOpen; this.onDelete = onDelete; }

  show(systems) {
    this.el.replaceChildren(...systems.toReversed().map(system => this.row(system)));
    if (!systems.length) this.el.textContent = 'Nothing yet.';
  }

  row(system) {
    const row = make('div', 'kept'), open = make('button', 'open'), remove = make('button', 'delete', '\u00d7');
    open.append(picture(system), ...describe(system).map(line => make('span', '', line)));
    open.title = 'Open this system'; remove.title = remove.ariaLabel = 'Delete this system';
    open.onclick = () => this.onOpen(system.id); remove.onclick = () => this.onDelete(system.id);
    row.append(open, remove);
    return row;
  }
}

function describe({ id, year, starMass, mix, planets, finished }) {
  const giants = planets.filter(p => p.kind === 'Gas giant').length, moons = planets.reduce((sum, p) => sum + p.moons.length, 0);
  return [
    [`${count(planets.length, 'planet')}${giants ? ` (${count(giants, 'gas giant')})` : ''}`, moons && count(moons, 'moon')].filter(Boolean).join(', '),
    `star x ${+starMass.toPrecision(2)} \u00b7 orbit ${orbitNumber(year, starMass)}`,
    ...(mix && makeup(mix) ? [makeup(mix)] : []), // those kept before version 1.38 have none
    `${new Date(id).toLocaleDateString('en', { day: 'numeric', month: 'short', year: 'numeric' })}${finished ? '' : ' \u00b7 kept by hand'}`,
  ];
}

function picture({ planets, bodies, iceLine }) {
  const svg = shape('svg', { viewBox: `0 0 ${WIDTH} ${HEIGHT}` }), middle = HEIGHT / 2;
  svg.append(...MARKS.map(a => shape('line', { x1: across(a), x2: across(a), y1: 0, y2: HEIGHT })), shape('circle', { cx: 0, cy: middle, r: STAR, fill: '#ffd76a' }));
  const f = { ...bodies, cfg: { iceLine } }; // enough of a picture (engine.js) to look up the colours
  const dots = planets.map((planet, i) => ({ ...planet, i })).filter(p => p.a !== null); // without those that are leaving
  dots.sort((p, q) => q.mass - p.mass); // small ones in front
  svg.append(...dots.map(({ a, mass, i }) => shape('circle', { cx: across(a), cy: middle, r: dot(mass), fill: `rgb(${bodyColors(f, i, 1).all.map(Math.round)})` })));
  return svg;
}

const make = (tag, name, text = '') => Object.assign(document.createElement(tag), { className: name, textContent: text });
function shape(tag, attributes) {
  const el = document.createElementNS('http://www.w3.org/2000/svg', tag);
  for (const [name, value] of Object.entries(attributes)) el.setAttribute(name, value);
  return el;
}
