//! CA-60 (volet R2) : les six captures de référence EF-13 à cadrage fixé (voir `support/scene.rs`). Écrites dans le
//! dossier désigné par `PANDORA_R2_SHOTS` : `<nom>_<l>x<h>.rgba` (RGBA8 brut, converti en PNG par un script) et
//! `framing.txt` (date T0, position, cible, champ, grandeurs calculées de chaque capture).
//!
//! Ce test produit des artefacts, il ne vérifie rien : il est `#[ignore]` pour ne pas compter comme un test vert quand il
//! n'a rien fait. La géométrie des cadrages est vérifiée par `ca60_framing.rs`. Lancement :
//! `PANDORA_R2_SHOTS=measurements/r2 cargo nextest run -p pandora-render --locked --run-ignored only six_reference_shots`.
//! Les captures 4 à 6 et la capture 7 (centre galactique) montrent les étoiles du catalogue réel (R3e) ; 1 à 3 n'en ont pas.

#![allow(clippy::disallowed_methods)] // D3 concerne la physique ; ces tests construisent des poses et des mesures

mod support;

use std::fmt::Write as _;

use pandora_coords::CameraView;
use support::scene::{
    FOV, GalacticCentreShot, SIZE, Shot, catalogue_stars, reference, render_galactic_centre,
    render_shot,
};
use support::{Harness, pos, t0};

fn assets() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

#[test]
#[ignore = "produit les six captures CA-60 dans PANDORA_R2_SHOTS ; ne vérifie rien (géométrie : ca60_framing.rs)"]
fn six_reference_shots_when_requested() {
    let dir = std::path::PathBuf::from(
        std::env::var_os("PANDORA_R2_SHOTS").expect("PANDORA_R2_SHOTS : dossier de sortie requis"),
    );
    assert!(
        assets().join("textures/earth.ktx2").exists(),
        "assets/textures/earth.ktx2 absent : captures impossibles"
    );
    std::fs::create_dir_all(&dir).expect("dossier");
    let r = reference();
    let mut h = Harness::new(SIZE, Some(&assets()));
    let stars = catalogue_stars();
    let mut stars_on = false;
    let mut log = String::new();
    writeln!(
        log,
        "T0 = 2026-01-01T00:00:00 TDB ({} s après J2000 TDB) ; champ vertical {:.1}° ; image {}x{} ; catalogue : {} étoiles",
        t0::T0_TDB_S,
        FOV.to_degrees(),
        SIZE[0],
        SIZE[1],
        stars.len()
    )
    .unwrap();
    let galactic = &r.galactic_centre;
    let shots: Vec<(&Shot, Option<&GalacticCentreShot>)> = r
        .shots
        .iter()
        .map(|s| (s, None))
        .chain([(&galactic.shot, Some(galactic))])
        .collect();
    for (shot, gc) in shots {
        let image = match gc {
            Some(g) => render_galactic_centre(&mut h, g, &stars, &mut stars_on),
            None => render_shot(&mut h, &r, shot, &stars, &mut stars_on),
        };
        let cam =
            CameraView::looking_along(pos(shot.camera), shot.target - shot.camera, shot.up, FOV);
        for (label, centre) in [("Terre", r.earth), ("Lune", r.moon)] {
            if gc.is_none()
                && let Some(p) = pandora_render::markers::project_to_px(&cam, pos(centre), SIZE)
            {
                let (x, y) = (
                    p[0].clamp(0.0, 1919.0) as u32,
                    p[1].clamp(0.0, 1079.0) as u32,
                );
                eprintln!(
                    "{} : {label} en ({:.0}, {:.0}), HDR {:?}",
                    shot.name,
                    p[0],
                    p[1],
                    image.hdr_at(x, y)
                );
            }
        }
        let exposure = h.graph.exposure().read(&h.gpu).expect("exposition");
        std::fs::write(
            dir.join(format!("{}_{}x{}.rgba", shot.name, SIZE[0], SIZE[1])),
            &image.rgba,
        )
        .expect("écriture");
        writeln!(
            log,
            "{} : {}
  caméra ICRF (m) {:?}
  cible ICRF (m) {:?}
  haut {:?}
  exposition : luminance mesurée {:.4e} cd/m², EV100 {:.2}",
            shot.name,
            shot.note,
            shot.camera.to_array(),
            shot.target.to_array(),
            shot.up.to_array(),
            exposure.avg_luminance_cd_m2,
            exposure.ev100
        )
        .unwrap();
        if !shot.computed.is_empty() {
            writeln!(log, "  calculé : {}", shot.computed).unwrap();
        }
    }
    std::fs::write(dir.join("framing.txt"), log).expect("framing");
}
