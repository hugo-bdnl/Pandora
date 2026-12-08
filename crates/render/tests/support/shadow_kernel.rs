//! Noyau de calcul des tests de paires d'ombre (lot 2c) : `shadow_sun_fraction` du shader des passes évaluée sur l'adaptateur réel.

#![allow(dead_code, clippy::disallowed_methods)]

use bytemuck::Pod;
use pandora_render::device::GpuContext;
use pandora_render::shadows::{SHADER_PART, ShadowSet};

const KERNEL: &str = "
@group(0) @binding(1) var<storage, read_write> out: array<f32>;
@group(0) @binding(2) var<storage, read> sets: array<ShadowSet>;
@group(0) @binding(3) var<storage, read> points: array<vec4<f32>>;
@compute @workgroup_size(64)
fn many(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= arrayLength(&points)) { return; }
    out[id.x] = shadow_sun_fraction(sets[id.x], points[id.x].xyz);
}
";

fn storage<T: Pod>(gpu: &GpuContext, data: &[T], out: bool) -> wgpu::Buffer {
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("pairs-kernel"),
        size: (std::mem::size_of_val(data).max(16)) as u64,
        usage: wgpu::BufferUsages::STORAGE
            | wgpu::BufferUsages::COPY_DST
            | if out {
                wgpu::BufferUsages::COPY_SRC
            } else {
                wgpu::BufferUsages::empty()
            },
        mapped_at_creation: false,
    });
    if !data.is_empty() {
        gpu.queue
            .write_buffer(&buffer, 0, bytemuck::cast_slice(data));
    }
    buffer
}

/// `shadow_sun_fraction(sets[i], points[i])` du shader des passes, évalué sur l'adaptateur réel.
pub fn gpu_fractions(gpu: &GpuContext, sets: &[ShadowSet], points: &[[f32; 4]]) -> Vec<f32> {
    let count = points.len();
    let source = format!("{SHADER_PART}\n{KERNEL}");
    let module = gpu
        .device
        .create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("pairs-kernel"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
    let entry = |binding, read_only| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    let bgl = gpu
        .device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[entry(1, false), entry(2, true), entry(3, true)],
        });
    let layout = gpu
        .device
        .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
    let pipeline = gpu
        .device
        .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("many"),
            layout: Some(&layout),
            module: &module,
            entry_point: Some("many"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        });
    let out = storage(gpu, &vec![0.0_f32; count], true);
    let sets_buf = storage(gpu, sets, false);
    let points_buf = storage(gpu, points, false);
    let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &bgl,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 1,
                resource: out.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: sets_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: points_buf.as_entire_binding(),
            },
        ],
    });
    let readback = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (count * 4) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
    {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: None,
            timestamp_writes: None,
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups((count as u32).div_ceil(64), 1, 1);
    }
    encoder.copy_buffer_to_buffer(&out, 0, &readback, 0, (count * 4) as u64);
    gpu.queue.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    readback.slice(..).map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    gpu.device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(pandora_render::device::GPU_WAIT_TIMEOUT),
        })
        .expect("attente");
    rx.recv().expect("canal").expect("mappage");
    let mapped = readback.slice(..).get_mapped_range().expect("plage");
    let values = bytemuck::cast_slice::<u8, f32>(&mapped).to_vec();
    drop(mapped);
    readback.unmap();
    values
}
