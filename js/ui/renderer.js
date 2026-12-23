// Renderer interface: draw(frame, view). 2D canvas now; 3D is a stub (state is already 3D).
export class Canvas2DRenderer {
  constructor(canvas) { this.c = canvas; this.g = canvas.getContext('2d'); }
  draw(f, view) {
    const { c, g } = this, w = c.width = c.clientWidth, h = c.height = c.clientHeight;
    const sx = x => w / 2 + (x - view.cx) * view.scale, sy = y => h / 2 - (y - view.cy) * view.scale;
    g.fillStyle = '#05070d'; g.fillRect(0, 0, w, h);
    if (view.dust) { // COSMETIC ONLY: not simulated, no physical effect.
      g.fillStyle = `rgba(170,140,100,${0.12 * Math.exp(-f.t / 1000)})`;
      g.beginPath(); g.arc(sx(0), sy(0), 4.5 * view.scale, 0, 7); g.moveTo(sx(0.5), sy(0)); g.arc(sx(0), sy(0), 0.5 * view.scale, 0, 7, true); g.fill();
    }
    g.fillStyle = '#ffd35a'; g.beginPath(); g.arc(sx(0), sy(0), 7, 0, 7); g.fill();
    g.setLineDash([4, 6]); g.strokeStyle = '#5b86a8'; g.beginPath(); g.arc(sx(0), sy(0), f.iceLine * view.scale, 0, 7); g.stroke(); g.setLineDash([]);
    g.fillStyle = '#5b86a8'; g.font = '11px monospace'; g.fillText('ice line', sx(0) - 24, sy(f.iceLine) - 4);
    let m0 = Infinity; for (const m of f.m) m0 = Math.min(m0, m);
    const radius = i => Math.min(11, 1.5 * Math.cbrt(f.m[i] / m0)); // marker size, not physical radius
    for (let i = 0; i < f.m.length; i++) {
      g.fillStyle = color(f.m[i], f.ice[i], f.gas[i]);
      const x = sx(f.pos[3 * i]), y = sy(f.pos[3 * i + 1]);
      g.beginPath(); g.arc(x, y, radius(i), 0, 7); g.fill();
      if (f.id[i] === view.selected) { g.strokeStyle = '#ff4d6d'; g.lineWidth = 2; g.beginPath(); g.arc(x, y, radius(i) + 4, 0, 7); g.stroke(); g.lineWidth = 1; }
    }
    // Label the three largest bodies, skipping labels that would overlap.
    const top = Array.from(f.m.keys()).sort((a, b) => f.m[b] - f.m[a]).slice(0, 3), used = [];
    g.font = '11px monospace'; g.fillStyle = '#fff';
    for (const i of top) {
      const text = `#${f.id[i]} ${(f.m[i] * 332946).toPrecision(2)} Me`;
      const x = Math.min(w - 90, sx(f.pos[3 * i]) + radius(i) + 2), y = sy(f.pos[3 * i + 1]) - 4;
      if (used.some(([u, v]) => Math.abs(u - x) < 90 && Math.abs(v - y) < 12)) continue;
      used.push([x, y]); g.fillText(text, x, y);
    }
  }
}
// Composition colour: rock (orange) -> ice (blue) by ice share of the solids; gas (violet) by gas share.
function color(m, ice, gas) {
  const i = m > gas ? Math.min(1, 2 * ice / (m - gas)) : 0, q = m ? gas / m : 0;
  const mix = (a, b, t) => a.map((v, k) => v + (b[k] - v) * t);
  return `rgb(${mix(mix([222, 140, 80], [130, 205, 255], i), [200, 120, 255], q).map(Math.round)})`;
}
export class Renderer3D { draw() { throw new Error('STUB: 3D renderer not implemented'); } }
