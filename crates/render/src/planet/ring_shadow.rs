//! Ombre des anneaux sur la planète dans la passe `planets` (lot 2b d'E1.2, CA-121 « anneaux sur Saturne »). Données par sphère
//! dessinée (même indice que les instances), bande radiale des anneaux et échantillonneur : bindings 2 à 4 du groupe d'ombres
//! (groupe 3) ; le calcul est dans `shaders/shadows/ring_shadow.part.wgsl` (miroir CPU : `rings::shadow`).
//!
//! Un groupe de liaison par bande d'anneaux (clé de matériau) : les corps sans anneaux utilisent une bande factice, jamais lue
//! (le drapeau `axis.w` des instances est 0).

use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};
use glam::DQuat;
use pandora_coords::UniversePos;

use super::library::MaterialLibrary;
use crate::device::GpuContext;
use crate::frame::BodyDraw;
use crate::light::LightSource;
use crate::rings::{RING_LAYERS, RingSpec};

/// Miroir de `RingShadow` de `ring_shadow.part.wgsl` (112 octets).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct RingShadowInstance {
    /// xyz : normale du plan des anneaux (repère vue) ; w : 1 si actif.
    pub axis: [f32; 4],
    /// x : rayon intérieur (m) ; y : rayon extérieur de la bande, u = 1 (m) ; z : bord de la matière (m).
    pub extent: [f32; 4],
    /// xyz : Soleil relatif au centre du corps (repère vue, m) ; w : rayon du Soleil (m).
    pub sun: [f32; 4],
    /// Par zone : (0, tau / alpha moyen, borne u, 0).
    pub layers: [[f32; 4]; RING_LAYERS],
}

impl RingShadowInstance {
    /// Corps sans anneaux, ou ombre coupée.
    pub const INACTIVE: Self = Self {
        axis: [0.0, 1.0, 0.0, 0.0],
        extent: [0.0; 4],
        sun: [0.0; 4],
        layers: [[0.0; 4]; RING_LAYERS],
    };

    /// Instance d'un corps à anneaux : `orientation` (monde -> vue incluse) tourne +Y (le pôle, normale du plan) ; `to_sun_view` :
    /// Soleil relatif au centre du corps, repère vue (m). L'échelle est réelle (D116 : aucune ombre en mode agrandi).
    pub fn new(
        spec: &RingSpec,
        orientation: DQuat,
        to_sun_view: glam::DVec3,
        sun_radius_m: f64,
    ) -> Self {
        let axis = (orientation * glam::DVec3::Y).as_vec3();
        let sun = to_sun_view.as_vec3();
        Self {
            axis: [axis.x, axis.y, axis.z, 1.0],
            extent: [
                spec.inner_m as f32,
                spec.outer_m as f32,
                spec.edge_m as f32,
                0.0,
            ],
            sun: [sun.x, sun.y, sun.z, sun_radius_m as f32],
            layers: spec
                .layers
                .map(|l| [0.0, l.tau / l.mean_alpha.max(1.0e-6), l.u_max, 0.0]),
        }
    }
}

/// État GPU de l'ombre des anneaux de la passe `planets`.
pub(super) struct RingShadows {
    buffer: wgpu::Buffer,
    capacity: usize,
    instances: Vec<RingShadowInstance>,
    /// Clé de la bande d'anneaux de chaque instance (`None` : pas d'anneaux).
    keys: Vec<Option<String>>,
    dummy_view: wgpu::TextureView,
    sampler: wgpu::Sampler,
    groups: HashMap<Option<String>, wgpu::BindGroup>,
}

impl RingShadows {
    /// Entrées de disposition 2 à 4 du groupe d'ombres.
    pub fn layout_entries() -> [wgpu::BindGroupLayoutEntry; 3] {
        [
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(
                        std::mem::size_of::<RingShadowInstance>() as u64,
                    ),
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2Array,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 4,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ]
    }

    pub fn new(gpu: &GpuContext, capacity: usize) -> Self {
        let device = &gpu.device;
        let dummy = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("planets-ring-strip-dummy"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let dummy_view = dummy.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("planets-ring-strip"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        Self {
            buffer: Self::make_buffer(device, capacity),
            capacity,
            instances: Vec::new(),
            keys: Vec::new(),
            dummy_view,
            sampler,
            groups: HashMap::new(),
        }
    }

    fn make_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("planets-ring-shadows"),
            size: (capacity.max(1) * std::mem::size_of::<RingShadowInstance>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    pub fn begin_frame(&mut self) {
        self.instances.clear();
        self.keys.clear();
    }

    /// Ajoute l'instance de la sphère suivante. Ombre active seulement si `enabled` (ombres allumées, échelle réelle) et si le
    /// corps a des anneaux (`library`).
    pub fn push(
        &mut self,
        library: &MaterialLibrary,
        body: &BodyDraw,
        to_view: DQuat,
        light: Option<&LightSource>,
        enabled: bool,
    ) {
        let rings = library.rings(&body.material.0);
        let to_sun = light.map(|l| (UniversePos::delta_m(body.position, l.position), l.radius_m));
        match (rings, to_sun) {
            (Some((spec, _)), Some((to_sun, radius_m)))
                if enabled && to_sun.length_squared() > 0.0 =>
            {
                let instance = RingShadowInstance::new(
                    spec,
                    to_view * body.orientation,
                    to_view * to_sun,
                    radius_m,
                );
                self.instances.push(instance);
                self.keys.push(Some(body.material.0.clone()));
            }
            _ => {
                self.instances.push(RingShadowInstance::INACTIVE);
                self.keys.push(None);
            }
        }
    }

    /// Les liaisons déjà construites ne sont plus valables (nouvelles anneaux enregistrés, tampon d'ensembles réalloué).
    pub fn invalidate(&mut self) {
        self.groups.clear();
    }

    /// Envoie les instances au GPU (réalloue le tampon au besoin) ; `true` si le tampon a été réalloué.
    pub fn upload(&mut self, gpu: &GpuContext) -> bool {
        let grown = self.instances.len() > self.capacity;
        if grown {
            self.capacity = self.instances.len().next_power_of_two();
            self.buffer = Self::make_buffer(&gpu.device, self.capacity);
            self.groups.clear();
        }
        if !self.instances.is_empty() {
            gpu.queue
                .write_buffer(&self.buffer, 0, bytemuck::cast_slice(&self.instances));
        }
        grown
    }

    /// Construit les liaisons manquantes des clés de la frame.
    pub fn prepare_groups(
        &mut self,
        gpu: &GpuContext,
        layout: &wgpu::BindGroupLayout,
        sets: &wgpu::Buffer,
        profile: &wgpu::Buffer,
        lights: &wgpu::Buffer,
        library: &MaterialLibrary,
    ) {
        for key in &self.keys {
            if self.groups.contains_key(key) {
                continue;
            }
            let strip = key
                .as_ref()
                .and_then(|k| library.rings(k))
                .map(|(_, texture)| texture.array_view());
            let view = strip.as_ref().unwrap_or(&self.dummy_view);
            let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("planets-shadows"),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: sets.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: profile.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: self.buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: lights.as_entire_binding(),
                    },
                ],
            });
            self.groups.insert(key.clone(), group);
        }
    }

    /// Liaison de la sphère `index` de la frame.
    pub fn group(&self, index: usize) -> &wgpu::BindGroup {
        &self.groups[&self.keys[index]]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_shadow_instance_is_112_bytes_like_the_wgsl_struct() {
        assert_eq!(std::mem::size_of::<RingShadowInstance>(), 112);
    }
}
