import { bodyColor } from './colors.js';
import { EARTH } from './settings.js';
// Draws the view from above. The simulation itself is 3D.
// The graphics chip draws all bodies in one go, through WebGL: it gets lists of places, sizes and colours, and the two small programs
// below run on it. Drawing thousands of circles one by one is too much for a phone. The names go on a second canvas on top.
const DOT = [139, 147, 168]; // light particles

// Sizes are for the eye. At true scale the star would be a tenth of a pixel wide, and nothing else could be seen. But the order is right: the
// star is the largest by far, and Jupiter comes next. The star fills most of the empty middle of the disk, and everything else follows it.
const STAR = [7, 24]; // smallest and largest radius of the star, in page pixels
const JUPITER = 0.4, JUPITER_MASS = 318 * EARTH; // radius of a body of this mass, in star radii (really 0.1)
const FLATTER = 0.15; // radius grows as mass to this power (really about a third), or small bodies would vanish next to large ones
const SMALLEST = 0.75; // radius in page pixels
const GLOW = 5; // how far the light around the star reaches, in star radii
const bodyRadius = mass => JUPITER * Math.min(1, (mass / JUPITER_MASS) ** FLATTER);
const SHARPEST = 2; // screen pixels per page pixel; phones often have 3, but the eye hardly sees that

// Runs once for each body: where on the screen, and how large. The screen goes from -1 to 1 in both directions.
const PLACE = `
  attribute vec2 place; attribute float radius; attribute vec3 color;
  uniform vec2 center, zoom; uniform float star, smallest;
  varying vec3 tint; varying float pixels;
  void main() {
    gl_Position = vec4((place - center) * zoom, 0.0, 1.0);
    pixels = 2.0 * max(smallest, radius * star) + 1.0;
    gl_PointSize = pixels;
    tint = color;
  }`;
// Runs for each pixel of the square around a body, and leaves out what is outside the circle. The edge fades over one pixel.
// The star is white in the middle and yellow at the edge, and its light fades away around it.
const PAINT = `
  precision mediump float;
  varying vec3 tint; varying float pixels;
  uniform bool shines; uniform highp float star;
  void main() {
    float middle = length(gl_PointCoord - 0.5) * pixels; // distance from it
    if (shines) {
      float inside = clamp(star - middle, 0.0, 1.0), rest = clamp(1.0 - 2.0 * middle / pixels, 0.0, 1.0);
      vec3 disk = mix(vec3(1.0, 0.98, 0.9), vec3(1.0, 0.8, 0.33), pow(min(1.0, middle / star), 2.0));
      gl_FragColor = vec4(mix(vec3(1.0, 0.66, 0.25) * 0.55 * pow(rest, 3.0), disk, inside), inside);
      return;
    }
    float inside = clamp(0.5 * pixels - middle, 0.0, 1.0);
    gl_FragColor = vec4(tint * inside, inside);
  }`;

export class Renderer {
  // redraw: called when the graphics chip is back after it was taken away, as phones do with a page in the background.
  constructor(canvas, names, redraw) {
    this.canvas = canvas; this.names = names; this.text = names.getContext('2d');
    this.gl = canvas.getContext('webgl', { antialias: false });
    if (!this.gl) throw new Error('This browser cannot draw the system, because WebGL is switched off');
    this.prepare();
    canvas.addEventListener('webglcontextlost', e => e.preventDefault());
    canvas.addEventListener('webglcontextrestored', () => { this.prepare(); redraw(); });
  }
  prepare() {
    const { gl } = this, program = gl.createProgram();
    for (const [kind, code] of [[gl.VERTEX_SHADER, PLACE], [gl.FRAGMENT_SHADER, PAINT]]) {
      const shader = gl.createShader(kind);
      gl.shaderSource(shader, code); gl.compileShader(shader); gl.attachShader(program, shader);
    }
    gl.linkProgram(program); gl.useProgram(program);
    this.lists = Object.fromEntries([['place', 2, gl.FLOAT], ['radius', 1, gl.FLOAT], ['color', 3, gl.UNSIGNED_BYTE]].map(([name, count, type]) => {
      const buffer = gl.createBuffer(), at = gl.getAttribLocation(program, name);
      gl.bindBuffer(gl.ARRAY_BUFFER, buffer); gl.enableVertexAttribArray(at);
      gl.vertexAttribPointer(at, count, type, type === gl.UNSIGNED_BYTE, 0, 0); // colours from 0-255 to 0-1
      return [name, buffer];
    }));
    this.uniforms = Object.fromEntries(['center', 'zoom', 'star', 'smallest', 'shines'].map(name => [name, gl.getUniformLocation(program, name)]));
    gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    gl.clearColor(5 / 255, 7 / 255, 13 / 255, 1);
    this.masses = null; // send everything again
  }
  send(name, list, use) { const { gl } = this; gl.bindBuffer(gl.ARRAY_BUFFER, this.lists[name]); gl.bufferData(gl.ARRAY_BUFFER, list, use); }

  draw(f, view) {
    const { gl, canvas } = this, { camera } = view, width = canvas.clientWidth, height = canvas.clientHeight;
    const sharpness = Math.min(SHARPEST, devicePixelRatio), [w, h] = [Math.round(width * sharpness), Math.round(height * sharpness)];
    if (canvas.width !== w || canvas.height !== h) { // only when needed: a canvas that gets a size is made anew
      for (const c of [canvas, this.names]) { c.width = w; c.height = h; }
      gl.viewport(0, 0, w, h);
    }
    if (this.masses !== f.m || this.iceLine !== f.cfg.iceLine) this.sendLooks(f);
    const star = Math.min(STAR[1], Math.max(STAR[0], 0.9 * f.cfg.rIn * camera.scale));
    const places = new Float32Array(2 + f.dots.length + f.pos.length); // first the star, at 0, then light particles, bodies on top
    places.set(f.dots, 2); places.set(f.pos, 2 + f.dots.length);
    this.send('place', places, gl.STREAM_DRAW);
    gl.uniform2f(this.uniforms.center, camera.cx, camera.cy);
    gl.uniform2f(this.uniforms.zoom, 2 * camera.scale / width, 2 * camera.scale / height);
    gl.uniform1f(this.uniforms.star, star * sharpness);
    gl.uniform1f(this.uniforms.smallest, SMALLEST * sharpness);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.uniform1i(this.uniforms.shines, 0); gl.drawArrays(gl.POINTS, 1, places.length / 2 - 1);
    gl.uniform1i(this.uniforms.shines, 1); gl.drawArrays(gl.POINTS, 0, 1); // the star last, so no crowd of bodies hides it
    this.drawNames(f, view, width, height, sharpness, star);
  }

  // Sizes and colours change only when a body does.
  sendLooks(f) {
    this.masses = f.m; this.iceLine = f.cfg.iceLine;
    this.radius = f.m.map(bodyRadius);
    this.send('radius', new Float32Array([GLOW, ...f.dotSize.map(d => Math.min(0.1, 0.05 * d)), ...this.radius]), this.gl.STATIC_DRAW);
    const bodies = Array.from(f.id, (id, i) => bodyColor(id, f.origin[i] / f.cfg.iceLine, f.gas[i] / f.m[i]));
    this.send('color', new Uint8Array([DOT, ...Array(f.dotSize.length).fill(DOT), ...bodies].flat()), this.gl.STATIC_DRAW);
  }

  // Names every planet, largest first; a name that would cover another one moves to a free side if there is one. Also a ring around the chosen body.
  drawNames(f, { camera, selected }, w, h, sharpness, star) {
    const g = this.text, at = i => [camera.x(f.pos[2 * i]), camera.y(f.pos[2 * i + 1])];
    g.setTransform(sharpness, 0, 0, sharpness, 0, 0); g.clearRect(0, 0, w, h);
    const chosen = selected === null ? -1 : f.id.indexOf(selected);
    if (chosen >= 0) { g.strokeStyle = '#ff4d6d'; g.lineWidth = 2; g.beginPath(); g.arc(...at(chosen), star * this.radius[chosen] + 4, 0, 7); g.stroke(); }
    const used = [];
    g.font = '11px monospace'; g.fillStyle = '#fff';
    for (const i of Array.from(f.m.keys()).filter(i => f.m[i] >= f.planet).sort((a, b) => f.m[b] - f.m[a])) {
      const [x, y] = at(i);
      if (x < 0 || x > w || y < 0 || y > h) continue;
      const text = `#${f.id[i]} ${+(f.m[i] / EARTH).toPrecision(2)} Me`, tw = g.measureText(text).width, r = star * this.radius[i] + 2;
      const spots = [[x + r, y - 4], [x - r - tw, y - 4], [x - tw / 2, y - r - 3], [x - tw / 2, y + r + 9]].filter(([u]) => u >= 0 && u + tw <= w);
      const spot = spots.find(([u, v]) => !used.some(([p, q, t]) => u < p + t + 4 && p < u + tw + 4 && Math.abs(v - q) < 12)) ?? spots[0];
      if (spot) { used.push([...spot, tw]); g.fillText(text, ...spot); }
    }
  }
}
