import { orbitNumber } from './clock.js';
import { num } from './settings.js';

// The column about one body. Masses are in millionths of the star's mass. show(life, starMass) takes the object made by engine/src/biography.rs.
// Sections are redrawn only when their content changes, and never under the pointer, so hover and scroll survive.
// Bar order. Neighbours were checked for colour blindness. Without carbon (only in very hot disks) gas and metal
// touch and look alike to some people; the legend and table still name them.
const COLORS = { gas: '#e24d8b', carbon: '#d28e05', metal: '#00a888', rock: '#e76624', ice: '#338ced' };
const GROUPS = { carbon: 'Carbon', metal: 'Metal', rock: 'Rock', ice: 'Water and ice', gas: 'Gas' };
const NAMES = { H: 'Hydrogen', He: 'Helium', C: 'Carbon', O: 'Oxygen', Mg: 'Magnesium', Al: 'Aluminium', Si: 'Silicon', S: 'Sulfur', Ca: 'Calcium', Fe: 'Iron', Ni: 'Nickel' };
const pct = v => v >= 0.0995 ? `${Math.round(100 * v)}%` : v >= 0.001 ? `${(100 * v).toFixed(1)}%` : '<0.1%';
const section = name => `<section data-s="${name}"></section>`;
const bar = (share, tip, color = '') => `<span class="track" data-tip="${tip}"><i style="width:${100 * share}%;${color && `background:${color}`}"></i></span>`;

// They can be put away without letting go of the body. Then only a button with its name is left, which brings them back.
export class DetailWindow {
  away = false;
  constructor(el, reopen, { onClose, onSelect, onFollow, onCloseUp, onBack }) {
    this.el = el; this.reopen = reopen; this.cache = {};
    el.innerHTML = `<header><b></b><button class="close" aria-label="Close details">&times;</button></header>
      <div class="actions"><button class="follow" aria-pressed="false" title="Keeps it in the middle, also while you zoom. Dragging the sky lets go.">Follow</button> <button class="close-up" title="Close enough to see its moons. Press again for the inner ones.">Zoom in</button> <button class="back">Whole system</button></div>
      ${section('summary')}${section('moons')}${section('air')}${section('inside')}${section('materials')}<details><summary>Single elements</summary>${section('elements')}</details>${['growth', 'origin', 'impacts'].map(section).join('')}<div class="tip" hidden></div>`;
    this.title = el.querySelector('b'); this.tip = el.querySelector('.tip');
    el.querySelector('.close').onclick = onClose;
    this.follow = el.querySelector('.follow'); this.follow.onclick = onFollow;
    this.closeUp = el.querySelector('.close-up'); this.closeUp.onclick = onCloseUp;
    this.back = el.querySelector('.back'); this.back.onclick = onBack;
    el.addEventListener('click', e => { const b = e.target.closest('[data-body]'); if (b) onSelect(+b.dataset.body); });
    el.addEventListener('pointermove', e => this.hover(e));
    el.addEventListener('pointerleave', () => { this.tip.hidden = true; });
  }
  hide() { this.away = false; this.el.hidden = this.reopen.hidden = true; this.id = null; }
  putAway(away) { this.away = away; this.el.hidden = away; this.reopen.hidden = !away; }
  show(life, starMass) {
    const d = { ...life, at: years => orbitNumber(years, starMass) }; // when something happened, as the clock of the page counts
    if (this.id !== d.id) { this.cache = {}; this.el.scrollTop = 0; this.tip.hidden = true; this.id = d.id; }
    this.putAway(this.away);
    this.title.textContent = this.reopen.textContent = `#${d.id} ${d.gone ? '' : d.kind}`;
    const { gone } = d;
    this.at = d.at;
    this.follow.hidden = this.closeUp.hidden = this.el.querySelector('details').hidden = !!gone;
    this.set('summary', gone ? fate(d) : summary(d));
    for (const [k, f] of Object.entries({ moons, air, inside, materials, elements, growth, origin, impacts })) this.set(k, gone ? '' : f(d));
  }
  set(k, html) {
    const s = this.el.querySelector(`[data-s=${k}]`);
    if (this.cache[k] === html || (html && this.cache[k] && s.matches(':hover'))) return;
    this.cache[k] = html; s.innerHTML = html;
  }
  hover(e) {
    const t = e.target.closest('[data-tip],[data-points]');
    if (!t) { this.tip.hidden = true; return; }
    let text = t.dataset.tip;
    const cross = this.el.querySelector('.cross');
    if (t.dataset.points) { // growth chart: value at the pointer's moment
      const { x0, x1, points } = JSON.parse(t.dataset.points), b = t.getBoundingClientRect();
      const at = Math.min(1, Math.max(0, (e.clientX - b.left) / b.width)), time = x0 + at * (x1 - x0);
      text = `orbit ${this.at(time)}: ${num(points.findLast(p => p[0] <= time)?.[1] ?? points[0][1])}`;
      cross?.setAttribute('transform', `translate(${at * t.width.baseVal.value} 0)`);
    }
    this.tip.textContent = text; this.tip.hidden = false;
    const w = this.el.getBoundingClientRect();
    this.tip.style.left = `${Math.min(e.clientX - w.left + 12, this.el.clientWidth - this.tip.offsetWidth - 6)}px`;
    this.tip.style.top = `${e.clientY - w.top + this.el.scrollTop + 16}px`;
  }
}
const AU = 149.6; // million km
const link = id => `<button class="link" data-body="${id}">#${id}</button>`;
const fate = ({ gone: g, at }) => `<p>${g.into ? `Merged into ${link(g.into)} at orbit ${at(g.t)}, with a mass of ${num(g.mass)}.` : g.flung ? `Flung out of the system at orbit ${at(g.t)}, too fast to come back.` : g.t !== undefined ? `Fell into the star at orbit ${at(g.t)}.` : 'This body no longer exists.'}</p>`;
const turn = days => days < 2 ? `${num(24 * days)} <small>hours</small>` : `${num(days)} <small>days</small>`;
function turning({ turning: t }) {
  if (t.unknown) return `${t.unknown}.`;
  if (t.locked) return 'Tides have slowed it down: the same side always faces what it goes round.';
  return `The hits that built it set it turning${t.tilt > Math.PI / 2 ? ', backwards' : ''}.`;
}
function summary(d) {
  const o = d.orbit, bound = o.a > 0 && o.e < 1, m = d.moonOf;
  const moon = m ? `<p>Moon of ${link(m.id)}, caught at orbit ${d.at(m.since)}. It is ${num(m.a * AU)} million km away from it and goes round it ${m.backwards ? 'backwards ' : ''}once in ${num(m.days)} days. Distance and round are those of the planet on its way round the star.</p>` : '';
  const tiles = [['Mass', `${num(d.mass)} <small>millionths</small>`], ['Distance', `${num(bound ? o.a : o.r)} <small>AU</small>`],
    ['One round', bound ? `${num(o.years)} <small>years</small>` : 'escaping'], ['Temperature', `${Math.round(d.temperature - 273.15).toLocaleString('en')} <small>&deg;C</small>`],
    ...(d.turning.unknown ? [] : [['One turn', turn(d.turning.days)], ['Axis tilt', `${Math.round(d.turning.tilt * 180 / Math.PI)}&deg;`]])];
  return `<div class="tiles">${tiles.map(([k, v]) => `<div><span>${k}</span><strong>${v}</strong></div>`).join('')}</div>${moon}${d.pieceOf ? `<p>A piece of ${link(d.pieceOf.id)}, which broke at orbit ${d.at(d.pieceOf.t)}.</p>` : ''}
    <p>${d.surface}${d.heat >= 100 ? `, about ${Math.round(d.heat / 100) * 100} degrees hotter inside than around it` : ''}.</p>
    <p>${turning(d)}</p>
    <p class="note">${bound ? `Moves between ${num(o.a * (1 - o.e))} and ${num(o.a * (1 + o.e))} AU, on an orbit tilted ${(o.inc * 180 / Math.PI).toFixed(1)}&deg;. ` : ''}Temperature is the average on the ground, or of the clouds on a planet without any.</p>`;
}
// The planet in the middle, and its moons on their orbits, seen from above.
function moons(d) {
  if (!d.moons.length) return '';
  const R = 150, scale = R / Math.max(...d.moons.map(m => m.a * (1 + m.e)));
  const orbit = m => m.id === null ? `<ellipse class="orbit" transform="rotate(${-m.along * 180 / Math.PI})" rx="${m.a * scale}" ry="${m.a * Math.abs(m.height) * scale}"/>` : `<ellipse class="orbit" transform="rotate(${-m.nearest * 180 / Math.PI})" cx="${-m.a * m.e * scale}" rx="${m.a * scale}" ry="${m.a * Math.sqrt(1 - m.e * m.e) * scale}"/>`;
  const dot = m => `<circle ${m.id === null ? 'data-tip="Made by a hit"' : `data-body="${m.id}" data-tip="#${m.id}"`} cx="${m.x * scale}" cy="${-m.y * scale}" r="5"/>`;
  return `<h4>Moons</h4><svg viewBox="-181 -160 362 320" role="img" aria-label="Orbits of its ${d.moons.length} moons">${d.moons.map(orbit).join('')}<circle class="planet" r="7"/>${d.moons.map(dot).join('')}</svg>
    <table><tr><th>Moon</th><th>Its mass</th><th>Million km</th><th>Days</th></tr>
    ${d.moons.map(m => `<tr><td>${m.id === null ? 'Impact' : link(m.id)}</td><td>${num(m.mass)}</td><td>${num(m.a * AU)}</td><td>${num(m.days)}${m.backwards ? ', backwards' : ''}</td></tr>`).join('')}</table>
    ${d.moons.filter(m => m.id === null).map(m => `<p>Debris of a big impact at orbit ${d.at(m.made)} became this moon. Its mass is part of that of the planet, and tides change its distance.</p>`).join('')}
    <p class="note">The planet and the moons are drawn far larger than they are.</p>`;
}
// With two digits however small a share is: the traces are what sets one giant apart from another.
const trace = v => v >= 0.0995 ? pct(v) : `${+(100 * v).toPrecision(2)}%`;
const gasTable = gases => `<table>${[...gases].sort((a, b) => b.share - a.share).map(g => `<tr><td>${g.name}</td><td>${trace(g.share)}</td></tr>`).join('')}</table>`;
function air(d) {
  if (d.gases) return `<h4>Its gases</h4>${gasTable(d.gases)}<p class="note">Counted in molecules. They depend on what the disk was made of, where the planet took them in and how warm it is. Where it is cold, water is hidden below the clouds.</p>`;
  if (!d.air) return '';
  if (d.air.bars < 1e-6) return '<h4>Air</h4><p>None.</p>';
  return `<h4>Air</h4><p>Presses on the ground with ${num(d.air.bars)} bar.</p>
    ${gasTable(d.air.gases)}`;
}
// A cut through the middle. The layers are drawn from the outside in, each on top of the one before.
function inside(d) {
  const R = 50, metal = d.materials.filter(m => m.group === 'metal').reduce((a, m) => a + m.share, 0);
  const ring = ({ kind, end }) => `<circle style="fill:${COLORS[kind]}" r="${R * end}" data-tip="${GROUPS[kind]}: up to ${pct(end)} of the way from the middle to the top"/>`;
  return `<h4>Inside</h4><div class="inside"><svg viewBox="-52 -52 104 104" role="img" aria-label="A cut through the middle">${[...d.layers].reverse().map(ring).join('')}</svg>
    <p>${d.layers[0]?.kind === 'metal' ? `Metal core: ${pct(metal)} of the mass, reaching ${pct(d.layers[0].end)} of the way up.` : 'No metal core.'}</p></div>`;
}
function materials(d) {
  const parts = Object.keys(COLORS).map(g => ({ g, share: d.materials.filter(m => m.group === g).reduce((a, m) => a + m.share, 0) })).filter(p => p.share > 0);
  return `<h4>Made of</h4><div class="stack">${parts.map(p => `<i style="flex:${p.share} 0 0;background:${COLORS[p.g]}" data-tip="${GROUPS[p.g]}: ${pct(p.share)}">${p.share > 0.14 ? pct(p.share) : ''}</i>`).join('')}</div>
    <div class="legend">${parts.map(p => `<span><i style="background:${COLORS[p.g]}"></i>${GROUPS[p.g]}</span>`).join('')}</div>
    <table>${[...d.materials].sort((a, b) => b.share - a.share).map(m => `<tr><td><i class="key" style="background:${COLORS[m.group]}"></i>${m.label}</td><td>${pct(m.share)}</td></tr>`).join('')}</table>
    ${d.estimated ? '<p class="note">This run came from an older save, so the rock is an average mix, not a record.</p>' : ''}`;
}
function elements(d) {
  return `<table class="bars">${d.elements.map(e => `<tr><td>${NAMES[e.key]}</td><td>${bar(e.share, `${NAMES[e.key]}: ${pct(e.share)}`)}</td><td>${pct(e.share)}</td></tr>`).join('')}</table>`;
}
function growth(d) {
  const W = 330, H = 110, x0 = d.since, x1 = Math.max(d.t, d.since + 1), ms = d.growth.map(p => p[1]);
  if (d.growth.length < 3) return '<h4>Growth</h4><p class="note">No growth recorded yet.</p>';
  let lo = Math.min(...ms), hi = Math.max(...ms);
  const log = hi / lo > 20, f = v => log ? Math.log10(v) : v;
  if (log) { lo = 10 ** Math.floor(Math.log10(lo)); hi = 10 ** Math.ceil(Math.log10(hi)); } else { lo = 0; const p = 10 ** Math.floor(Math.log10(hi)); hi = [1, 2, 5, 10].map(k => k * p).find(v => v >= hi); }
  const X = t => W * (t - x0) / (x1 - x0), Y = v => H - H * (f(v) - f(lo)) / (f(hi) - f(lo));
  const ticks = log ? Array.from({ length: Math.round(f(hi) - f(lo)) + 1 }, (_, k) => lo * 10 ** k) : [0, hi / 2, hi];
  let path = '';
  d.growth.forEach(([t, v], k) => { path += k ? `H${X(t).toFixed(1)}V${Y(v).toFixed(1)}` : `M${X(t).toFixed(1)} ${Y(v).toFixed(1)}`; });
  const keep = d.growth.map(([t, v]) => [+t.toFixed(1), +v.toPrecision(4)]);
  return `<h4>Growth of its mass${log ? ' (each line is 10x)' : ''}</h4><svg viewBox="-42 -8 384 142" role="img" aria-label="Mass over time, now ${num(d.mass)} millionths of the star">
    ${ticks.map(v => `<line class="grid" x2="${W}" y1="${Y(v)}" y2="${Y(v)}"/><text x="-6" y="${Y(v) + 4}" text-anchor="end">${num(v)}</text>`).join('')}
    <path d="${path}"/><circle cx="${X(d.t)}" cy="${Y(d.mass)}" r="4"/><g class="cross"><line y2="${H}"/></g>
    <text y="${H + 18}">orbit ${d.at(x0)}</text><text x="${W}" y="${H + 18}" text-anchor="end">${d.at(x1)}</text>
    <rect width="${W}" height="${H}" data-points='${JSON.stringify({ x0, x1, points: keep })}'/></svg>`;
}
function origin(d) {
  if (!d.zones) return `<h4>Where its solids came from</h4><p class="note">Not known: the record starts at orbit ${d.at(d.since)}, when an older save was loaded.</p>`;
  const top = Math.max(...d.zones.map(z => z.mass)), all = d.zones.reduce((a, z) => a + z.mass, 0);
  return `<h4>Where its solids came from</h4><p class="note">${d.bodies === 1 ? 'One original body' : `Built from ${d.bodies} original bodies`}. ${d.born ? `#${d.id} itself started at ${num(d.born)} AU.` : ''}</p>
    <table class="bars">${d.zones.map(z => `<tr><td>${z.from.toFixed(1)}&ndash;${z.to.toFixed(1)} AU</td><td>${bar(z.mass / top, `a mass of ${num(z.mass)}`)}</td><td>${z.mass ? pct(z.mass / all) : '0%'}</td></tr>`).join('')}</table>`;
}
function impacts(d) {
  const bounce = (d.bounces ? ` It also survived ${d.bounces} glancing ${d.bounces === 1 ? 'hit' : 'hits'}.` : '') + (d.breaks ? ` Pieces broke off ${d.breaks === 1 ? 'once' : `${d.breaks} times`}.` : '');
  if (!d.mergers) return `<h4>Collisions</h4><p class="note">None recorded.${bounce}</p>`;
  return `<h4>Biggest collisions</h4><table><tr><th>Orbit</th><th>Body</th><th>Its mass</th><th>Mass gain</th></tr>
    ${d.impacts.map(q => `<tr><td>${d.at(q.t)}</td><td>${link(q.from)}</td><td>${num(q.mass)}</td><td>+${pct(q.mass / q.before)}</td></tr>`).join('')}</table>
    <p class="note">${d.mergers} ${d.mergers === 1 ? 'merger' : 'mergers'} in all.${bounce}</p>`;
}
