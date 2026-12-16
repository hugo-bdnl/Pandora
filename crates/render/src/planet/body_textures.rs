//! Table des textures des lunes (lot 2d d'E1.2, CA-136, CA-137) : clé de matériau, largeur minimale (règle de CA-61, exceptions
//! listées avec leur raison) et présence d'une couverture partielle (masque en alpha, D105).
//!
//! La clé est le nom du corps en minuscules (`content::categories::sphere_named`) : `<dossier>/<clé>.ktx2` est chargé par
//! `MaterialLibrary::load_dir`, sans autre branchement. Les KTX2 sont générés hors git (D49, `tools/textures/`) : un clone sans eux
//! voit les lunes en gris uni, et `missing` le **signale** (journal au chargement ; échec des tests si `PANDORA_REQUIRE_TEXTURES`).

use std::path::Path;

use super::texture;

/// Largeur minimale d'une texture de corps (CA-61, spec 003).
pub const MIN_WIDTH_PX: u32 = 4096;

/// Une texture attendue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BodyTexture {
    /// Clé de matériau = nom du corps en minuscules.
    pub key: &'static str,
    /// Largeur minimale en pixels : `MIN_WIDTH_PX`, ou celle de l'exception listée.
    pub min_width_px: u32,
    /// Raison de l'exception à la règle des 4 096 px ; `None` : aucune exception.
    pub exception: Option<&'static str>,
    /// Livrée en RGBA8 sRGB non compressé (cartes de 1 440 px : la frange de BC7 au bord du masque se verrait de près) ; sinon BC7.
    pub lossless: bool,
    /// Carte à couverture partielle : une partie des texels est « non cartographiée » (alpha 0, teinte neutre, D105).
    pub partial: bool,
}

const UNIFORM_EXCEPTION: &str =
    "CA-61, D135 : seule source libre = carte JPL 1 440 x 720 (Voyager 2), aucune plus fine";

const fn standard(key: &'static str, partial: bool) -> BodyTexture {
    BodyTexture {
        key,
        min_width_px: MIN_WIDTH_PX,
        exception: None,
        lossless: false,
        partial,
    }
}

const fn exception(key: &'static str) -> BodyTexture {
    BodyTexture {
        key,
        min_width_px: 1440,
        exception: Some(UNIFORM_EXCEPTION),
        lossless: true,
        partial: true,
    }
}

/// Les 12 lunes de D99 et D112, plus Pluton (mise en conformité, D105).
pub const MOON_TEXTURES: [BodyTexture; 13] = [
    standard("io", true),
    standard("europa", true),
    standard("ganymede", true),
    standard("callisto", true),
    standard("titan", true),
    standard("triton", true),
    standard("charon", true),
    exception("miranda"),
    exception("ariel"),
    exception("umbriel"),
    exception("titania"),
    exception("oberon"),
    standard("pluto", true),
];

/// Clés des textures de `table` absentes de `dir` (fichier `<clé>.ktx2` inexistant), dans l'ordre de la table.
pub fn missing(dir: &Path, table: &[BodyTexture]) -> Vec<&'static str> {
    table
        .iter()
        .filter(|t| !dir.join(format!("{}.ktx2", t.key)).is_file())
        .map(|t| t.key)
        .collect()
}

/// Poids d'interpolation BC7 à 4 bits d'indice (spécification BC7).
const BC7_WEIGHTS_4: [u32; 16] = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];

/// Alpha décodé du texel `texel` (0 à 15) d'un bloc BC7 de mode 6, ou `None` si le bloc n'est pas de mode 6.
///
/// Mode 6 : bits 0 à 6 = `0b1000000` ; extrémités alpha A0 (bits 49 à 55) et A1 (56 à 62) sur 7 bits, complétées par les p-bits
/// (bits 63 et 64) ; indices de 4 bits dès le bit 65, le premier (ancre) n'en occupe que 3.
fn bc7_mode6_alpha(block: &[u8; 16], texel: usize) -> Option<u32> {
    let bits = u128::from_le_bytes(*block);
    if bits & 0x7F != 0x40 {
        return None;
    }
    let a0 = ((((bits >> 49) & 0x7F) as u32) << 1) | ((bits >> 63) & 1) as u32;
    let a1 = ((((bits >> 56) & 0x7F) as u32) << 1) | ((bits >> 64) & 1) as u32;
    let (shift, width) = if texel == 0 {
        (65, 3)
    } else {
        (68 + 4 * (texel - 1), 4)
    };
    let index = ((bits >> shift) & ((1 << width) - 1)) as usize;
    let w = BC7_WEIGHTS_4[index];
    Some(((64 - w) * a0 + w * a1 + 32) >> 6)
}

/// `true` si le niveau 0 contient au moins un texel dont l'alpha est inférieur à 128 : le masque de couverture (D105) est présent.
/// RGBA8 : lu directement. BC7 mode 6 : alpha décodé de chaque texel du bloc (la rangée polaire d'Io ne remplit pas un bloc 4 x 4
/// entier). Une ancienne texture d'E1.1 (alpha 255 partout, zone sud comblée) donne `false`.
pub fn has_unmapped_texel(format: wgpu::TextureFormat, level0: &[u8]) -> bool {
    match format {
        wgpu::TextureFormat::Rgba8UnormSrgb => level0.as_chunks::<4>().0.iter().any(|t| t[3] < 128),
        wgpu::TextureFormat::Bc7RgbaUnormSrgb => level0
            .as_chunks::<16>()
            .0
            .iter()
            .any(|block| (0..16).any(|t| bc7_mode6_alpha(block, t).is_some_and(|a| a < 128))),
        _ => false,
    }
}

/// Largeur maximale du niveau de mip lu pour le masque de couverture (lot 3e d'E1.2, CA-136) : un niveau grossier suffit à la
/// part cartographiée et se lit sans décoder 8 192 x 4 096 texels.
const COVERAGE_MAX_WIDTH_PX: u32 = 512;

/// Masque de couverture d'une carte équirectangulaire (centre de l'image = longitude 0, est à droite, ligne 0 = pôle nord).
/// Chaque cellule garde son alpha (0 à 255) lu au niveau de mip le plus fin d'au plus `COVERAGE_MAX_WIDTH_PX` de large : l'alpha
/// d'un mip est la part cartographiée de la cellule, ce qui garde la part de surface exacte même pour une bande plus fine qu'une
/// cellule (rangée polaire d'Io). Une cellule est « cartographiée » (`is_mapped`) à partir de 128 (D105). Un bloc BC7 qui n'est
/// pas de mode 6 est refusé (`from_ktx2` rend une erreur) : aucune part fausse n'est annoncée en silence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverageMask {
    width: u32,
    height: u32,
    alpha: Vec<u8>,
}

impl CoverageMask {
    /// `None` si `mapped` n'a pas `width x height` éléments, ou si une dimension est nulle.
    pub fn new(width: u32, height: u32, mapped: Vec<bool>) -> Option<Self> {
        Self::from_alpha(
            width,
            height,
            mapped.iter().map(|&m| if m { 255 } else { 0 }).collect(),
        )
    }

    /// Masque d'alphas (0 à 255) ; `None` si la taille ne correspond pas ou si une dimension est nulle.
    pub fn from_alpha(width: u32, height: u32, alpha: Vec<u8>) -> Option<Self> {
        (width > 0 && height > 0 && alpha.len() == width as usize * height as usize).then_some(
            Self {
                width,
                height,
                alpha,
            },
        )
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    fn alpha_at(&self, col: u32, row: u32) -> u8 {
        if col >= self.width || row >= self.height {
            255
        } else {
            self.alpha[row as usize * self.width as usize + col as usize]
        }
    }

    /// La cellule (`col`, `row`) est-elle cartographiée ? Hors image : `true` (rien n'est signalé non cartographié).
    pub fn is_mapped(&self, col: u32, row: u32) -> bool {
        self.alpha_at(col, row) >= 128
    }

    /// Part de la SURFACE cartographiée, dans [0 ; 1] : chaque cellule pèse `cos(latitude)` de sa rangée (aire sur la sphère) et
    /// compte pour son alpha.
    pub fn mapped_fraction(&self) -> f64 {
        let (mut mapped, mut total) = (0.0, 0.0);
        for row in 0..self.height {
            let lat =
                (0.5 - (f64::from(row) + 0.5) / f64::from(self.height)) * std::f64::consts::PI;
            let sum: u64 = (0..self.width)
                .map(|c| u64::from(self.alpha_at(c, row)))
                .sum();
            mapped += lat.cos() * sum as f64 / 255.0;
            total += lat.cos() * f64::from(self.width);
        }
        mapped / total
    }

    /// Masque d'un KTX2 (une couche), lu au niveau de mip décrit plus haut.
    pub fn from_ktx2(bytes: &[u8]) -> Result<Self, String> {
        let image = texture::view_ktx2(bytes).map_err(|e| e.to_string())?;
        if image.layers != 1 {
            return Err("image en tuiles : pas de masque".to_owned());
        }
        let level = (0..image.levels.len() as u32)
            .find(|&l| texture::level_size(image.width, image.height, l).0 <= COVERAGE_MAX_WIDTH_PX)
            .unwrap_or(image.levels.len() as u32 - 1);
        let (w, h) = texture::level_size(image.width, image.height, level);
        let data = image.levels[level as usize];
        let alpha: Vec<u8> = match image.format {
            wgpu::TextureFormat::Rgba8UnormSrgb => {
                data.as_chunks::<4>().0.iter().map(|t| t[3]).collect()
            }
            wgpu::TextureFormat::Bc7RgbaUnormSrgb => {
                let blocks = data.as_chunks::<16>().0;
                let per_row = w.div_ceil(4) as usize;
                let mut alpha = Vec::with_capacity(w as usize * h as usize);
                for y in 0..h as usize {
                    for x in 0..w as usize {
                        let block = blocks
                            .get((y / 4) * per_row + x / 4)
                            .ok_or("niveau de mip tronqué")?;
                        let a = bc7_mode6_alpha(block, (y % 4) * 4 + x % 4)
                            .ok_or("bloc BC7 d'un autre mode que 6 : alpha non lu")?;
                        alpha.push(a.min(255) as u8);
                    }
                }
                alpha
            }
            other => return Err(format!("format {other:?} sans masque")),
        };
        Self::from_alpha(w, h, alpha).ok_or_else(|| "niveau de mip tronqué".to_owned())
    }
}

/// Masque de la texture `<dir>/<key>.ktx2` ; `None` (journalisé) si le fichier est absent ou illisible : aucune part n'est alors
/// annoncée.
pub fn load_coverage(dir: &Path, key: &str) -> Option<CoverageMask> {
    let path = dir.join(format!("{key}.ktx2"));
    let bytes = std::fs::read(&path).ok()?;
    CoverageMask::from_ktx2(&bytes)
        .map_err(|e| log::warn!("masque de couverture de {} : {e}", path.display()))
        .ok()
}

/// Contrôle le KTX2 de `entry` dans `dir` : lisible, format attendu, largeur au moins égale à celle de la table, hauteur moitié de
/// la largeur (équirectangulaire), chaîne de mips complète, et, pour une carte `partial`, présence du masque de couverture
/// (au moins un alpha à 0 au niveau 0 : `has_unmapped_texel`). Ne contrôle PAS la teinte neutre des texels : c'est le rôle des
/// tests Python (`tools/textures/test_coverage.py`, CA-136), qui relisent les octets du niveau 0.
pub fn check_file(dir: &Path, entry: &BodyTexture) -> Result<(u32, u32), String> {
    let path = dir.join(format!("{}.ktx2", entry.key));
    let bytes = std::fs::read(&path).map_err(|e| format!("{} : {e}", path.display()))?;
    let image = texture::view_ktx2(&bytes).map_err(|e| format!("{} : {e}", path.display()))?;
    let expected = if entry.lossless {
        wgpu::TextureFormat::Rgba8UnormSrgb
    } else {
        wgpu::TextureFormat::Bc7RgbaUnormSrgb
    };
    if image.format != expected {
        return Err(format!(
            "{} : format {:?} au lieu de {expected:?}",
            entry.key, image.format
        ));
    }
    if image.width < entry.min_width_px {
        return Err(format!(
            "{} : largeur {} px sous le minimum {} px",
            entry.key, image.width, entry.min_width_px
        ));
    }
    if image.height * 2 != image.width {
        return Err(format!(
            "{} : {} x {} n'est pas équirectangulaire 2:1",
            entry.key, image.width, image.height
        ));
    }
    let full = texture::mip_level_count(image.width, image.height) as usize;
    if image.levels.len() != full {
        return Err(format!(
            "{} : {} niveaux de mips sur {full}",
            entry.key,
            image.levels.len()
        ));
    }
    if entry.partial && !has_unmapped_texel(image.format, image.levels[0]) {
        return Err(format!(
            "{} : aucun texel à alpha 0 au niveau 0 : texture sans masque de couverture (ancienne texture ? régénérer avec tools/textures)",
            entry.key
        ));
    }
    Ok((image.width, image.height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_lists_the_twelve_moons_and_pluto_once() {
        let mut keys: Vec<_> = MOON_TEXTURES.iter().map(|t| t.key).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), 13);
        for moon in [
            "io", "europa", "ganymede", "callisto", "titan", "triton", "charon", "miranda",
            "ariel", "umbriel", "titania", "oberon",
        ] {
            assert!(keys.contains(&moon), "{moon}");
        }
    }

    #[test]
    fn exceptions_are_exactly_the_five_uranian_moons_and_carry_a_reason() {
        let exceptions: Vec<_> = MOON_TEXTURES
            .iter()
            .filter(|t| t.min_width_px < MIN_WIDTH_PX)
            .map(|t| t.key)
            .collect();
        assert_eq!(
            exceptions,
            ["miranda", "ariel", "umbriel", "titania", "oberon"]
        );
        assert!(
            MOON_TEXTURES
                .iter()
                .all(|t| t.exception.is_some() == (t.min_width_px < MIN_WIDTH_PX))
        );
    }

    #[test]
    fn only_the_exception_maps_are_delivered_uncompressed() {
        assert!(
            MOON_TEXTURES
                .iter()
                .all(|t| t.lossless == t.exception.is_some())
        );
    }

    #[test]
    fn the_coverage_mask_is_found_in_rgba8_and_in_bc7_blocks() {
        use wgpu::TextureFormat::{Bc7RgbaUnormSrgb, Rgba8UnormSrgb};
        let opaque = [[10u8, 20, 30, 255]; 4].concat();
        assert!(!has_unmapped_texel(Rgba8UnormSrgb, &opaque));
        let mut masked = opaque.clone();
        masked[11] = 0;
        assert!(has_unmapped_texel(Rgba8UnormSrgb, &masked));

        // Bloc BC7 mode 6 : mode, extrémités RVB quelconques, alpha d'extrémité a0 / a1 (7 bits), indices `indices`.
        let block = |a0: u128, a1: u128, p: u128, indices: u128| -> [u8; 16] {
            (0x40 | (0x55u128 << 7) | (a0 << 49) | (a1 << 56) | (p << 63) | (indices << 65))
                .to_le_bytes()
        };
        let clear = block(0, 0, 0, 0);
        let solid = block(0x7F, 0x7F, 0b11, 0);
        assert!(has_unmapped_texel(
            Bc7RgbaUnormSrgb,
            &[solid, clear].concat()
        ));
        assert!(!has_unmapped_texel(
            Bc7RgbaUnormSrgb,
            &[solid, solid].concat()
        ));
        // Bloc mixte (comme la rangée polaire d'Io) : alpha 0 / 255, le texel 0 (ancre, indice 0) et le texel 2 (indice 0)
        // valent A0 = 0, le texel 1 (indice 15) vaut A1 = 255.
        let mixed = block(0, 0x7F, 0b10, 0b1111 << 3);
        assert!(has_unmapped_texel(Bc7RgbaUnormSrgb, &mixed));
        assert_eq!(bc7_mode6_alpha(&mixed, 0), Some(0));
        assert_eq!(bc7_mode6_alpha(&mixed, 1), Some(255));
        assert_eq!(bc7_mode6_alpha(&mixed, 2), Some(0));
        let other_mode: u128 = 0b10; // mode 1 : ne compte pas
        assert!(!has_unmapped_texel(
            Bc7RgbaUnormSrgb,
            &other_mode.to_le_bytes()
        ));
    }

    #[test]
    fn an_absent_directory_reports_every_texture_missing() {
        let dir = Path::new("definitely/not/a/directory");
        assert_eq!(missing(dir, &MOON_TEXTURES).len(), MOON_TEXTURES.len());
    }
}
