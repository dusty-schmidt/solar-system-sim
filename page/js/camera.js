// The view from above: what the camera looks at and how far it is zoomed in. Everything that turns simulation
// coordinates (AU) into screen pixels, or back, is here, so a 3D view only has to replace this file and renderer.js.
const MIN_ZOOM = 1, MAX_ZOOM = 1e5; // pixels per AU; far enough out to see scattered planets
const PICK_RADIUS = 10; // pixels

export class Camera {
  cx = 0; cy = 0; scale = 150; // centre (AU) and pixels per AU
  moved = false; // whether someone changed the view since the last fit()
  constructor(canvas) { this.canvas = canvas; }
  // Shows the starting disk. Its edge is not sharp: half of the solids are left at rOut, and nearly nothing at the rim of the view.
  fit(cfg) { this.moved = false; this.cx = this.cy = 0; this.scale = Math.min(this.canvas.clientWidth, this.canvas.clientHeight) / (2.6 * cfg.rOut); }
  x(au) { return this.canvas.clientWidth / 2 + (au - this.cx) * this.scale; }
  y(au) { return this.canvas.clientHeight / 2 - (au - this.cy) * this.scale; }
  zoom(factor) { this.moved = true; this.scale = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, this.scale * factor)); }
  pan(dx, dy) { this.moved = true; this.cx -= dx / this.scale; this.cy += dy / this.scale; } // by screen pixels
  // Puts a body in the middle. Called before every drawing, this follows it.
  centre(frame, id) {
    const i = frame.id.indexOf(id);
    if (i >= 0) { this.moved = true; this.cx = frame.pos[2 * i]; this.cy = frame.pos[2 * i + 1]; }
  }
  // Zooms so that this many AU to each side of the middle can be seen.
  show(au) { this.moved = true; this.scale = Math.min(MAX_ZOOM, 0.4 * Math.min(this.canvas.clientWidth, this.canvas.clientHeight) / au); }
  // Id of the body nearest to a point on the canvas, or null if none is close.
  pick(frame, px, py) {
    let best = PICK_RADIUS ** 2, id = null;
    for (let i = 0; i < frame.id.length; i++) {
      const d = (this.x(frame.pos[2 * i]) - px) ** 2 + (this.y(frame.pos[2 * i + 1]) - py) ** 2;
      if (d < best) { best = d; id = frame.id[i]; }
    }
    return id;
  }
}
