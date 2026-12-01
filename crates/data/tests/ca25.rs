//! CA-25 (lot P2) : critères d'EF-01 (TOL-31, source par corps, date d'extraction, refus hors plage D42, chargement à
//! la demande par année) et d'EF-02 (14 corps, barycentres de systèmes), sur les données réelles de `data/`.

use std::fs;
use std::path::{Path, PathBuf};

use pandora_data::{
    DataError, DataRoot, DataSet, T0_MAX_TDB_S, T0_MIN_TDB_S, initial_conditions, load, locate_root,
};
use pandora_model::{CategoryId, Provenance, SourceId};
use serde_json::Value;
use sha2::{Digest, Sha256};

const DAY_S: f64 = 86_400.0;
/// 2026-01-01 00:00 TDB (JD 2461041,5).
const T_2026_01_01: f64 = (2_461_041.5 - 2_451_545.0) * DAY_S;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn real() -> (DataRoot, DataSet) {
    let root = locate_root(Some(&repo_root()), Path::new(".")).expect("racine des données");
    let ds = load(&root).expect("chargement de data/");
    (root, ds)
}

fn read_json(rel: &str) -> Value {
    let text = fs::read_to_string(repo_root().join(rel)).expect("fichier");
    serde_json::from_str(&text).expect("JSON")
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pandora-ca25-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("dossier temporaire");
    dir
}

/// Copie `data/sources.json`, `data/bodies/` et les fichiers d'éphéméride demandés vers un dossier temporaire.
fn partial_copy(name: &str, years: &[i32]) -> PathBuf {
    let dir = scratch(name);
    let src = repo_root().join("data");
    fs::create_dir_all(dir.join("data/bodies")).unwrap();
    fs::create_dir_all(dir.join("data/ephemeris")).unwrap();
    fs::create_dir_all(dir.join("data/ephemeris-subsystems")).unwrap();
    fs::copy(src.join("sources.json"), dir.join("data/sources.json")).unwrap();
    for file in ["bodies/bodies.json", "bodies/subsystems.json"] {
        fs::copy(src.join(file), dir.join("data").join(file)).unwrap();
    }
    for y in years {
        for folder in ["ephemeris", "ephemeris-subsystems"] {
            let file = format!("{folder}/{y}.json");
            fs::copy(src.join(&file), dir.join("data").join(&file)).unwrap();
        }
    }
    dir
}

#[test]
fn ef02_the_e11_bodies_file_is_unchanged_and_merged_into_26_bodies() {
    // `bodies.json` d'E1.1 n'a pas changé : 14 enregistrements, dont 6 barycentres de système (horizons_id 4 à 9) que la
    // fusion d'E1.2 remplace par les planètes au corps (lot 1a ; CA-100 : `ca100_ca101.rs`).
    let (root, ds) = real();
    let (legacy, _) = pandora_data::bodies::load_bodies(&root, &ds.sources).unwrap();
    let names: Vec<&str> = legacy.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Sun", "Mercury", "Venus", "Earth", "Moon", "Mars", "Jupiter", "Saturn", "Uranus",
            "Neptune", "Pluto", "Ceres", "Pallas", "Vesta"
        ]
    );
    let ids: Vec<&str> = legacy.iter().map(|b| b.horizons_id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "10", "199", "299", "399", "301", "4", "5", "6", "7", "8", "9", "1;", "2;", "4;"
        ]
    );
    assert_eq!(legacy.iter().filter(|b| b.system_barycentre).count(), 6);
    assert_eq!(ds.bodies.len(), 26);
    for b in &ds.bodies {
        assert!(b.gm_m3_per_s2.value_si.is_finite() && b.gm_m3_per_s2.value_si > 0.0);
        assert!(b.radius_m.value_si.is_finite() && b.radius_m.value_si > 0.0);
        for q in [&b.gm_m3_per_s2, &b.radius_m] {
            assert!(q.provenance.is_complete(&ds.sources), "{} : source", b.name);
        }
    }
    // GM de DE440 (constantes.md) : Soleil, à l'égalité float64 des valeurs vérifiées.
    assert_eq!(ds.bodies[0].gm_m3_per_s2.value_si, 1.3271244004127947e20);
    assert_eq!(ds.bodies[0].category, CategoryId::new("star"));
    assert!(!ds.sources.is_empty());
}

#[test]
fn ef02_the_system_gm_of_de440_is_kept_on_the_barycentre_and_not_on_the_planet() {
    // E1.1 : le GM du barycentre est celui du système (GM5 = 1,267 127 641e17). E1.2 : il reste sur `SystemBarycentre`
    // (`gm_de440`), et la planète porte son GM effectif (planète + lunes repliées).
    let (_, ds) = real();
    let de440 = |n: &str| {
        ds.systems
            .iter()
            .find(|s| s.name == n)
            .map(|s| s.gm_de440_m3_per_s2.value_si)
            .unwrap()
    };
    assert!((de440("Jupiter") - 1.267_127_641e17).abs() < 1e8);
    assert!((de440("Pluto") - 9.755e11).abs() < 1e8);
    let gm = |n: &str| {
        ds.bodies
            .iter()
            .find(|b| b.name == n)
            .map(|b| b.gm_m3_per_s2.value_si)
            .unwrap()
    };
    assert!(gm("Jupiter") < de440("Jupiter"));
    // Terre / Lune = EMRAT de DE440 (header.440, 81,300 568 221 497 22).
    assert!((gm("Earth") / gm("Moon") / 81.300_568_221_497_22 - 1.0).abs() < 1e-12);
}

#[test]
fn tol31_initial_state_equals_the_json_to_the_bit() {
    let (root, ds) = real();
    for t0 in [T0_MIN_TDB_S, T_2026_01_01, T0_MAX_TDB_S] {
        let init = initial_conditions(&root, &ds, t0).expect("conditions initiales");
        assert_eq!(init.t0_tdb_s, t0);
        assert_eq!(init.grid_epoch_tdb_s, t0);
        let year = match t0 {
            t if t == T0_MIN_TDB_S => 1976,
            t if t == T0_MAX_TDB_S => 2076,
            _ => 2026,
        };
        let json = read_json(&format!("data/ephemeris/{year}.json"));
        let first = json["first_epoch_tdb_s"].as_f64().unwrap();
        let node = ((t0 - first) / DAY_S) as usize;
        assert_eq!(init.objects.len(), 26);
        // 8 corps lus tels quels de la grille, Mars (état DE441 de son barycentre `4`, Phobos et Déimos repliés : lot 1d), plus les 6
        // barycentres de système (états de `init.systems`).
        let mut checked = Vec::new();
        for (object, state) in &init.objects {
            let hid = object.horizons_id.as_deref().unwrap();
            if let Provenance::Real { .. } = object.state_provenance {
                let json_id = if hid == "499" { "4" } else { hid };
                checked.push((object.name.clone(), json_id.to_owned(), *state));
            }
        }
        for s in &init.systems {
            checked.push((
                format!("barycentre {}", s.barycentre_horizons_id),
                s.barycentre_horizons_id.clone(),
                s.barycentre,
            ));
        }
        assert_eq!(checked.len(), 15);
        for (name, hid, state) in checked {
            let body = json["bodies"]
                .as_array()
                .unwrap()
                .iter()
                .find(|b| b["horizons_id"].as_str() == Some(hid.as_str()))
                .unwrap();
            let row = body["states"][node].as_array().unwrap();
            let raw: Vec<f64> = row.iter().map(|v| v.as_f64().unwrap()).collect();
            let loaded = [
                state.position_m[0],
                state.position_m[1],
                state.position_m[2],
                state.velocity_m_per_s[0],
                state.velocity_m_per_s[1],
                state.velocity_m_per_s[2],
            ];
            for i in 0..6 {
                assert_eq!(
                    loaded[i].to_bits(),
                    raw[i].to_bits(),
                    "{name} t0={t0} composante {i}"
                );
            }
        }
    }
}

#[test]
fn tol31_the_json_equals_the_horizons_text_times_1000() {
    // Fixture : texte brut de Horizons (requêtes TLIST indépendantes de l'extraction), tools/data/make_fixture.py.
    let text =
        fs::read_to_string(repo_root().join("crates/data/tests/fixtures/horizons-epochs.csv"))
            .unwrap();
    let (root, ds) = real();
    let mut checked = 0;
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.starts_with("source,"))
    {
        let f: Vec<&str> = line.split(',').collect();
        let jd: f64 = f[1].parse().unwrap();
        let t0 = (jd - 2_451_545.0) * DAY_S;
        let init = initial_conditions(&root, &ds, t0).unwrap();
        // Barycentres de système (4 à 9) : l'état de `init.systems` ; les 8 autres : l'objet.
        let (name, state) = match init
            .systems
            .iter()
            .find(|s| s.barycentre_horizons_id == f[0])
        {
            Some(s) => (format!("barycentre {}", f[0]), s.barycentre),
            None => {
                let (o, st) = init
                    .objects
                    .iter()
                    .find(|(o, _)| o.horizons_id.as_deref() == Some(f[0]))
                    .expect("corps");
                (o.name.clone(), *st)
            }
        };
        let expected: Vec<f64> = f[2..8]
            .iter()
            .map(|s| s.parse::<f64>().unwrap() * 1000.0)
            .collect();
        let loaded = [
            state.position_m[0],
            state.position_m[1],
            state.position_m[2],
            state.velocity_m_per_s[0],
            state.velocity_m_per_s[1],
            state.velocity_m_per_s[2],
        ];
        for i in 0..6 {
            assert_eq!(
                loaded[i].to_bits(),
                expected[i].to_bits(),
                "{name} JD {jd} composante {i}"
            );
        }
        checked += 1;
    }
    assert_eq!(checked, 14 * 4);
}

#[test]
fn ef01_every_body_carries_the_source_declared_by_horizons_and_the_extraction_date() {
    let (root, ds) = real();
    let year = pandora_data::ephemeris::load_year(&root, 2026, &ds.sources).unwrap();
    assert_eq!(year.bodies.len(), 14);
    for body in &year.bodies {
        let massive_planet = [
            "10", "199", "299", "399", "301", "4", "5", "6", "7", "8", "9",
        ];
        if massive_planet.contains(&body.horizons_id.as_str()) {
            assert_eq!(body.horizons_source, "DE441", "{}", body.name);
        } else {
            assert!(
                body.horizons_source.starts_with("JPL#"),
                "{} : {}",
                body.name,
                body.horizons_source
            );
        }
        let d = body.extracted_utc.as_bytes();
        assert!(
            d.len() == 10 && d[4] == b'-' && d[7] == b'-',
            "date d'extraction : {}",
            body.extracted_utc
        );
        assert!(ds.sources.get(body.source).is_some());
    }
    // Chaque objet des conditions initiales renvoie à la source (SourceId) de l'état : `Real` pour les 8 corps lus tels
    // quels, `Derived` (B + rho) pour les planètes et les lunes ; toutes complètes.
    let init = initial_conditions(&root, &ds, T_2026_01_01).unwrap();
    for (object, _) in &init.objects {
        assert!(object.state_provenance.is_complete(&ds.sources));
        assert!(object.provenance.is_complete(&ds.sources));
        match object.state_provenance {
            Provenance::Real {
                source: SourceId(_),
            } => {}
            Provenance::Derived { .. } => {}
            ref other => panic!("{} : {other:?}", object.name),
        }
    }
}

#[test]
fn d42_dates_outside_1976_2076_are_refused() {
    let (root, ds) = real();
    for t in [
        T0_MIN_TDB_S - 1.0,
        T0_MIN_TDB_S - DAY_S,
        T0_MAX_TDB_S + 1.0,
        T0_MAX_TDB_S + DAY_S,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ] {
        match initial_conditions(&root, &ds, t) {
            Err(DataError::OutOfRange { .. }) => {}
            other => panic!("t = {t} : attendu OutOfRange, obtenu {other:?}"),
        }
    }
}

#[test]
fn bounds_are_inclusive() {
    let (root, ds) = real();
    assert!(initial_conditions(&root, &ds, T0_MIN_TDB_S).is_ok());
    assert!(initial_conditions(&root, &ds, T0_MAX_TDB_S).is_ok());
}

#[test]
fn only_the_year_of_t0_is_loaded_on_demand() {
    let (_, ds) = real();
    let dir = partial_copy("on-demand", &[2026]);
    let root = locate_root(Some(&dir), Path::new(".")).unwrap();
    let ok =
        initial_conditions(&root, &ds, T_2026_01_01 + 10.0 * DAY_S).expect("2026 seule présente");
    assert_eq!(ok.digests.last().unwrap().path, "data/ephemeris/2026.json");
    // Une autre année : le fichier manque, l'erreur désigne ce fichier et rien d'autre n'a été lu.
    match initial_conditions(&root, &ds, T0_MIN_TDB_S) {
        Err(DataError::Io { path, .. }) => assert!(path.ends_with("1976.json"), "{path}"),
        other => panic!("attendu Io(1976.json), obtenu {other:?}"),
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn between_two_grid_nodes_the_state_is_the_previous_node() {
    let (root, ds) = real();
    let t0 = T_2026_01_01 + 3.0 * DAY_S + 12_345.678;
    let init = initial_conditions(&root, &ds, t0).unwrap();
    assert_eq!(init.t0_tdb_s, t0);
    assert_eq!(init.grid_epoch_tdb_s, T_2026_01_01 + 3.0 * DAY_S);
    let node = initial_conditions(&root, &ds, T_2026_01_01 + 3.0 * DAY_S).unwrap();
    assert_eq!(
        init.objects.iter().map(|(_, s)| *s).collect::<Vec<_>>(),
        node.objects.iter().map(|(_, s)| *s).collect::<Vec<_>>()
    );
}

#[test]
fn the_primary_is_first_massive_and_has_a_positive_gm() {
    let (root, ds) = real();
    let init = initial_conditions(&root, &ds, T_2026_01_01).unwrap();
    let (sun, state) = &init.objects[0];
    assert_eq!(sun.name, "Sun");
    let gm = sun
        .properties
        .get(&pandora_model::PropertyKey::new("gm"))
        .unwrap();
    assert!(gm.value_si > 1.0e20);
    assert!(
        state.position_m.iter().all(|v| v.abs() < 1.0e10),
        "le Soleil est près du barycentre"
    );
    assert!(
        init.objects
            .iter()
            .all(|(o, _)| o.id.0 < pandora_data::FIRST_RUNTIME_OBJECT_ID)
    );
}

#[test]
fn digests_are_the_sha256_of_the_files_read() {
    let (root, ds) = real();
    let init = initial_conditions(&root, &ds, T_2026_01_01).unwrap();
    assert!(init.digests.len() >= 3);
    for d in &init.digests {
        let bytes = fs::read(repo_root().join(&d.path)).unwrap();
        let expected: [u8; 32] = Sha256::digest(&bytes).into();
        assert_eq!(d.sha256, expected, "{}", d.path);
    }
    let paths: Vec<&str> = init.digests.iter().map(|d| d.path.as_str()).collect();
    assert!(paths.contains(&"data/sources.json") && paths.contains(&"data/bodies/bodies.json"));
    assert!(paths.contains(&"data/bodies/subsystems.json"));
    assert!(paths.contains(&"data/ephemeris-subsystems/2026.json"));
}

#[test]
fn loading_twice_is_identical() {
    let (root, ds) = real();
    let a = initial_conditions(&root, &ds, T_2026_01_01 + 5.5 * DAY_S).unwrap();
    let b = initial_conditions(&root, &ds, T_2026_01_01 + 5.5 * DAY_S).unwrap();
    assert_eq!(a.objects, b.objects);
    assert_eq!(a.digests, b.digests);
}

#[test]
fn one_ulp_before_a_node_still_uses_that_nodes_predecessor() {
    // C1 : (t0 - T0_MIN) / 86400 arrondit au nœud suivant ; le nœud utilisé doit rester le dernier <= t0.
    let (root, ds) = real();
    let node = T_2026_01_01 + 3.0 * DAY_S;
    let t0 = node.next_down();
    let init = initial_conditions(&root, &ds, t0).unwrap();
    assert!(init.grid_epoch_tdb_s <= t0);
    assert_eq!(init.grid_epoch_tdb_s, node - DAY_S);
    // La veille du 1er janvier : le fichier de l'année précédente, pas celui du 1er janvier.
    let eve = T_2026_01_01.next_down();
    let init = initial_conditions(&root, &ds, eve).unwrap();
    assert_eq!(init.grid_epoch_tdb_s, T_2026_01_01 - DAY_S);
    assert_eq!(
        init.digests.last().unwrap().path,
        "data/ephemeris/2025.json"
    );
}

#[test]
fn all_101_year_files_load_and_validate() {
    let (root, ds) = real();
    let mut nodes = 0;
    for year in 1976..=2076 {
        let y = pandora_data::ephemeris::load_year(&root, year, &ds.sources)
            .unwrap_or_else(|e| panic!("{year} : {e:?}"));
        assert_eq!(y.bodies.len(), 14);
        nodes += y.count;
    }
    assert_eq!(nodes, 36_891);
}

#[test]
fn the_e11_scene_is_the_unchanged_14_body_scene_read_from_ephemeris_only() {
    // `load_e11_scene` : bodies.json tel quel (barycentres 4 à 9 comme objets, GM de DE440), aucun système, aucune lecture de
    // subsystems.json ni de data/ephemeris-subsystems/ : c'est la scène des bancs de non-régression d'E1.1.
    let root = locate_root(Some(&repo_root()), Path::new(".")).expect("racine des données");
    let ds = pandora_data::load_e11_scene(&root).expect("scène d'E1.1");
    assert_eq!(ds.bodies.len(), 14);
    assert!(ds.systems.is_empty() && ds.subsystems.is_none());
    let init = initial_conditions(&root, &ds, T_2026_01_01).unwrap();
    assert_eq!(init.objects.len(), 14);
    assert!(init.systems.is_empty());
    let json = read_json("data/ephemeris/2026.json");
    for (k, (object, state)) in init.objects.iter().enumerate() {
        let body = &json["bodies"][k];
        assert_eq!(
            body["horizons_id"].as_str().unwrap(),
            object.horizons_id.as_deref().unwrap()
        );
        let row = body["states"][0].as_array().unwrap();
        assert_eq!(
            state.position_m[0].to_bits(),
            row[0].as_f64().unwrap().to_bits()
        );
        assert_eq!(
            state.velocity_m_per_s[2].to_bits(),
            row[5].as_f64().unwrap().to_bits()
        );
        assert!(matches!(object.state_provenance, Provenance::Real { .. }));
    }
    let paths: Vec<&str> = init.digests.iter().map(|d| d.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "data/sources.json",
            "data/bodies/bodies.json",
            "data/ephemeris/2026.json"
        ]
    );
}
