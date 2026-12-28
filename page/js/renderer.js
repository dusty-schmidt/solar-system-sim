import { MAX_ZOOM } from './camera.js';
import { bodyColors, chance, gassy, veiled } from './colors.js';
import { matching } from './engine.js';
import { drawLabels, highlighted } from './labels.js';
import { EARTH } from './settings.js';
import { paintBody } from './surfaces.js';
// Draws the view from above. The simulation itself is 3D.
// The graphics chip draws all bodies in one go, through WebGL: it gets lists of places, sizes and colours, and the two small programs
// below, and those in surfaces.js, run on it. Drawing thousands of circles one by one is too much for a phone. The names go on a second canvas on top.

// Sizes are for the eye. At true scale the star would be a tenth of a pixel wide, and nothing else could be seen. But the order is right: the
// star is the largest by far, and Jupiter comes next.
// The star grows and shrinks with the zoom. Close enough, it leaves most of the empty middle of the disk open: planets wander inwards past the edge of
// the disk, and must stay clear of it and its light. From farther away it covers the innermost ones: it has to stay large, or there would be no room for
// sizes between it and the smallest dots. Far zoomed in it grows more slowly than the distances around it, and gets close to its true size.
const STAR = 0.3; // its radius, as part of the empty middle
const SMALLEST_STAR = 8, STAR_PART = 0.014; // but at least this in page pixels, and at least this part of the shorter side of the view
const GLARE = [1.25, 1.7]; // nearer than this, in star radii, its light outshines a body; from the second on the body is fully seen. So nothing seems to touch it
const SLOWER = 30; // from this radius on, in page pixels, it grows only as the square root of the zoom
const GLOW = 2; // how far the light around it reaches, in star radii
const slower = r => r < SLOWER ? r : Math.sqrt(r * SLOWER);
const starRadius = (rIn, scale, side) => slower(Math.max(SMALLEST_STAR, STAR_PART * side, STAR * rIn * scale));
// The sizes of the other bodies are parts of the star's, so that it stays the largest. As the view comes closer, they grow a little before it does.
const SOONER = 0.3, AHEAD = 1.5; // pixels per pixel-per-AU of zoom; and at most as if the star were this many times as large
const sizeOfAll = (star, scale) => Math.min(AHEAD * star, Math.max(star, SOONER * scale));
const FULL = 26; // star radius at which the other bodies stop growing along, or they would cover their neighbours
// From close by they grow again, so that there is something to look at. More slowly than the distances, so that a planet lets go of its moons.
const CLOSE = 1500, GROW = 0.7; // from how many pixels per AU on, and with which power of the zoom
const LARGEST = 150; // radius in page pixels
const CLEAR = 0.5; // a planet fills at most this part of the way to its innermost moon
const LOOK = 80, LOOK_PART = 0.17; // radius of a planet that is looked at from close by: in page pixels, and at most as part of the view
const JUPITER = 0.4, JUPITER_MASS = 318 * EARTH; // radius of a body of this mass, in star radii (really 0.1)
const FLATTER = 0.25; // radius grows as mass to this power (really about a third), or small bodies would vanish next to large ones
const SMALLEST = 0.4; // page pixels that every body gets on top of that, so that the lightest can be seen and the next heavier ones still look larger
// Zoomed out far, this shrinks a little, or a crowded disk would run together.
const CROWDED = 15, FINEST = 0.7; // from how many pixels per AU on; and the least of SMALLEST that is left
const smallestDot = scale => SMALLEST * Math.min(1, Math.max(FINEST, Math.sqrt(scale / CROWDED)));
// What sets a planet apart from the small bodies: it is at least this many times larger than the smallest dot, is brighter, has a thin
// dark ring that keeps it apart from a crowd behind it, and has a day and a night side once it is large enough on the screen. Small bodies are dimmer.
// A body gets there little by little as it grows, from half a planet's mass on. No body starts out heavier than that (`grown_mass` in
// engine/src/settings.rs), so nothing looks like a planet from the start.
const PLANET = 4.2, RING = 0.8; // smallest radius in smallest dots; width of the ring in page pixels
const GROWING = 0.5; // the part of a planet's mass from which on a body begins to look like one
const DULL = 0.65; // brightness of the small bodies
const DIM = 0.3; // brightness of all others while some bodies are highlighted
const planetLike = (mass, planet) => { const t = Math.min(1, Math.max(0, 1 - Math.log(mass / planet) / Math.log(GROWING))); return t * t * (3 - 2 * t); };
const bodyRadius = mass => JUPITER * Math.min(1, (mass / JUPITER_MASS) ** FLATTER);
const LOOKS = ['m', 'gas', 'origin', 'glow', 'temperature', 'air', 'sea', 'ice']; // a body with the same of all these looks the same
const SKY = [5, 7, 13].map(v => v / 255); // the background
const SHARPEST = 2; // screen pixels per page pixel; phones often have 3, but the eye hardly sees that

// Runs once for each body: where on the screen, and how large. The screen goes from -1 to 1 in both directions.
const PLACE = `
  const float PLANET = ${PLANET.toFixed(2)}, DULL = ${DULL.toFixed(2)};
  attribute vec2 place, body; attribute vec3 color, land, sort; attribute vec4 look; attribute float light;
  uniform vec2 center, zoom; uniform float full, smallest, largest, star; uniform highp float ring;
  varying vec3 tint, ground; varying vec4 state; varying vec3 kind; varying float pixels, size, grown, lit, shown; varying vec2 sunward;
  void main() {
    gl_Position = vec4((place - center) * zoom, 0.0, 1.0);
    float radius = body.x, planet = body.y;
    size = min(largest, max(smallest * mix(1.0, PLANET, planet), smallest + radius * full));
    pixels = 2.0 * (size + ring) + 1.0;
    gl_PointSize = pixels;
    grown = planet; tint = light * mix(color * DULL, mix(color, vec3(1.0), 0.12), planet);
    ground = land; lit = light; kind = sort; state = vec4(look.x * 25500.0, look.yzw); // the heat was packed in steps of 100 degrees
    shown = smoothstep(${GLARE[0].toFixed(2)}, ${GLARE[1].toFixed(2)}, length(place) / star);
    sunward = vec2(-place.x, place.y) / max(length(place), 0.001); // on the screen y points down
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
    this.bodies = this.program(PLACE, paintBody(SKY), { place: 0, body: 1, land: 2, color: 3, light: 5, look: 6, sort: 7 }, ['center', 'zoom', 'full', 'smallest', 'largest', 'ring', 'star']);
    this.star = this.program(PLACE_STAR, PAINT_STAR, { corner: 4 }, ['center', 'zoom', 'screen', 'star']);
    this.lists = Object.fromEntries([['place', 2, gl.FLOAT], ['body', 2, gl.FLOAT], ['land', 3, gl.UNSIGNED_BYTE], ['color', 3, gl.UNSIGNED_BYTE], ['corner', 2, gl.FLOAT], ['light', 1, gl.FLOAT], ['look', 4, gl.UNSIGNED_BYTE], ['sort', 3, gl.UNSIGNED_BYTE]].map(([name, count, type], at) => {
      const buffer = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, buffer); gl.enableVertexAttribArray(at);
      gl.vertexAttribPointer(at, count, type, type === gl.UNSIGNED_BYTE, 0, 0); // colours from 0-255 to 0-1
      return [name, buffer];
    }));
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, gl.createBuffer()); // the order to draw in
    this.send('corner', new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
    gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    gl.clearColor(...SKY, 1);
    this.largestPoint = gl.getParameter(gl.ALIASED_POINT_SIZE_RANGE)[1]; // in screen pixels
    this.masses = this.looks = this.lit = null; // send everything again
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
    const lit = highlighted(f, view);
    this.sendLight(f, lit);
    const { bodies, star } = this, side = Math.min(width, height), starSize = starRadius(f.cfg.rIn, camera.scale, side);
    const full = this.fullSize(f, camera, sizeOfAll(starSize, camera.scale)), smallest = smallestDot(camera.scale);
    const zoom = [2 * camera.scale / width, 2 * camera.scale / height];
    this.send('place', f.pos, gl.STREAM_DRAW);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.useProgram(bodies.program);
    gl.uniform2f(bodies.center, camera.cx, camera.cy); gl.uniform2f(bodies.zoom, ...zoom);
    gl.uniform1f(bodies.full, full * sharpness); gl.uniform1f(bodies.smallest, smallest * sharpness);
    const largest = Math.min(LARGEST, this.largestPoint / 2 / sharpness - RING - 1); // chips differ in how large a point can be
    gl.uniform1f(bodies.largest, largest * sharpness); gl.uniform1f(bodies.ring, RING * sharpness);
    gl.uniform1f(bodies.star, starSize / camera.scale); // in AU, like the places
    gl.drawElements(gl.POINTS, f.m.length, gl.UNSIGNED_SHORT, 0);
    gl.useProgram(star.program); // the star last, so no crowd of bodies hides it
    gl.uniform2f(star.center, camera.cx, camera.cy); gl.uniform2f(star.zoom, ...zoom);
    gl.uniform2f(star.screen, w, h); gl.uniform1f(star.star, starSize * sharpness);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    const text = this.text, radius = i => Math.min(largest, Math.max(smallest * (f.m[i] >= f.planet ? PLANET : 1), smallest + full * this.radius[i]));
    text.setTransform(sharpness, 0, 0, sharpness, 0, 0); text.clearRect(0, 0, width, height);
    drawLabels(text, f, view, width, height, radius, lit);
    this.drawnRadius = radius; // for clicks
  }

  // The star radius that the sizes of all bodies on the screen are worked out from.
  fullSize(f, camera, size) {
    const usual = Math.min(FULL, size), close = usual * Math.max(1, camera.scale / CLOSE) ** GROW;
    if (close === usual) return usual;
    // The planet whose moons are in view decides, so that none of them ends up inside it.
    const [w, h] = [this.canvas.clientWidth, this.canvas.clientHeight];
    const limits = f.diag.planets.filter(planet => planet.moons.length).map(planet => {
      const i = f.id.indexOf(planet.id), x = camera.x(f.pos[2 * i]), y = camera.y(f.pos[2 * i + 1]);
      if (i < 0 || x < 0 || x > w || y < 0 || y > h) return Infinity;
      return CLEAR * Math.min(...planet.moons.map(moon => moon.a * (1 - moon.e))) * camera.scale / this.radius[i];
    });
    return Math.max(usual, Math.min(close, ...limits));
  }
  // The zooms from which a body is worth looking at, the widest first: with all its moons in view, without the outermost one, and so on. One of
  // them shows the body itself, LOOK pixels large. Some moons are a hundred times farther out than others, so one view does not show them all.
  closeUps(f, camera, id) {
    const reach = (f.diag.planets.find(planet => planet.id === id)?.moons ?? []).map(moon => moon.a * (1 + moon.e));
    const wanted = Math.min(LOOK, LOOK_PART * Math.min(this.canvas.clientWidth, this.canvas.clientHeight)), size = FULL * this.radius[f.id.indexOf(id)];
    return [...reach.map(au => camera.across(1.25 * au)), Math.min(MAX_ZOOM, CLOSE * Math.max(1, wanted / size) ** (1 / GROW))].sort((a, b) => a - b);
  }

  // How bright each body is, sent only when other ones are highlighted or the list of bodies has changed.
  sendLight(f, lit) {
    const key = lit && [...lit].join();
    if (this.lit?.of === f.id && this.lit.key === key) return;
    this.lit = { of: f.id, key };
    this.send('light', Float32Array.from(f.id, id => !lit || lit.has(id) ? 1 : DIM), this.gl.STATIC_DRAW);
  }

  // Sizes and colours change only when a body does. In a young disk that is several times a second, and then usually one body of thousands, so
  // the looks of the others are kept. On a phone, working them all out again would stop the picture for a moment each time.
  sendLooks(f) {
    const n = f.m.length, known = this.iceLine === f.cfg.iceLine && this.looks, places = known ? matching(known.of.id, f.id) : null;
    const lists = { body: new Float32Array(2 * n), land: new Uint8Array(3 * n), color: new Uint8Array(3 * n), look: new Uint8Array(4 * n), sort: new Uint8Array(3 * n) };
    const small = [], large = [];
    for (let i = 0; i < n; i++) {
      const j = places ? places[i] : i;
      if (known && j >= 0 && LOOKS.every(name => known.of[name][j] === f[name][i])) {
        for (const name in lists) { const list = lists[name], wide = list.length / n; for (let k = 0; k < wide; k++) list[wide * i + k] = known.lists[name][wide * j + k]; }
      } else {
        const planet = planetLike(f.m[i], f.planet), { land, all } = bodyColors(f, i, planet);
        lists.body.set([bodyRadius(f.m[i]), planet], 2 * i);
        lists.land.set(land, 3 * i); lists.color.set(all, 3 * i);
        lists.look.set([f.glow[i], f.air[i], f.sea[i], f.ice[i]], 4 * i);
        lists.sort.set([gassy(f.gas[i] / f.m[i]), veiled(f.air[i] / 255, 10 * f.temperature[i]), chance(f.id[i], 5)].map(v => 255 * v), 3 * i); // the last makes its pattern its own
      }
      (f.m[i] > GROWING * f.planet ? large : small).push(i);
    }
    this.masses = f.m; this.iceLine = f.cfg.iceLine; this.looks = { of: f, lists }; this.radius = lists.body.filter((_, k) => k % 2 === 0);
    for (const name in lists) this.send(name, lists[name], this.gl.STATIC_DRAW);
    large.sort((a, b) => f.m[a] - f.m[b]); // the heaviest last, so no small body covers a planet
    this.gl.bufferData(this.gl.ELEMENT_ARRAY_BUFFER, Uint16Array.from(small.concat(large)), this.gl.STATIC_DRAW);
  }
}
