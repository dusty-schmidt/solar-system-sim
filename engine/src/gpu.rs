//! Gravity between bodies on the graphics card, the same calculation as js/core/gravity-gpu.js.
//! `double` works in 64 bits, which browsers do not offer.
use crate::sim::{G, V3, len};

const CELLS: f64 = 1024.0; // per AU: 32-bit positions are sent as a whole number of cells and a remainder
const GROUP: u32 = 64;

const SHARE: &str = "
fn share(d2: real, p: real, q: real, r: real) -> real {
  let top = max(p, q);
  if (top == real(0.0)) { return real(1.0); }
  let ratio = min(p, q) / top;
  let a = real(1.0) + ratio * ratio * ratio;
  var g = real(1.13);
  for (var k = 0; k < ROOT_STEPS; k++) { g = (real(2.0) * g + a / (g * g)) / real(3.0); }
  let y = (sqrt(d2) / (g * top * r) - real(1.0) / real(10.0)) / (real(9.0) / real(10.0));
  if (y <= real(0.0)) { return real(0.0); }
  if (y >= real(1.0)) { return real(1.0); }
  return y * y / (real(2.0) * y * y - real(2.0) * y + real(1.0));
}
@compute @workgroup_size(64) fn main(@builtin(global_invocation_id) id: vec3<u32>) {
  let i = id.x;
  let n = u32(job.x);
  if (i >= n) { return; }
  let me = bodies[i];
  var sum = vec3<real>(real(0.0));
  for (var j = 0u; j < n; j++) {
    let o = bodies[j];
    let d = OFFSET;
    let d2 = dot(d, d);
    let r2 = d2 + job.z;
    var k = o.m / (r2 * sqrt(r2));
    let reach = (me.near + o.near) * (me.r + o.r);
    if (d2 < reach * reach) {
      if (i == j) { continue; }
      k *= share(d2, me.near, o.near, me.r + o.r);
    }
    sum += k * d;
  }
  pull[i] = vec4<real>(job.y * sum, real(0.0));
}";
const HEAD: &str = "
@group(0) @binding(0) var<storage, read> job: vec4<real>;
@group(0) @binding(1) var<storage, read> bodies: array<Body>;
@group(0) @binding(2) var<storage, read_write> pull: array<vec4<real>>;
";

pub struct Card {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    bind: wgpu::BindGroup,
    job: wgpu::Buffer,
    bodies: wgpu::Buffer,
    pull: wgpu::Buffer,
    back: wgpu::Buffer,
    double: bool,
    pub name: String,
}

impl Card {
    /// `capacity`: the largest number of bodies it will be asked for.
    pub fn new(capacity: usize, double: bool, any_adapter: bool) -> Self {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::VULKAN));
        let adapter = adapters.into_iter().find(|a| any_adapter || a.get_info().device_type == wgpu::DeviceType::DiscreteGpu).expect("no graphics card");
        let name = adapter.get_info().name;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_features: if double { wgpu::Features::SHADER_F64 } else { wgpu::Features::empty() },
            required_limits: wgpu::Limits::default(),
            memory_hints: wgpu::MemoryHints::Performance,
            ..Default::default()
        })).expect("graphics card refused");
        let (body, offset, steps) = if double {
            ("alias real = f64; struct Body { p: vec3<f64>, m: f64, near: f64, r: f64, a: f64, b: f64 }", "o.p - me.p", "6")
        } else {
            ("alias real = f32; struct Body { cell: vec3<i32>, near: f32, rest: vec3<f32>, m: f32, r: f32, a: f32, b: f32, c: f32 }",
                "vec3<f32>(o.cell - me.cell) * 0.0009765625 + (o.rest - me.rest)", "3")
        };
        let code = format!("{body}{HEAD}{SHARE}").replace("OFFSET", offset).replace("ROOT_STEPS", steps);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(code.into()) });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None, layout: None, module: &module, entry_point: Some("main"), compilation_options: Default::default(), cache: None,
        });
        use wgpu::BufferUsages as U;
        let wide = if double { 2 } else { 1 };
        let buffer = |size: usize, usage| device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (wide * size) as u64, usage, mapped_at_creation: false });
        let (job, bodies) = (buffer(16, U::STORAGE | U::COPY_DST), buffer(if double { 32 } else { 48 } * capacity, U::STORAGE | U::COPY_DST));
        let (pull, back) = (buffer(16 * capacity, U::STORAGE | U::COPY_SRC), buffer(16 * capacity, U::MAP_READ | U::COPY_DST));
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None, layout: &pipeline.get_bind_group_layout(0),
            entries: &[&job, &bodies, &pull].iter().enumerate().map(|(k, b)| wgpu::BindGroupEntry { binding: k as u32, resource: b.as_entire_binding() }).collect::<Vec<_>>(),
        });
        Card { device, queue, pipeline, bind, job, bodies, pull, back, double, name }
    }
    /// Pulls between bodies, without the close share that belongs to the drift.
    pub fn accelerations(&mut self, x: &[V3], m: &[f64], star: f64, softening: f64, out: &mut [V3]) {
        let n = x.len();
        let near = |m: f64| 1.5 * (m / (3.0 * star)).cbrt();
        let job = [n as f64, G, softening * softening, 0.0];
        if self.double {
            let data: Vec<[f64; 8]> = x.iter().zip(m).map(|(p, &m)| [p[0], p[1], p[2], m, near(m), len(*p), 0.0, 0.0]).collect();
            self.queue.write_buffer(&self.job, 0, bytemuck::cast_slice(&job));
            self.queue.write_buffer(&self.bodies, 0, bytemuck::cast_slice(&data));
        } else {
            let data: Vec<[u32; 12]> = x.iter().zip(m).map(|(p, &m)| {
                let c = p.map(|q| (q * CELLS).round());
                let f = |q: f64| (q as f32).to_bits();
                let i = |q: f64| q as i32 as u32;
                let rest = |k: usize| f(p[k] - c[k] / CELLS);
                [i(c[0]), i(c[1]), i(c[2]), f(near(m)), rest(0), rest(1), rest(2), f(m), f(len(*p)), 0, 0, 0]
            }).collect();
            self.queue.write_buffer(&self.job, 0, bytemuck::cast_slice(&job.map(|q| q as f32)));
            self.queue.write_buffer(&self.bodies, 0, bytemuck::cast_slice(&data));
        }
        let mut e = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = e.begin_compute_pass(&Default::default());
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind, &[]);
            pass.dispatch_workgroups((n as u32).div_ceil(GROUP), 1, 1);
        }
        let size = (n * if self.double { 32 } else { 16 }) as u64;
        e.copy_buffer_to_buffer(&self.pull, 0, &self.back, 0, size);
        self.queue.submit([e.finish()]);
        let part = self.back.slice(..size);
        part.map_async(wgpu::MapMode::Read, |r| r.expect("could not read from the graphics card"));
        self.device.poll(wgpu::PollType::wait_indefinitely()).expect("the graphics card stopped responding");
        {
            let data = part.get_mapped_range().expect("could not read from the graphics card");
            if self.double { for (a, q) in out.iter_mut().zip(bytemuck::cast_slice::<u8, [f64; 4]>(&data)) { *a = [q[0], q[1], q[2]]; } }
            else { for (a, q) in out.iter_mut().zip(bytemuck::cast_slice::<u8, [f32; 4]>(&data)) { *a = [q[0] as f64, q[1] as f64, q[2] as f64]; } }
        }
        self.back.unmap();
    }
}
