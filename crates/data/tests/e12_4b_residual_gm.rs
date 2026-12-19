//! Lot 4b d'E1.2 : GM du barycentre dans le global = GM système de DE440 (`lunes-et-aplatissement.md` § 4.2, `TOL-60` (c)).
//!
//! Références indépendantes du chargeur : `data/bodies/bodies.json` relu ici en JSON brut (entrées `system_barycentre`),
//! et la table des valeurs attendues de `δ_B` du § 4.2 (km³ s⁻²).

use std::path::{Path, PathBuf};

use pandora_data::{DataRoot, DataSet, initial_conditions, load, locate_root};
use serde_json::Value;

const T0_TDB_S: f64 = 8.0 * 365.25 * 86_400.0;

/// `δ_B` du § 4.2, km³ s⁻² : `(numéro Horizons du barycentre, valeur)`.
const DELTA_B_KM3_S2: [(&str, f64); 6] = [
    ("4", 0.0),
    ("5", 2.258_557),
    ("6", 122.484_659),
    ("7", -4.287_594),
    ("8", -4.540_345),
    ("9", 0.072_738_5),
];

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn real() -> (DataRoot, DataSet) {
    let root = locate_root(Some(&repo_root()), Path::new(".")).expect("racine des données");
    let ds = load(&root).expect("chargement de data/");
    (root, ds)
}

/// GM système de DE440 (m³ s⁻²) lu dans le JSON brut de `bodies.json`, par numéro Horizons du barycentre.
fn de440_system_gm(horizons_id: &str) -> f64 {
    let text =
        std::fs::read_to_string(repo_root().join("data/bodies/bodies.json")).expect("bodies.json");
    let json: Value = serde_json::from_str(&text).expect("JSON");
    json["bodies"]
        .as_array()
        .expect("bodies")
        .iter()
        .find(|b| b["system_barycentre"] == true && b["horizons_id"] == horizons_id)
        .and_then(|b| b["gm_m3_per_s2"]["value"].as_f64())
        .expect("GM du barycentre")
}

#[test]
fn the_global_gm_of_each_system_is_the_de440_system_gm_bit_for_bit() {
    let (root, ds) = real();
    let init = initial_conditions(&root, &ds, T0_TDB_S).expect("conditions initiales");
    assert_eq!(init.systems.len(), 6);
    for s in &init.systems {
        let want = de440_system_gm(&s.barycentre_horizons_id);
        assert_eq!(
            s.global_gm_m3_per_s2.value_si.to_bits(),
            want.to_bits(),
            "système {} : GM global",
            s.barycentre_horizons_id
        );
        // Le GM du sous-système reste `μ_S` (somme des GM simulés) : distinct du global sauf pour Mars.
        let record = ds
            .systems
            .iter()
            .find(|r| r.barycentre_horizons_id == s.barycentre_horizons_id)
            .expect("système");
        assert_eq!(
            s.gm_m3_per_s2.value_si.to_bits(),
            record.gm_m3_per_s2.value_si.to_bits()
        );
        assert_eq!(record.gm_de440_m3_per_s2.value_si.to_bits(), want.to_bits());
    }
}

#[test]
fn the_residual_matches_the_table_to_1e_6_km3_s2() {
    let (root, ds) = real();
    let init = initial_conditions(&root, &ds, T0_TDB_S).expect("conditions initiales");
    for (id, want_km3) in DELTA_B_KM3_S2 {
        let record = ds
            .systems
            .iter()
            .find(|r| r.barycentre_horizons_id == id)
            .expect("système");
        let s = init
            .systems
            .iter()
            .find(|s| s.barycentre_horizons_id == id)
            .expect("conditions du système");
        for got_m3 in [record.residual_gm_m3_per_s2, s.residual_gm_m3_per_s2] {
            let got_km3 = got_m3 / 1.0e9;
            assert!(
                (got_km3 - want_km3).abs() < 1.0e-6,
                "système {id} : δ_B = {got_km3} km³/s², attendu {want_km3}"
            );
        }
        // Une soustraction f64, sans autre arrondi : δ_B = GM_k - μ_S.
        let exact = record.gm_de440_m3_per_s2.value_si - record.gm_m3_per_s2.value_si;
        assert_eq!(record.residual_gm_m3_per_s2.to_bits(), exact.to_bits());
    }
    // Mars : planète effective = barycentre, résidu nul au bit près.
    let mars = ds
        .systems
        .iter()
        .find(|r| r.barycentre_horizons_id == "4")
        .expect("Mars");
    assert_eq!(mars.residual_gm_m3_per_s2, 0.0);
}
