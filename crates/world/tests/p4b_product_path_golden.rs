//! Décision owner D60 : R2 (recalage du massif tous les 16 j) reste réservé au contrôle (modèle de référence). Le chemin
//! PRODUIT (`propagate_test_masses`, `propagate_test_masses_tracked`, `derive_test_mass_states`, construction du monde)
//! doit rester BIT-IDENTIQUE à celui du commit `f6f77f6` (une seule intégration du massif sur tout l'intervalle).
//!
//! Les empreintes SHA-256 ci-dessous ont été calculées avec CE MÊME fichier de test sur le commit `f6f77f6` (arbre propre,
//! `git worktree`), échantillon de 18 objets versionné, puis recopiées ici : elles ne sortent pas du code courant.

use std::path::{Path, PathBuf};

use pandora_data::testmasses::{TestMassSet, load_index_of, load_year};
// Scène d'E1.1 (`load_e11_scene`, 14 corps) : l'or f6f77f6 est le hash de la scène à 14 corps (non-régression d'E1.1).
use pandora_data::{DataRoot, DataSet, calendar, load_e11_scene as load, locate_root};
use pandora_model::StateVector;
use pandora_sim::constants::DAY_S;
use pandora_world::region::testmass_start::{propagate_test_masses, propagate_test_masses_tracked};
use pandora_world::solar_initial_conditions;
use sha2::{Digest, Sha256};

/// `(scénario, SHA-256)` mesurés sur `f6f77f6`.
const GOLDEN: [(&str, &str); 6] = [
    (
        "avant 100 j",
        "fb20488645da4a768a9f709f6bcdca6b97294e5f1c120c0f83d9911060988896",
    ),
    (
        "arrière 100 j",
        "75f2f5ecbf352bb78aa954354c7b87adea539384eaeb59f41b45bfc665d3ffd0",
    ),
    (
        "relevé 100 j",
        "0ab6fb52864885d9e8f83db94cd84c1391cc13cc0161ddfe41969ed29f277b41",
    ),
    (
        "avant 17 j",
        "872d3426d8e59ad4580581b71e8e2ad1c018f6d5b826145bbd58dcd529ad18d9",
    ),
    (
        "construction 1976-01-01 (arrière)",
        "71b0e67e29a2e9b52af63300621c5fa8dc68d779ae0965966e5cd7716d68e8d0",
    ),
    (
        "construction 2026-03-15 (avant ou arrière selon l'époque)",
        "5fa233d7a81e9da4ddb3a683a5a82f46f18bcd680daac9e6baccc69e9ca73bda",
    ),
];

fn real() -> (DataRoot, DataSet) {
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = locate_root(Some(&dir), Path::new(".")).expect("racine des données");
    let ds = load(&root).expect("chargement");
    (root, ds)
}

fn digest(states: &[StateVector], extra: &[f64]) -> String {
    let mut h = Sha256::new();
    for s in states {
        for v in s.position_m.iter().chain(&s.velocity_m_per_s) {
            h.update(v.to_bits().to_le_bytes());
        }
    }
    for v in extra {
        h.update(v.to_bits().to_le_bytes());
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn scenarios() -> Vec<(&'static str, String)> {
    let (root, ds) = real();
    let index = load_index_of(&root, &ds.sources, TestMassSet::Sample).expect("échantillon");
    let year = load_year(&root, 2026, &index).expect("année 2026");
    let t0 = calendar::jan_1_tdb_s(2026) + 182.0 * DAY_S;
    let states: Vec<StateVector> = index
        .entries
        .iter()
        .filter_map(|e| year.objects[&e.id].iter().find(|s| s.t_tdb_s == t0))
        .map(|s| s.state)
        .collect();
    assert!(states.len() >= 8);
    let end = t0 + 100.0 * DAY_S;
    let forward = propagate_test_masses(&root, &ds, t0, &states, end, 1).unwrap();
    let backward = propagate_test_masses(&root, &ds, end, &states, t0, 1).unwrap();
    let tracked = propagate_test_masses_tracked(&root, &ds, t0, &states, end, 1).unwrap();
    let short = propagate_test_masses(&root, &ds, t0, &states, t0 + 17.0 * DAY_S, 1).unwrap();
    let build = |t: f64| {
        let init = solar_initial_conditions(&root, &ds, Some(&index), t, 2, &mut |_| {}).unwrap();
        let s: Vec<StateVector> = init.objects.iter().map(|(_, s)| *s).collect();
        digest(&s, &[])
    };
    vec![
        ("avant 100 j", digest(&forward, &[])),
        ("arrière 100 j", digest(&backward, &[])),
        (
            "relevé 100 j",
            digest(&tracked.states, &tracked.min_primary_distance_m),
        ),
        ("avant 17 j", digest(&short, &[])),
        (
            "construction 1976-01-01 (arrière)",
            build(calendar::jan_1_tdb_s(1976)),
        ),
        (
            "construction 2026-03-15 (avant ou arrière selon l'époque)",
            build(calendar::jan_1_tdb_s(2026) + 73.0 * DAY_S),
        ),
    ]
}

#[test]
fn the_product_path_is_bit_identical_to_commit_f6f77f6() {
    let got = scenarios();
    for (name, d) in &got {
        eprintln!("GOLDEN {name} = {d}");
    }
    for ((name, d), (gname, golden)) in got.iter().zip(GOLDEN) {
        assert_eq!(*name, gname);
        assert_eq!(
            d, golden,
            "{name} : le chemin produit n'est plus celui de f6f77f6"
        );
    }
}
