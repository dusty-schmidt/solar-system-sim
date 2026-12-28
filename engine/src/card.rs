//! Talks to the graphics card: sends it the bodies, starts gravity.wgsl and fetches the pulls.
//! It uses wgpu, a library that works with cards of any make, through Vulkan or, on a Mac, Metal.
use crate::gravity::Ranks;
use crate::settings::*;
use crate::sim::BATCH;
use crate::vectors::*;
use rayon::prelude::*;
use wgpu::BufferUsages as Use;

/// Must match gravity.wgsl: cells per AU, bodies worked out as one group, and parts of each sum.
const CELLS: f64 = 1024.0;
const WORKGROUP: u32 = 64;
const PARTS: u32 = 16;

pub struct Card {
    pub name: String,
    most: usize, // bodies that fit in the reserved memory
    device: wgpu::Device,
    queue: wgpu::Queue,               // work waiting for the card
    sum_parts: wgpu::ComputePipeline, // the two programs in gravity.wgsl
    add_parts: wgpu::ComputePipeline,
    connections: wgpu::BindGroup, // which memory is which variable in gravity.wgsl
    settings: wgpu::Buffer,
    bodies: wgpu::Buffer,
    pulls: wgpu::Buffer,
    copy_of_pulls: wgpu::Buffer, // the program's own memory cannot be read from here, but a copy can
}

/// One body as the card wants it. The names and the order are those in gravity.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Body {
    cell: [i32; 3],
    near: f32,
    rest: [f32; 3],
    mass: f32,
    from_star: f32,
    unused: [f32; 3], // the card wants every body to start at a multiple of 16 bytes
}

impl Card {
    /// Finds a graphics card. `any` also accepts one imitated by software, for tests.
    pub fn find(any: bool) -> Option<Card> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let all = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::VULKAN | wgpu::Backends::METAL));
        let real = |a: &wgpu::Adapter| matches!(a.get_info().device_type, wgpu::DeviceType::DiscreteGpu | wgpu::DeviceType::IntegratedGpu);
        let mut usable: Vec<wgpu::Adapter> = all.into_iter().filter(|a| any || real(a)).collect();
        usable.sort_by_key(|a| a.get_info().device_type != wgpu::DeviceType::DiscreteGpu); // a card of its own before a built-in one
        let adapter = usable.into_iter().next()?;
        let request = wgpu::DeviceDescriptor { memory_hints: wgpu::MemoryHints::Performance, ..Default::default() };
        let (device, queue) = pollster::block_on(adapter.request_device(&request)).ok()?;
        Some(Card::with_room_for(4096, adapter.get_info().name, device, queue))
    }

    /// Reserves memory on the card for `most` bodies.
    fn with_room_for(most: usize, name: String, device: wgpu::Device, queue: wgpu::Queue) -> Card {
        let code = device.create_shader_module(wgpu::include_wgsl!("gravity.wgsl"));
        let use_as = |usage| wgpu::BindingType::Buffer { ty: usage, has_dynamic_offset: false, min_binding_size: None };
        let slot = |binding, usage| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: use_as(usage),
            count: None,
        };
        let (read, write) = (wgpu::BufferBindingType::Storage { read_only: true }, wgpu::BufferBindingType::Storage { read_only: false });
        let slots = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[slot(0, wgpu::BufferBindingType::Uniform), slot(1, read), slot(2, write), slot(3, write)],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&slots)],
            immediate_size: 0,
        });
        let program = |name| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: None,
                layout: Some(&layout),
                module: &code,
                entry_point: Some(name),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let (sum_parts, add_parts) = (program("main"), program("add_parts"));

        let reserve = |bytes: usize, usage| {
            device.create_buffer(&wgpu::BufferDescriptor { label: None, size: bytes as u64, usage, mapped_at_creation: false })
        };
        let settings = reserve(32, Use::UNIFORM | Use::COPY_DST);
        let bodies = reserve(most * size_of::<Body>(), Use::STORAGE | Use::COPY_DST);
        let pulls = reserve(most * 16, Use::STORAGE | Use::COPY_SRC);
        let copy_of_pulls = reserve(most * 16, Use::MAP_READ | Use::COPY_DST);
        let parts = reserve(most * 16 * PARTS as usize, Use::STORAGE);
        let connections = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &slots,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: settings.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: bodies.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: pulls.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 3, resource: parts.as_entire_binding() },
            ],
        });
        Card { name, most, device, queue, sum_parts, add_parts, connections, settings, bodies, pulls, copy_of_pulls }
    }

    /// Lets the card work out the pull of all other bodies on each one, without the close share that close_passes.rs handles.
    /// The processor is free until it needs the answer.
    pub fn start(&mut self, position: &[Vector], mass: &[f64], star_mass: f64, softening: f64, ranks: &Ranks) {
        let one = |&i: &usize| pack(position[i], mass[i], star_mass);
        let bodies: Vec<Body> = ranks.order.par_iter().with_min_len(BATCH).map(one).collect();
        let count = bodies.len() as u32;
        if bodies.len() > self.most {
            *self = Card::with_room_for(2 * bodies.len(), self.name.clone(), self.device.clone(), self.queue.clone());
        }
        let numbers = [G as f32, (softening * softening) as f32, ranks.light_weight as f32, 0.0].map(f32::to_bits);
        let settings = [[count, ranks.heavy as u32, ranks.pulling as u32, ranks.inner as u32], numbers];
        self.queue.write_buffer(&self.settings, 0, bytemuck::cast_slice(&settings));
        self.queue.write_buffer(&self.bodies, 0, bytemuck::cast_slice(&bodies));

        // Write down what the card has to do, then hand it over in one go.
        let mut orders = self.device.create_command_encoder(&Default::default());
        let mut pass = orders.begin_compute_pass(&Default::default());
        pass.set_bind_group(0, &self.connections, &[]);
        pass.set_pipeline(&self.sum_parts);
        pass.dispatch_workgroups(count.div_ceil(WORKGROUP), PARTS, 1);
        pass.set_pipeline(&self.add_parts);
        pass.dispatch_workgroups(count.div_ceil(WORKGROUP), 1, 1);
        drop(pass);
        orders.copy_buffer_to_buffer(&self.pulls, 0, &self.copy_of_pulls, 0, 16 * count as u64);
        self.queue.submit([orders.finish()]);
    }

    /// Waits for the answer and writes it into `pull`.
    pub fn finish(&mut self, ranks: &Ranks, pull: &mut [Vector]) {
        let answer = self.copy_of_pulls.slice(..16 * ranks.order.len() as u64);
        answer.map_async(wgpu::MapMode::Read, |result| result.expect("cannot read from the graphics card"));
        self.device.poll(wgpu::PollType::wait_indefinitely()).expect("the graphics card stopped responding");
        let numbers = answer.get_mapped_range().expect("cannot read from the graphics card");
        for (&i, sum) in ranks.order.iter().zip(bytemuck::cast_slice::<u8, [f32; 4]>(&numbers)) {
            pull[i] = [sum[0] as f64, sum[1] as f64, sum[2] as f64];
        }
        drop(numbers);
        self.copy_of_pulls.unmap();
    }
}

/// 3 Hill radii (close_passes.rs) of a body, per AU of (its distance + that of the other one) from the star.
fn close_factor(mass: f64, star_mass: f64) -> f64 {
    1.5 * (mass / (3.0 * star_mass)).cbrt()
}

fn pack(position: Vector, mass: f64, star_mass: f64) -> Body {
    let cell = position.map(|p| (p * CELLS).round());
    let rest = [0, 1, 2].map(|k| (position[k] - cell[k] / CELLS) as f32);
    Body {
        cell: cell.map(|c| c as i32),
        near: close_factor(mass, star_mass) as f32,
        rest,
        mass: mass as f32,
        from_star: length(position) as f32,
        unused: [0.0; 3],
    }
}
