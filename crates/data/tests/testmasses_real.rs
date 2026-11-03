//! CA-25 (lot P2), volet masses-tests : format, source par objet, date d'extraction, règle d'époque de départ
//! (masses-tests-donnees.md § 3.2 et § 5), sur les données réelles de `data/testmasses/`.
//!
//! **Ces tests lisent explicitement l'échantillon** (`TestMassSet::Sample`, ADR-0019), jamais `data/testmasses/full/`,
//! qu'il soit présent ou non : le résultat ne dépend pas de la machine. `data/testmasses/` contient l'échantillon généré
//! par `tools/data/cli.py testmasses --sample` (2 objets par population + 99942, 101955, 433, 65803) ; le jeu complet de
//! 10 000 objets se génère par `tools/data/cli.py testmasses` (nuit).

use std::path::{Path, PathBuf};

use pandora_data::testmasses::{
    FIRST_TESTMASS_OBJECT_ID, TestMassIndex, TestMassKind, TestMassSet, load_index_of, load_year,
    start_epoch,
};
use pandora_data::{DataRoot, DataSet, FIRST_RUNTIME_OBJECT_ID, load, locate_root};
use pandora_model::Provenance;

const DAY_S: f64 = 86_400.0;
/// Garde de non-régression de la chaîne d'extraction (pas une tolérance physique : `tolerances.md` ne fixe rien ici). Un
/// biais de 50 m en position à 1 au correspond à 50 m x (v / r = 30 km/s / 1,5e11 m = 2e-7 s^-1) = 1e-5 m/s ; borne à
/// 2e-5 m/s, pour un maximum mesuré de 7e-6 m/s (Apophis, jambe arrière, biais d'aller-retour de 31 m).
const MAX_VELOCITY_GAP_M_PER_S: f64 = 2.0e-5;

fn real() -> (DataRoot, DataSet) {
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = locate_root(Some(&dir), Path::new(".")).expect("racine");
    let ds = load(&root).expect("chargement");
    (root, ds)
}

fn sample_index(root: &DataRoot, ds: &DataSet) -> TestMassIndex {
    let index =
        load_index_of(root, &ds.sources, TestMassSet::Sample).expect("index de l'échantillon");
    assert_eq!(index.set, TestMassSet::Sample);
    assert!(index.fallback.is_none());
    index
}

/// 00:00 TDB du jour civil `year-month-day` (calendrier de `pandora_data::calendar`).
fn tdb_s(year: i32, month: u32, day: u32) -> f64 {
    let days = pandora_data::calendar::days_from_civil(year, month, day) - 10_957;
    days as f64 * DAY_S - 43_200.0
}

#[test]
fn the_list_is_frozen_with_its_query_date_and_every_object_has_a_jpl_source_and_extraction_date() {
    let (root, ds) = real();
    let index = sample_index(&root, &ds);
    assert!(index.entries.len() >= 16);
    assert_eq!(index.recipe_version, 2);
    assert_eq!(index.horizons_api_version, "1.2");
    assert_eq!(
        index.files.len(),
        101,
        "une empreinte par année 1976 à 2076"
    );
    assert_eq!(index.queried_utc.len(), 10);
    assert_eq!(index.sbq_signature_version, "1.0");
    for e in &index.entries {
        assert!(
            e.horizons_source.starts_with("JPL#"),
            "{} : {}",
            e.designation,
            e.horizons_source
        );
        assert_eq!(e.extracted_utc.len(), 10);
        assert!(ds.sources.get(e.source).is_some());
        assert!((FIRST_TESTMASS_OBJECT_ID..FIRST_RUNTIME_OBJECT_ID).contains(&e.id.0));
    }
    // 101955 Bennu : source Horizons non JPL# (SPK de mission), exclu au build et jamais dans les données.
    assert!(index.entries.iter().all(|e| e.designation != "101955"));
}

#[test]
fn population_kinds_and_non_gravitational_flags_follow_sbdb() {
    let (root, ds) = real();
    let index = sample_index(&root, &ds);
    let find = |d: &str| index.entries.iter().find(|e| e.designation == d).unwrap();
    assert_eq!(find("1P").kind, TestMassKind::Comet);
    assert_eq!(find("99942").kind, TestMassKind::Asteroid);
    assert!(
        find("99942").nongravitational(),
        "Apophis : A1/A2 non nuls dans SBDB (masses-tests-donnees.md § 2.1)"
    );
    assert!(!find("433").nongravitational(), "Eros : aucune mention");
    assert!(find("433").non_gravitational.is_none());
    // Valeurs d'Horizons (en-têtes du cache), unités au/j^2 : Apophis A1 = 5,0e-13, A2 = -2,9e-14 (valeurs d Horizons) ; modèle (1 au / r)^2.
    let apophis = find("99942")
        .non_gravitational
        .expect("paramètres d'Apophis");
    assert!(
        (apophis.a1_au_per_d2 - 4.999_999_873_689e-13).abs() < 1.0e-24
            && (apophis.a2_au_per_d2 + 2.901_766_720_242e-14).abs() < 1.0e-24
    );
    let law = apophis.law.expect("g(r) d'Apophis");
    assert_eq!((law.aln, law.nm, law.r0_au), (1.0, 2.0, 1.0));
    // Comètes : modèle standard de Marsden (ALN = 0,1112620426, NM = 2,15, NN = 5,093, R0 = 2,808 au, NK = 4,6142).
    for designation in ["1P", "2P"] {
        let law = find(designation)
            .non_gravitational
            .and_then(|n| n.law)
            .expect("g(r)");
        assert_eq!(
            (law.aln, law.nk, law.nm, law.nn, law.r0_au),
            (0.1112620426, 4.6142, 2.15, 5.093, 2.808),
            "{designation}"
        );
    }
    assert_eq!(find("99942").horizons_source, "JPL#220");
    assert_eq!(find("1P").horizons_source, "JPL#75");
}

#[test]
fn a_year_file_holds_the_year_epoch_for_asteroids_and_the_32_day_grid_for_comets() {
    let (root, ds) = real();
    let index = sample_index(&root, &ds);
    let year = load_year(&root, 2026, &index).unwrap();
    let id_of = |d: &str| {
        index
            .entries
            .iter()
            .find(|e| e.designation == d)
            .unwrap()
            .id
    };
    let eros = &year.objects[&id_of("433")];
    assert_eq!(eros.len(), 1);
    assert_eq!(eros[0].t_tdb_s, tdb_s(2026, 7, 2));
    let halley = &year.objects[&id_of("1P")];
    assert!(
        halley.len() >= 11 && halley.len() <= 13,
        "{} époques",
        halley.len()
    );
    // Grille : 1976-01-17 00:00 TDB + 32 k jours ; les bords précèdent le 1er janvier et suivent le 31 décembre.
    let origin = tdb_s(1976, 1, 17);
    for e in halley {
        assert_eq!(((e.t_tdb_s - origin) / DAY_S) % 32.0, 0.0);
    }
    assert!(
        halley[0].t_tdb_s < tdb_s(2026, 1, 1)
            && halley[halley.len() - 1].t_tdb_s >= tdb_s(2027, 1, 1)
    );
}

#[test]
fn apophis_2029_starts_from_the_window_edge_not_from_the_year_epoch() {
    // masses-tests-donnees.md § 5 : « Apophis : T0 = 2029-01-01, état dérivé depuis le bord 2029-04-12 et non depuis E_2029 ».
    let (root, ds) = real();
    let index = sample_index(&root, &ds);
    let apophis = index
        .entries
        .iter()
        .find(|e| e.designation == "99942")
        .unwrap();
    let year = load_year(&root, 2029, &index).unwrap();
    let epochs = &year.objects[&apophis.id];
    let t0 = tdb_s(2029, 1, 1);
    let start = start_epoch(apophis, epochs, t0).expect("époque de départ");
    assert_eq!(start.epoch.t_tdb_s, tdb_s(2029, 4, 12));
    assert!(start.in_window && !start.is_exact(t0));
    // Un jour de la fenêtre : état Horizons de ce jour, sans propagation.
    let t_flyby = tdb_s(2029, 4, 14);
    assert!(
        start_epoch(apophis, epochs, t_flyby)
            .unwrap()
            .is_exact(t_flyby)
    );
    // Après la rencontre : jamais de départ avant la fenêtre (E_2029 = 2 juillet, du même côté).
    let late = start_epoch(apophis, epochs, tdb_s(2029, 6, 1)).unwrap();
    assert!(
        late.epoch.t_tdb_s >= tdb_s(2029, 4, 16),
        "{}",
        late.epoch.t_tdb_s
    );
    // |T0 - E| reste borné par la règle (183 j) hors fenêtres.
    let eros = index
        .entries
        .iter()
        .find(|e| e.designation == "433")
        .unwrap();
    let t = tdb_s(2029, 12, 31);
    let s = start_epoch(eros, &year.objects[&eros.id], t).unwrap();
    assert!((s.epoch.t_tdb_s - t).abs() <= 183.0 * DAY_S);
}

#[test]
fn every_stored_epoch_of_an_object_with_a_window_day_is_listed_and_loading_is_deterministic() {
    let (root, ds) = real();
    let index = sample_index(&root, &ds);
    let a = load_year(&root, 2029, &index).unwrap();
    let b = load_year(&root, 2029, &index).unwrap();
    assert_eq!(a.objects, b.objects);
    assert_eq!(a.digest, b.digest);
    let apophis = index
        .entries
        .iter()
        .find(|e| e.designation == "99942")
        .unwrap();
    let days: Vec<f64> = (12..=16).map(|d| tdb_s(2029, 4, d)).collect();
    for d in days {
        assert!(
            a.objects[&apophis.id].iter().any(|e| e.t_tdb_s == d),
            "jour de fenêtre {d} absent"
        );
    }
    // Provenance (§ 3.2) : « réel » si T0 est une époque stockée ; la source de l'état est celle de la table.
    let p = Provenance::Real {
        source: apophis.source,
    };
    assert!(p.is_complete(&ds.sources));
}

#[test]
fn a_year_outside_the_index_files_is_refused_and_no_other_year_is_read() {
    let (root, ds) = real();
    let index = sample_index(&root, &ds);
    assert!(matches!(
        load_year(&root, 1900, &index),
        Err(pandora_data::DataError::Schema { .. })
    ));
}

/// Masses-tests-donnees.md § 3.6 : l'état stocké est celui d'une requête Horizons directe (une date par requête, donc
/// `E_sol` -> date sans aller-retour) à quelques dizaines de mètres. Les données de la première version (requête unique
/// depuis 1976) s'écartaient de 222 km (2029-07-02), 2 972 km (2030) et 50 046 km (2076) pour Apophis.
#[test]
fn stored_states_match_direct_horizons_requests_to_a_few_tens_of_metres() {
    let (root, ds) = real();
    let index = sample_index(&root, &ds);
    let text = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/horizons-testmasses-direct.csv"),
    )
    .unwrap();
    let mut checked = 0;
    let mut worst_m: f64 = 0.0;
    let mut worst_v: f64 = 0.0;
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = line.split(',').collect();
        let designation = f[0].trim_end_matches(';');
        let entry = index
            .entries
            .iter()
            .find(|e| e.designation == designation)
            .expect("objet");
        let t = (f[1].parse::<f64>().unwrap() - 2_451_545.0) * DAY_S;
        let year = pandora_data::calendar::year_of_tdb_s(t);
        let epochs = &load_year(&root, year, &index).unwrap().objects[&entry.id];
        let stored = epochs
            .iter()
            .find(|e| e.t_tdb_s == t)
            .unwrap_or_else(|| panic!("{designation} JD {} absent", f[1]));
        let direct: Vec<f64> = f[2..5]
            .iter()
            .map(|s| s.parse::<f64>().unwrap() * 1000.0)
            .collect();
        let d = (0..3)
            .map(|i| {
                let dx = stored.state.position_m[i] - direct[i];
                dx * dx
            })
            .sum::<f64>()
            .sqrt();
        worst_m = worst_m.max(d);
        assert!(d <= 50.0, "{designation} JD {} : {d} m", f[1]);
        let direct_v: Vec<f64> = f[5..8]
            .iter()
            .map(|s| s.parse::<f64>().unwrap() * 1000.0)
            .collect();
        let dv = (0..3)
            .map(|i| {
                let dx = stored.state.velocity_m_per_s[i] - direct_v[i];
                dx * dx
            })
            .sum::<f64>()
            .sqrt();
        worst_v = worst_v.max(dv);
        assert!(
            dv <= MAX_VELOCITY_GAP_M_PER_S,
            "{designation} JD {} : {dv} m/s",
            f[1]
        );
        checked += 1;
    }
    assert_eq!(checked, 19);
    eprintln!("écart maximal à la requête directe : {worst_m:.1} m, {worst_v:.2e} m/s");
}
