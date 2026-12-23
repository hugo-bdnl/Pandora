//! Surfaces générées des planètes créées (ADR-0032 point 5) : textures cube par corps, téléversées hors du fil de rendu.
//!
//! - [`SurfaceHub`] (clonable, envoyable entre fils) : le fil de génération appelle `stage`, qui crée les textures et
//!   remplit des tampons mappés ; le fil de rendu ne copie jamais d'octets.
//! - [`SurfaceStore`] (passe `planets`) : à chaque image, enregistre au plus [`COPY_BYTES_PER_FRAME`] de copies GPU
//!   (des bandes de lignes, `copy`), puis met la nouvelle surface en service d'un coup. Jusque-là le corps garde sa
//!   surface précédente, ou sa teinte unie.
//!
//! L'albédo stocké est un motif relatif : `réflectance = texel² x mul + add` ([`albedo_terms`]), de moyenne égale à
//! l'albédo de Bond quel qu'il soit, sans recalcul quand l'albédo change.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::device::GpuContext;
use crate::pass::with_validation_scope;

mod copy;

use copy::{Cursor, copy_band, face_stride, padded};

/// Copies GPU enregistrées par image au plus.
pub const COPY_BYTES_PER_FRAME: u64 = 2 * 1024 * 1024;
/// Faces d'un cube.
const FACES: u32 = 6;

/// Cartes d'une surface : `albedo[niveau]` et `relief[niveau]` portent six faces RGBA8 à la suite (+X, -X, +Y, -Y, +Z,
/// -Z). `relief` vide : surface lisse.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceImage {
    pub face_size: u32,
    pub albedo: Vec<Vec<u8>>,
    pub relief: Vec<Vec<u8>>,
    /// Valeur linéaire codée par l'octet 255 (`valeur = (octet / 255)² x encoding_max`).
    pub encoding_max: f32,
    /// Facteur qui ramène la moyenne des valeurs décodées à 1.
    pub reflectance_scale: f32,
    /// Plus grande réflectance relative d'un canal, après `reflectance_scale`.
    pub reflectance_peak: f32,
}

impl SurfaceImage {
    /// Mémoire vidéo de la surface (octets).
    pub fn gpu_bytes(&self) -> u64 {
        self.albedo
            .iter()
            .chain(&self.relief)
            .map(|level| level.len() as u64)
            .sum()
    }

    fn check(&self) -> Result<(), String> {
        let levels = self.face_size.checked_ilog2().map_or(0, |l| l as usize + 1);
        let complete = |maps: &[Vec<u8>]| {
            maps.len() == levels
                && maps.iter().enumerate().all(|(level, bytes)| {
                    let side = (self.face_size >> level) as usize;
                    bytes.len() == side * side * 4 * FACES as usize
                })
        };
        let valid = self.face_size.is_power_of_two()
            && complete(&self.albedo)
            && (self.relief.is_empty() || complete(&self.relief));
        valid
            .then_some(())
            .ok_or_else(|| format!("surface incohérente (face de {} texels)", self.face_size))
    }
}

/// `(mul, add)` tels que `réflectance = texel² x mul + add` (`texel` : valeur lue, dans [0 ; 1]). Moyenne = `albedo`.
/// Quand `albedo x pic` dépasse 1, le contraste est réduit juste assez (mêmes motifs, même moyenne).
pub fn albedo_terms(albedo: f32, encoding_max: f32, scale: f32, peak: f32) -> (f32, f32) {
    let albedo = albedo.clamp(0.0, 1.0);
    let contrast = if peak > 1.0 && albedo * peak > 1.0 {
        (1.0 - albedo) / (albedo * (peak - 1.0))
    } else {
        1.0
    };
    (
        albedo * contrast * scale * encoding_max,
        albedo * (1.0 - contrast),
    )
}

/// `RENDER_ATTACHMENT` : wgpu met à zéro une face avant sa première copie partielle ; il le fait alors par une passe
/// d'effacement, et non en copiant des dizaines de Mio de zéros, hors plafond. `COPY_SRC` : relecture par les tests.
fn surface_usages() -> wgpu::TextureUsages {
    let usages = wgpu::TextureUsages::TEXTURE_BINDING
        | wgpu::TextureUsages::COPY_DST
        | wgpu::TextureUsages::RENDER_ATTACHMENT;
    if cfg!(test) {
        usages | wgpu::TextureUsages::COPY_SRC
    } else {
        usages
    }
}

struct Upload {
    texture: wgpu::Texture,
    staging: wgpu::Buffer,
    face_size: u32,
}

/// Surface préparée, à copier.
struct Staged {
    key: u64,
    maps: Vec<Upload>,
    /// Prochaine ligne à copier.
    cursor: Cursor,
    info: Info,
}

#[derive(Debug, Clone, Copy)]
struct Info {
    bytes: u64,
    encoding_max: f32,
    scale: f32,
    peak: f32,
}

enum Command {
    Upload(Box<Staged>),
    Remove(u64),
}

struct Shared {
    device: wgpu::Device,
    inbox: Mutex<Vec<Command>>,
    resident_bytes: AtomicU64,
}

/// Point d'entrée des surfaces, partagé entre le fil de génération et la passe `planets`.
#[derive(Clone)]
pub struct SurfaceHub(Arc<Shared>);

fn extent(side: u32) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width: side,
        height: side,
        depth_or_array_layers: 1,
    }
}

impl SurfaceHub {
    pub fn new(device: &wgpu::Device) -> Self {
        Self(Arc::new(Shared {
            device: device.clone(),
            inbox: Mutex::new(Vec::new()),
            resident_bytes: AtomicU64::new(0),
        }))
    }

    fn push(&self, command: Command) {
        // Un fil qui panique en tenant ce verrou ne laisse qu'une liste de commandes : elle reste utilisable.
        self.0
            .inbox
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(command);
    }

    fn upload_of(&self, label: &str, face_size: u32, levels: &[Vec<u8>]) -> Result<Upload, String> {
        let device = &self.0.device;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: face_size,
                height: face_size,
                depth_or_array_layers: FACES,
            },
            mip_level_count: levels.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: surface_usages(),
            view_formats: &[],
        });
        let size = face_stride(face_size) * u64::from(FACES);
        let staging = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("planets-surface-staging"),
            size,
            // `MAP_WRITE` : écrit directement en mémoire visible, sans tampon intermédiaire de wgpu recopié à l'envoi
            // suivant (qui aurait lieu sur le fil de rendu).
            usage: wgpu::BufferUsages::MAP_WRITE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: true,
        });
        {
            let mut view = staging
                .slice(..)
                .get_mapped_range_mut()
                .map_err(|e| format!("tampon de transfert : {e}"))?;
            let mut bytes = vec![0_u8; usize::try_from(size).map_err(|e| e.to_string())?];
            let mut at = 0;
            for face in 0..FACES as usize {
                for (level, data) in levels.iter().enumerate() {
                    let side = (face_size >> level) as usize;
                    let (row, pitch) = (side * 4, padded(side as u32 * 4) as usize);
                    for y in 0..side {
                        let from = (face * side + y) * row;
                        bytes[at..at + row].copy_from_slice(&data[from..from + row]);
                        at += pitch;
                    }
                }
            }
            view.copy_from_slice(&bytes);
        }
        staging.unmap();
        Ok(Upload {
            texture,
            staging,
            face_size,
        })
    }

    /// Prépare la surface du corps `key` (à appeler hors du fil de rendu) : elle remplacera la précédente.
    ///
    /// # Errors
    /// Cartes incohérentes, ou refus du GPU (validation, mémoire vidéo épuisée).
    pub fn stage(&self, key: u64, image: &SurfaceImage) -> Result<(), String> {
        image.check()?;
        // Portée propre à cette passe : sans elle, une allocation refusée ne serait qu'une erreur non capturée et la
        // texture invalide casserait ensuite les images de la scène.
        let memory = self
            .0
            .device
            .push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let built = with_validation_scope(&self.0.device, || {
            let mut maps =
                vec![self.upload_of("planets-surface-albedo", image.face_size, &image.albedo)?];
            if !image.relief.is_empty() {
                maps.push(self.upload_of(
                    "planets-surface-relief",
                    image.face_size,
                    &image.relief,
                )?);
            }
            Ok::<_, String>(maps)
        });
        // La mémoire d'abord : les erreurs de validation qui suivent un refus n'en sont que la conséquence.
        if let Some(error) = pollster::block_on(memory.pop()) {
            return Err(format!("mémoire vidéo épuisée : {error}"));
        }
        let maps = built.map_err(|e| e.to_string())??;
        self.push(Command::Upload(Box::new(Staged {
            key,
            maps,
            cursor: Cursor::default(),
            info: Info {
                bytes: image.gpu_bytes(),
                encoding_max: image.encoding_max,
                scale: image.reflectance_scale,
                peak: image.reflectance_peak,
            },
        })));
        Ok(())
    }

    /// Libère la surface du corps `key` (il retrouve sa teinte unie).
    pub fn remove(&self, key: u64) {
        self.push(Command::Remove(key));
    }

    /// Mémoire vidéo des surfaces en service (octets), sans les téléversements en cours.
    pub fn resident_bytes(&self) -> u64 {
        self.0.resident_bytes.load(Ordering::Relaxed)
    }
}

struct Resident {
    group: wgpu::BindGroup,
    info: Info,
}

/// Côté rendu : les surfaces en service et les copies en attente.
pub(crate) struct SurfaceStore {
    hub: SurfaceHub,
    pub(crate) layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// Cube 1 x 1 « normale de la sphère » des surfaces lisses.
    flat: wgpu::Texture,
    flat_written: bool,
    resident: HashMap<u64, Resident>,
    pending: VecDeque<Box<Staged>>,
}

fn cube_view(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::Cube),
        ..Default::default()
    })
}

impl SurfaceStore {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let cube = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::Cube,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("planets-surface"),
            entries: &[
                cube(3),
                cube(4),
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("planets-surface"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 16,
            ..Default::default()
        });
        let flat = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("planets-surface-flat"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: FACES,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        Self {
            hub: SurfaceHub::new(device),
            layout,
            sampler,
            flat,
            flat_written: false,
            resident: HashMap::new(),
            pending: VecDeque::new(),
        }
    }

    pub(crate) fn hub(&self) -> SurfaceHub {
        self.hub.clone()
    }

    /// `(mul, add, liaison présente)` de la surface en service de `key`.
    pub(crate) fn terms(&self, key: u64, albedo: f32) -> Option<(f32, f32)> {
        let info = self.resident.get(&key)?.info;
        Some(albedo_terms(
            albedo,
            info.encoding_max,
            info.scale,
            info.peak,
        ))
    }

    pub(crate) fn group(&self, key: u64) -> Option<&wgpu::BindGroup> {
        self.resident.get(&key).map(|r| &r.group)
    }

    fn write_flat(&mut self, gpu: &GpuContext) {
        if self.flat_written {
            return;
        }
        // Octet 128 : écart nul (`sphere.wgsl` et `generated.part.wgsl`).
        for face in 0..FACES {
            gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.flat,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: 0,
                        z: face,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                &[128, 128, 128, 255],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4),
                    rows_per_image: Some(1),
                },
                extent(1),
            );
        }
        self.flat_written = true;
    }

    fn receive(&mut self) {
        // Jamais d'attente sur le fil de rendu : la liste sera relue à l'image suivante.
        let Ok(mut inbox) = self.hub.0.inbox.try_lock() else {
            return;
        };
        for command in inbox.drain(..) {
            match command {
                Command::Upload(staged) => {
                    self.pending.retain(|p| p.key != staged.key);
                    self.pending.push_back(staged);
                }
                Command::Remove(key) => {
                    self.pending.retain(|p| p.key != key);
                    self.resident.remove(&key);
                }
            }
        }
    }

    /// Reçoit les commandes (préparation de l'image).
    pub(crate) fn prepare(&mut self, gpu: &GpuContext) {
        self.write_flat(gpu);
        self.receive();
    }

    /// Enregistre les copies d'une image dans l'encodeur de la frame : pas de soumission à part.
    pub(crate) fn record_copies(&mut self, gpu: &GpuContext, encoder: &mut wgpu::CommandEncoder) {
        let mut room = COPY_BYTES_PER_FRAME;
        while let Some(mut staged) = self.pending.pop_front() {
            let maps = staged.maps.len();
            let face_size = staged.maps[0].face_size;
            while let Some(band) = staged
                .cursor
                .take(face_size, maps, room, COPY_BYTES_PER_FRAME)
            {
                copy_band(encoder, &staged.maps[band.map], &band);
                room -= band.cost;
            }
            if !staged.cursor.done(maps) {
                self.pending.push_front(staged);
                break;
            }
            let resident = self.bind(gpu, &staged);
            self.resident.insert(staged.key, resident);
            // Libérer des centaines de Mio de transfert coûte des millisecondes : pas sur le fil de rendu.
            if let Err(e) = std::thread::Builder::new()
                .name("surface-release".to_owned())
                .spawn(move || drop(staged))
            {
                log::debug!("libération d'un transfert sur le fil de rendu : {e}");
            }
        }
        let bytes = self.resident.values().map(|r| r.info.bytes).sum();
        self.hub.0.resident_bytes.store(bytes, Ordering::Relaxed);
    }

    fn bind(&self, gpu: &GpuContext, staged: &Staged) -> Resident {
        let albedo = cube_view(&staged.maps[0].texture);
        let relief = cube_view(staged.maps.get(1).map_or(&self.flat, |m| &m.texture));
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("planets-surface"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&albedo),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&relief),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        Resident {
            group,
            info: staged.info,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Moyenne de `réflectance` sur des texels de motif relatif de moyenne 1 : l'albédo, à tout albédo, sans dépasser 1.
    #[test]
    fn the_albedo_terms_keep_the_mean_and_never_exceed_one() {
        let (encoding_max, scale) = (3.0_f32, 1.25_f32);
        // Deux texels de parts égales : réflectances relatives 0,4 et 1,6.
        let texels = [0.4_f32, 1.6].map(|r| (r / (scale * encoding_max)).sqrt());
        for albedo in [0.0_f32, 0.05, 0.25, 0.503, 0.72, 0.9, 1.0] {
            let (mul, add) = albedo_terms(albedo, encoding_max, scale, 1.6);
            let values = texels.map(|t| t * t * mul + add);
            let mean = (values[0] + values[1]) / 2.0;
            assert!((mean - albedo).abs() < 1e-6, "{albedo} : {mean}");
            assert!(values[1] <= 1.0 + 1e-6 && values[0] >= -1e-6, "{albedo}");
        }
    }

    #[test]
    fn an_incomplete_chain_is_refused() {
        let image = SurfaceImage {
            face_size: 4,
            albedo: vec![vec![0; 4 * 4 * 4 * 6]],
            relief: Vec::new(),
            encoding_max: 3.0,
            reflectance_scale: 1.0,
            reflectance_peak: 1.0,
        };
        assert!(image.check().is_err());
    }
}
