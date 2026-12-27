// The list of planets beside the sky, from the star outwards. It comes from engine/src/planets.rs.
import { bodyColor } from './colors.js';
import { num } from './settings.js';

const CELLS = ['dot', 'name', 'mass', 'distance', 'moons'];

export class PlanetList {
  // el: where the rows go. onSelect: called with the id of the planet that is clicked, or null if it was already chosen.
  constructor(el, onSelect) { this.el = el; this.onSelect = onSelect; this.rows = new Map(); }

  // Rows stay the same elements while their planet exists, or a click could fall between two pictures and get lost.
  show(f, selected) {
    const { planets } = f.diag, now = new Set(planets.map(p => p.id));
    for (const [id, row] of this.rows) if (!now.has(id)) { row.remove(); this.rows.delete(id); }
    planets.forEach((planet, place) => {
      const row = this.rows.get(planet.id) ?? this.add(planet.id), i = f.id.indexOf(planet.id);
      if (this.el.children[place] !== row) this.el.insertBefore(row, this.el.children[place] ?? null);
      const [dot, name, mass, distance, moons] = row.children;
      if (i >= 0) dot.style.background = `rgb(${bodyColor(planet.id, f.origin[i] / f.cfg.iceLine, f.gas[i] / f.m[i])})`;
      write(name, `#${planet.id}`); write(mass, num(planet.mass));
      write(distance, planet.a === null ? 'leaving' : num(planet.a)); write(moons, planet.moons.length || '');
      row.title = planet.kind;
      row.setAttribute('aria-pressed', planet.id === selected);
    });
  }

  add(id) {
    const row = document.createElement('button');
    for (const name of CELLS) row.appendChild(document.createElement('span')).className = name;
    row.onclick = () => this.onSelect(row.getAttribute('aria-pressed') === 'true' ? null : id);
    this.rows.set(id, row);
    return row;
  }
}

const write = (cell, text) => { if (cell.textContent !== String(text)) cell.textContent = text; };
