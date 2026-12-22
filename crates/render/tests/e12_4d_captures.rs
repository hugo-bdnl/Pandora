//! Lot 4d d'E1.2 (CA-123, D106) : les cinq captures de référence à cadrage fixé, rendues avec les corps du produit (scènes de
//! `measurements/4d/scenes`, voir `e12_4d_common`). `#[ignore]` : produit des artefacts (PNG 1920x1080 RGBA8, `framing.txt`) dans
//! le dossier `PANDORA_4D_OUT` et ne vérifie rien ; la géométrie est vérifiée par `e12_4d_framing.rs`, les images par
//! `e12_4d_image_diff.rs`. Lancement :
//! `PANDORA_4D_OUT=measurements/4d/refs cargo nextest run -p pandora-render --locked --run-ignored only --test e12_4d_captures`.
//! `PANDORA_4D_ONLY=a_solar_eclipse,...` limite les captures.

#![allow(clippy::disallowed_methods)]

mod e12_4d_common;
mod support;

use std::fmt::Write as _;

use e12_4d_common::framings::{self, IDS};
use e12_4d_common::measures;
use e12_4d_common::{Scene, harness_with_stars, render};
use support::scene::SIZE;

pub fn write_png(path: &std::path::Path, size: [u32; 2], rgba: &[u8]) {
    let file = std::fs::File::create(path).unwrap_or_else(|e| panic!("{} : {e}", path.display()));
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), size[0], size[1]);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::High);
    enc.write_header()
        .expect("en-tête")
        .write_image_data(rgba)
        .expect("pixels");
}

#[test]
#[ignore = "produit les cinq captures D106 dans PANDORA_4D_OUT ; ne vérifie rien (géométrie : e12_4d_framing.rs)"]
fn e12_4d_captures() {
    let out = std::path::PathBuf::from(
        std::env::var_os("PANDORA_4D_OUT").expect("PANDORA_4D_OUT : dossier de sortie requis"),
    );
    assert!(
        e12_4d_common::assets().join("textures/earth.ktx2").exists(),
        "assets/textures/*.ktx2 absent : captures impossibles"
    );
    std::fs::create_dir_all(&out).expect("dossier");
    let only: Option<Vec<String>> = std::env::var("PANDORA_4D_ONLY")
        .ok()
        .map(|v| v.split(',').map(str::to_owned).collect());
    let mut log = String::new();
    writeln!(
        log,
        "Captures D106 du lot 4d d'E1.2 (CA-123) : image {}x{} ; catalogue : {} étoiles ; sans interface ni marqueurs.\n\
         Scènes : état publié par le monde du produit (états initiaux JPL à la date de départ, avancés par la physique du produit), temps de lumière des ombres de la vue de publication.\n\
         Positions ICRF en m, relatives au barycentre du système solaire ; TDB = temps de la simulation, UTC = TDB - 69,184 s en 2026 (56,184 s en 1988).\n\
         AEROSOL_TRANSMISSION = {} (calé, ombres-eclipses.md § 3).",
        SIZE[0], SIZE[1], support::scene::catalogue_stars().len(), pandora_render::shadows::umbra::AEROSOL_TRANSMISSION
    )
    .unwrap();
    for id in IDS {
        if only.as_ref().is_some_and(|o| !o.iter().any(|n| n == id)) {
            continue;
        }
        // Un harnais neuf par capture : le rendu dépend de l'indice de l'image (bruit de tramage) et de l'historique de l'exposition ;
        // chaque capture est ainsi la première image d'un graphe neuf, quel que soit l'ordre ou le filtre `PANDORA_4D_ONLY`.
        let (mut h, stars) = harness_with_stars();
        let scene = Scene::load(id);
        let framing = framings::framing(id, &scene);
        let image = render(&mut h, &scene, &framing, &stars);
        write_png(&out.join(format!("{id}.png")), SIZE, &image.rgba);
        let exposure = h.graph.exposure().read(&h.gpu).expect("exposition");
        let fov_x = 2.0
            * ((framing.fov_deg.to_radians() * 0.5).tan() * f64::from(SIZE[0])
                / f64::from(SIZE[1]))
            .atan()
            .to_degrees();
        writeln!(
            log,
            "\n{id} : {}\n  instant TDB : {:?} s depuis J2000 ; UTC {} ; départ du monde : {:?} s TDB\n  caméra ICRF (m) {:?}\n  cible ICRF (m) {:?}\n  haut {:?}\n  champ vertical {:.4}° (horizontal {fov_x:.4}°)\n  exposition : luminance mesurée {:.4e} cd/m², EV100 {:.2}",
            framing.note,
            scene.t_tdb_s,
            scene.utc,
            scene.start_tdb_s,
            framing.eye.to_array(),
            framing.target.to_array(),
            framing.up.to_array(),
            framing.fov_deg,
            exposure.avg_luminance_cd_m2,
            exposure.ev100
        )
        .unwrap();
        for line in measures::measure(id, &scene, &framing, &image) {
            writeln!(log, "  mesuré : {line}").unwrap();
        }
        for line in &framing.computed {
            writeln!(log, "  calculé : {line}").unwrap();
        }
        eprintln!("{id} écrit");
    }
    std::fs::write(out.join("framing.txt"), log).expect("framing");
}
