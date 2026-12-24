// Gravity between bodies on the graphics card (WebGPU, https://www.w3.org/TR/webgpu/). Every body pulls on every other one.
// Close pulls are split as in encounter.js: the card returns only the share K that belongs in the kick.
//
// Graphics cards calculate with 32-bit numbers, good to about 7 digits. The star's pull and the orbits stay on the
// processor in 64 bits; only the much weaker pull between bodies is worked out here. Distances keep their precision because each
// position is sent as a whole number of cells plus a small remainder: cells are subtracted exactly, whatever the distance from the star.
// Results differ from the processor's in about the 7th digit, and may differ between graphics cards.
import { rcritFactor, splitForces } from './encounter.js';

const CELLS = 1024; // per AU
const GROUP = 64;
const shader = `
struct Job { n: u32, G: f32, e2: f32, pad: f32 }
struct Body { cell: vec3<i32>, near: f32, rest: vec3<f32>, m: f32, r: f32, a: f32, b: f32, c: f32 }
@group(0) @binding(0) var<uniform> job: Job;
@group(0) @binding(1) var<storage, read> bodies: array<Body>;
@group(0) @binding(2) var<storage, read_write> pull: array<vec4<f32>>;

// changeover() in encounter.js, with rcrit = cbrt(near_i^3 + near_j^3) (r_i + r_j)
fn share(d2: f32, p: f32, q: f32, r: f32) -> f32 {
  let top = max(p, q);
  if (top == 0.0) { return 1.0; }
  let ratio = min(p, q) / top;
  let a = 1.0 + ratio * ratio * ratio;
  var g = 1.13;
  for (var k = 0; k < 3; k++) { g = (2.0 * g + a / (g * g)) / 3.0; }
  let rc = g * top * r;
  let y = (sqrt(d2) / rc - 0.1) / 0.9;
  if (y <= 0.0) { return 0.0; }
  if (y >= 1.0) { return 1.0; }
  return y * y / (2.0 * y * y - 2.0 * y + 1.0);
}

@compute @workgroup_size(${GROUP}) fn main(@builtin(global_invocation_id) id: vec3<u32>) {
  let i = id.x;
  if (i >= job.n) { return; }
  let me = bodies[i];
  var sum = vec3<f32>(0.0);
  for (var j = 0u; j < job.n; j++) {
    let o = bodies[j];
    let d = vec3<f32>(o.cell - me.cell) * ${1 / CELLS} + (o.rest - me.rest);
    let d2 = dot(d, d);
    let r2 = d2 + job.e2;
    var k = o.m / (r2 * sqrt(r2));
    let reach = (me.near + o.near) * (me.r + o.r); // never less than rcrit
    if (d2 < reach * reach) {
      if (i == j) { continue; }
      k *= share(d2, me.near, o.near, me.r + o.r);
    }
    sum += k * d;
  }
  pull[i] = vec4<f32>(job.G * sum, 0.0);
}`;
const WORDS = 12; // 32-bit numbers per Body

export class GpuGravity {
  // Resolves to null where there is no usable graphics card. A software stand-in is refused unless `anyAdapter` is set (tests).
  static async create({ anyAdapter = false } = {}) {
    try {
      const gpu0 = globalThis.navigator?.gpu;
      let adapter = null; // Chromium on Linux can answer null while the driver is still starting
      for (let k = 0; gpu0 && !adapter && k < 4; k++) { if (k) await new Promise(r => setTimeout(r, 300)); adapter = await gpu0.requestAdapter({ powerPreference: 'high-performance' }); }
      const info = adapter?.info;
      if (!adapter || (!anyAdapter && (info?.isFallbackAdapter || /swiftshader|llvmpipe/i.test(`${info?.architecture} ${info?.device} ${info?.description}`)))) return null;
      const device = await adapter.requestDevice(), gpu = new GpuGravity(device, info);
      await gpu.ready;
      return gpu;
    } catch (e) { console.warn('Graphics card not used:', e.message); return null; }
  }
  constructor(device, info) {
    this.device = device; this.name = [info?.vendor, info?.architecture].filter(Boolean).join(' ') || 'graphics card';
    this.capacity = 0; this.lost = null;
    device.lost.then(e => { this.lost = e.message || 'The graphics card stopped responding'; });
    this.job = device.createBuffer({ size: 16, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST });
    this.ready = device.createComputePipelineAsync({ layout: 'auto', compute: { module: device.createShaderModule({ code: shader }), entryPoint: 'main' } })
      .then(p => { this.pipeline = p; });
  }
  reserve(n) {
    if (n <= this.capacity) return;
    for (const b of [this.bodies, this.pull, this.back]) b?.destroy();
    const d = this.device, size = this.capacity = n;
    this.data = new ArrayBuffer(4 * WORDS * size);
    this.ints = new Int32Array(this.data); this.floats = new Float32Array(this.data);
    this.bodies = d.createBuffer({ size: 4 * WORDS * size, usage: GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_DST });
    this.pull = d.createBuffer({ size: 16 * size, usage: GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_SRC });
    this.back = d.createBuffer({ size: 16 * size, usage: GPUBufferUsage.MAP_READ | GPUBufferUsage.COPY_DST });
    this.bind = d.createBindGroup({ layout: this.pipeline.getBindGroupLayout(0),
      entries: [this.job, this.bodies, this.pull].map((buffer, binding) => ({ binding, resource: { buffer } })) });
  }
  // Fills s.ax, s.ay and s.az, close pulls split: what solver.accelerations and splitForces do together on the processor.
  async accelerations(s) {
    const { n, x, y, z, m } = s;
    if (!n) return;
    if (this.lost) throw new Error(this.lost);
    this.reserve(n);
    const { device: d, ints: I, floats: F } = this, thr = s.cfg.encounterMass;
    if (thr) throw new Error('The graphics card needs encounterMass 0');
    for (let i = 0, o = 0; i < n; i++, o += WORDS) {
      const cx = Math.round(x[i] * CELLS), cy = Math.round(y[i] * CELLS), cz = Math.round(z[i] * CELLS);
      I[o] = cx; I[o + 1] = cy; I[o + 2] = cz; F[o + 3] = rcritFactor(m[i], s.M);
      F[o + 4] = x[i] - cx / CELLS; F[o + 5] = y[i] - cy / CELLS; F[o + 6] = z[i] - cz / CELLS; F[o + 7] = m[i];
      F[o + 8] = Math.sqrt(x[i] * x[i] + y[i] * y[i] + z[i] * z[i]);
    }
    const job = new ArrayBuffer(16);
    new Uint32Array(job)[0] = n; new Float32Array(job).set([s.G, s.cfg.softening ** 2], 1);
    d.queue.writeBuffer(this.job, 0, job);
    d.queue.writeBuffer(this.bodies, 0, this.data, 0, 4 * WORDS * n);
    const e = d.createCommandEncoder(), pass = e.beginComputePass();
    pass.setPipeline(this.pipeline); pass.setBindGroup(0, this.bind); pass.dispatchWorkgroups(Math.ceil(n / GROUP)); pass.end();
    e.copyBufferToBuffer(this.pull, 0, this.back, 0, 16 * n);
    d.queue.submit([e.finish()]);
    await this.back.mapAsync(GPUMapMode.READ, 0, 16 * n);
    const a = new Float32Array(this.back.getMappedRange(0, 16 * n));
    for (let i = 0; i < n; i++) { s.ax[i] = a[4 * i]; s.ay[i] = a[4 * i + 1]; s.az[i] = a[4 * i + 2]; }
    this.back.unmap();
  }
  close() { this.device.destroy(); }
}

// Whether the card is faster than the processor for this many bodies: it depends on the computer and the browser (results/BENCH.md).
// Works out the pulls that s already has, both ways, and leaves s as it was. The best of five tries counts,
// and the card has to win clearly: measured in a real page, it lost by a sixth at 2,500 bodies when the two were about even.
export async function gpuIsFaster(gpu, s) {
  const { n, x, y, z, m, M, G, cfg } = s, copy = { n, x, y, z, m, M, G, cfg, ax: new Float64Array(n), ay: new Float64Array(n), az: new Float64Array(n) };
  let card = Infinity, processor = Infinity;
  for (let k = 0; k < 5; k++) { const t = performance.now(); await gpu.accelerations(copy); card = Math.min(card, performance.now() - t); }
  for (let k = 0; k < 5; k++) { const t = performance.now(); s.solver.accelerations(s); splitForces(s); processor = Math.min(processor, performance.now() - t); }
  return card < 0.8 * processor;
}
