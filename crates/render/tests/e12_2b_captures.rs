//! Lot 2b d'E1.2 : captures de preuve (Saturne aplatie, ombre de Saturne sur les anneaux, ombre des anneaux sur Saturne), prises
//! dans l'application de rendu (graphe complet, textures `.ktx2` locales de `assets/textures`). Écrit des PNG dans
//! `PANDORA_2B_SHOTS`. `#[ignore]` : produit des artefacts, ne vérifie rien (les tests `e12_2b_*` le font).
//! Géométrie : pôle de Saturne selon +Z, Soleil à l'élévation `sun_b_deg` au-dessus du plan des anneaux (négatif : face sud
//! éclairée, comme le 2026-07-01 : -6,29 degrés, ombres-eclipses.md § 4 (d)), Saturne à 9,4628 au du Soleil.

#![allow(clippy::disallowed_methods)]

mod support;

use glam::{DQuat, DVec3};
use pandora_render::CameraView;
use pandora_render::frame::{BodyDraw, MaterialKey, RenderFrame};
use pandora_render::photometry as ph;
use support::{Harness, pos, saturn_shape};

const VOLUMETRIC_RADIUS_M: f64 = 58_232_000.0;

/// Dossier d'assets : `PANDORA_2B_ASSETS` (les `.ktx2` sont générés hors git, donc absents d'un worktree), sinon `assets/`.
fn assets() -> std::path::PathBuf {
    std::env::var_os("PANDORA_2B_ASSETS").map_or_else(
        || std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets"),
        std::path::PathBuf::from,
    )
}

/// Caméra à `distance_m` du centre, azimut `azimuth_deg` depuis la direction du Soleil, élévation `elevation_deg` sur le plan.
fn eye(distance_m: f64, azimuth_deg: f64, elevation_deg: f64) -> DVec3 {
    let (a, e) = (azimuth_deg.to_radians(), elevation_deg.to_radians());
    DVec3::new(e.cos() * a.cos(), e.cos() * a.sin(), e.sin()) * distance_m
}

#[test]
#[ignore = "captures du lot 2b ; PANDORA_2B_SHOTS = dossier de sortie"]
fn e12_2b_captures() {
    let dir = std::path::PathBuf::from(
        std::env::var_os("PANDORA_2B_SHOTS").expect("PANDORA_2B_SHOTS : dossier de sortie requis"),
    );
    std::fs::create_dir_all(&dir).expect("dossier");
    let size = [1920, 1080];
    let mut h = Harness::new(size, Some(&assets()));
    // (fichier, élévation du Soleil, distance, azimut caméra, élévation caméra, champ vertical, ombres actives)
    let shots: [(&str, f64, f64, f64, f64, f64, bool); 7] = [
        (
            "saturne_ombre_sur_les_anneaux_2026-07-01",
            -6.29,
            8.0e8,
            38.0,
            -9.01,
            24.0,
            true,
        ),
        (
            "saturne_ombre_sur_les_anneaux_2026-07-01_sans_ombres",
            -6.29,
            8.0e8,
            38.0,
            -9.01,
            24.0,
            false,
        ),
        (
            "anneaux_ombrant_saturne_soleil_a_-6deg",
            -6.29,
            2.6e8,
            8.0,
            12.0,
            30.0,
            true,
        ),
        (
            "anneaux_ombrant_saturne_soleil_a_-6deg_sans_ombres",
            -6.29,
            2.6e8,
            8.0,
            12.0,
            30.0,
            false,
        ),
        (
            "anneaux_ombrant_saturne_soleil_a_-20deg",
            -20.0,
            2.6e8,
            8.0,
            12.0,
            30.0,
            true,
        ),
        (
            "saturne_aplatie_pole_vertical",
            -6.29,
            1.6e9,
            0.0,
            0.0,
            5.0,
            true,
        ),
        (
            "saturne_ombre_sur_les_anneaux_soleil_a_-20deg",
            -20.0,
            8.0e8,
            55.0,
            -12.0,
            24.0,
            true,
        ),
    ];
    for (name, sun_b_deg, distance, azimuth, elevation, fov_deg, shadows) in shots {
        let b = f64::to_radians(sun_b_deg);
        let sun = pos(DVec3::new(b.cos(), 0.0, b.sin()) * 9.4628 * ph::AU_M);
        let bodies = [BodyDraw {
            key: 1,
            position: pos(DVec3::ZERO),
            radius_m: VOLUMETRIC_RADIUS_M,
            orientation: DQuat::from_rotation_x(std::f64::consts::FRAC_PI_2),
            material: MaterialKey("saturn".to_owned()),
            shape: saturn_shape(VOLUMETRIC_RADIUS_M),
            emission: None,
            tint: None,
        }];
        // Pôle (+Z) vers le haut de l'image ; exposition automatique (pas de compensation).
        let from = eye(distance, azimuth, elevation);
        let cam = CameraView::looking_along(pos(from), -from, DVec3::Z, fov_deg.to_radians());
        let frame = RenderFrame {
            camera: cam,
            lights: &[pandora_render::LightSource::sun(sun)],
            bodies: &bodies,
            points: &[],
            markers: &[],
            radius_scale: 1.0,
            t_tdb_s: 0.0,
            light_time: None,
        };
        h.graph.settings().set_shadows_enabled(shadows);
        // Deux rendus : l'exposition automatique converge à la deuxième image.
        let _ = h.render(&frame);
        let image = h.render(&frame);
        let file = std::fs::File::create(dir.join(format!("{name}.png"))).expect("fichier");
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), size[0], size[1]);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header()
            .expect("en-tête")
            .write_image_data(&image.rgba)
            .expect("pixels");
        eprintln!(
            "{name} : Soleil à {sun_b_deg} deg, caméra à {distance:e} m, azimut {azimuth}, élévation {elevation}, champ {fov_deg} deg, ombres {shadows}"
        );
    }
}
