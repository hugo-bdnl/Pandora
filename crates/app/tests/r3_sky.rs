//! Lot R3d : branchement du catalogue d'étoiles dans `app` (`sky.rs`). Le catalogue réel (`data/stars/`) est chargé comme au
//! démarrage ; le `Renderer` (GPU, fenêtre) n'est pas nécessaire pour ce qui est testé ici : la conversion et les erreurs.

use std::path::{Path, PathBuf};

use pandora_app::sky;
use pandora_data::stars::StarCatalog;
use pandora_data::{DataRoot, locate_root, sources, stars};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn real_catalog() -> StarCatalog {
    let root: DataRoot = locate_root(Some(&repo_root()), &repo_root()).expect("racine");
    let (table, _) = sources::load_sources(&root).expect("sources");
    stars::load(&root, &table).expect("catalogue d'étoiles")
}

/// Copie de `data/sources.json` et, au choix, des fichiers d'étoiles, dans un dossier jetable.
fn scratch_root(name: &str, with_stars: bool) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pandora-r3-sky-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("data/stars")).expect("dossier");
    std::fs::copy(
        repo_root().join("data/sources.json"),
        dir.join("data/sources.json"),
    )
    .expect("sources.json");
    if with_stars {
        for f in ["stars.bin", "stars.json"] {
            std::fs::copy(
                repo_root().join("data/stars").join(f),
                dir.join("data/stars").join(f),
            )
            .expect("copie");
        }
    }
    dir
}

#[test]
fn sky_maps_every_record_once_with_epoch_direction_and_pm() {
    let catalog = real_catalog();
    let draws = sky::star_draws(&catalog);
    assert_eq!(draws.len(), catalog.len());
    assert!(draws.len() > 400_000, "{}", draws.len());
    for (record, draw) in catalog.iter().zip(&draws) {
        let u = record.direction_icrf_at(stars::STAR_EPOCH_TDB_S);
        let pm = record.proper_motion_vector_rad_per_yr();
        for i in 0..3 {
            assert_eq!(draw.direction_epoch_icrf[i], u[i] as f32, "{:?}", record.id);
            assert_eq!(draw.proper_motion_rad_per_yr[i], pm[i] as f32);
        }
        let norm: f32 = draw.direction_epoch_icrf.iter().map(|c| c * c).sum();
        assert!((norm - 1.0).abs() < 1e-6);
        assert_eq!(draw.v_mag, record.v_mag);
        let pc = record.distance.metres() / pandora_render::photometry::PARSEC_M;
        assert_eq!(draw.distance_pc, pc as f32);
        assert!(draw.distance_pc > 0.0 && draw.distance_pc.is_finite());
        match record.color_temperature_k() {
            Some(t) => assert_eq!(draw.color_temperature_k, t),
            None => assert!(
                draw.color_temperature_k.is_nan(),
                "sans couleur : NaN (blanc)"
            ),
        }
    }
    // La première étoile du fichier (V croissante) est Sirius : V = -1,44.
    assert!((draws[0].v_mag + 1.44).abs() < 0.01, "{}", draws[0].v_mag);
}

#[test]
fn sky_install_fails_cleanly_on_missing_or_corrupt_catalogue() {
    // Racine sans catalogue : message, pas de panique.
    let missing = scratch_root("missing", false);
    let err = sky::load_draws(&missing).expect_err("catalogue absent");
    assert!(err.starts_with("catalogue d'étoiles"), "{err}");
    assert!(err.contains("stars.bin"), "{err}");
    // Racine sans marqueur de données.
    let empty = std::env::temp_dir().join(format!("pandora-r3-sky-empty-{}", std::process::id()));
    std::fs::create_dir_all(&empty).expect("dossier");
    assert!(sky::load_draws(&empty).is_err());
    // Fichier corrompu : un octet changé au milieu, puis un fichier tronqué.
    let corrupt = scratch_root("corrupt", true);
    let bin = corrupt.join("data/stars/stars.bin");
    let mut bytes = std::fs::read(&bin).expect("lecture");
    let mid = bytes.len() / 2;
    bytes[mid] ^= 0xFF;
    std::fs::write(&bin, &bytes).expect("écriture");
    let err = sky::load_draws(&corrupt).expect_err("catalogue corrompu");
    assert!(err.starts_with("catalogue d'étoiles"), "{err}");
    std::fs::write(&bin, &bytes[..100]).expect("écriture");
    assert!(sky::load_draws(&corrupt).is_err());
    // Le message de démarrage porte la cause dans les deux langues.
    let shown = pandora_app::messages::startup_failure(&err);
    assert!(shown.contains("could not start") && shown.contains("catalogue d'étoiles"));
    // Le catalogue intact se charge.
    let ok = scratch_root("ok", true);
    let started = std::time::Instant::now();
    let loaded = sky::load_draws(&ok).expect("intact");
    eprintln!(
        "chargement du catalogue : {} étoiles en {:.0} ms (ENF-03)",
        loaded.len(),
        started.elapsed().as_secs_f64() * 1000.0
    );
    assert!(loaded.len() > 400_000);
    for d in [missing, empty, corrupt, ok] {
        let _ = std::fs::remove_dir_all(d);
    }
}

#[test]
fn sky_prefix_cut_keeps_the_brightest() {
    let draws = sky::star_draws(&real_catalog());
    for v_max in [3.0_f32, 6.0, 9.0] {
        let cut = sky::brightest_prefix(&draws, v_max);
        assert!(!cut.is_empty() && cut.len() < draws.len());
        assert!(cut.iter().all(|s| s.v_mag <= v_max));
        // Tout ce qui est coupé est plus faible que la limite : c'est bien le préfixe des plus brillantes.
        assert!(draws[cut.len()..].iter().all(|s| s.v_mag > v_max));
        assert!(
            std::ptr::eq(cut.as_ptr(), draws.as_ptr()),
            "préfixe, pas une copie"
        );
    }
    assert_eq!(sky::brightest_prefix(&draws, 99.0).len(), draws.len());
    assert!(sky::brightest_prefix(&draws, -99.0).is_empty());
}

#[test]
fn render_and_data_agree_on_the_catalogue_epoch() {
    // `render` ne dépend pas de `data` : sa copie de J2016,0 doit rester égale à celle du catalogue.
    assert_eq!(
        pandora_render::stars::propagation::STAR_EPOCH_TDB_S,
        stars::STAR_EPOCH_TDB_S
    );
}
