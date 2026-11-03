//! Uniforme de vue partagé par les passes de dessin du lot R1 (planètes, anneaux, points, marqueurs) : demi-ouverture
//! du champ, plan proche et taille de la cible. Chaque passe possède son propre tampon (écrit à chaque frame).

use bytemuck::{Pod, Zeroable};

use crate::pass::CameraInput;

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct ViewUniform {
    /// Demi-ouverture : `tan(fov_y / 2) * aspect`, `tan(fov_y / 2)`.
    pub tan_half: [f32; 2],
    pub near: f32,
    pub pad: f32,
    /// Taille de la cible en pixels.
    pub viewport_px: [f32; 2],
    pub pad2: [f32; 2],
}

impl ViewUniform {
    pub fn new(camera: &CameraInput, size_px: [u32; 2]) -> Self {
        let tan_y = (camera.fov_y_rad * 0.5).tan();
        let aspect = size_px[0] as f32 / size_px[1].max(1) as f32;
        Self {
            tan_half: [tan_y * aspect, tan_y],
            near: camera.near_m,
            pad: 0.0,
            viewport_px: [size_px[0] as f32, size_px[1] as f32],
            pad2: [0.0; 2],
        }
    }
}

/// Tampon uniforme, schéma de liaison et liaison correspondants.
pub struct ViewBinding {
    pub layout: wgpu::BindGroupLayout,
    buffer: wgpu::Buffer,
    pub bind_group: wgpu::BindGroup,
}

impl ViewBinding {
    pub fn new(device: &wgpu::Device, label: &str) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(label),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(
                        std::mem::size_of::<ViewUniform>() as u64
                    ),
                },
                count: None,
            }],
        });
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: std::mem::size_of::<ViewUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        Self {
            layout,
            buffer,
            bind_group,
        }
    }

    pub fn write(&self, queue: &wgpu::Queue, uniform: &ViewUniform) {
        queue.write_buffer(&self.buffer, 0, bytemuck::bytes_of(uniform));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_uniform_is_32_bytes() {
        assert_eq!(std::mem::size_of::<ViewUniform>(), 32);
    }
}
