// The gas: the disk around the star, and the small disks around planets that pull it in. The engine says how much there is at every distance
// (engine/src/gas_view.rs). Here that becomes light, drawn behind the bodies.
import { rise } from './colors.js';
import { clearSpace } from './star.js';

// Real gas like this cannot be seen, so its brightness and colours are chosen for the eye. There is hundreds of times more of it near the star than far out.
// Drawn in proportion, only a bright spot would be left. So a tenth of the gas gives half of the light, and a hundredth a quarter.
const POWER = 0.3;
const STAR = { full: 3000, brightest: 0.85 }; // grams per cm^2 at which the gas is as bright as it gets, and how bright that is, as part of what a screen can show
const PLANET = { full: 1e6, brightest: 0.6 }; // the same for gas around a planet, of which there is far more in one place
// From close by the gas around the star is the same everywhere in view, and only gets in the way. So there it is dimmer: from and up to how many pixels per AU, and what is left.
const CLOSE = [300, 5000], DIM = 0.3;
// Warm gas near the star, cold gas far out: distance in snow lines, and the colour there.
const WARM = [255, 150, 88], MIDDLE = [172, 120, 150], COLD = [74, 112, 190];
const color = distance => {
  const [a, b] = [rise(Math.log(distance), Math.log(0.05), 0), rise(Math.log(distance), Math.log(0.5), Math.log(6))];
  return WARM.map((v, k) => (v + (MIDDLE[k] - v) * a) * (1 - b) + COLD[k] * b);
};
const light = (grams, { full, brightest }) => brightest * Math.min(1, grams / full) ** POWER;

// Draws a square around the middle of a disk, just large enough for it. The star shader in renderer.js does the same.
export const PLACE_GAS = `
  attribute vec2 corner; uniform vec2 middle, zoom; uniform float edge;
  varying highp vec2 away;
  void main() { away = corner * edge; gl_Position = vec4((middle + away) * zoom, 0.0, 1.0); }`;
// Bodies near the star are shown farther out than they are (star.js), and so is the gas. That leaves a clear ring around the star, here with a soft edge. The table holds the colours from the inner to the outer edge.
// The light changes so slowly from place to place that the steps between the 256 shades of a screen would show as rings. A little noise hides them.
export const PAINT_GAS = `
  precision highp float;
  varying vec2 away; uniform float clear, from, to, bright; uniform sampler2D colors;
  void main() {
    float distance = sqrt(max(0.0, dot(away, away) - clear * clear));
    if (distance > to || distance < from) discard;
    float soft = smoothstep(0.9 * clear, 1.4 * clear + 1e-9, length(away));
    float noise = fract(sin(dot(gl_FragCoord.xy, vec2(12.9898, 78.233))) * 43758.5453) - 0.5;
    gl_FragColor = vec4(texture2D(colors, vec2(log(distance / from) / log(to / from), 0.5)).rgb * soft * bright + noise / 255.0, 0.0);
  }`;

export class Gas {
  constructor(gl, program) { this.gl = gl; this.program = program; this.tables = []; this.known = null; }

  // `zoom` turns AU into parts of the screen, and `width` is that of the screen in pixels.
  draw(f, camera, zoom, width) {
    const { gl, program } = this, { star, planets } = f.gasAt;
    if (this.known !== f.gasAt) this.fill(f);
    gl.useProgram(program.program);
    gl.uniform2f(program.zoom, ...zoom); gl.uniform1i(program.colors, 0);
    const disk = (table, { from, to }, [x, y], clear, bright) => {
      const edge = Math.hypot(to, clear);
      if (edge * zoom[0] * width < 2 || Math.abs(x) * zoom[0] > 1 + edge * zoom[0] || Math.abs(y) * zoom[1] > 1 + edge * zoom[1]) return; // too small, or out of view
      gl.bindTexture(gl.TEXTURE_2D, this.tables[table]);
      gl.uniform2f(program.middle, x, y); gl.uniform1f(program.edge, edge); gl.uniform1f(program.clear, clear);
      gl.uniform1f(program.from, from); gl.uniform1f(program.to, to); gl.uniform1f(program.bright, bright);
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    };
    disk(0, star, [-camera.cx, -camera.cy], clearSpace(f, camera.scale, camera.side), 1 - (1 - DIM) * rise(Math.log(camera.scale), ...CLOSE.map(Math.log)));
    planets.forEach((planet, k) => {
      const i = f.id.indexOf(planet.id);
      if (i >= 0) disk(k + 1, planet, [f.pos[2 * i] - camera.cx, f.pos[2 * i + 1] - camera.cy], 0, 1);
    });
  }

  // Works out the colours again, one table for each disk.
  fill(f) {
    const { gl } = this, { star, planets } = f.gasAt, { iceLine } = f.cfg;
    this.known = f.gasAt;
    const table = (k, amounts, kind, colorOf) => {
      this.tables[k] ??= gl.createTexture();
      const colors = new Uint8Array(4 * amounts.length);
      amounts.forEach((grams, ring) => colors.set([...colorOf(ring).map(v => v * light(grams, kind)), 255], 4 * ring));
      gl.bindTexture(gl.TEXTURE_2D, this.tables[k]);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, amounts.length, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, colors);
      for (const side of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, side, gl.CLAMP_TO_EDGE);
      for (const size of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, size, gl.LINEAR);
    };
    table(0, star.amounts, STAR, ring => color(star.from * (star.to / star.from) ** (ring / (star.rings - 1)) / iceLine));
    planets.forEach(({ id, amounts }, k) => {
      const i = f.id.indexOf(id), own = color(i < 0 ? 1 : Math.hypot(f.pos[2 * i], f.pos[2 * i + 1]) / iceLine); // it is as warm as the gas around the star there
      table(k + 1, amounts, PLANET, () => own);
    });
  }
}
