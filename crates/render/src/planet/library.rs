//! Table des matériaux : texture d'albédo par clé de matériau, textures des anneaux, texture blanche de repli (lot R1).
//!
//! Un matériau est une liaison `group(1)` : tableau de textures 2D filtrable (une couche, ou plusieurs tuiles en
//! longitude, voir `TextureImage`) + échantillonneur trilinéaire anisotrope. Image entière : répétition en longitude,
//! bord répété aux pôles. Image en tuiles : bord répété aussi en longitude, car chaque tuile est échantillonnée
//! séparément (erreur d'au plus un demi-texel sur les lignes de jonction). Les corps sans texture (clés de test, clé
//! inconnue) utilisent la texture blanche 1 x 1 : le shader multiplie toujours la couleur d'instance par le texel, il
//! n'y a qu'un pipeline.
//!
//! Chargement : `load_dir` lit `<dossier>/<clé>.ktx2` (albédo) et `<dossier>/<clé>_rings.ktx2` (bande radiale des
//! anneaux, alpha). Un fichier illisible ou refusé par le GPU est journalisé et sauté : le corps garde son aspect
//! uni, le démarrage n'échoue pas.

use std::collections::HashMap;
use std::path::Path;

use crate::device::GpuContext;
use crate::pass::with_validation_scope;
use crate::planet::texture::{self, TextureData, TextureError, TextureImage};
use crate::rings::RingSpec;

/// Texture envoyée au GPU avec sa liaison.
pub struct BoundTexture {
    pub bind_group: wgpu::BindGroup,
    _texture: wgpu::Texture,
    bytes: usize,
    size_px: [u32; 2],
    layers: u32,
}

impl BoundTexture {
    /// Mémoire GPU occupée (octets).
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// Dimensions d'une couche.
    pub fn size_px(&self) -> [u32; 2] {
        self.size_px
    }

    /// Nombre de tuiles en longitude.
    pub fn layers(&self) -> u32 {
        self.layers
    }
}

/// Résultat de `load_dir`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LoadReport {
    pub loaded: Vec<String>,
    pub failed: Vec<(String, String)>,
}

pub struct MaterialLibrary {
    pub layout: wgpu::BindGroupLayout,
    /// Répétition en longitude (image entière).
    sampler_wrap: wgpu::Sampler,
    /// Bord répété en longitude (images en tuiles).
    sampler_clamp: wgpu::Sampler,
    white: BoundTexture,
    bodies: Vec<BoundTexture>,
    slots: HashMap<String, usize>,
    rings: HashMap<String, (RingSpec, BoundTexture)>,
}

/// Anisotropie maximale de l'échantillonneur : les planètes sont vues sous des incidences rasantes près du limbe.
const ANISOTROPY: u16 = 16;

/// Textures livrées mais pas encore échantillonnées par un shader : non chargées (121 Mo de VRAM économisés).
/// `earth_night` (Black Marble) attend le côté nuit de R2.
const UNUSED_KEYS: [&str; 1] = ["earth_night"];

impl MaterialLibrary {
    pub fn new(gpu: &GpuContext) -> Self {
        let device = &gpu.device;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("materials"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let sampler = |label: &str, u: wgpu::AddressMode| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some(label),
                address_mode_u: u,
                address_mode_v: wgpu::AddressMode::ClampToEdge,
                address_mode_w: wgpu::AddressMode::ClampToEdge,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                anisotropy_clamp: ANISOTROPY,
                ..Default::default()
            })
        };
        let sampler_wrap = sampler("materials-wrap", wgpu::AddressMode::Repeat);
        let sampler_clamp = sampler("materials-clamp", wgpu::AddressMode::ClampToEdge);
        let white_image = TextureImage {
            format: wgpu::TextureFormat::Rgba8Unorm,
            width: 1,
            height: 1,
            layers: 1,
            levels: vec![vec![255; 4]],
        };
        let white = Self::bind(gpu, &layout, &sampler_wrap, "white", &white_image.data())
            .expect("texture blanche 1 x 1 : toujours acceptée");
        Self {
            layout,
            sampler_wrap,
            sampler_clamp,
            white,
            bodies: Vec::new(),
            slots: HashMap::new(),
            rings: HashMap::new(),
        }
    }

    /// Envoie la texture et crée sa liaison dans une portée d'erreurs de validation : toute erreur wgpu devient un `Err`
    /// (le fichier est journalisé et sauté), jamais une erreur non capturée qui ferait tomber l'application.
    fn bind(
        gpu: &GpuContext,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        label: &str,
        image: &TextureData<'_>,
    ) -> Result<BoundTexture, TextureError> {
        match with_validation_scope(&gpu.device, || {
            Self::bind_unchecked(gpu, layout, sampler, label, image)
        }) {
            Ok(result) => result,
            Err(e) => Err(TextureError::Gpu(e.to_string())),
        }
    }

    fn bind_unchecked(
        gpu: &GpuContext,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        label: &str,
        image: &TextureData<'_>,
    ) -> Result<BoundTexture, TextureError> {
        let texture = texture::upload(gpu, label, image)?;
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let bind_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        });
        Ok(BoundTexture {
            bind_group,
            _texture: texture,
            bytes: image.gpu_bytes(),
            size_px: [image.width, image.height],
            layers: image.layers,
        })
    }

    /// Enregistre l'albédo de la clé `key` (remplace une texture précédente de même clé).
    pub fn add_body(
        &mut self,
        gpu: &GpuContext,
        key: &str,
        image: &TextureImage,
    ) -> Result<(), TextureError> {
        self.add_body_data(gpu, key, &image.data())
    }

    fn add_body_data(
        &mut self,
        gpu: &GpuContext,
        key: &str,
        image: &TextureData<'_>,
    ) -> Result<(), TextureError> {
        let sampler = if image.layers > 1 {
            &self.sampler_clamp
        } else {
            &self.sampler_wrap
        };
        let bound = Self::bind(gpu, &self.layout, sampler, key, image)?;
        match self.slots.get(key) {
            Some(&slot) => self.bodies[slot] = bound,
            None => {
                self.slots.insert(key.to_owned(), self.bodies.len());
                self.bodies.push(bound);
            }
        }
        Ok(())
    }

    /// Enregistre les anneaux du corps `key` : `image` est la bande radiale (u = 0 au bord intérieur), alpha compris.
    pub fn add_rings(
        &mut self,
        gpu: &GpuContext,
        key: &str,
        spec: RingSpec,
        image: &TextureImage,
    ) -> Result<(), TextureError> {
        self.add_rings_data(gpu, key, spec, &image.data())
    }

    fn add_rings_data(
        &mut self,
        gpu: &GpuContext,
        key: &str,
        spec: RingSpec,
        image: &TextureData<'_>,
    ) -> Result<(), TextureError> {
        let label = format!("{key}-rings");
        let bound = Self::bind(gpu, &self.layout, &self.sampler_clamp, &label, image)?;
        self.rings.insert(key.to_owned(), (spec, bound));
        Ok(())
    }

    /// Indice de la texture de `key`, `None` si elle n'est pas chargée.
    pub fn slot(&self, key: &str) -> Option<usize> {
        self.slots.get(key).copied()
    }

    /// Nombre de tuiles en longitude d'un indice (1 pour la texture blanche).
    pub fn tiles(&self, slot: Option<usize>) -> u32 {
        slot.map_or(1, |i| self.bodies[i].layers)
    }

    /// Liaison d'un indice ; `None` : texture blanche.
    pub fn bind_group(&self, slot: Option<usize>) -> &wgpu::BindGroup {
        match slot {
            Some(i) => &self.bodies[i].bind_group,
            None => &self.white.bind_group,
        }
    }

    pub fn rings(&self, key: &str) -> Option<&(RingSpec, BoundTexture)> {
        self.rings.get(key)
    }

    /// Nombre de textures d'albédo chargées (hors blanche).
    pub fn body_count(&self) -> usize {
        self.bodies.len()
    }

    /// Mémoire GPU totale des textures chargées (octets), mips compris (ENF-04).
    pub fn total_bytes(&self) -> usize {
        self.white.bytes
            + self.bodies.iter().map(BoundTexture::bytes).sum::<usize>()
            + self.rings.values().map(|(_, t)| t.bytes()).sum::<usize>()
    }

    /// Charge `<dir>/<clé>.ktx2` et `<dir>/<clé>_rings.ktx2`. Dossier absent : rapport vide. Ordre alphabétique.
    pub fn load_dir(&mut self, gpu: &GpuContext, dir: &Path) -> LoadReport {
        let mut report = LoadReport::default();
        let Ok(entries) = std::fs::read_dir(dir) else {
            return report;
        };
        let mut files: Vec<_> = entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "ktx2"))
            .collect();
        files.sort();
        for path in files {
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()).map(str::to_owned) else {
                continue;
            };
            if UNUSED_KEYS.contains(&stem.as_str()) {
                continue;
            }
            match self.load_file(gpu, &path, &stem) {
                Ok(()) => report.loaded.push(stem),
                Err(reason) => {
                    log::warn!("texture {} ignorée : {reason}", path.display());
                    report.failed.push((stem, reason));
                }
            }
        }
        report
    }

    fn load_file(&mut self, gpu: &GpuContext, path: &Path, stem: &str) -> Result<(), String> {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        // Les niveaux empruntent `bytes` : aucune copie par niveau.
        let image = texture::view_ktx2(&bytes).map_err(|e| e.to_string())?;
        match stem.strip_suffix("_rings") {
            Some(body) => {
                let spec = crate::rings::spec_for(body)
                    .ok_or_else(|| format!("anneaux de {body} : dimensions inconnues"))?;
                self.add_rings_data(gpu, body, spec, &image)
                    .map_err(|e| e.to_string())
            }
            None => self
                .add_body_data(gpu, stem, &image)
                .map_err(|e| e.to_string()),
        }
    }
}
