//! Lot 3g d'E1.2 (D136, CA-128) : éléments de rotation de `data/bodies/subsystems.json` (`docs/physics/orientation-corps.md` § 3).
//!
//! | Test | Contrôle |
//! |---|---|
//! | `every_massive_body_of_the_product_has_its_rotation_elements` | les 26 corps massifs : un pôle avec `W`, source 29 |
//! | `the_constants_equal_the_document_table_for_the_26_bodies` | `alpha0`, `delta0`, `W0`, `Ẇ` et le nombre de termes de la table du § 3, égalité exacte |
//! | `the_sun_and_three_small_bodies_come_from_pck00011` | Soleil, Cérès, Pallas, Vesta : source `naif-pck00011` |
//! | `mars_lists_phobos_and_deimos_as_included_in_its_gm` | lunes comprises dans le GM de Mars, en données, avec source |

use std::path::{Path, PathBuf};

use pandora_data::{DataRoot, DataSet, load, locate_root};

fn root() -> DataRoot {
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    locate_root(Some(&dir), Path::new(".")).expect("racine des données")
}

fn dataset() -> DataSet {
    load(&root()).expect("chargement")
}

/// Table du § 3 : (numéro Horizons de l'objet, `alpha0`, `alpha0'`, `delta0`, `delta0'`, `W0`, `Ẇ`, termes périodiques `(alpha ; delta ; W)`).
#[allow(clippy::type_complexity)]
const TABLE: &[(&str, f64, f64, f64, f64, f64, f64, (usize, usize, usize))] = &[
    ("10", 286.13, 0.0, 63.87, 0.0, 84.176, 14.1844, (0, 0, 0)),
    (
        "199",
        281.0103,
        -0.0328,
        61.4155,
        -0.0049,
        329.5988,
        6.1385108,
        (0, 0, 5),
    ),
    ("299", 272.76, 0.0, 67.16, 0.0, 160.2, -1.4813688, (0, 0, 0)),
    (
        "399",
        0.0,
        -0.641,
        90.0,
        -0.557,
        190.147,
        360.9856235,
        (0, 0, 0),
    ),
    (
        "499",
        317.269202,
        -0.10927547,
        54.432516,
        -0.05827105,
        176.049863,
        350.891982443297,
        (5, 5, 6),
    ),
    (
        "599",
        268.056595,
        -0.006499,
        64.495303,
        0.002413,
        284.95,
        870.536,
        (5, 5, 0),
    ),
    (
        "699",
        40.589,
        -0.036,
        83.537,
        -0.004,
        38.9,
        810.7939024,
        (0, 0, 0),
    ),
    (
        "799",
        257.311,
        0.0,
        -15.175,
        0.0,
        203.81,
        -501.1600928,
        (0, 0, 0),
    ),
    (
        "899",
        299.36,
        0.0,
        43.46,
        0.0,
        249.978,
        541.1397757,
        (1, 1, 1),
    ),
    (
        "999",
        132.993,
        0.0,
        -6.163,
        0.0,
        302.695,
        56.3625225,
        (0, 0, 0),
    ),
    (
        "301",
        269.9949,
        0.0031,
        66.5392,
        0.013,
        38.3213,
        13.17635815,
        (7, 8, 13),
    ),
    (
        "501",
        268.05,
        -0.009,
        64.5,
        0.003,
        200.39,
        203.4889538,
        (2, 2, 2),
    ),
    (
        "502",
        268.08,
        -0.009,
        64.51,
        0.003,
        36.022,
        101.3747235,
        (4, 4, 4),
    ),
    (
        "503",
        268.2,
        -0.009,
        64.57,
        0.003,
        44.064,
        50.3176081,
        (3, 3, 3),
    ),
    (
        "504",
        268.72,
        -0.009,
        64.83,
        0.003,
        259.51,
        21.5710715,
        (3, 3, 3),
    ),
    (
        "606",
        39.4827,
        0.0,
        83.4279,
        0.0,
        186.5855,
        22.5769768,
        (0, 0, 0),
    ),
    (
        "801",
        299.36,
        0.0,
        41.17,
        0.0,
        296.53,
        -61.2572637,
        (9, 7, 9),
    ),
    (
        "901",
        132.993,
        0.0,
        -6.163,
        0.0,
        122.695,
        56.3625225,
        (0, 0, 0),
    ),
    (
        "705",
        257.43,
        0.0,
        -15.08,
        0.0,
        30.7,
        -254.6906892,
        (2, 2, 4),
    ),
    (
        "701",
        257.43,
        0.0,
        -15.1,
        0.0,
        156.22,
        -142.8356681,
        (1, 1, 2),
    ),
    (
        "702",
        257.43,
        0.0,
        -15.1,
        0.0,
        108.05,
        -86.8688923,
        (1, 1, 2),
    ),
    (
        "703",
        257.43,
        0.0,
        -15.1,
        0.0,
        77.74,
        -41.3514316,
        (1, 1, 1),
    ),
    ("704", 257.43, 0.0, -15.1, 0.0, 6.77, -26.7394932, (1, 1, 1)),
    ("1;", 291.418, 0.0, 66.764, 0.0, 170.65, 952.1532, (0, 0, 0)),
    ("2;", 33.0, 0.0, -3.0, 0.0, 38.0, 1105.8036, (0, 0, 0)),
    (
        "4;",
        309.031,
        0.0,
        42.235,
        0.0,
        285.39,
        1617.3329428,
        (0, 0, 0),
    ),
];

#[test]
fn every_massive_body_of_the_product_has_its_rotation_elements() {
    let ds = dataset();
    let subs = ds.subsystems.as_ref().expect("subsystems.json");
    let poles = subs.poles();
    assert_eq!(poles.len(), 26);
    for body in &ds.bodies {
        let (_, pole) = poles
            .iter()
            .find(|(h, _)| *h == body.horizons_id)
            .unwrap_or_else(|| {
                panic!(
                    "{} ({}) sans élément de rotation",
                    body.name, body.horizons_id
                )
            });
        assert_eq!(pole.source, 29, "{}", body.name);
        let w = pole
            .pm_deg_poly
            .unwrap_or_else(|| panic!("{} sans W", body.name));
        assert!(w.iter().all(|v| v.is_finite()), "{}", body.name);
    }
    assert_eq!(ds.bodies.len(), 26);
}

#[test]
fn the_constants_equal_the_document_table_for_the_26_bodies() {
    let ds = dataset();
    let poles = ds.subsystems.as_ref().expect("subsystems.json").poles();
    assert_eq!(TABLE.len(), 26);
    for &(hid, a0, a1, d0, d1, w0, w1, (na, nd, nw)) in TABLE {
        let (_, p) = poles
            .iter()
            .find(|(h, _)| *h == hid)
            .unwrap_or_else(|| panic!("{hid} absent"));
        assert_eq!(p.alpha0_deg_poly, [a0, a1, 0.0], "{hid} alpha0");
        assert_eq!(p.delta0_deg_poly, [d0, d1, 0.0], "{hid} delta0");
        let w = p.pm_deg_poly.expect("W");
        // La Lune porte `w2` = -1,4e-12 (le seul non nul, § 2) ; les autres 0.
        let w2 = if hid == "301" { w[2] } else { 0.0 };
        assert_eq!(w, [w0, w1, w2], "{hid} W");
        if hid == "301" {
            assert_eq!(w[2], -1.4e-12);
        }
        assert_eq!(
            (
                p.alpha_sin_terms_deg.len(),
                p.delta_cos_terms_deg.len(),
                p.pm_sin_terms_deg.len()
            ),
            (na, nd, nw),
            "{hid} termes périodiques"
        );
    }
}

#[test]
fn the_sun_and_three_small_bodies_come_from_pck00011() {
    let ds = dataset();
    let subs = ds.subsystems.as_ref().expect("subsystems.json");
    let ids: Vec<&str> = subs
        .orientations
        .iter()
        .map(|o| o.horizons_id.as_str())
        .collect();
    assert_eq!(ids, ["10", "1;", "2;", "4;"]);
    let key = ds
        .sources
        .get(pandora_model::SourceId(29))
        .expect("source 29");
    assert!(key.url.contains("pck00011.tpc"), "{}", key.url);
    for o in &subs.orientations {
        assert_eq!(o.pole.source, 29);
        assert!(o.pole.origin.contains("pck00011"), "{}", o.name);
        let body = ds
            .bodies
            .iter()
            .find(|b| b.horizons_id == o.horizons_id)
            .unwrap_or_else(|| panic!("{} absent des corps massifs", o.name));
        assert_eq!(body.name, o.name);
    }
}

#[test]
fn mars_lists_phobos_and_deimos_as_included_in_its_gm() {
    let ds = dataset();
    let subs = ds.subsystems.as_ref().expect("subsystems.json");
    for system in &subs.systems {
        let expected: &[&str] = if system.planet_horizons_id == "499" {
            &["401", "402"]
        } else {
            &[]
        };
        assert_eq!(
            system.gm_included_moon_horizons_ids, expected,
            "{}",
            system.name
        );
    }
}
