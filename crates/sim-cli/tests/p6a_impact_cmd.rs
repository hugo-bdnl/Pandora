//! a8 (plan P6a) : `pandora-sim impact --json` rend les grandeurs de `impact_report` (cas A d'impacts.md).

use std::f64::consts::PI;
use std::process::Command;

use pandora_content::impact::scalar::{ScalarImpact, scalar_impact_report};

fn run_json() -> serde_json::Value {
    let out = Command::new(env!("CARGO_BIN_EXE_pandora-sim"))
        .args(["impact", "--json"])
        .output()
        .expect("lancement de pandora-sim");
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    serde_json::from_slice(&out.stdout).expect("json")
}

fn case_a() -> ScalarImpact {
    ScalarImpact {
        target_category: "moon".to_owned(),
        target_horizons_id: Some("301".to_owned()),
        target_gm_m3_per_s2: 4_902_800_118_457.551,
        target_radius_m: 1_737_400.0,
        projectile_radius_m: 10.0,
        projectile_density_kg_m3: 3000.0,
        speed_m_per_s: 20_000.0,
        angle_from_horizontal_rad: 45.0_f64.to_radians(),
    }
}

#[test]
fn a8_json_equals_the_report_values_of_case_a() {
    let json = run_json();
    let report = scalar_impact_report(&case_a());
    let items = json["items"].as_array().expect("items");
    assert_eq!(items.len(), report.items.len());
    for (shown, (key, q)) in items.iter().zip(&report.items) {
        assert_eq!(shown["key"], key.0.as_ref());
        let value = shown["value"].as_f64().expect("nombre");
        let tolerance = 1e-15 * q.value_si.abs();
        assert!((value - q.value_si).abs() <= tolerance, "{}", key.0);
    }
    let warnings: Vec<_> = json["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w.as_str().unwrap())
        .collect();
    let expected: Vec<_> = report.warnings.iter().map(|w| w.0.as_ref()).collect();
    assert_eq!(warnings, expected);
    // Valeurs de l'énoncé du cas A (impacts.md), précision affichée.
    let value_of = |key: &str| {
        items.iter().find(|i| i["key"] == key).unwrap()["value"]
            .as_f64()
            .unwrap()
    };
    assert!((value_of("impact-energy") - 2.5133e15).abs() <= 0.5e11);
    assert!((value_of("crater-final-diameter") - 905.3).abs() <= 0.05);
    assert!((value_of("impact-angle") - PI / 4.0).abs() < 1e-14);
}
