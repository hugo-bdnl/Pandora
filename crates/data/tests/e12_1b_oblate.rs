//! Lot 1b d'E1.2, CA-110 (volet « coefficients, `R_ref` et pôle sourcés », ENF-12) : les corps aplatis tirés du jeu de données.
//!
//! Valeurs attendues : `docs/physics/constantes.md` § Corps d'E1.2, « Zonaux et rayons de référence » (recopiées ici avec leur
//! fichier source) ; `ΔJ_n` : « Lunes repliées : `a_f` et `ΔJ_n` figés ». Mercure et Vénus sont dans `subsystems.json` (blocs
//! `mercury`, `venus`, sources 30 et 31) : rien ne manque au chargement.
//!
//! | Test | Critère |
//! |---|---|
//! | `the_eight_oblate_bodies_carry_their_sourced_constants` | 8 corps, `R_ref`, J2, J4 égaux à constantes.md, provenance `Real` d'une source de la table |
//! | `members_and_folded_moons_follow_the_system_files` | membres, `ΔJ_n` et GM replié de chaque système |
//! | `the_e11_scene_has_no_oblate_body` | `load_e11_scene` : liste vide (l'or `f6f77f6` ne change pas) |
//! | `initial_conditions_carry_the_oblate_bodies` | `initial_conditions` les porte, dans l'ordre des `ObjectId` |

use std::path::{Path, PathBuf};

use pandora_data::{DataRoot, DataSet, initial_conditions, load, load_e11_scene, locate_root};
use pandora_model::Provenance;

fn root() -> DataRoot {
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    locate_root(Some(&dir), Path::new(".")).expect("racine des données")
}

fn dataset() -> (DataRoot, DataSet) {
    let root = root();
    let ds = load(&root).expect("chargement");
    (root, ds)
}

/// (numéro Horizons, `R_ref` en m, J2, J4 ou 0) de constantes.md.
const EXPECTED: [(&str, f64, f64, f64); 8] = [
    ("199", 2_440_000.0, 5.029142693e-5, 0.0),
    ("299", 6_051_000.0, 4.404435325e-6, 0.0),
    ("399", 6_378_136.6, 1.08262539e-3, 0.0),
    ("499", 3_396_000.0, 1.956608633534895e-3, 0.0),
    ("599", 71_492_000.0, 1.46965063e-2, -5.866085e-4),
    (
        "699",
        60_330_000.0,
        1.629061510215236e-2,
        -9.351185734877162e-4,
    ),
    (
        "799",
        25_559_000.0,
        3.508966976546036e-3,
        -3.579347133056984e-5,
    ),
    (
        "899",
        24_764_000.0,
        3.536205996177839e-3,
        -3.595236402334314e-5,
    ),
];

#[test]
fn the_eight_oblate_bodies_carry_their_sourced_constants() {
    let (_, ds) = dataset();
    let oblate = pandora_data::oblate::oblate_bodies(&ds).expect("corps aplatis");
    assert_eq!(oblate.len(), 8, "Pluton (J2 = 0) n'y est pas");
    for (hid, r_ref, j2, j4) in EXPECTED {
        let b = oblate
            .iter()
            .find(|b| b.horizons_id == hid)
            .unwrap_or_else(|| panic!("corps {hid} absent"));
        assert_eq!(b.r_ref_m.value_si, r_ref, "{hid} R_ref");
        assert_eq!(b.j2.value_si, j2, "{hid} J2");
        assert_eq!(b.j4.as_ref().map_or(0.0, |q| q.value_si), j4, "{hid} J4");
        // Chaque grandeur cite une source de la table (ENF-12).
        let quantities = [
            Some(&b.r_ref_m),
            Some(&b.j2),
            b.j4.as_ref(),
            Some(&b.mu_alone_m3_per_s2),
        ];
        for q in quantities.into_iter().flatten() {
            let Provenance::Real { source } = q.provenance else {
                panic!("{hid} : provenance Real attendue")
            };
            assert!(
                ds.sources.get(source).is_some(),
                "{hid} : source {source:?} absente"
            );
        }
        // Le pôle porte sa source (pck00011) et le modèle complet (angles et termes).
        assert!(
            ds.sources
                .get(pandora_model::SourceId(b.pole.source))
                .is_some(),
            "{hid} pôle"
        );
    }
    // Pôle de Mars : les 10 angles de précession-nutation et les termes longs (obligatoires, constantes.md).
    let mars = oblate.iter().find(|b| b.horizons_id == "499").unwrap();
    assert_eq!(mars.pole.angles.len(), 16); // BODY4_NUT_PREC_ANGLES : 16 angles ; les termes de Mars en utilisent 10
    assert!(
        mars.pole
            .alpha_sin_terms_deg
            .iter()
            .any(|(_, a)| (*a - 0.419057).abs() < 1e-12)
    );
    assert!(
        mars.pole
            .delta_cos_terms_deg
            .iter()
            .any(|(_, a)| (*a - 1.591274).abs() < 1e-12)
    );
    // Jupiter : les termes NUT_PREC (amplitudes <= 0,0021°) sont là aussi.
    let jupiter = oblate.iter().find(|b| b.horizons_id == "599").unwrap();
    assert_eq!(jupiter.pole.alpha_sin_terms_deg.len(), 5);
}

#[test]
fn members_and_folded_moons_follow_the_system_files() {
    let (_, ds) = dataset();
    let oblate = pandora_data::oblate::oblate_bodies(&ds).unwrap();
    let by = |hid: &str| oblate.iter().find(|b| b.horizons_id == hid).unwrap();
    // Membres : 4 Galiléennes, Titan, 5 lunes d'Uranus, Triton ; aucun pour la Terre, Mars, Mercure, Vénus.
    assert_eq!(
        [
            by("599").members.len(),
            by("699").members.len(),
            by("799").members.len(),
            by("899").members.len()
        ],
        [4, 1, 5, 1]
    );
    assert!(
        ["199", "299", "399", "499"]
            .iter()
            .all(|h| by(h).members.is_empty())
    );
    // ΔJ_n de constantes.md : Saturne 2,076e-4 et -1,024e-2 ; Neptune 4,6e-6 ; Jupiter 4,2e-9 ; Uranus 0 (Puck exclu).
    assert!(
        (by("699").delta_j2 / 2.076e-4 - 1.0).abs() < 1e-3,
        "{}",
        by("699").delta_j2
    );
    assert!((by("699").delta_j4 / -1.024e-2 - 1.0).abs() < 1e-3);
    assert!((by("899").delta_j2 / 4.6e-6 - 1.0).abs() < 1e-2);
    assert!((by("599").delta_j2 / 4.2e-9 - 1.0).abs() < 5e-2);
    assert_eq!((by("799").delta_j2, by("799").delta_j4), (0.0, 0.0));
    // GM replié : GM intégré - GM de la planète seule, égal à la somme des repliées du système (même fichier).
    for b in &oblate {
        let system = ds.systems.iter().find(|s| s.planet == b.object);
        let sum: f64 = system.map_or(0.0, |s| {
            s.folded.iter().map(|f| f.gm_m3_per_s2.value_si).sum()
        });
        let record = ds.bodies.iter().find(|r| r.id == b.object).unwrap();
        let integrated = record.gm_m3_per_s2.value_si;
        assert!(
            (integrated - b.mu_alone_m3_per_s2.value_si - b.folded_gm_m3_per_s2).abs()
                <= 1e-15 * integrated,
            "{}",
            b.name
        );
        // Mars : Phobos et Déimos sont repliés dans le GM du système DE440 sans entrée `folded` (GM4 - MAR099, vérifié plus bas).
        if system.is_some() && b.horizons_id != "499" {
            assert!(
                (b.folded_gm_m3_per_s2 - sum).abs() <= 1e-9 * integrated.max(1.0),
                "{} : {} / {}",
                b.name,
                b.folded_gm_m3_per_s2,
                sum
            );
        }
    }
    // Mars : GM dynamique = GM4 de DE440 (système), GM de la planète seule = MAR099 (affichage).
    assert!(by("499").folded_gm_m3_per_s2 > 0.0 && by("499").folded_gm_m3_per_s2 < 2.0e6);
}

#[test]
fn the_e11_scene_has_no_oblate_body() {
    let root = root();
    let ds = load_e11_scene(&root).expect("scène d'E1.1");
    assert!(pandora_data::oblate::oblate_bodies(&ds).unwrap().is_empty());
    let init = initial_conditions(&root, &ds, 8.0e8).expect("conditions");
    assert!(init.oblate.is_empty());
}

#[test]
fn initial_conditions_carry_the_oblate_bodies() {
    let (root, ds) = dataset();
    let init = initial_conditions(&root, &ds, 8.0e8).expect("conditions");
    assert_eq!(init.oblate.len(), 8);
    assert!(init.oblate.windows(2).all(|w| w[0].object < w[1].object));
    for b in &init.oblate {
        assert!(
            init.objects.iter().any(|(o, _)| o.id == b.object),
            "{}",
            b.name
        );
    }
}
