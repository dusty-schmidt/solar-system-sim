import { EARTH, planetMass } from '../core/params.js';
// Draws the view from above. The simulation itself is 3D.
export class Canvas2DRenderer {
  constructor(canvas) { this.c = canvas; this.g = canvas.getContext('2d'); }
  draw(f, view) {
    const { c, g } = this, w = c.width = c.clientWidth, h = c.height = c.clientHeight;
    const cam = view.camera, sx = x => cam.x(x), sy = y => cam.y(y);
    g.fillStyle = '#05070d'; g.fillRect(0, 0, w, h);
    if (view.dust) { // COSMETIC ONLY: not simulated, no physical effect.
      g.fillStyle = `rgba(170,140,100,${0.12 * Math.exp(-f.t / f.cfg.gasTau)})`;
      g.beginPath(); g.arc(sx(0), sy(0), f.cfg.rOut * cam.scale, 0, 7); g.moveTo(sx(f.cfg.rIn), sy(0)); g.arc(sx(0), sy(0), f.cfg.rIn * cam.scale, 0, 7, true); g.fill();
    }
    g.fillStyle = '#ffd35a'; g.beginPath(); g.arc(sx(0), sy(0), 7, 0, 7); g.fill();
    g.fillStyle = '#8b93a8'; // light particles and their clumps, under the bodies
    for (let i = 0; i < f.dots.length; i += 3) {
      const d = Math.min(4, 1.5 * f.dotSize[i / 3]);
      g.fillRect(sx(f.dots[i]) - d / 2, sy(f.dots[i + 1]) - d / 2, d, d);
    }
    let m0 = Infinity; for (const m of f.m) m0 = Math.min(m0, m);
    const least = f.cfg.sizeRange > 1 ? 1 : 1.5, radius = i => Math.min(11, least * Math.cbrt(f.m[i] / m0)); // marker size, not physical radius
    for (let i = 0; i < f.m.length; i++) {
      g.fillStyle = color(f.m[i], f.ice[i], f.gas[i]);
      const x = sx(f.pos[3 * i]), y = sy(f.pos[3 * i + 1]);
      g.beginPath(); g.arc(x, y, radius(i), 0, 7); g.fill();
      if (f.id[i] === view.selected) { g.strokeStyle = '#ff4d6d'; g.lineWidth = 2; g.beginPath(); g.arc(x, y, radius(i) + 4, 0, 7); g.stroke(); g.lineWidth = 1; }
    }
    // Label every planet, largest first; a label that would cover another one moves to a free side if there is one.
    const used = [], big = planetMass(f.cfg);
    g.font = '11px monospace'; g.fillStyle = '#fff';
    for (const i of Array.from(f.m.keys()).filter(i => f.m[i] >= big).sort((a, b) => f.m[b] - f.m[a])) {
      const text = `#${f.id[i]} ${+(f.m[i] / EARTH).toPrecision(2)} Me`, tw = g.measureText(text).width, r = radius(i) + 2;
      const x = sx(f.pos[3 * i]), y = sy(f.pos[3 * i + 1]);
      if (x < 0 || x > w || y < 0 || y > h) continue;
      const spots = [[x + r, y - 4], [x - r - tw, y - 4], [x - tw / 2, y - r - 3], [x - tw / 2, y + r + 9]].filter(([u]) => u >= 0 && u + tw <= w);
      const spot = spots.find(([u, v]) => !used.some(([p, q, t]) => u < p + t + 4 && p < u + tw + 4 && Math.abs(v - q) < 12)) ?? spots[0];
      if (spot) { used.push([...spot, tw]); g.fillText(text, ...spot); }
    }
  }
}
// Composition colour: rock (orange) -> ice (blue) by ice share of the solids; gas (violet) by gas share.
function color(m, ice, gas) {
  const i = m > gas ? Math.min(1, 2 * ice / (m - gas)) : 0, q = m ? gas / m : 0;
  const mix = (a, b, t) => a.map((v, k) => v + (b[k] - v) * t);
  return `rgb(${mix(mix([222, 140, 80], [130, 205, 255], i), [200, 120, 255], q).map(Math.round)})`;
}
