//! CA-60 (volet test automatisé) : différence d'image des six captures de référence validées par l'owner (D51), rendues
//! avec les mêmes scènes et cadrages que `ca60_shots.rs` (`support/scene.rs`), comparées pixel à pixel à
//! `measurements/r2/<nom>.png` (versionnées, exception dans `.gitignore`).
//!
//! Métrique : `support/imgdiff.rs` ; seuils : `MAX_*` ci-dessous (bruit mesuré : zéro, rendu identique au bit près d'un
//! processus à l'autre sur la machine de référence ; marges choisies sur des régressions injectées). Comportement sans textures (hors git, D48) : le test est ignoré avec un message, sauf si
//! `PANDORA_REQUIRE_TEXTURES=1` (alors échec). Références absentes ou illisibles : échec.
//!
//! Re-référencement après une évolution voulue du rendu : régénérer les captures (`ca60_shots.rs`), faire valider par
//! l'owner, remplacer les PNG. Les captures 4 à 6 montrent les étoiles du catalogue (R3e, `support/scene.rs`). Le test n'écrit jamais dans `measurements/r2/`. `PANDORA_CA60_OUT=<dossier>` écrit les
//! rendus obtenus (`<nom>_1920x1080.rgba`) pour inspection.

#![allow(clippy::disallowed_methods)] // D3 concerne la physique ; ces tests construisent des poses et des mesures

mod support;

use support::Harness;
use support::imgdiff::{DiffStats, PIXEL_STEP, diff};
use support::png_ref::decode_rgba8;
use support::scene::{SIZE, catalogue_stars, reference, render_shot};

fn assets() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

/// Références versionnées ; `PANDORA_CA60_REFS=<dossier>` compare à des candidates (R3e : `measurements/r3/captures`) avant
/// que l'owner les valide et qu'on les copie dans `measurements/r2/`.
fn refs_dir() -> std::path::PathBuf {
    std::env::var_os("PANDORA_CA60_REFS").map_or_else(
        || std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../measurements/r2"),
        std::path::PathBuf::from,
    )
}

const NAMES: [&str; 6] = [
    "1_earth_limb_400km",
    "2_earth_moon_1e8m",
    "3_saturn_rings",
    "4_sun_1e13m",
    "5_sky_from_earth",
    "6_solar_system_1e5au",
];

/// Seuils communs aux six captures (justification : bruit mesuré nul sur la machine de référence, régressions injectées
/// détectées avec marge ; voir le rapport du lot). Une capture passe si les trois conditions tiennent.
/// Erreur absolue moyenne maximale (niveaux 8 bits sRGB, canaux R, G, B).
const MAX_MAE: f64 = 0.01;
/// Centile 99 maximal de l'écart par pixel (niveaux).
const MAX_P99: u8 = 2;
/// Fraction maximale de pixels dont l'écart dépasse `PIXEL_STEP` niveaux (5e-6 de 2 073 600 pixels = 10 pixels) : garde
/// des captures presque noires (4 et 6), où la moyenne et le centile 99 ne voient pas un décalage de quelques pixels.
const MAX_FRAC_OVER: f64 = 5.0e-6;

fn exceeds(s: &DiffStats) -> bool {
    s.mae > MAX_MAE || s.p99 > MAX_P99 || s.frac_over > MAX_FRAC_OVER
}

/// Rend les six captures dans l'ordre et avec le même graphe que le générateur.
fn render_all() -> Vec<(&'static str, Vec<u8>)> {
    let r = reference();
    let mut h = Harness::new(SIZE, Some(&assets()));
    let stars = catalogue_stars();
    let mut stars_on = false;
    r.shots
        .iter()
        .map(|shot| {
            (
                shot.name,
                render_shot(&mut h, &r, shot, &stars, &mut stars_on).rgba,
            )
        })
        .collect()
}

fn load_reference(name: &str) -> Vec<u8> {
    let path = refs_dir().join(format!("{name}.png"));
    let bytes = std::fs::read(&path)
        .unwrap_or_else(|e| panic!("référence {} illisible : {e}", path.display()));
    let png = decode_rgba8(&bytes).unwrap_or_else(|e| panic!("{} : {e}", path.display()));
    assert_eq!(png.size, SIZE, "{} : taille inattendue", path.display());
    png.rgba
}

fn describe(name: &str, s: &DiffStats) -> String {
    format!(
        "{name} : MAE {:.4}, p99 {}, frac(> {PIXEL_STEP}) {:.3e}, max {}",
        s.mae, s.p99, s.frac_over, s.max
    )
}

#[test]
fn six_shots_match_owner_validated_references() {
    if !assets().join("textures/earth.ktx2").exists() {
        assert!(
            std::env::var_os("PANDORA_REQUIRE_TEXTURES").is_none(),
            "assets/textures/earth.ktx2 absent et PANDORA_REQUIRE_TEXTURES défini : CA-60 non vérifiable"
        );
        eprintln!("assets/textures/*.ktx2 absent (D48, tools/textures/) : test CA-60 ignoré");
        return;
    }
    let rendered = render_all();
    let out = std::env::var_os("PANDORA_CA60_OUT").map(std::path::PathBuf::from);
    let mut failures = Vec::new();
    for ((name, got), expected) in rendered.iter().zip(NAMES) {
        assert_eq!(*name, expected, "ordre des captures modifié");
        if let Some(dir) = &out {
            std::fs::create_dir_all(dir).expect("dossier de sortie");
            std::fs::write(
                dir.join(format!("{name}_{}x{}.rgba", SIZE[0], SIZE[1])),
                got,
            )
            .expect("écriture");
        }
        let s = diff(&load_reference(name), got);
        eprintln!("{}", describe(name, &s));
        if exceeds(&s) {
            failures.push(describe(name, &s));
        }
    }
    assert!(
        failures.is_empty(),
        "régression visuelle CA-60 :\n{}",
        failures.join("\n")
    );
}

#[test]
fn reference_pngs_decode_to_expected_size() {
    for name in NAMES {
        let rgba = load_reference(name);
        assert_eq!(rgba.len(), (SIZE[0] * SIZE[1] * 4) as usize);
        assert!(rgba.iter().any(|&b| b != 0), "{name} : image noire");
    }
}

#[test]
fn metric_is_zero_on_identical_and_sees_a_local_change() {
    let a = vec![100u8; 1000 * 1000 * 4];
    assert_eq!(diff(&a, &a).max, 0);
    // 2 % des pixels changent de 40 niveaux : p99 = 40, fraction = 0,02, MAE = 0,02 x 40 = 0,8.
    let mut b = a.clone();
    for px in b.as_chunks_mut::<4>().0.iter_mut().take(20_000) {
        px[0] += 40;
        px[1] += 40;
        px[2] += 40;
    }
    let s = diff(&a, &b);
    assert_eq!(s.p99, 40);
    assert!((s.frac_over - 0.02).abs() < 1e-12);
    assert!((s.mae - 0.8).abs() < 1e-12);
    assert_eq!(s.max, 40);
    // Changement alpha seul : ignoré.
    let mut c = a.clone();
    c[3] = 0;
    assert_eq!(diff(&a, &c).max, 0);
}

/// Mesure du bruit (rendu répété, dans le processus), ne vérifie rien. `PANDORA_CA60_REPEATS` (défaut 3).
#[test]
#[ignore = "mesure du bruit de rendu pour fixer les seuils ; ne vérifie rien"]
fn measure_render_noise() {
    let n: usize = std::env::var("PANDORA_CA60_REPEATS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3);
    let runs: Vec<_> = (0..n).map(|_| render_all()).collect();
    for i in 0..6 {
        let name = runs[0][i].0;
        let reference = load_reference(name);
        for (k, run) in runs.iter().enumerate() {
            eprintln!(
                "{}",
                describe(
                    &format!("{name} rendu{k} vs réf"),
                    &diff(&reference, &run[i].1)
                )
            );
            if k > 0 {
                eprintln!(
                    "{}",
                    describe(
                        &format!("{name} rendu{k} vs rendu0"),
                        &diff(&runs[0][i].1, &run[i].1)
                    )
                );
            }
        }
    }
}
