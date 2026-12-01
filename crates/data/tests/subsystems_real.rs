//! Lot 0c (CA-100, volet données) : fichiers réels `data/bodies/subsystems.json` et `data/ephemeris-subsystems/`.
//!
//! Exige les entrées 23 à 31 de `data/sources.json` (clés `naif-jup365`, `naif-sat441`, `naif-ura182`, `naif-nep098`,
//! `naif-plu060`, `naif-mar099`, `naif-pck00011`, `hgm008`, `mgnp180u`).

use std::path::{Path, PathBuf};

use pandora_data::subsystem_bodies::load_subsystem_bodies;
use pandora_data::subsystems::load_subsystem_year;
use pandora_data::{DataRoot, locate_root};

fn root() -> DataRoot {
    let default = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    // PANDORA_SUBSYSTEMS_TEST_ROOT : racine de rechange (copie de data/ avec les entrées de sources à venir)
    let dir: PathBuf =
        std::env::var_os("PANDORA_SUBSYSTEMS_TEST_ROOT").map_or(default, PathBuf::from);
    locate_root(Some(&dir), Path::new(".")).expect("racine des données")
}

#[test]
fn the_real_subsystem_files_load_and_are_consistent() {
    let root = root();
    let (sources, _) = pandora_data::sources::load_sources(&root).expect("sources");
    let bodies = load_subsystem_bodies(&root, &sources).expect("subsystems.json");
    assert_eq!(bodies.bodies.len(), 18);
    let moons = bodies
        .bodies
        .iter()
        .filter(|b| b.category.0.as_str() == "moon")
        .count();
    assert_eq!(moons, 12);
    for system in &bodies.systems {
        // Σ des GM d'un système = GM de la planète effective + membres, à l'arrondi
        let mut total = bodies
            .bodies
            .iter()
            .find(|b| b.horizons_id == system.planet_horizons_id)
            .unwrap()
            .gm_m3_per_s2
            .value_si;
        total += system
            .folded
            .iter()
            .map(|f| f.gm_m3_per_s2.value_si)
            .sum::<f64>();
        let effective = system.planet_effective_gm_m3_per_s2.value_si;
        assert!(
            (total - effective).abs() <= 1e-12 * effective,
            "{}",
            system.name
        );
    }
    for year in [1976, 2000, 2024, 2026, 2076] {
        let y =
            load_subsystem_year(&root, year, &sources).unwrap_or_else(|e| panic!("{year} : {e:?}"));
        // 17 corps stockés : Mars (499) n'a aucun état stocké, il est à l'état DE441 de son barycentre.
        assert_eq!(y.bodies.len(), 17, "{year}");
        assert_eq!(y.systems.len(), 6, "{year}");
        let ids: Vec<&str> = y.bodies.iter().map(|b| b.horizons_id.as_str()).collect();
        for b in bodies.bodies.iter().filter(|b| b.horizons_id != "499") {
            assert!(
                ids.contains(&b.horizons_id.as_str()),
                "{} absent de {year}",
                b.horizons_id
            );
        }
        assert!(
            y.bodies
                .iter()
                .all(|b| b.centre != "500@0" && !b.horizons_source.is_empty())
        );
    }
}

#[test]
fn momentum_of_the_stored_rho_vanishes_in_each_centroid_system() {
    let root = root();
    let (sources, _) = pandora_data::sources::load_sources(&root).expect("sources");
    let bodies = load_subsystem_bodies(&root, &sources).expect("subsystems.json");
    let y = load_subsystem_year(&root, 2026, &sources).expect("2026");
    for h in y.systems.iter().filter(|s| !s.barycentre_state) {
        let rec = bodies
            .systems
            .iter()
            .find(|s| s.barycentre_horizons_id == h.barycentre_horizons_id)
            .unwrap();
        let mut ids = vec![rec.planet_horizons_id.clone()];
        ids.extend(rec.member_horizons_ids.clone());
        let mut total = [0.0f64; 3];
        for (k, id) in ids.iter().enumerate() {
            let mu = if k == 0 {
                h.planet_effective_gm_m3_per_s2
            } else {
                bodies
                    .bodies
                    .iter()
                    .find(|b| &b.horizons_id == id)
                    .unwrap()
                    .gm_m3_per_s2
                    .value_si
            };
            let st = y
                .bodies
                .iter()
                .find(|b| &b.horizons_id == id)
                .unwrap()
                .states[100];
            for (t, p) in total.iter_mut().zip(st.position_m) {
                *t += mu * p;
            }
        }
        for t in total {
            assert!(
                t.abs() <= 4.0 * f64::EPSILON * 1.0e10 * h.planet_effective_gm_m3_per_s2, // arrondi de w - c, |w| < 1e10 m
                "système {} : {t}",
                rec.name
            );
        }
    }
}

#[test]
fn frozen_fold_constants_follow_the_half_r_min_rule_and_extras_are_present() {
    let root = root();
    let (sources, _) = pandora_data::sources::load_sources(&root).expect("sources");
    let l = load_subsystem_bodies(&root, &sources).expect("subsystems.json");
    let kept = |system: &str| -> Vec<(String, bool)> {
        let s = l.systems.iter().find(|s| s.name == system).unwrap();
        s.folded
            .iter()
            .map(|f| (f.horizons_id.clone(), f.in_delta_j))
            .collect()
    };
    let jup = kept("Jupiter");
    assert_eq!(
        jup.iter()
            .filter(|(_, k)| !k)
            .map(|(id, _)| id.as_str())
            .collect::<Vec<_>>(),
        ["514"],
        "Thébé seule exclue"
    );
    assert!(kept("Saturn").iter().all(|(_, k)| *k));
    assert!(kept("Uranus").iter().all(|(_, k)| !*k));
    assert!(kept("Neptune").iter().all(|(_, k)| *k));
    let ids: Vec<&str> = l.extras.iter().map(|e| e.horizons_id.as_str()).collect();
    assert_eq!(ids, ["399", "199", "299", "301"]);
    assert!(l.extras[1].j2.is_some() && l.extras[2].j2.is_some());
}
