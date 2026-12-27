import { bodyColor } from './colors.js';
import { matching } from './engine.js';
import { EARTH } from './settings.js';
// Draws the view from above. The simulation itself is 3D.
// The graphics chip draws all bodies in one go, through WebGL: it gets lists of places, sizes and colours, and the two small programs
// below run on it. Drawing thousands of circles one by one is too much for a phone. The names go on a second canvas on top.

// Sizes are for the eye. At true scale the star would be a tenth of a pixel wide, and nothing else could be seen. But the order is right: the
// star is the largest by far, and Jupiter comes next.
// The star grows and shrinks with the zoom, and leaves the empty middle of the disk open, so that the inner bodies are clear of it and its light.
// Far zoomed in it grows more slowly than the distances around it, and gets close to its true size.
const STAR = 0.5, SMALLEST_STAR = 3.5; // its radius, as part of the empty middle; and in page pixels
const SLOWER = 30; // from this radius on, in page pixels, it grows only as the square root of the zoom
const GLOW = 2.6; // how far the light around it reaches, in star radii
const starRadius = (rIn, scale) => { const r = Math.max(SMALLEST_STAR, STAR * rIn * scale); return r < SLOWER ? r : Math.sqrt(r * SLOWER); };
const FULL = 19; // star radius at which the other bodies stop growing along, or a giant would cover its moons
const JUPITER = 0.7, JUPITER_MASS = 318 * EARTH; // radius of a body of this mass, in star radii (really 0.1)
const FLATTER = 0.2; // radius grows as mass to this power (really about a third), or small bodies would vanish next to large ones
const SMALLEST = 0.75; // radius in page pixels
// What sets a planet apart from the small bodies: it is at least this many times larger than the smallest dot, shines in its own colour, and has
// a day and a night side once it is large enough on the screen. Small bodies are dimmer, and more so in the planets view. A body gets there little by little as it grows, from a tenth of a planet's mass on.
const PLANET = 2.2, HALO = 3.5; // smallest radius in SMALLEST, reach of the shine in planet radii
const DULL = 0.75, DULLER = 0.45; // brightness of the small bodies, usually and in the planets view
const planetLike = (mass, planet) => { const t = Math.min(1, Math.max(0, 1 + Math.log10(mass / planet))); return t * t * (3 - 2 * t); };
const bodyRadius = mass => JUPITER * Math.min(1, (mass / JUPITER_MASS) ** FLATTER);
const SHARPEST = 2; // screen pixels per page pixel; phones often have 3, but the eye hardly sees that

// Runs once for each body: where on the screen, and how large. The screen goes from -1 to 1 in both directions.
const PLACE = `
  const float PLANET = ${PLANET.toFixed(2)}, HALO = ${HALO.toFixed(2)};
  attribute vec2 place; attribute float radius; attribute float planet; attribute vec3 color;
  uniform vec2 center, zoom; uniform float full, smallest, dull;
  varying vec3 tint; varying float pixels, size, grown; varying vec2 sunward;
  void main() {
    gl_Position = vec4((place - center) * zoom, 0.0, 1.0);
    size = max(smallest * mix(1.0, PLANET, planet), radius * full);
    pixels = 2.0 * size * mix(1.0, HALO, planet) + 1.0;
    gl_PointSize = pixels;
    grown = planet; tint = mix(color * dull, mix(color, vec3(1.0), 0.15), planet);
    sunward = vec2(-place.x, place.y) / max(length(place), 0.001); // on the screen y points down
  }`;
// Runs for each pixel of the square around a body, and leaves out what is outside the circle. The edge fades over one pixel.
const PAINT = `
  precision mediump float;
  varying vec3 tint; varying float pixels, size, grown; varying vec2 sunward;
  void main() {
    vec2 from = (gl_PointCoord - 0.5) * pixels; float middle = length(from); // distance from the middle
    float inside = clamp(size + 0.5 - middle, 0.0, 1.0), shine = pow(clamp(1.0 - 2.0 * middle / pixels, 0.0, 1.0), 2.0);
    float day = clamp(0.8 + 0.6 * dot(from, sunward) / size, 0.25, 1.0); // brightest on the side of the star
    float round = grown * smoothstep(8.0, 20.0, size); // on a dot of a few pixels, a night side would only look like a piece missing
    gl_FragColor = vec4(tint * mix(0.8 * grown * shine, mix(1.0, day, round), inside), inside);
  }`;

// The star has its own two programs, which draw a square: a chip can only draw points up to a limited size, and leaves out one whose middle is
// off the screen. It is white in the middle and yellow at the edge, and its light fades away around it.
const PLACE_STAR = `
  attribute vec2 corner; uniform vec2 center, zoom, screen; uniform float star;
  varying vec2 from;
  void main() {
    from = corner * star * ${GLOW.toFixed(2)};
    gl_Position = vec4(-center * zoom + 2.0 * from / screen, 0.0, 1.0);
  }`;
const PAINT_STAR = `
  precision highp float;
  varying vec2 from; uniform float star;
  void main() {
    float middle = length(from) / star; // distance from the middle, in star radii
    float inside = clamp((1.0 - middle) * star + 0.5, 0.0, 1.0), rest = clamp((${GLOW.toFixed(2)} - middle) / ${(GLOW - 1).toFixed(2)}, 0.0, 1.0);
    vec3 disk = mix(vec3(1.0, 0.98, 0.9), vec3(1.0, 0.8, 0.33), min(1.0, middle * middle));
    gl_FragColor = vec4(mix(vec3(1.0, 0.66, 0.25) * 0.4 * rest * rest * rest, disk, inside), inside);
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
    const { gl } = this;
    this.bodies = this.program(PLACE, PAINT, { place: 0, radius: 1, planet: 2, color: 3 }, ['center', 'zoom', 'full', 'smallest', 'dull']);
    this.star = this.program(PLACE_STAR, PAINT_STAR, { corner: 4 }, ['center', 'zoom', 'screen', 'star']);
    this.lists = Object.fromEntries([['place', 2, gl.FLOAT], ['radius', 1, gl.FLOAT], ['planet', 1, gl.FLOAT], ['color', 3, gl.UNSIGNED_BYTE], ['corner', 2, gl.FLOAT]].map(([name, count, type], at) => {
      const buffer = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, buffer); gl.enableVertexAttribArray(at);
      gl.vertexAttribPointer(at, count, type, type === gl.UNSIGNED_BYTE, 0, 0); // colours from 0-255 to 0-1
      return [name, buffer];
    }));
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, gl.createBuffer()); // the order to draw in
    this.send('corner', new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
    gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    gl.clearColor(5 / 255, 7 / 255, 13 / 255, 1);
    this.masses = this.looks = null; // send everything again
  }
  // Builds a program from its two parts. `lists`: the place of each list it reads. `uniforms`: the values that are the same for a whole drawing.
  program(place, paint, lists, uniforms) {
    const { gl } = this, program = gl.createProgram();
    for (const [kind, code] of [[gl.VERTEX_SHADER, place], [gl.FRAGMENT_SHADER, paint]]) {
      const shader = gl.createShader(kind);
      gl.shaderSource(shader, code); gl.compileShader(shader); gl.attachShader(program, shader);
    }
    for (const [name, at] of Object.entries(lists)) gl.bindAttribLocation(program, at, name);
    gl.linkProgram(program);
    return { program, ...Object.fromEntries(uniforms.map(name => [name, gl.getUniformLocation(program, name)])) };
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
    const { bodies, star } = this, starSize = starRadius(f.cfg.rIn, camera.scale), full = Math.min(FULL, starSize);
    const zoom = [2 * camera.scale / width, 2 * camera.scale / height];
    this.send('place', f.pos, gl.STREAM_DRAW);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.useProgram(bodies.program);
    gl.uniform2f(bodies.center, camera.cx, camera.cy); gl.uniform2f(bodies.zoom, ...zoom);
    gl.uniform1f(bodies.full, full * sharpness); gl.uniform1f(bodies.smallest, SMALLEST * sharpness);
    gl.uniform1f(bodies.dull, view.planets ? DULLER : DULL);
    gl.drawElements(gl.POINTS, f.m.length, gl.UNSIGNED_SHORT, 0);
    gl.useProgram(star.program); // the star last, so no crowd of bodies hides it
    gl.uniform2f(star.center, camera.cx, camera.cy); gl.uniform2f(star.zoom, ...zoom);
    gl.uniform2f(star.screen, w, h); gl.uniform1f(star.star, starSize * sharpness);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    this.drawNames(f, view, width, height, sharpness, full);
  }

  // Sizes and colours change only when a body does. In a young disk that is several times a second, and then usually one body of thousands, so
  // the looks of the others are kept. On a phone, working them all out again would stop the picture for a moment each time.
  sendLooks(f) {
    const n = f.m.length, known = this.iceLine === f.cfg.iceLine && this.looks, looks = { of: f, radius: new Float32Array(n), color: new Uint8Array(3 * n) };
    const planet = new Float32Array(n), places = known ? matching(known.of.id, f.id) : null, small = [], large = [];
    for (let i = 0; i < n; i++) {
      const j = places ? places[i] : i, to = 3 * i, from = 3 * j;
      if (known && j >= 0 && known.of.m[j] === f.m[i] && known.of.gas[j] === f.gas[i] && known.of.origin[j] === f.origin[i]) {
        looks.radius[i] = known.radius[j];
        for (let k = 0; k < 3; k++) looks.color[to + k] = known.color[from + k];
      } else {
        looks.radius[i] = bodyRadius(f.m[i]);
        looks.color.set(bodyColor(f.id[i], f.origin[i] / f.cfg.iceLine, f.gas[i] / f.m[i]), to);
      }
      if (f.m[i] > 0.1 * f.planet) { planet[i] = planetLike(f.m[i], f.planet); large.push(i); } else small.push(i);
    }
    this.masses = f.m; this.iceLine = f.cfg.iceLine; this.looks = looks; this.radius = looks.radius;
    for (const [name, list] of Object.entries({ radius: looks.radius, planet, color: looks.color })) this.send(name, list, this.gl.STATIC_DRAW);
    large.sort((a, b) => f.m[a] - f.m[b]); // the heaviest last, so no small body covers a planet
    this.gl.bufferData(this.gl.ELEMENT_ARRAY_BUFFER, Uint16Array.from(small.concat(large)), this.gl.STATIC_DRAW);
  }

  // A ring around the chosen body. In the planets view also the name of every planet, largest first; a name that would cover another one moves
  // to a free side if there is one.
  drawNames(f, { camera, selected, planets }, w, h, sharpness, full) {
    const g = this.text, at = i => [camera.x(f.pos[2 * i]), camera.y(f.pos[2 * i + 1])];
    g.setTransform(sharpness, 0, 0, sharpness, 0, 0); g.clearRect(0, 0, w, h);
    const chosen = selected === null ? -1 : f.id.indexOf(selected);
    if (chosen >= 0) { g.strokeStyle = '#ff4d6d'; g.lineWidth = 2; g.beginPath(); g.arc(...at(chosen), full * this.radius[chosen] + 4, 0, 7); g.stroke(); }
    if (!planets) return;
    const used = [];
    g.font = '11px monospace'; g.fillStyle = '#fff';
    for (const i of Array.from(f.m.keys()).filter(i => f.m[i] >= f.planet).sort((a, b) => f.m[b] - f.m[a])) {
      const [x, y] = at(i);
      if (x < 0 || x > w || y < 0 || y > h) continue;
      const text = `#${f.id[i]} ${+(f.m[i] / EARTH).toPrecision(2)} Me`, tw = g.measureText(text).width, r = Math.max(PLANET * SMALLEST, full * this.radius[i]) + 2;
      const spots = [[x + r, y - 4], [x - r - tw, y - 4], [x - tw / 2, y - r - 3], [x - tw / 2, y + r + 9]].filter(([u]) => u >= 0 && u + tw <= w);
      const spot = spots.find(([u, v]) => !used.some(([p, q, t]) => u < p + t + 4 && p < u + tw + 4 && Math.abs(v - q) < 12)) ?? spots[0];
      if (spot) { used.push([...spot, tw]); g.fillText(text, ...spot); }
    }
  }
}
