// Keeps bodies that go round the star very fast from seeming to run backwards.
// At a quarter of a year per second, a body at 0.05 AU goes round the star 22 times a second. A screen shows only 20 to 60 pictures in that time, so from
// one to the next it gets most of a round further, and the eye takes the shorter way: backwards, like the wheels of a car in a film.
// So what is too fast to follow is shown going round more slowly. Only on the screen, and only its angle: how far out it is stays right. As soon as it is
// slow enough again it catches up, and in a pause every body is where it really is.
import { matching } from './engine.js';
import { moonsOf } from './star.js';

// ASSUMPTION, for the eye only: up to EXACT rounds per second bodies are shown as they are. Faster ones get closer and closer to FASTEST, so that the inner
// ones still overtake the outer ones.
const EXACT = 1.5, FASTEST = 2.5;
const PER_PICTURE = 1 / 8; // of a round, at most, however few pictures a slow device draws
const SETTLE = 0.5; // seconds in which the distance follows. On a long ellipse it changes many times a second, which would only flicker
const CLOSE = 0.1; // radians; nearer than this to its real place, a body has caught up
const LONGEST = 0.25; // seconds between two pictures that still count as motion, after the page was in the background for example
const ROUND = 2 * Math.PI;

const shownSpeed = speed => speed <= EXACT ? speed : FASTEST - (FASTEST - EXACT) * Math.exp((EXACT - speed) / (FASTEST - EXACT));

export class Whirl {
  // For each body the angle at which it is shown and its distance, or NaN if it is shown where it is.
  angle = new Float32Array(); distance = new Float32Array();
  last = null; // the picture before
  now = 0; // and when it was drawn, in milliseconds
  shown = null;
  made = new Map(); // the angles of moons that a hit has made, by the number of their planet

  // The picture `f` with the fast bodies turned back to where they are shown. `now` is the time in milliseconds.
  at(f, now) {
    const { last } = this;
    if (last === f) return this.shown; // drawn again, because the view moved
    const years = last ? f.shown - last.shown : 0, seconds = Math.min(LONGEST, Math.max(0.001, (now - this.now) / 1000));
    if (!f.playing || !last || last.cfg.seed !== f.cfg.seed || years < 0) {
      this.angle = new Float32Array(f.id.length).fill(NaN); this.distance = this.angle.slice();
      this.last = f; this.now = now;
      return this.shown = f;
    }
    if (years === 0 && last.id === f.id) return this.shown; // the same moment
    const places = matching(last.id, f.id);
    if (places) for (const name of ['angle', 'distance']) this[name] = Float32Array.from(places, (old => j => j < 0 ? NaN : old[j])(this[name]));

    // Kepler's third law: rounds per second = sqrt(mass of the star) / distance^1.5 * years per second. So one distance decides which bodies are too fast.
    const pace = Math.sqrt(f.cfg.starMass) * years / seconds, tooFast = (pace / EXACT) ** (2 / 3), pos = f.pos.slice(), moons = moonsOf(f);
    for (let i = 0; i < f.id.length; i++) {
      const x = f.pos[2 * i], y = f.pos[2 * i + 1], square = x * x + y * y;
      if (isNaN(this.angle[i]) && square > tooFast * tooFast || moons.has(i)) continue;
      const distance = Math.sqrt(square), real = Math.atan2(y, x);
      if (isNaN(this.angle[i])) { this.angle[i] = real; this.distance[i] = distance; continue; } // it has just become too fast, and goes on from here
      this.distance[i] += (distance - this.distance[i]) * Math.min(1, seconds / SETTLE);
      const speed = pace / this.distance[i] ** 1.5;
      let step = Math.min(PER_PICTURE, shownSpeed(speed) * seconds) * ROUND;
      if (speed <= EXACT) {
        const behind = (((real - this.angle[i] - step) % ROUND) + ROUND) % ROUND, extra = (EXACT - speed) * seconds * ROUND;
        if (behind < Math.max(CLOSE, extra) || behind > ROUND - CLOSE) { this.angle[i] = this.distance[i] = NaN; continue; }
        step += extra;
      }
      this.angle[i] = (this.angle[i] + step) % ROUND;
      pos[2 * i] = this.distance[i] * Math.cos(this.angle[i]); pos[2 * i + 1] = this.distance[i] * Math.sin(this.angle[i]);
    }
    for (const [moon, planet] of moons) for (const k of [0, 1]) pos[2 * moon + k] += pos[2 * planet + k] - f.pos[2 * planet + k]; // they stay with it
    this.turnMade(f, years, seconds);
    this.last = f; this.now = now;
    return this.shown = { ...f, pos, made: this.made };
  }

  // Moons made by a hit are no bodies of their own, so a picture has no places for them, only their orbits.
  turnMade(f, years, seconds) {
    const angles = new Map();
    for (const { id, moons } of f.diag.planets) for (const moon of moons.filter(m => m.id === null)) {
      const step = Math.min(PER_PICTURE, shownSpeed(365.25 * years / moon.days / seconds) * seconds) * ROUND;
      angles.set(id, (this.made.get(id) ?? moon.angle) + step);
    }
    this.made = angles;
  }
}
