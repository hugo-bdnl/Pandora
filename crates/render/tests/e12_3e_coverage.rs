//! Lot 3e d'E1.2 (CA-136, volet écran) : la part cartographiée de chaque carte partielle, lue dans le masque de la texture
//! chargée, égale un calcul indépendant fait sur le niveau 0 (décodage propre à ce test, aire = cos latitude).
//! Texture absente : message, et échec si `PANDORA_REQUIRE_TEXTURES` est défini.

#![allow(clippy::disallowed_methods)] // crate de rendu hors chemin déterministe (clippy.toml) : aire = cos(latitude)

use std::path::{Path, PathBuf};

use pandora_render::planet::body_textures::{CoverageMask, MOON_TEXTURES, load_coverage};
use pandora_render::planet::texture::view_ktx2;

fn textures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/textures")
}

/// Alpha de chaque texel du niveau 0 (RGBA8, ou BC7 mode 6 : spécification BC7, extrémités alpha 7 bits + p-bits).
fn level0_mapped(bytes: &[u8]) -> (usize, usize, Vec<bool>) {
    let image = view_ktx2(bytes).expect("ktx2");
    let (w, h) = (image.width as usize, image.height as usize);
    let data = image.levels[0];
    if data.len() == w * h * 4 {
        return (w, h, data.chunks(4).map(|t| t[3] >= 128).collect());
    }
    const WEIGHTS: [u32; 16] = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];
    let per_row = w.div_ceil(4);
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let block: [u8; 16] = data[((y / 4) * per_row + x / 4) * 16..][..16]
                .try_into()
                .unwrap();
            let bits = u128::from_le_bytes(block);
            assert_eq!(bits & 0x7F, 0x40, "bloc BC7 hors mode 6");
            let a0 = ((((bits >> 49) & 0x7F) as u32) << 1) | ((bits >> 63) & 1) as u32;
            let a1 = ((((bits >> 56) & 0x7F) as u32) << 1) | ((bits >> 64) & 1) as u32;
            let t = (y % 4) * 4 + x % 4;
            let (shift, width) = if t == 0 {
                (65, 3)
            } else {
                (68 + 4 * (t - 1), 4)
            };
            let wgt = WEIGHTS[((bits >> shift) & ((1 << width) - 1)) as usize];
            out.push(((64 - wgt) * a0 + wgt * a1 + 32) >> 6 >= 128);
        }
    }
    (w, h, out)
}

fn independent_fraction(bytes: &[u8]) -> f64 {
    let (w, h, mapped) = level0_mapped(bytes);
    let (mut m, mut t) = (0.0, 0.0);
    for y in 0..h {
        let lat = (0.5 - (y as f64 + 0.5) / h as f64) * std::f64::consts::PI;
        let row = &mapped[y * w..(y + 1) * w];
        m += lat.cos() * row.iter().filter(|&&b| b).count() as f64;
        t += lat.cos() * w as f64;
    }
    m / t
}

#[test]
fn e12_3e_mapped_share_of_every_partial_map_matches_an_independent_level0_computation() {
    let dir = textures();
    let mut table = String::new();
    for entry in MOON_TEXTURES.iter().filter(|t| t.partial) {
        let path = dir.join(format!("{}.ktx2", entry.key));
        let Ok(bytes) = std::fs::read(&path) else {
            assert!(
                std::env::var_os("PANDORA_REQUIRE_TEXTURES").is_none(),
                "{} absente et PANDORA_REQUIRE_TEXTURES défini",
                entry.key
            );
            eprintln!("{} absente : ignorée", entry.key);
            continue;
        };
        let mask = load_coverage(&dir, entry.key).expect("masque");
        let ours = mask.mapped_fraction();
        let reference = independent_fraction(&bytes);
        table += &format!(
            "{:10} {}x{} niveau 0 : {:6.2} %  masque : {:6.2} %\n",
            entry.key,
            mask.width(),
            mask.height(),
            100.0 * reference,
            100.0 * ours
        );
        assert!(
            (ours - reference).abs() < 0.005,
            "{} : {ours} contre {reference}",
            entry.key
        );
        assert!(ours > 0.0 && ours < 1.0, "{} : carte partielle", entry.key);
    }
    eprintln!("{table}");
}

#[test]
fn e12_3e_a_fully_opaque_map_is_fully_mapped() {
    let mask = CoverageMask::new(8, 4, vec![true; 32]).unwrap();
    assert_eq!(mask.mapped_fraction(), 1.0);
}
