// The view from above: what the camera looks at and how far it is zoomed in. Everything that turns simulation
// coordinates (AU) into screen pixels, or back, is here and in star.js, so a 3D view only has to replace these and renderer.js.
import { shownAt } from './star.js';
const MIN_ZOOM = 1; // pixels per AU; far enough out to see scattered planets
export const MAX_ZOOM = 5e5; // and close enough to look at a small one
const PICK_RADIUS = 10; // pixels
const FLIGHT = matchMedia('(prefers-reduced-motion: reduce)').matches ? 0 : 900; // milliseconds from one view to another
const smooth = part => part * part * (3 - 2 * part); // starts and ends gently

export class Camera {
  cx = 0; cy = 0; scale = 150; // centre (AU) and pixels per AU
  flight = null; // while the view moves by itself
  moved = false; // whether someone changed the view since the last fit()
  constructor(canvas) { this.canvas = canvas; }
  // Shows the starting disk. Its edge is not sharp: half of the solids are left at rOut, and nearly nothing at the rim of the view.
  fit(cfg) { this.moved = false; this.flight = null; this.cx = this.cy = 0; this.scale = this.whole(cfg); }
  whole(cfg) { return this.across(1.3 * cfg.rOut); }
  // The zoom at which this many AU to each side of the middle can be seen.
  across(au) { return Math.min(MAX_ZOOM, this.side / (2 * au)); }
  get side() { return Math.min(this.canvas.clientWidth, this.canvas.clientHeight); } // the shorter one, in pixels
  x(au) { return this.canvas.clientWidth / 2 + (au - this.cx) * this.scale; }
  y(au) { return this.canvas.clientHeight / 2 - (au - this.cy) * this.scale; }
  zoom(factor) { this.moved = true; this.flight = null; this.scale = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, this.scale * factor)); }
  pan(dx, dy) { this.moved = true; this.flight = null; this.cx -= dx / this.scale; this.cy += dy / this.scale; } // by screen pixels
  // Flies to a body, or to the whole system if there is none. `zoom` gives the zoom to end with. It is a function, because the window
  // can change its size on the way: on a phone a sheet may open.
  flyTo(id, zoom) { this.moved = true; this.flight = { id, zoom, start: performance.now(), from: this.scale }; }
  // Called before every drawing. Goes on with a flight, and keeps the body that is followed in the middle.
  move(frame, followed) {
    const { flight } = this, id = flight ? flight.id : followed, i = frame.id.indexOf(id);
    if (!flight && i < 0) return;
    const place = () => i < 0 ? [0, 0] : shownAt(frame, i, this.scale, this.side); // depends on the zoom
    if (!flight) { [this.cx, this.cy] = place(); return; }
    // The body starts from where it is on the screen, and glides to the middle while the zoom changes by the same factor in equal times.
    flight.away ??= place().map((v, k) => (v - [this.cx, this.cy][k]) * this.scale);
    const part = FLIGHT ? smooth(Math.min(1, (performance.now() - flight.start) / FLIGHT)) : 1;
    this.scale = flight.from * (flight.zoom() / flight.from) ** part;
    const [x, y] = place();
    this.cx = x - (1 - part) * flight.away[0] / this.scale; this.cy = y - (1 - part) * flight.away[1] / this.scale;
    if (part === 1) { this.flight = null; this.moved = id !== null; }
  }
  // Id of the body at a point on the canvas, or of the nearest one if there is one close by, or null. radius(i) is how large body i is drawn.
  // `frame` has every body where it is shown.
  pick(frame, px, py, radius) {
    let best = Infinity, id = null;
    for (let i = 0; i < frame.id.length; i++) {
      const d = (this.x(frame.pos[2 * i]) - px) ** 2 + (this.y(frame.pos[2 * i + 1]) - py) ** 2;
      if (d < best && d < Math.max(PICK_RADIUS, radius(i)) ** 2) { best = d; id = frame.id[i]; }
    }
    return id;
  }
}
