// What a planet looks like from close by: the program that the graphics chip runs for each pixel of a body.
// It treats the disk on the screen as the front of a ball, and paints that ball with "noise": random bumps, large and small ones added up. Nothing here
// is calculated by the simulation. What is, is how much sea, ice, air and gas there is and how hot the rock is (engine/src/surface.rs, heat.rs).
import { DIRTY_ICE, GLOWS, HOT, ICE, SEA } from './colors.js';

const number = v => v.toFixed(4);
const color = rgb => `vec3(${rgb.map(v => number(v / 255))})`;
// The same steps as in colors.js, written as code for the chip.
const hotSteps = HOT.slice(1).map(([degrees, rgb], k) => `c = mix(c, ${color(rgb)}, clamp((t - ${number(HOT[k][0])}) / ${number(degrees - HOT[k][0])}, 0.0, 1.0));`).join('\n    ');

// `sky` is the colour of the background, as three numbers from 0 to 1.
export const paintBody = sky => `
  precision highp float;
  const vec3 SKY = vec3(${sky.map(number)});
  const float OWN = 40.0; // spreads the planets far apart in the noise
  uniform float ring;
  varying vec3 tint, ground; varying vec4 state; varying vec3 kind; varying float pixels, size, grown, lit; varying vec2 sunward;

  // ---- noise: a random number for every corner of a grid, and smooth in between ----
  float random(vec3 p) { p = fract(p * vec3(0.3183, 0.3679, 0.4142) + vec3(0.1, 0.17, 0.23)); p *= 17.0; return fract(p.x * p.y * p.z * (p.x + p.y + p.z)); }
  float noise(vec3 p) {
    vec3 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
    return mix(mix(mix(random(i), random(i + vec3(1, 0, 0)), f.x), mix(random(i + vec3(0, 1, 0)), random(i + vec3(1, 1, 0)), f.x), f.y),
      mix(mix(random(i + vec3(0, 0, 1)), random(i + vec3(1, 0, 1)), f.x), mix(random(i + vec3(0, 1, 1)), random(i + vec3(1, 1, 1)), f.x), f.y), f.z);
  }
  // Bumps of five sizes added up, each half as large as the one before. On average 0.5.
  float bumps(vec3 p) {
    float sum = 0.0, part = 0.5;
    for (int k = 0; k < 5; k++) { sum += part * noise(p); p = p * 2.03 + 7.1; part *= 0.5; }
    return sum + 0.016;
  }
  // Craters: in some cells of a grid there is one. Darker inside, brighter at the rim.
  float craters(vec3 p, float many) {
    vec3 cell = floor(p); float sum = 0.0;
    for (int x = -1; x <= 1; x++) for (int y = -1; y <= 1; y++) for (int z = -1; z <= 1; z++) {
      vec3 at = cell + vec3(x, y, z);
      float r = random(at + 3.7);
      if (r > many) continue;
      float wide = 0.25 + 0.4 * random(at + 9.2), d = length(p - at - vec3(random(at), random(at + 1.3), random(at + 2.6))) / wide;
      sum += smoothstep(0.75, 0.95, d) * (1.0 - smoothstep(0.95, 1.5, d)) * (0.1 + 0.3 * r / many) - (1.0 - smoothstep(0.6, 0.95, d)) * 0.3;
    }
    return clamp(sum, -0.5, 0.6);
  }
  vec3 hot(float t) {
    vec3 c = ${color(HOT[0][1])};
    ${hotSteps}
    return c;
  }

  // ---- what there can be on a ball. p: a point on it, p.y along its axis ----
  vec3 clouds_of_giant(vec3 p, float own) {
    float waves = bumps(p * vec3(3.0, 9.0, 3.0) + own), wide = 3.0 + 4.0 * fract(own * 7.3);
    float height = p.y + 0.07 * (waves - 0.5);
    float band = noise(vec3(height * wide, own, 0.0)) * 0.65 + noise(vec3(height * wide * 3.1, own, 5.0)) * 0.35;
    float streaks = bumps(vec3(p.x * 2.0, height * 26.0, p.z * 2.0) + own);
    vec3 c = ground * (0.5 + 0.55 * band + 0.3 * streaks);
    c = mix(c, vec3(dot(c, vec3(0.33))) * 1.25, 0.35 * smoothstep(0.55, 0.8, band)); // the bright bands are paler
    vec2 storm = vec2(atan(p.x, p.z), p.y) - vec2(0.0, 0.32 - 0.64 * step(0.5, fract(own * 3.7))); // one large storm, on half of them
    float oval = length(storm * vec2(1.0, 2.1)) / 0.22;
    return mix(c, ground * vec3(1.0, 0.62, 0.5), step(0.5, fract(own * 5.1)) * 0.8 * (1.0 - smoothstep(0.6, 1.1, oval)));
  }
  vec3 solid_ground(vec3 p, float own, float air, float sea, float ice, float veil) {
    float land = bumps(p * 1.9 + own), fine = bumps(p * 7.0 + own);
    vec3 c = ground * (0.55 + 0.55 * land + 0.4 * fine);
    c = mix(c, c * 0.6, 0.7 * smoothstep(0.54, 0.62, bumps(p * 1.3 - own))); // dark plains of old lava
    if (air < 0.6) c *= 1.0 + (1.0 - air) * (craters(p * 2.6 + own, 0.4) + 0.7 * craters(p * 6.5 + own, 0.5));
    // The land is drowned up to a height that leaves the right part of it dry.
    float shore = 0.5 + (sea - 0.5) * 0.5;
    float wet = sea > 0.0 ? 1.0 - smoothstep(shore - 0.012, shore + 0.012, land) : 0.0;
    c = mix(c, ${color(SEA)} * (0.75 + 0.7 * smoothstep(shore - 0.14, shore, land)), wet);
    // Ice starts at the poles. With enough of it everything is white, with cracks.
    float cracks = smoothstep(0.035, 0.0, abs(bumps(p * 2.4 + own + 4.0) - 0.5)) * 0.35;
    float dirt = fract(own / OWN * 13.7), tar = dirt * smoothstep(0.62 - 0.3 * dirt, 0.7 - 0.22 * dirt, bumps(p * 1.6 - own * 0.7));
    vec3 frozen = mix(${color(ICE)}, ${color(DIRTY_ICE)}, tar) * (0.72 + 0.4 * fine) * mix(vec3(1.0), vec3(0.75, 0.55, 0.42), cracks);
    if (air < 0.6) frozen *= 1.0 + 0.8 * craters(p * 3.1 + own, 0.3);
    c = mix(c, frozen, smoothstep(-0.05, 0.05, abs(p.y) + 0.35 * (land - 0.5) - 1.0 + 1.2 * ice) * step(0.01, ice));
    // Clouds: closed over a hot planet, white shreds over a wet one, hardly any over a desert.
    float shreds = bumps(p * vec3(2.2, 4.4, 2.2) + bumps(p * 3.0 + own) * 1.4 - own);
    c = mix(c, vec3(0.95), air * (0.12 + 0.75 * max(sea, 0.4 * ice)) * smoothstep(0.5, 0.68, shreds));
    return mix(c, ground * (0.7 + 0.6 * shreds), veil);
  }

  void main() {
    vec2 from = (gl_PointCoord - 0.5) * pixels; float middle = length(from); // distance from the middle
    float inside = clamp(size + 0.5 - middle, 0.0, 1.0), ringed = clamp(size + ring + 0.5 - middle, 0.0, 1.0);
    float covered = mix(inside, ringed, grown);
    vec3 c = tint;
    float close = grown * smoothstep(4.0, 10.0, size); // on a dot of a few pixels nothing of this could be seen
    if (close > 0.0 && inside > 0.0) {
      vec2 flat_ = from / size; float r2 = min(1.0, dot(flat_, flat_));
      vec3 ball = vec3(flat_.x, -flat_.y, sqrt(1.0 - r2)); // z points to the viewer
      // Every planet has an axis of its own, for the eye: the simulation does not follow how they turn.
      float own = kind.z, lean = (own - 0.5) * 2.4, tip = 0.5 * fract(own * 11.7);
      vec3 p = vec3(cos(lean) * ball.x + sin(lean) * ball.y, cos(lean) * ball.y - sin(lean) * ball.x, ball.z);
      p = vec3(p.x, cos(tip) * p.y + sin(tip) * p.z, cos(tip) * p.z - sin(tip) * p.y);
      own *= OWN;
      vec3 surface = kind.x > 0.5 ? clouds_of_giant(p, own) : solid_ground(p, own, state.y, state.z, state.w, kind.y);
      float air = max(state.y, kind.x);
      surface = mix(surface, mix(vec3(0.45, 0.62, 0.9), ground, max(kind.x, kind.y)), 0.55 * air * pow(1.0 - ball.z, 3.0)); // the edge is seen through more air
      // Glowing rock: the crust is darker and has bright cracks, until all of it is liquid.
      float t = state.x, glows = smoothstep(${number(GLOWS[0])}, ${number(GLOWS[1])}, t);
      float seams = 1.0 - abs(2.0 * bumps(p * 2.6 + own) - 1.0) * 3.2, liquid = smoothstep(1300.0, 3000.0, t);
      float here = kind.x > 0.5 ? t * (0.7 + 0.6 * bumps(p * vec3(2.0, 9.0, 2.0) + own)) : t * mix(0.5 + 0.62 * smoothstep(0.35, 0.95, seams), 0.72 + 0.32 * clamp(seams, -0.6, 1.0), liquid);
      surface *= 1.0 - 0.6 * glows * (1.0 - kind.x);
      vec3 shine = hot(here) * smoothstep(${number(GLOWS[0])}, ${number(GLOWS[1])}, here);
      // The star lights one side. It is drawn a little above the disk, so that more than half of the planet can be seen. What glows needs no light.
      float day = 0.1 + 1.05 * smoothstep(-0.1, 0.95, dot(ball, normalize(vec3(sunward.x, -sunward.y, 0.75))));
      c = mix(c, lit * (surface * day * (1.0 - 0.7 * smoothstep(0.0, 0.6, max(shine.r, 0.0)) * glows) + shine * (0.45 + 0.6 * ball.z)), close);
    }
    gl_FragColor = vec4(c * inside + SKY * (covered - inside), covered);
  }`;
