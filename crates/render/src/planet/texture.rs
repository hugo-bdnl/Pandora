//! Images de texture des corps : conteneur CPU (`TextureImage`), mips, lecture KTX2 et envoi au GPU (lot R1).
//!
//! Une `TextureImage` porte une chaîne de mips déjà prête (niveau 0 d'abord) dans un format wgpu : `Rgba8Unorm[Srgb]`
//! (textures de substitution générées par les tests, `rgba8_with_mips`) ou blocs BC4 / BC5 / BC7 (produits hors ligne,
//! D34, lus depuis un fichier KTX2 par `from_ktx2`). Les albédos sont en sRGB : le matériel convertit à
//! l'échantillonnage, et la moyenne des mips générés ici se fait en lumière linéaire (une moyenne en sRGB assombrit les
//! détails fins). Les données quantitatives (relief) ne sont jamais en sRGB.
//!
//! Limites connues, remontées à l'orchestrateur : la supercompression zstd des KTX2 n'est pas lue (le choix du
//! décodeur est une décision en attente, workspace-e1.1 § 5) ; les formats BC exigent `TEXTURE_COMPRESSION_BC` sur le
//! device, que `device.rs` (R0) ne demande pas encore.

use std::fmt;

use crate::device::GpuContext;

/// Taille maximale d'un envoi unique au GPU (octets) : au-delà, un niveau est envoyé par bandes de lignes de blocs, pour
/// ne pas allouer un tampon intermédiaire de la taille du niveau (233 Mo pour la Terre à 21 600 px).
const UPLOAD_BAND_BYTES: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextureError {
    /// Largeur, hauteur ou nombre de couches nul.
    EmptyImage,
    /// Longueur des données différente de celle qu'impliquent le format et les dimensions.
    BadLength {
        level: usize,
        expected: usize,
        found: usize,
    },
    /// Fichier KTX2 illisible.
    Ktx2(String),
    /// Variante KTX2 ou format non pris en charge (raison).
    Unsupported(String),
    /// Le device refuse la largeur ou la hauteur demandée (`max_texture_dimension_2d`).
    TooLarge { width: u32, max: u32 },
    /// Le device refuse le nombre de couches (`max_texture_array_layers`).
    TooManyLayers { layers: u32, max: u32 },
    /// Fonctionnalité GPU absente du device.
    MissingFeature(String),
    /// Plus de niveaux que la chaîne complète des dimensions.
    TooManyLevels { levels: usize, max: u32 },
    /// Erreur de validation wgpu pendant la création (texture, liaison).
    Gpu(String),
}

impl fmt::Display for TextureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyImage => write!(f, "image vide"),
            Self::BadLength {
                level,
                expected,
                found,
            } => write!(
                f,
                "niveau {level} : {found} octets au lieu de {expected} attendus"
            ),
            Self::Ktx2(e) => write!(f, "KTX2 illisible : {e}"),
            Self::Unsupported(e) => write!(f, "non pris en charge : {e}"),
            Self::TooLarge { width, max } => write!(
                f,
                "largeur {width} px supérieure à la limite du GPU ({max} px)"
            ),
            Self::TooManyLayers { layers, max } => {
                write!(f, "{layers} couches, limite du GPU : {max}")
            }
            Self::MissingFeature(e) => write!(f, "fonctionnalité GPU absente : {e}"),
            Self::TooManyLevels { levels, max } => {
                write!(
                    f,
                    "{levels} niveaux de mip, maximum {max} pour ces dimensions"
                )
            }
            Self::Gpu(e) => write!(f, "erreur GPU : {e}"),
        }
    }
}

impl std::error::Error for TextureError {}

/// Image avec sa chaîne de mips.
///
/// Carte équirectangulaire éventuellement DÉCOUPÉE en `layers` tuiles égales selon la longitude (couche 0 : de u = 0 à
/// 1 / layers, etc.) : sur le GPU de référence `max_texture_dimension_2d` vaut 16 384, la Terre à 21 600 px (D39) est donc
/// livrée en deux hémisphères de 10 800 x 10 800 (`layers = 2`). Chaque niveau stocke ses couches l'une après l'autre
/// (ordre KTX2 : couche, puis lignes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextureImage {
    pub format: wgpu::TextureFormat,
    /// Dimensions d'UNE couche.
    pub width: u32,
    pub height: u32,
    /// Nombre de tuiles en longitude (1 : image entière).
    pub layers: u32,
    /// `levels[0]` : niveau de base ; chaque niveau a la moitié des dimensions du précédent (arrondie par défaut,
    /// au moins 1).
    pub levels: Vec<Vec<u8>>,
}

/// Nombre de niveaux d'une chaîne complète.
pub fn mip_level_count(width: u32, height: u32) -> u32 {
    32 - width.max(height).max(1).leading_zeros()
}

/// Dimensions du niveau `level`.
pub fn level_size(width: u32, height: u32, level: u32) -> (u32, u32) {
    (
        width.checked_shr(level).unwrap_or(0).max(1),
        height.checked_shr(level).unwrap_or(0).max(1),
    )
}

/// Taille en octets d'un niveau de `format` aux dimensions `w` x `h`, saturée à `usize::MAX` : des dimensions hostiles
/// ne débordent pas, et aucune tranche réelle ne peut avoir cette longueur (`validate` la refuse).
fn level_bytes(format: wgpu::TextureFormat, w: u32, h: u32) -> usize {
    let (bw, bh) = format.block_dimensions();
    let block = format.block_copy_size(None).unwrap_or(4) as usize;
    (w.div_ceil(bw) as usize)
        .saturating_mul(h.div_ceil(bh) as usize)
        .saturating_mul(block)
}

/// Vue empruntée d'une image : mêmes champs que `TextureImage`, niveaux en tranches (aucune copie depuis un fichier
/// KTX2 lu en mémoire).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextureData<'a> {
    pub format: wgpu::TextureFormat,
    pub width: u32,
    pub height: u32,
    pub layers: u32,
    pub levels: Vec<&'a [u8]>,
}

impl TextureData<'_> {
    /// Vérifie la cohérence des longueurs de niveau avec le format et les dimensions, et que la chaîne n'est pas plus
    /// longue que la chaîne complète (un `levelCount` hostile ne doit ni paniquer ni atteindre le GPU).
    pub fn validate(&self) -> Result<(), TextureError> {
        if self.width == 0 || self.height == 0 || self.layers == 0 || self.levels.is_empty() {
            return Err(TextureError::EmptyImage);
        }
        let max = mip_level_count(self.width, self.height);
        if self.levels.len() > max as usize {
            return Err(TextureError::TooManyLevels {
                levels: self.levels.len(),
                max,
            });
        }
        for (index, level) in self.levels.iter().enumerate() {
            let (w, h) = level_size(self.width, self.height, index as u32);
            let expected = level_bytes(self.format, w, h).saturating_mul(self.layers as usize);
            if level.len() != expected {
                return Err(TextureError::BadLength {
                    level: index,
                    expected,
                    found: level.len(),
                });
            }
        }
        Ok(())
    }

    /// Mémoire GPU occupée (octets), tous niveaux.
    pub fn gpu_bytes(&self) -> usize {
        self.levels.iter().map(|l| l.len()).sum()
    }
}

impl TextureImage {
    /// Vue empruntée de l'image.
    pub fn data(&self) -> TextureData<'_> {
        TextureData {
            format: self.format,
            width: self.width,
            height: self.height,
            layers: self.layers,
            levels: self.levels.iter().map(Vec::as_slice).collect(),
        }
    }

    /// Vérifie la cohérence des longueurs de niveau avec le format et les dimensions.
    pub fn validate(&self) -> Result<(), TextureError> {
        self.data().validate()
    }

    /// Mémoire GPU occupée (octets), tous niveaux.
    pub fn gpu_bytes(&self) -> usize {
        self.levels.iter().map(Vec::len).sum()
    }
}

fn srgb_to_linear(c: u8) -> f32 {
    let v = f32::from(c) / 255.0;
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(v: f32) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let c = if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    (c * 255.0 + 0.5) as u8
}

/// Réduit de moitié un niveau RGBA8 (filtre boîte 2 x 2, bord répété pour les dimensions impaires). En sRGB, les trois
/// canaux de couleur sont moyennés en lumière linéaire ; l'alpha est toujours linéaire.
fn downsample_rgba8(src: &[u8], w: u32, h: u32, srgb: bool) -> Vec<u8> {
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    let lut: Vec<f32> = (0..=255u8).map(srgb_to_linear).collect();
    let mut out = Vec::with_capacity(nw as usize * nh as usize * 4);
    for y in 0..nh {
        let (y0, y1) = ((2 * y).min(h - 1), (2 * y + 1).min(h - 1));
        for x in 0..nw {
            let (x0, x1) = ((2 * x).min(w - 1), (2 * x + 1).min(w - 1));
            let taps = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)].map(|(tx, ty)| {
                let at = (ty as usize * w as usize + tx as usize) * 4;
                &src[at..at + 4]
            });
            for channel in 0..3 {
                let sum: f32 = taps
                    .iter()
                    .map(|t| {
                        if srgb {
                            lut[usize::from(t[channel])]
                        } else {
                            f32::from(t[channel])
                        }
                    })
                    .sum();
                let mean = sum / 4.0;
                out.push(if srgb {
                    linear_to_srgb(mean)
                } else {
                    (mean + 0.5) as u8
                });
            }
            let alpha: f32 = taps.iter().map(|t| f32::from(t[3])).sum();
            out.push((alpha / 4.0 + 0.5) as u8);
        }
    }
    out
}

/// Image RGBA8 avec chaîne de mips complète générée sur le CPU : voie des textures de substitution et des tests. Les
/// textures livrées arrivent en KTX2 avec leurs mips précalculés (D34).
pub fn rgba8_with_mips(
    width: u32,
    height: u32,
    pixels: &[u8],
    srgb: bool,
) -> Result<TextureImage, TextureError> {
    let format = if srgb {
        wgpu::TextureFormat::Rgba8UnormSrgb
    } else {
        wgpu::TextureFormat::Rgba8Unorm
    };
    if width == 0 || height == 0 {
        return Err(TextureError::EmptyImage);
    }
    let expected = width as usize * height as usize * 4;
    if pixels.len() != expected {
        return Err(TextureError::BadLength {
            level: 0,
            expected,
            found: pixels.len(),
        });
    }
    let count = mip_level_count(width, height);
    let mut levels = vec![pixels.to_vec()];
    for level in 1..count {
        let (w, h) = level_size(width, height, level - 1);
        let next = downsample_rgba8(&levels[level as usize - 1], w, h, srgb);
        levels.push(next);
    }
    Ok(TextureImage {
        format,
        width,
        height,
        layers: 1,
        levels,
    })
}

/// Correspondance format KTX2 (Vulkan) -> format wgpu, pour les formats que la chaîne d'outils produit.
fn wgpu_format(format: ktx2::Format) -> Result<wgpu::TextureFormat, TextureError> {
    let table = [
        (
            ktx2::Format::R8G8B8A8_SRGB,
            wgpu::TextureFormat::Rgba8UnormSrgb,
        ),
        (
            ktx2::Format::R8G8B8A8_UNORM,
            wgpu::TextureFormat::Rgba8Unorm,
        ),
        (
            ktx2::Format::BC7_SRGB_BLOCK,
            wgpu::TextureFormat::Bc7RgbaUnormSrgb,
        ),
        (
            ktx2::Format::BC7_UNORM_BLOCK,
            wgpu::TextureFormat::Bc7RgbaUnorm,
        ),
        (
            ktx2::Format::BC5_UNORM_BLOCK,
            wgpu::TextureFormat::Bc5RgUnorm,
        ),
        (
            ktx2::Format::BC4_UNORM_BLOCK,
            wgpu::TextureFormat::Bc4RUnorm,
        ),
    ];
    table
        .into_iter()
        .find(|(k, _)| *k == format)
        .map(|(_, w)| w)
        .ok_or_else(|| TextureError::Unsupported(format!("format KTX2 {format:?}")))
}

/// Lit un fichier KTX2 (2D ou tableau de tuiles, mips présents, sans cubemap ni volume) SANS copier les niveaux : les
/// tranches empruntent `bytes`. Refuse la supercompression (zstd : décision en attente).
pub fn view_ktx2(bytes: &[u8]) -> Result<TextureData<'_>, TextureError> {
    let reader = ktx2::Reader::new(bytes).map_err(|e| TextureError::Ktx2(e.to_string()))?;
    let header = reader.header();
    if header.supercompression_scheme.is_some() {
        return Err(TextureError::Unsupported(
            "supercompression (zstd) : décodeur non choisi".to_owned(),
        ));
    }
    if header.face_count > 1 || header.pixel_depth > 1 {
        return Err(TextureError::Unsupported("cubemap ou volume".to_owned()));
    }
    let format = wgpu_format(
        header
            .format
            .ok_or_else(|| TextureError::Unsupported("format indéfini (Basis)".to_owned()))?,
    )?;
    // `Level::data` emprunte le lecteur : on le ré-emprunte à `bytes` par son décalage (tranches du même tampon).
    let base = bytes.as_ptr() as usize;
    let mut levels = Vec::new();
    for level in reader.levels() {
        let offset = (level.data.as_ptr() as usize)
            .checked_sub(base)
            .filter(|o| o + level.data.len() <= bytes.len())
            .ok_or_else(|| TextureError::Ktx2("niveau hors du fichier".to_owned()))?;
        levels.push(&bytes[offset..offset + level.data.len()]);
    }
    let data = TextureData {
        format,
        width: header.pixel_width,
        height: header.pixel_height,
        layers: header.layer_count.max(1),
        levels,
    };
    data.validate()?;
    Ok(data)
}

/// Comme `view_ktx2`, avec copie des niveaux (tests, outils).
pub fn from_ktx2(bytes: &[u8]) -> Result<TextureImage, TextureError> {
    let view = view_ktx2(bytes)?;
    Ok(TextureImage {
        format: view.format,
        width: view.width,
        height: view.height,
        layers: view.layers,
        levels: view.levels.iter().map(|l| l.to_vec()).collect(),
    })
}

/// Envoie `image` au GPU. Refuse (erreur, jamais de panique) une largeur au-delà de la limite du device ou un format
/// compressé que le device ne gère pas.
pub fn upload(
    gpu: &GpuContext,
    label: &str,
    image: &TextureData<'_>,
) -> Result<wgpu::Texture, TextureError> {
    image.validate()?;
    let (bw, bh) = image.format.block_dimensions();
    if !image.width.is_multiple_of(bw) || !image.height.is_multiple_of(bh) {
        return Err(TextureError::Unsupported(format!(
            "{} x {} : le niveau de base d'un format compressé doit être un multiple de {bw} x {bh}",
            image.width, image.height
        )));
    }
    let limits = gpu.device.limits();
    let max = limits.max_texture_dimension_2d;
    if image.width > max || image.height > max {
        return Err(TextureError::TooLarge {
            width: image.width.max(image.height),
            max,
        });
    }
    if image.layers > limits.max_texture_array_layers {
        return Err(TextureError::TooManyLayers {
            layers: image.layers,
            max: limits.max_texture_array_layers,
        });
    }
    let missing = image.format.required_features() - gpu.device.features();
    if !missing.is_empty() {
        return Err(TextureError::MissingFeature(format!("{missing:?}")));
    }
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: image.width,
            height: image.height,
            depth_or_array_layers: image.layers,
        },
        mip_level_count: image.levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: image.format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let block = image.format.block_copy_size(None).unwrap_or(4) as usize;
    for (index, data) in image.levels.iter().enumerate() {
        let (w, h) = level_size(image.width, image.height, index as u32);
        let row_bytes = w.div_ceil(bw) as usize * block;
        let block_rows = h.div_ceil(bh) as usize;
        let layer_bytes = row_bytes * block_rows;
        let band_rows = (UPLOAD_BAND_BYTES / row_bytes.max(1)).max(1);
        for layer in 0..image.layers {
            let layer_data =
                &data[layer as usize * layer_bytes..(layer as usize + 1) * layer_bytes];
            let mut row = 0;
            while row < block_rows {
                let rows = band_rows.min(block_rows - row);
                let y = row as u32 * bh;
                // Étendue PHYSIQUE (multiple du bloc) : exigée par wgpu pour les formats compressés, y compris
                // pour les niveaux dont la taille n'est pas un multiple de 4 (337, 675, ...).
                let height = rows as u32 * bh;
                gpu.queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &texture,
                        mip_level: index as u32,
                        origin: wgpu::Origin3d { x: 0, y, z: layer },
                        aspect: wgpu::TextureAspect::All,
                    },
                    &layer_data[row * row_bytes..(row + rows) * row_bytes],
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(row_bytes as u32),
                        rows_per_image: Some(rows as u32),
                    },
                    wgpu::Extent3d {
                        width: w.next_multiple_of(bw),
                        height,
                        depth_or_array_layers: 1,
                    },
                );
                row += rows;
            }
        }
    }
    Ok(texture)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: u32, h: u32, rgba: [u8; 4]) -> Vec<u8> {
        (0..w * h).flat_map(|_| rgba).collect()
    }

    #[test]
    fn a_full_mip_chain_ends_at_one_texel() {
        assert_eq!(mip_level_count(1, 1), 1);
        assert_eq!(mip_level_count(4096, 2048), 13);
        assert_eq!(mip_level_count(21_600, 10_800), 15);
        assert_eq!(level_size(21_600, 10_800, 14), (1, 1));
        assert_eq!(level_size(21_600, 10_800, 1), (10_800, 5_400));
    }

    #[test]
    fn generated_chains_have_the_expected_lengths() {
        let image = rgba8_with_mips(8, 4, &solid(8, 4, [10, 20, 30, 255]), true).expect("image");
        assert_eq!(image.levels.len(), 4);
        assert_eq!(image.levels[0].len(), 8 * 4 * 4);
        assert_eq!(image.levels[3].len(), 4);
        image.validate().expect("cohérente");
        // Dimensions impaires : 5 x 3 -> 2 x 1 -> 1 x 1.
        let odd = rgba8_with_mips(5, 3, &solid(5, 3, [1, 2, 3, 4]), false).expect("image");
        assert_eq!(odd.levels.len(), 3);
        assert_eq!(odd.levels[1].len(), 2 * 4);
        assert_eq!(odd.levels[2].len(), 4);
    }

    #[test]
    fn a_uniform_image_keeps_its_colour_in_every_mip() {
        for srgb in [false, true] {
            let image =
                rgba8_with_mips(16, 8, &solid(16, 8, [200, 100, 50, 255]), srgb).expect("image");
            for level in &image.levels {
                for texel in level.chunks(4) {
                    assert_eq!(texel, [200, 100, 50, 255], "srgb = {srgb}");
                }
            }
        }
    }

    #[test]
    fn srgb_mips_average_in_linear_light() {
        // Un damier noir / blanc a une moyenne linéaire de 0,5, soit 188 en sRGB (et non 128).
        let mut pixels = Vec::new();
        for i in 0..4u32 {
            let v = if i % 2 == 0 { 0 } else { 255 };
            pixels.extend_from_slice(&[v, v, v, 255]);
        }
        let srgb = rgba8_with_mips(2, 2, &pixels, true).expect("srgb");
        let linear = rgba8_with_mips(2, 2, &pixels, false).expect("lin");
        assert!((i32::from(srgb.levels[1][0]) - 188).abs() <= 1);
        assert!((i32::from(linear.levels[1][0]) - 128).abs() <= 1);
    }

    #[test]
    fn wrong_lengths_and_empty_images_are_rejected() {
        assert_eq!(
            rgba8_with_mips(0, 4, &[], true).unwrap_err(),
            TextureError::EmptyImage
        );
        assert!(matches!(
            rgba8_with_mips(2, 2, &[0; 15], true),
            Err(TextureError::BadLength { level: 0, .. })
        ));
        let mut image = rgba8_with_mips(4, 4, &solid(4, 4, [0; 4]), false).expect("image");
        image.levels[1].pop();
        assert!(matches!(
            image.validate(),
            Err(TextureError::BadLength { level: 1, .. })
        ));
    }

    #[test]
    fn layered_images_store_their_layers_one_after_the_other() {
        let tile = |v: u8| -> Vec<u8> { (0..4 * 2 * 4).map(|_| v).collect() };
        let mut level0 = tile(1);
        level0.extend(tile(2));
        let image = TextureImage {
            format: wgpu::TextureFormat::Rgba8Unorm,
            width: 4,
            height: 2,
            layers: 2,
            levels: vec![level0, vec![0; 2 * 4 * 2], vec![0; 4 * 2]],
        };
        image.validate().expect("deux tuiles 4 x 2");
        assert_eq!(image.gpu_bytes(), 64 + 16 + 8);
        let mut wrong = image.clone();
        wrong.layers = 3;
        assert!(matches!(
            wrong.validate(),
            Err(TextureError::BadLength { level: 0, .. })
        ));
        wrong.layers = 0;
        assert_eq!(wrong.validate(), Err(TextureError::EmptyImage));
    }

    #[test]
    fn block_formats_size_their_levels_per_block() {
        // BC7 : 16 octets par bloc de 4 x 4 ; un niveau de 1 x 1 occupe encore un bloc.
        assert_eq!(level_bytes(wgpu::TextureFormat::Bc7RgbaUnormSrgb, 8, 4), 32);
        assert_eq!(level_bytes(wgpu::TextureFormat::Bc7RgbaUnormSrgb, 1, 1), 16);
        assert_eq!(level_bytes(wgpu::TextureFormat::Bc4RUnorm, 8, 8), 32);
        // Terre à 21 600 x 10 800 : 1 octet par texel en BC7, soit 233,28 Mo pour le niveau de base.
        assert_eq!(
            level_bytes(wgpu::TextureFormat::Bc7RgbaUnormSrgb, 21_600, 10_800),
            233_280_000
        );
    }

    #[test]
    fn hostile_dimensions_are_refused_without_overflow() {
        // 2^32 - 1 px par axe : 2^30 blocs par axe, produit hors de `usize` sans saturation (panique en debug).
        assert_eq!(
            level_bytes(wgpu::TextureFormat::Bc7RgbaUnormSrgb, u32::MAX, u32::MAX),
            usize::MAX
        );
        let level = [0_u8; 16];
        let hostile = TextureData {
            format: wgpu::TextureFormat::Bc7RgbaUnormSrgb,
            width: u32::MAX,
            height: u32::MAX,
            layers: u32::MAX,
            levels: vec![&level],
        };
        assert!(matches!(
            hostile.validate(),
            Err(TextureError::BadLength { level: 0, .. })
        ));
    }

    #[test]
    fn the_earth_texture_with_mips_is_about_311_megabytes_in_bc7() {
        let total: usize = (0..mip_level_count(21_600, 10_800))
            .map(|l| {
                let (w, h) = level_size(21_600, 10_800, l);
                level_bytes(wgpu::TextureFormat::Bc7RgbaUnormSrgb, w, h)
            })
            .sum();
        assert!((310_000_000..312_500_000).contains(&total), "{total}");
    }

    #[test]
    fn ktx2_formats_map_to_wgpu_formats() {
        assert_eq!(
            wgpu_format(ktx2::Format::BC7_SRGB_BLOCK),
            Ok(wgpu::TextureFormat::Bc7RgbaUnormSrgb)
        );
        assert!(matches!(
            wgpu_format(ktx2::Format::R16G16B16A16_SFLOAT),
            Err(TextureError::Unsupported(_))
        ));
    }

    #[test]
    fn garbage_is_not_a_ktx2_file() {
        assert!(matches!(from_ktx2(&[0u8; 8]), Err(TextureError::Ktx2(_))));
    }
}
