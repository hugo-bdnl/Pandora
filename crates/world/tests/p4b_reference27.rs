//! Lot CA-26 (décision owner D59, option E) : le modèle de référence à 27 corps des contrôles de données
//! (`tests/reference27/mod.rs`) : liste des perturbateurs de SB441-N16, lecteur du SPK, accord avec le massif du produit.
//!
//! Les tests sans `#[ignore]` ne lisent que le tableau et l'évaluateur de Tchebychev. Les tests `--ignored` lisent
//! `sb441-n16.bsp` (615,8 Mo, `PANDORA_SB441_N16` ou `.cache/sb441-n16.bsp`) :
//! `cargo nextest run -p pandora-world --locked --release --run-ignored only -E 'binary(p4b_reference27)'`.

mod reference27;

use std::path::{Path, PathBuf};

// Scène d'E1.1 (`load_e11_scene`, 14 corps) : la référence REBOUND à 27 corps est celle de la scène à 14 corps massifs.
use pandora_data::{
    DataRoot, DataSet, calendar, initial_conditions, load_e11_scene as load, locate_root,
};
use pandora_sim::constants::DAY_S;
use pandora_sim::{BodyState, State};
use pandora_world::region::testmass_start::MassiveExtension;
use reference27::{PERTURBERS, PRODUCT_PERTURBERS, Reference27, Spk, chebyshev, spk_path};

fn real() -> (DataRoot, DataSet) {
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = locate_root(Some(&dir), Path::new(".")).expect("racine des données");
    let ds = load(&root).expect("chargement");
    (root, ds)
}

#[test]
fn chebyshev_evaluates_value_and_derivative_in_closed_form() {
    // c0 + c1 T1 + c2 T2 + c3 T3 = c0 + c1 s + c2 (2 s² - 1) + c3 (4 s³ - 3 s)
    let c = [0.5, -1.25, 2.0, 0.75];
    for s in [-1.0, -0.3, 0.0, 0.42, 1.0] {
        let value =
            c[0] + c[1] * s + c[2] * (2.0 * s * s - 1.0) + c[3] * (4.0 * s * s * s - 3.0 * s);
        let derivative = c[1] + c[2] * 4.0 * s + c[3] * (12.0 * s * s - 3.0);
        let (v, d) = chebyshev(&c, s);
        assert!((v - value).abs() < 1e-14, "valeur en {s}");
        assert!((d - derivative).abs() < 1e-13, "dérivée en {s}");
    }
    assert_eq!(chebyshev(&[3.0], 0.7), (3.0, 0.0));
    assert_eq!(chebyshev(&[3.0, 2.0], 0.7), (3.0 + 1.4, 2.0));
}

#[test]
fn the_added_bodies_and_the_product_ones_are_the_sixteen_of_sb441_n16() {
    // Liste de l'IOM 392R-21-005 (§ 2.1 de l'arbitrage), triée par numéro.
    let sb441_n16: [u32; 16] = [1, 2, 3, 4, 7, 10, 15, 16, 31, 52, 65, 87, 88, 107, 511, 704];
    let mut all: Vec<u32> = PERTURBERS
        .iter()
        .map(|p| p.number)
        .chain(PRODUCT_PERTURBERS)
        .collect();
    all.sort_unstable();
    assert_eq!(all, sb441_n16);
    for p in &PERTURBERS {
        assert_eq!(p.spice_id, 2_000_000 + p.number as i32, "{}", p.name);
    }
    // Table 1 triée par GM décroissant.
    assert!(
        PERTURBERS
            .windows(2)
            .all(|w| w[0].gm_au3_per_d2 > w[1].gm_au3_per_d2)
    );
    // Hygiea : 5,63 km³/s² (DE441, arbitrage § 3.3) ; Cybèle, la plus petite des 13 : 0,94 km³/s².
    let hygiea = PERTURBERS[0].gm_m3_per_s2() / 1e9;
    assert!((hygiea - 5.63).abs() < 0.01, "{hygiea}");
    assert!((PERTURBERS[12].gm_m3_per_s2() / 1e9 - 0.94).abs() < 0.01);
}

#[test]
fn the_product_massive_keeps_the_three_perturbers_and_has_no_other_asteroid() {
    let (root, ds) = real();
    let t = calendar::jan_1_tdb_s(2026);
    let init = initial_conditions(&root, &ds, t).unwrap();
    let names: Vec<&str> = init.objects.iter().map(|(o, _)| o.name.as_str()).collect();
    for n in ["Ceres", "Pallas", "Vesta"] {
        assert!(
            names.contains(&n),
            "{n} dans le massif du produit : {names:?}"
        );
    }
    assert_eq!(init.objects.len(), 14);
}

#[test]
#[ignore = "lit sb441-n16.bsp (615,8 Mo hors dépôt) : voir l'en-tête du fichier"]
fn the_spk_reader_is_in_the_frame_and_the_epoch_of_the_product_grid_for_ceres_pallas_and_vesta() {
    let (root, ds) = real();
    let mut spk = Spk::open(&spk_path()).expect("sb441-n16.bsp");
    let mut targets = spk.targets();
    targets.sort_unstable();
    let expected: Vec<i32> = [1, 2, 3, 4, 7, 10, 15, 16, 31, 52, 65, 87, 88, 107, 511, 704]
        .iter()
        .map(|n| 2_000_000 + n)
        .collect();
    assert_eq!(targets, expected, "les 16 cibles de SB441-N16");
    let mut worst = (0.0_f64, String::new());
    for (year, days) in [
        (1976, 0.0),
        (1990, 100.0),
        (2026, 0.0),
        (2050, 200.0),
        (2076, 300.0),
    ] {
        let t = calendar::jan_1_tdb_s(year) + days * DAY_S;
        let init = initial_conditions(&root, &ds, t).unwrap();
        assert_eq!(init.grid_epoch_tdb_s, t);
        let sun = init.objects[0].1;
        for (name, id) in [
            ("Ceres", 2_000_001),
            ("Pallas", 2_000_002),
            ("Vesta", 2_000_004),
        ] {
            let helio = spk.state_km(id, t).unwrap();
            let product = init.objects.iter().find(|(o, _)| o.name == name).unwrap().1;
            let d = (0..3)
                .map(|i| {
                    let d = helio[i] * 1000.0 + sun.position_m[i] - product.position_m[i];
                    d * d
                })
                .sum::<f64>()
                .sqrt();
            if d > worst.0 {
                worst = (d, format!("{name} {year}"));
            }
        }
    }
    eprintln!(
        "écart SPK / grille du produit, pire : {:.3} m ({})",
        worst.0, worst.1
    );
    // Test de repère, de centre et d'époque, pas d'égalité : la grille Horizons du produit vient d'un ajustement plus
    // récent que SB441-N16 (2021), d'où 0,8 km (Cérès 2026) à ~170 km (Vesta 2076). Une erreur de repère ou de
    // centre donnerait des millions de km. Le lecteur lui-même est validé à 0,24 mm contre CSPICE (en-tête de reference27).
    assert!(worst.0 < 300_000.0, "{} m ({})", worst.0, worst.1);
}

#[test]
#[ignore = "lit sb441-n16.bsp (615,8 Mo hors dépôt) : voir l'en-tête du fichier"]
fn the_reference_model_appends_the_thirteen_bodies_after_the_fourteen() {
    let (root, ds) = real();
    let model = Reference27::load().expect("table des perturbateurs");
    let t = calendar::jan_1_tdb_s(2026);
    let init = initial_conditions(&root, &ds, t).unwrap();
    let mut state = State {
        t_tdb_s: t,
        bodies: init
            .objects
            .iter()
            .map(|(_, s)| BodyState {
                position_m: s.position_m,
                velocity_m_per_s: s.velocity_m_per_s,
                gm_m3_per_s2: 1.0,
                radius_m: 1.0,
            })
            .collect(),
    };
    model.extend(t, &mut state).unwrap();
    assert_eq!(state.bodies.len(), 27);
    let sun = state.bodies[0].position_m;
    for (p, b) in PERTURBERS.iter().zip(&state.bodies[14..]) {
        let r_au = (0..3)
            .map(|i| {
                let d = b.position_m[i] - sun[i];
                d * d
            })
            .sum::<f64>()
            .sqrt()
            / pandora_sim::constants::AU_M;
        // Ceinture principale et Cybèle : 1,8 à 4,0 au.
        assert!((1.8..4.2).contains(&r_au), "{} à {r_au} au", p.name);
        assert_eq!(b.gm_m3_per_s2, p.gm_m3_per_s2());
    }
    // Un instant qui n'est pas un nœud est refusé, pas arrondi.
    assert!(model.extend(t + 3600.0, &mut state).is_err());
}

/// Valeurs CSPICE (`spkez(2000000 + n, et, "J2000", "NONE", 10)`, m et m/s, héliocentriques) exportées par
/// l'astrophysicist le 2026-11-04 depuis `sb441-n16.bsp` : `(jour depuis 1975-01-01 00:00 TDB, indice dans PERTURBERS,
/// [x, y, z, vx, vy, vz])`. Hygiea (0), Juno (6) et Iris (10) au 1976-01-01, 2026-01-01 et 2076-12-31.
const CSPICE: [(usize, usize, [f64; 6]); 9] = [
    (
        365,
        0,
        [
            -37025245449.31826,
            467957336113.6646,
            209299263383.87314,
            -15096.667536286179,
            -1555.4738528349314,
            -1783.26960187652,
        ],
    ),
    (
        365,
        6,
        [
            -313099592226.5835,
            196495414237.18954,
            48435650572.04455,
            -14264.93447762289,
            -13134.77786730264,
            -1929.7191414152694,
        ],
    ),
    (
        365,
        10,
        [
            -88410115006.80435,
            -374677849476.3332,
            -164309532981.88388,
            16097.671942458348,
            -1472.6798321968079,
            1043.5326808625712,
        ],
    ),
    (
        18628,
        0,
        [
            -16602955421.86971,
            464925072458.60156,
            208837502724.33163,
            -15337.623956996393,
            -1025.4527689501144,
            -1561.1716214758296,
        ],
    ),
    (
        18628,
        6,
        [
            -20663196800.1921,
            -471706551373.50543,
            -87875962001.32825,
            14735.160539751636,
            1824.7556196921562,
            -252.8954183399549,
        ],
    ),
    (
        18628,
        10,
        [
            -283302018443.77423,
            200284581425.66656,
            53562134268.79231,
            -14755.737494313636,
            -11324.837009347448,
            -6190.924911870235,
        ],
    ),
    (
        37254,
        0,
        [
            -344541427183.1924,
            315046431370.36615,
            116133406244.4075,
            -9916.77948156162,
            -11626.338498043448,
            -5933.00893907844,
        ],
    ),
    (
        37254,
        6,
        [
            -442025739259.1263,
            -131190044376.87779,
            -5444861372.08239,
            1178.5416610408904,
            -15282.269036410244,
            -2939.7504570967544,
        ],
    ),
    (
        37254,
        10,
        [
            114329967122.891,
            229850704658.33652,
            106272582176.46628,
            -21195.93583375054,
            11318.040455300483,
            2474.952644960751,
        ],
    ),
];

#[test]
#[ignore = "lit sb441-n16.bsp (615,8 Mo hors dépôt) : voir l'en-tête du fichier"]
fn the_reference_states_match_frozen_cspice_values() {
    // `Reference27::load` contrôle la taille et le SHA-256 du fichier avant de le lire.
    let model = Reference27::load().expect("table des perturbateurs");
    for (day, k, want) in CSPICE {
        let got = model.heliocentric(day, k);
        for i in 0..3 {
            assert!(
                (got[i] - want[i]).abs() < 1e-3,
                "jour {day} corps {k} position {i} : {} contre {}",
                got[i],
                want[i]
            );
            assert!(
                (got[3 + i] - want[3 + i]).abs() < 1e-9,
                "jour {day} corps {k} vitesse {i}"
            );
        }
    }
}
