// Smooth motion on a device that gets only a few pictures per second. Between two pictures every body goes round the star by itself.
// A picture shows the bodies in the year `shown`: a little later than `t`, the last step that was worked out (make_picture in engine/src/show.rs).
// What is on screen runs a little behind, so that the next picture is there in time, also when the connection stutters.
import { matching } from './engine.js';

const BEHIND = [0.45, 6]; // seconds: usually, and at most, while pictures come seldom (one per 2 seconds with 50,000 bodies) or irregularly
const LOST = 3; // seconds; farther behind than this, jump ahead
const SLOWEST = 0.5; // share of the speed, while a longer wait is being prepared for: going on slowly looks better than standing still
const TURN = 2 * Math.PI;

export class Motion {
  pictures = []; // the newest last
  year = null; // what is on screen
  behind = BEHIND[0];
  add(picture) {
    const last = this.pictures.at(-1);
    if (last && (picture.shown < last.shown || picture.cfg.seed !== last.cfg.seed)) { this.pictures = []; this.year = null; } // another run
    if (picture.shown === last?.shown) this.pictures.pop();
    this.pictures.push({ ...picture, polar: polar(picture.pos) }); // now, so that there is less to do when it is this picture's turn
    if (this.pictures.length > 20) this.pictures.shift();
    const now = performance.now(), gap = (now - this.arrived) / 1000 || 0;
    this.behind = Math.min(BEHIND[1], Math.max(BEHIND[0], 1.3 * gap, 0.99 * this.behind)); // after a long wait, be prepared for another
    this.arrived = now;
  }

  // The picture for this moment. `from` is the one it was made of.
  at(now) {
    const newest = this.pictures.at(-1), first = this.pictures[0], speed = newest.actual; // years per second
    const seconds = this.year === null ? 0 : (now - this.before) / 1000;
    const wanted = newest.shown + speed * ((now - this.arrived) / 1000 - this.behind);
    this.before = now;
    if (!newest.playing) this.year = newest.shown;
    else if (this.year === null || wanted - this.year > LOST * speed) this.year = wanted;
    else this.year += Math.max(SLOWEST * speed * seconds, speed * seconds + (wanted - this.year) * Math.min(1, seconds)); // run on, and make up for differences slowly
    this.year = Math.min(newest.shown, Math.max(first.shown, this.year));

    while (this.pictures.length > 2 && this.pictures[1].shown < this.year) this.pictures.shift();
    const [a, b = a] = this.pictures;
    if (a === b || this.year >= b.shown) return { ...b, from: b };
    if (this.a !== a || this.b !== b) { this.a = a; this.b = b; this.bodies = paths(a, b, matching(a.id, b.id)); this.moons = moonPaths(a, b); }
    const part = (this.year - a.shown) / (b.shown - a.shown);
    const pos = along(this.bodies, part);
    turnMoons(pos, this.moons, part);
    return { ...b, t: this.year, shown: this.year, pos, from: b };
  }
}

// Distance from the star and angle of every body.
function polar(places) {
  const list = new Float32Array(places.length);
  for (let i = 0; i < places.length; i += 2) {
    list[i] = Math.hypot(places[i], places[i + 1]); list[i + 1] = Math.atan2(places[i + 1], places[i]);
  }
  return list;
}

// Four numbers for each: distance from the star and angle in the earlier picture, and how much they change until the later one.
function paths(a, b, places) {
  const from = a.polar, to = b.polar, list = new Float32Array(2 * to.length), pull = TURN * Math.sqrt(b.cfg.starMass) * (b.shown - a.shown);
  for (let i = 0; 2 * i < to.length; i++) {
    const j = places ? places[i] : i, r = to[2 * i], angle = to[2 * i + 1];
    if (j < 0) { list[4 * i] = r; list[4 * i + 1] = angle; continue; }
    const r0 = from[2 * j], angle0 = from[2 * j + 1];
    // Close to the star a body may go round more than once between two pictures. Kepler's law tells about how far it went.
    const expected = pull / ((r0 + r) / 2) ** 1.5, turn = angle - angle0;
    list[4 * i] = r0; list[4 * i + 1] = angle0; list[4 * i + 2] = r - r0; list[4 * i + 3] = turn + TURN * Math.round((expected - turn) / TURN);
  }
  return list;
}

// Moons go round their planet on the way, often many times between two pictures. Its orbit tells about how far each one gets.
function moonPaths(a, b) {
  const seen = (f, planet, moon) => { const x = f.pos[2 * moon] - f.pos[2 * planet], y = f.pos[2 * moon + 1] - f.pos[2 * planet + 1]; return [Math.hypot(x, y), Math.atan2(y, x)]; };
  return b.diag.planets.flatMap(planet => planet.moons.flatMap(({ id, days, backwards }) => {
    const [p0, m0, p1, m1] = [a.id.indexOf(planet.id), a.id.indexOf(id), b.id.indexOf(planet.id), b.id.indexOf(id)];
    if (Math.min(p0, m0, p1, m1) < 0) return [];
    const [[r0, angle0], [r1, angle1]] = [seen(a, p0, m0), seen(b, p1, m1)];
    const expected = (backwards ? -1 : 1) * TURN * 365.25 * (b.shown - a.shown) / days, turn = angle1 - angle0;
    return [{ planet: p1, moon: m1, r0, angle0, further: r1 - r0, turn: turn + TURN * Math.round((expected - turn) / TURN) }];
  }));
}

function turnMoons(places, moons, part) {
  for (const { planet, moon, r0, angle0, further, turn } of moons) {
    const r = r0 + part * further, angle = angle0 + part * turn;
    places[2 * moon] = places[2 * planet] + r * Math.cos(angle); places[2 * moon + 1] = places[2 * planet + 1] + r * Math.sin(angle);
  }
}

function along(paths, part) {
  const places = new Float32Array(paths.length / 2);
  for (let i = 0; i < paths.length; i += 4) {
    const r = paths[i] + part * paths[i + 2], angle = paths[i + 1] + part * paths[i + 3];
    places[i / 2] = r * Math.cos(angle); places[i / 2 + 1] = r * Math.sin(angle);
  }
  return places;
}
