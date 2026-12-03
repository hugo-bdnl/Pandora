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
    texture: wgpu::Texture,
    bytes: usize,
    size_px: [u32; 2],
    layers: u32,
}

impl BoundTexture {
    /// Vue en tableau de couches de la texture (liaison de la bande des anneaux dans le groupe d'ombres de la passe `planets`).
    pub fn array_view(&self) -> wgpu::TextureView {
        self.texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        })
    }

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

/// Lumières nocturnes d'un corps (Black Marble pour la Terre) : texture, nombre de tuiles en longitude.
struct NightLayer {
    _texture: wgpu::Texture,
    view: wgpu::TextureView,
    tiles: u32,
    bytes: usize,
}

pub struct MaterialLibrary {
    pub layout: wgpu::BindGroupLayout,
    /// Texture noire 1 x 1 des corps sans lumières nocturnes (liaison 2).
    night_fallback: wgpu::TextureView,
    _night_fallback_texture: wgpu::Texture,
    night: HashMap<String, NightLayer>,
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

/// Suffixe d'un fichier de lumières nocturnes : `<clé>_night.ktx2` (Black Marble : `earth_night`).
const NIGHT_SUFFIX: &str = "_night";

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
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let (night_fallback_texture, night_fallback) = Self::black_texture(gpu);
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
        let white = Self::bind(
            gpu,
            &layout,
            &sampler_wrap,
            "white",
            &white_image.data(),
            &night_fallback,
        )
        .expect("texture blanche 1 x 1 : toujours acceptée");
        Self {
            layout,
            night_fallback,
            _night_fallback_texture: night_fallback_texture,
            night: HashMap::new(),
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
        night: &wgpu::TextureView,
    ) -> Result<BoundTexture, TextureError> {
        match with_validation_scope(&gpu.device, || {
            Self::bind_unchecked(gpu, layout, sampler, label, image, night)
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
        night: &wgpu::TextureView,
    ) -> Result<BoundTexture, TextureError> {
        let texture = texture::upload(gpu, label, image)?;
        let bind_group = Self::bind_group_of(gpu, layout, sampler, label, &texture, night);
        Ok(BoundTexture {
            bind_group,
            texture,
            bytes: image.gpu_bytes(),
            size_px: [image.width, image.height],
            layers: image.layers,
        })
    }

    fn bind_group_of(
        gpu: &GpuContext,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        label: &str,
        texture: &wgpu::Texture,
        night: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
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
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(night),
                },
            ],
        })
    }

    /// Texture noire 1 x 1 (une couche) : lumières nocturnes absentes.
    fn black_texture(gpu: &GpuContext) -> (wgpu::Texture, wgpu::TextureView) {
        let image = TextureImage {
            format: wgpu::TextureFormat::Rgba8Unorm,
            width: 1,
            height: 1,
            layers: 1,
            levels: vec![vec![0, 0, 0, 255]],
        };
        let texture = texture::upload(gpu, "night-fallback", &image.data())
            .expect("texture noire 1 x 1 : toujours acceptée");
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        (texture, view)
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
        let night = self
            .night
            .get(key)
            .map_or(&self.night_fallback, |n| &n.view);
        let bound = Self::bind(gpu, &self.layout, sampler, key, image, night)?;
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
        let bound = Self::bind(
            gpu,
            &self.layout,
            &self.sampler_clamp,
            &label,
            image,
            &self.night_fallback,
        )?;
        self.rings.insert(key.to_owned(), (spec, bound));
        Ok(())
    }

    /// Enregistre les lumières nocturnes du corps `key` (image entière ou tuiles de longitude). Si l'albédo de `key`
    /// est déjà chargé, sa liaison est refaite.
    pub fn add_night(
        &mut self,
        gpu: &GpuContext,
        key: &str,
        image: &TextureImage,
    ) -> Result<(), TextureError> {
        self.add_night_data(gpu, key, &image.data())
    }

    fn add_night_data(
        &mut self,
        gpu: &GpuContext,
        key: &str,
        image: &TextureData<'_>,
    ) -> Result<(), TextureError> {
        let label = format!("{key}-night");
        let texture =
            match with_validation_scope(&gpu.device, || texture::upload(gpu, &label, image)) {
                Ok(result) => result?,
                Err(e) => return Err(TextureError::Gpu(e.to_string())),
            };
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        self.night.insert(
            key.to_owned(),
            NightLayer {
                _texture: texture,
                view,
                tiles: image.layers,
                bytes: image.gpu_bytes(),
            },
        );
        if let Some(&slot) = self.slots.get(key) {
            let sampler = if self.bodies[slot].layers > 1 {
                &self.sampler_clamp
            } else {
                &self.sampler_wrap
            };
            let group = Self::bind_group_of(
                gpu,
                &self.layout,
                sampler,
                key,
                &self.bodies[slot].texture,
                &self.night[key].view,
            );
            self.bodies[slot].bind_group = group;
        }
        Ok(())
    }

    /// Nombre de tuiles de longitude des lumières nocturnes de la clé `key` ; 0 : aucune.
    pub fn night_tiles(&self, key: &str) -> u32 {
        self.night.get(key).map_or(0, |n| n.tiles)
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
            + self.night.values().map(|n| n.bytes).sum::<usize>()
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
        if let Some(body) = stem.strip_suffix(NIGHT_SUFFIX) {
            return self
                .add_night_data(gpu, body, &image)
                .map_err(|e| e.to_string());
        }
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
