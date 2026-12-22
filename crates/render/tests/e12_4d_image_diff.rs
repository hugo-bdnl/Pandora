//! Lot 4d d'E1.2 (CA-123) : différence d'image des cinq captures D106 validées par l'owner, rendues avec les mêmes scènes et cadrages que
//! `e12_4d_captures.rs` (un graphe neuf par capture), comparées pixel à pixel à `measurements/4d/refs/<id>.png`.
//!
//! Métrique : `support/imgdiff.rs`. Seuils fixés par qa-engineer (références validées, D140), mêmes valeurs que CA-60 : bruit
//! mesuré nul (MAE 0, max 0 sur 5 processus) ; mutations temporaires du produit toutes détectées : ombre d'Io absente (c : MAE
//! 0,0223, fraction 1,5e-4), `AEROSOL_TRANSMISSION` 0,12 -> 0,15 (b : MAE 0,0098, fraction 3,5e-5, vu par la SEULE fraction),
//! ombre des anneaux coupée (d : MAE 0,51, fraction 5,3e-3). Détail : `measurements/4d/README.md`. Sans textures (hors git,
//! D48) : ignoré avec un message, sauf `PANDORA_REQUIRE_TEXTURES=1` (échec). Références absentes ou illisibles : échec.
//! `PANDORA_4D_REFS=<dossier>` compare à des candidates. Le test n'écrit jamais dans `measurements/4d/refs`.
//!
//! Niveau (D138) : ~12 s, niveau courant ; pas de `threads-required` (rendu déterministe, aucune mesure de temps).

#![allow(clippy::disallowed_methods)]

mod e12_4d_common;
mod support;

use e12_4d_common::framings::{self, IDS};
use e12_4d_common::{Scene, harness_with_stars, render};
use support::imgdiff::{DiffStats, PIXEL_STEP, diff};
use support::png_ref::decode_rgba8;
use support::scene::SIZE;

const MAX_MAE: f64 = 0.01;
const MAX_P99: u8 = 2;
const MAX_FRAC_OVER: f64 = 5.0e-6;

fn exceeds(s: &DiffStats) -> bool {
    s.mae > MAX_MAE || s.p99 > MAX_P99 || s.frac_over > MAX_FRAC_OVER
}

fn refs_dir() -> std::path::PathBuf {
    std::env::var_os("PANDORA_4D_REFS").map_or_else(
        || std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../measurements/4d/refs"),
        std::path::PathBuf::from,
    )
}

fn load_reference(id: &str) -> Vec<u8> {
    let path = refs_dir().join(format!("{id}.png"));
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

fn textures_present() -> bool {
    let present = e12_4d_common::assets().join("textures/earth.ktx2").exists();
    if !present {
        assert!(
            std::env::var_os("PANDORA_REQUIRE_TEXTURES").is_none(),
            "assets/textures/earth.ktx2 absent et PANDORA_REQUIRE_TEXTURES défini : CA-123 non vérifiable"
        );
        eprintln!("assets/textures/*.ktx2 absent (D48) : test d'image CA-123 ignoré");
    }
    present
}

fn shoot(id: &str, shift_target_px: f64) -> Vec<u8> {
    let (mut h, stars) = harness_with_stars();
    let scene = Scene::load(id);
    let mut framing = framings::framing(id, &scene);
    if shift_target_px != 0.0 {
        // Régression injectée : la visée glisse de `shift_target_px` pixels (au centre) vers la droite de l'image.
        let fwd = framing.target - framing.eye;
        let right = fwd.cross(framing.up).normalize();
        let px_m =
            fwd.length() * (framing.fov_deg.to_radians() * 0.5).tan() / (f64::from(SIZE[1]) * 0.5);
        framing.target += right * px_m * shift_target_px;
    }
    render(&mut h, &scene, &framing, &stars).rgba
}

#[test]
fn five_shots_match_owner_validated_references() {
    if !textures_present() {
        return;
    }
    let mut failures = Vec::new();
    for id in IDS {
        let s = diff(&load_reference(id), &shoot(id, 0.0));
        eprintln!("{}", describe(id, &s));
        if exceeds(&s) {
            failures.push(describe(id, &s));
        }
    }
    assert!(
        failures.is_empty(),
        "régression visuelle CA-123 :\n{}",
        failures.join("\n")
    );
}

#[test]
fn reference_pngs_decode_to_expected_size() {
    for id in IDS {
        let rgba = load_reference(id);
        assert_eq!(rgba.len(), (SIZE[0] * SIZE[1] * 4) as usize);
        assert!(rgba.iter().any(|&b| b != 0), "{id} : image noire");
    }
}

/// Sensibilité : une visée décalée d'un demi-pixel de la capture (d) (anneaux) dépasse les seuils.
#[test]
fn a_half_pixel_camera_shift_is_detected() {
    if !textures_present() {
        return;
    }
    let s = diff(
        &load_reference("d_saturn_rings"),
        &shoot("d_saturn_rings", 0.5),
    );
    eprintln!("{}", describe("d_saturn_rings décalée de 0,5 px", &s));
    assert!(
        exceeds(&s),
        "un demi-pixel de décalage n'est pas vu : {}",
        describe("d", &s)
    );
}
