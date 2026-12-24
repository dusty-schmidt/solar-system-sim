// Smooth motion on a device that gets only a few pictures per second. Between two pictures every body goes round the star by itself.
// What is on screen runs a little behind, so that the next picture is there in time, also when the connection stutters.
const BEHIND = [0.45, 2]; // seconds: usually, and at most, while pictures come irregularly
const LOST = 3; // seconds; farther behind than this, jump ahead
const TURN = 2 * Math.PI;

export class Motion {
  pictures = []; // the newest last
  year = null; // what is on screen
  behind = BEHIND[0];
  add(picture) {
    const last = this.pictures.at(-1);
    if (last && (picture.t < last.t || picture.cfg.seed !== last.cfg.seed)) { this.pictures = []; this.year = null; } // another run
    if (picture.t === last?.t) this.pictures.pop();
    this.pictures.push(picture);
    if (this.pictures.length > 20) this.pictures.shift();
    const now = performance.now(), gap = (now - this.arrived) / 1000 || 0;
    this.behind = Math.min(BEHIND[1], Math.max(BEHIND[0], 1.3 * gap, 0.99 * this.behind)); // after a long wait, be prepared for another
    this.arrived = now;
  }

  // The picture for this moment. `from` is the one it was made of.
  at(now) {
    const newest = this.pictures.at(-1), first = this.pictures[0], speed = newest.actual; // years per second
    const seconds = this.year === null ? 0 : (now - this.before) / 1000;
    const wanted = newest.t + speed * ((now - this.arrived) / 1000 - this.behind);
    this.before = now;
    if (!newest.playing) this.year = newest.t;
    else if (this.year === null || Math.abs(wanted - this.year) > LOST * speed) this.year = wanted;
    else this.year += speed * seconds + (wanted - this.year) * Math.min(1, seconds); // run on, and make up for differences slowly
    this.year = Math.min(newest.t, Math.max(first.t, this.year));

    while (this.pictures.length > 2 && this.pictures[1].t < this.year) this.pictures.shift();
    const [a, b = a] = this.pictures;
    if (a === b || this.year >= b.t) return { ...b, from: b };
    if (this.a !== a || this.b !== b) { this.a = a; this.b = b; this.bodies = paths(a, b, a.pos, b.pos, matching(a.id, b.id)); this.dots = paths(a, b, a.dots, b.dots, null); }
    const part = (this.year - a.t) / (b.t - a.t);
    return { ...b, t: this.year, pos: along(this.bodies, part), dots: along(this.dots, part), from: b };
  }
}

// For every body in the later picture, where it is in the earlier one. Null if nothing has changed.
function matching(before, after) {
  if (before === after) return null;
  const places = new Map(Array.from(before, (id, i) => [id, i]));
  return Array.from(after, id => places.get(id) ?? -1);
}

// Four numbers for each: distance from the star and angle in the earlier picture, and how much they change until the later one.
function paths(a, b, from, to, places) {
  const list = new Float32Array(2 * to.length), pull = TURN * Math.sqrt(b.cfg.starMass) * (b.t - a.t);
  const same = places || from.length === to.length; // light particles have no number, so when some are gone, the rest jumps
  for (let i = 0; 2 * i < to.length; i++) {
    const j = places ? places[i] : i, x = to[2 * i], y = to[2 * i + 1], r = Math.hypot(x, y), angle = Math.atan2(y, x);
    if (!same || j < 0) { list.set([r, angle, 0, 0], 4 * i); continue; }
    const r0 = Math.hypot(from[2 * j], from[2 * j + 1]), angle0 = Math.atan2(from[2 * j + 1], from[2 * j]);
    // Close to the star a body may go round more than once between two pictures. Kepler's law tells about how far it went.
    const expected = pull / ((r0 + r) / 2) ** 1.5, turn = angle - angle0;
    list.set([r0, angle0, r - r0, turn + TURN * Math.round((expected - turn) / TURN)], 4 * i);
  }
  return list;
}

function along(paths, part) {
  const places = new Float32Array(paths.length / 2);
  for (let i = 0; i < paths.length; i += 4) {
    const r = paths[i] + part * paths[i + 2], angle = paths[i + 1] + part * paths[i + 3];
    places[i / 2] = r * Math.cos(angle); places[i / 2 + 1] = r * Math.sin(angle);
  }
  return places;
}
