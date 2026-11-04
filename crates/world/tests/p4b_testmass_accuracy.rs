//! Lot P4b : exactitude des états de masses-tests du monde de production contre Horizons (`TOL-38`, `TOL-39`;
//! `docs/physics/masses-tests-donnees.md` § 5, « Exactitude des états dérivés »).
//!
//! La référence est la fixture figée `crates/data/tests/fixtures/horizons-testmasses-accuracy.csv` : une requête
//! Horizons par objet et par date (réponses brutes de l'astrophysicist, 2026-11-04), jamais régénérée depuis le
//! simulateur. Le chemin testé est celui du produit : `World::new_solar_with_categories` à la date (un nœud de la
//! grille, 00:00 TDB), état barycentrique relu par `World::state_at` (état héliocentrique du monde + état du Soleil à
//! ce nœud), comparé à Horizons. Seuils : `TOL-38` (objet sans force non gravitationnelle, 1 km) et `TOL-39`
//! (`1 km + 3 x 1/2 |A| g(r_min) dt^2`), tels que définis dans `docs/physics/tolerances.md`. `TOL-35`, qui compare deux
//! schémas numériques entre eux, n'intervient pas ici.
//!
//! 2P (Encke) est exclue de la fixture : JPL l'a re-résolue le 2026-11-03 (`K273/24` stockée, `K273/26` servie), l'écart
//! viendrait du changement de solution et non de la propagation ; sa précision est contrôlée par la fermeture contre
//! l'état stocké (`p3_nbody_region.rs`, `TOL-39`).
//!
//! | Test | Critère |
//! |---|---|
//! | `derived_states_match_horizons_within_tol_38_and_tol_39` | échantillon de 18 masses-tests (17 dans la fixture), 27 dates dont 1976-01-01, 2076-12-31, Apophis 2029-01-01, jours voisins d'une fenêtre, 1P près d'un périhélie |
//! | `a_fixture_from_another_jpl_solution_is_refused` | la solution de la fixture doit être celle (`horizons_source`) de l'index |
//! | `a_command_repeated_in_the_fixture_counts_as_one_object` | `min_objects` compte des objets distincts (par commande), pas des blocs |
//! | `derived_states_match_horizons_on_the_full_set` (ignoré) | jeu complet `data/testmasses/full/`, fixture `horizons-testmasses-accuracy-full.csv` d'au moins 30 objets distincts (50 livrés) ; compte les objets de `full/` à `AMRAT` non nul (0) |
//!
//! Variante sur le jeu complet, à lancer à la main une fois `full/` extrait et la fixture étendue :
//! `cargo nextest run -p pandora-world --locked --run-ignored only -E 'test(on_the_full_set)'`, fixture
//! `PANDORA_ACCURACY_FIXTURE_FULL` (défaut : `horizons-testmasses-accuracy-full.csv` à côté de la fixture de
//! l'échantillon).

mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use pandora_data::testmasses::{
    TestMassEntry, TestMassIndex, TestMassKind, TestMassSet, load_index_of, load_year,
};
use pandora_data::{DataRoot, DataSet, calendar, initial_conditions, load, locate_root};
use pandora_model::galactic::solar_system_origin;
use pandora_sim::constants::{AU_M, DAY_S};
use pandora_sim::det_math;
use pandora_world::SolarBuild;
use pandora_world::region::testmass_start::{
    derive_test_mass_states, propagate_test_masses_tracked,
};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::world::{World, WorldConfig};

/// `TOL-38` : 1 km (`tolerances.md`).
const TOL_38_M: f64 = 1000.0;
/// Terme constant de `TOL-39` : 1 km.
const TOL_39_BASE_M: f64 = 1000.0;
/// Domaine de `TOL-38` / `TOL-39` : `|T0 - E| <= 183 j` (comètes : 16 j).
const MAX_DT_ASTEROID_D: f64 = 183.0;
const MAX_DT_COMET_D: f64 = 16.0;
/// JD TDB de J2000 (2000-01-01 12:00 TDB).
const J2000_JD_TDB: f64 = 2_451_545.0;

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../data/tests/fixtures")
}

fn real() -> (DataRoot, DataSet) {
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = locate_root(Some(&dir), Path::new(".")).expect("racine des données");
    let ds = load(&root).expect("chargement");
    (root, ds)
}

/// Un objet de la fixture : en-tête `#object,COMMAND,solution,Soln.date,date de requête` puis une ligne par date.
struct FixtureObject {
    command: String,
    jpl_source: String,
    solution_date: String,
    request_date: String,
    /// `(JD TDB, [x, y, z (m), vx, vy, vz (m/s)])`.
    rows: Vec<(f64, [f64; 6])>,
}

fn parse_fixture(text: &str) -> Vec<FixtureObject> {
    let mut out: Vec<FixtureObject> = Vec::new();
    for line in text.lines().filter(|l| !l.is_empty()) {
        if let Some(header) = line.strip_prefix("#object,") {
            let f: Vec<&str> = header.split(',').collect();
            assert_eq!(f.len(), 4, "en-tête d'objet : {line}");
            out.push(FixtureObject {
                command: f[0].to_owned(),
                jpl_source: f[1].to_owned(),
                solution_date: f[2].to_owned(),
                request_date: f[3].to_owned(),
                rows: Vec::new(),
            });
        } else if !line.starts_with('#') {
            let f: Vec<&str> = line.split(',').collect();
            assert_eq!(f.len(), 8, "ligne de données : {line}");
            let current = out.last_mut().expect("ligne avant tout en-tête d'objet");
            assert_eq!(
                f[0], current.command,
                "ligne sous l'en-tête d'un autre objet"
            );
            let v: Vec<f64> = f[1..]
                .iter()
                .map(|x| x.trim().parse().expect("nombre"))
                .collect();
            // Horizons rend km et km/s.
            let si = [v[1], v[2], v[3], v[4], v[5], v[6]].map(|x| x * 1000.0);
            current.rows.push((v[0], si));
        }
    }
    for o in &out {
        assert!(
            !o.jpl_source.is_empty() && !o.solution_date.is_empty() && !o.request_date.is_empty(),
            "en-tête incomplet pour {}",
            o.command
        );
        assert!(!o.rows.is_empty(), "objet sans ligne : {}", o.command);
    }
    out
}

/// Refuse une fixture dont la solution JPL diffère de celle de l'index (`horizons_source`) : une autre solution
/// changerait l'état de référence sans que la propagation y soit pour rien.
fn entries_of<'a>(
    index: &'a TestMassIndex,
    fixture: &[FixtureObject],
    require_all: bool,
) -> Result<Vec<&'a TestMassEntry>, String> {
    let mut out = Vec::new();
    for o in fixture {
        match index
            .entries
            .iter()
            .find(|e| e.horizons_command == o.command)
        {
            Some(e) if e.horizons_source == o.jpl_source => out.push(e),
            Some(e) => {
                return Err(format!(
                    "{} : la fixture est de la solution {} (Soln.date {}, requête {}), l'index de {}",
                    o.command, o.jpl_source, o.solution_date, o.request_date, e.horizons_source
                ));
            }
            None if require_all => return Err(format!("{} absent de l'index", o.command)),
            None => {}
        }
    }
    Ok(out)
}

/// Nombre d'objets distincts (par commande Horizons) : deux blocs `#object` de la même commande ne comptent qu'un objet.
fn distinct_commands(entries: &[&TestMassEntry]) -> usize {
    entries
        .iter()
        .map(|e| e.horizons_command.as_str())
        .collect::<BTreeSet<_>>()
        .len()
}

/// Borne de `TOL-39` (m) : `1 km + 3 x 1/2 |A| g(r_min) dt^2`, `|A|` en au/j^2, `g(r) = ALN (r/R0)^-NM`.
fn tol_39_bound_m(entry: &TestMassEntry, r_min_m: f64, dt_d: f64) -> f64 {
    let n = entry
        .non_gravitational
        .expect("paramètres non gravitationnels");
    let law = n.law.expect("modèle g(r) dans l'index (TOL-39)");
    assert_eq!(
        n.amrat_m2_per_kg, 0.0,
        "{} : AMRAT = {} non nul, que TOL-39 ne couvre pas (masses-tests-donnees.md § 3.6) : à exclure de la fixture et à signaler",
        entry.designation, n.amrat_m2_per_kg
    );
    TOL_39_BASE_M
        + 3.0
            * 0.5
            * n.acceleration_scale_au_per_d2()
            * law.aln
            * det_math::pow(r_min_m / AU_M / law.r0_au, -law.nm)
            * dt_d
            * dt_d
            * AU_M
}

/// Résultat d'un cas.
struct Case {
    command: String,
    jd: f64,
    dt_d: f64,
    exact: bool,
    tol: &'static str,
    gap_m: f64,
    bound_m: f64,
}

fn run_accuracy(
    set: TestMassSet,
    fixture_path: &Path,
    min_objects: usize,
    require_all: bool,
) -> Vec<Case> {
    let (root, ds) = real();
    let index = Arc::new(load_index_of(&root, &ds.sources, set).expect("index du jeu"));
    let text = std::fs::read_to_string(fixture_path)
        .unwrap_or_else(|e| panic!("fixture {} : {e}", fixture_path.display()));
    let fixture = parse_fixture(&text);
    let entries = entries_of(&index, &fixture, require_all).unwrap_or_else(|e| panic!("{e}"));
    // Objets DISTINCTS : une commande répétée dans la fixture (deux blocs `#object`) ne compte qu'une fois.
    let distinct = distinct_commands(&entries);
    assert!(
        distinct >= min_objects,
        "{distinct} objets distincts de la fixture dans le jeu ({} blocs), {min_objects} exigés (masses-tests-donnees.md § 5)",
        entries.len()
    );
    // Lignes regroupées par date : un monde par date.
    let mut by_date: BTreeMap<u64, Vec<(&TestMassEntry, [f64; 6])>> = BTreeMap::new();
    for o in &fixture {
        let Some(entry) = entries.iter().find(|e| e.horizons_command == o.command) else {
            continue;
        };
        for &(jd, state) in &o.rows {
            by_date
                .entry(jd.to_bits())
                .or_default()
                .push((entry, state));
        }
    }
    let mut cases = Vec::new();
    for (jd_bits, rows) in by_date {
        let jd = f64::from_bits(jd_bits);
        let t = (jd - J2000_JD_TDB) * DAY_S;
        let init = initial_conditions(&root, &ds, t).expect("conditions initiales");
        assert_eq!(
            init.grid_epoch_tdb_s, t,
            "{jd} n'est pas un nœud de la grille"
        );
        let sun = init.objects[0].1;
        let derived = derive_test_mass_states(&root, &ds, &index, &init, 2).expect("dérivation");
        let year = load_year(&root, calendar::year_of_tdb_s(t), &index).expect("année");
        let world = World::new_solar_with_categories(
            support::product_registry(),
            &SolarBuild {
                root: &root,
                ds: &ds,
                test_masses: Some(Arc::clone(&index)),
                origin: solar_system_origin(),
                cfg: WorldConfig {
                    snapshot_policy: SnapshotPolicy::default(),
                    threads: 2,
                },
            },
            t,
            &mut |_| {},
        )
        .expect("monde de production");
        for (entry, hz) in rows {
            let k = index.entries.iter().position(|e| e.id == entry.id).unwrap();
            let d = &derived[k];
            let helio = world
                .state_at(entry.id, t)
                .expect("état du monde")
                .heliocentric;
            let position: [f64; 3] = [0, 1, 2].map(|i| helio.position_m[i] + sun.position_m[i]);
            let gap_m = position
                .iter()
                .zip(&hz[..3])
                .map(|(a, b)| (a - b) * (a - b))
                .sum::<f64>()
                .sqrt();
            let dt_d = (d.start_epoch_tdb_s - t).abs() / DAY_S;
            let limit = match entry.kind {
                TestMassKind::Comet => MAX_DT_COMET_D,
                TestMassKind::Asteroid => MAX_DT_ASTEROID_D,
            };
            assert!(
                dt_d <= limit,
                "{} à JD {jd} : |T0 - E| = {dt_d:.1} j hors du domaine de TOL-38/39 ({limit} j)",
                entry.designation
            );
            let (tol, bound_m) = if entry.nongravitational() {
                let r_min_m = if dt_d == 0.0 {
                    f64::INFINITY
                } else {
                    r_min_m(&root, &ds, &year.objects[&entry.id], d, t)
                };
                ("TOL-39", tol_39_bound_m(entry, r_min_m, dt_d))
            } else {
                ("TOL-38", TOL_38_M)
            };
            cases.push(Case {
                command: entry.horizons_command.clone(),
                jd,
                dt_d,
                exact: d.exact,
                tol,
                gap_m,
                bound_m,
            });
        }
    }
    cases
}

/// Plus petite distance au Soleil sur l'intervalle de propagation (sortie dense, 6 h), pour `TOL-39` : en avant depuis
/// l'état stocké de l'époque de départ, ou, si cette époque suit `t`, depuis l'état dérivé en `t` vers l'époque (la
/// même trajectoire parcourue à rebours).
fn r_min_m(
    root: &DataRoot,
    ds: &DataSet,
    epochs: &[pandora_data::testmasses::StoredEpoch],
    d: &pandora_world::region::testmass_start::DerivedTestMass,
    t: f64,
) -> f64 {
    let (from, state, to) = if d.start_epoch_tdb_s < t {
        let stored = epochs
            .iter()
            .find(|e| e.t_tdb_s == d.start_epoch_tdb_s)
            .expect("époque stockée");
        (d.start_epoch_tdb_s, stored.state, t)
    } else {
        (t, d.state, d.start_epoch_tdb_s)
    };
    propagate_test_masses_tracked(root, ds, from, &[state], to, 1)
        .expect("propagation relevée")
        .min_primary_distance_m[0]
}

fn report(cases: &[Case]) {
    for c in cases {
        eprintln!(
            "{:>14} JD {:.1} dt {:6.1} j {} {} : {:10.4} km pour {:10.4} km (rapport {:.3})",
            c.command,
            c.jd,
            c.dt_d,
            if c.exact { "exact  " } else { "dérivé " },
            c.tol,
            c.gap_m / 1000.0,
            c.bound_m / 1000.0,
            c.gap_m / c.bound_m
        );
    }
    for tol in ["TOL-38", "TOL-39"] {
        let worst = cases
            .iter()
            .filter(|c| c.tol == tol && !c.exact)
            .max_by(|a, b| (a.gap_m / a.bound_m).total_cmp(&(b.gap_m / b.bound_m)));
        if let Some(w) = worst {
            eprintln!(
                "{tol} : pire cas dérivé {} JD {:.1} (dt {:.1} j) {:.4} km pour {:.4} km",
                w.command,
                w.jd,
                w.dt_d,
                w.gap_m / 1000.0,
                w.bound_m / 1000.0
            );
        }
    }
}

#[test]
fn derived_states_match_horizons_within_tol_38_and_tol_39() {
    let fixture = fixtures_dir().join("horizons-testmasses-accuracy.csv");
    let cases = run_accuracy(TestMassSet::Sample, &fixture, 15, true);
    report(&cases);
    for c in &cases {
        assert!(
            c.gap_m <= c.bound_m,
            "{} : {} JD {:.1} (dt {:.1} j) : {} m > {} m",
            c.tol,
            c.command,
            c.jd,
            c.dt_d,
            c.gap_m,
            c.bound_m
        );
    }
    // Cas exigés : 1976-01-01 (JD 2442778,5, propagation arrière de 183 j), 2076-12-31 (2479668,5, avant),
    // Apophis 2029-01-01 (2462137,5), jours voisins de la fenêtre de 3122 Florence (2457995,5 et 2458000,5) et 1P
    // en deux dates au moins.
    let has = |command: &str, jd: f64| cases.iter().any(|c| c.command == command && c.jd == jd);
    assert!(cases.iter().any(|c| c.jd == 2_442_778.5 && !c.exact));
    assert!(cases.iter().any(|c| c.jd == 2_479_668.5 && !c.exact));
    assert!(has("99942;", 2_462_137.5));
    assert!(has("3122;", 2_457_995.5) && has("3122;", 2_458_000.5));
    assert!(cases.iter().filter(|c| c.command == "DES=1P;CAP;").count() >= 2);
    assert!(cases.iter().any(|c| c.tol == "TOL-39" && !c.exact));
    assert!(cases.iter().any(|c| c.tol == "TOL-38" && !c.exact));
}

#[test]
fn a_fixture_from_another_jpl_solution_is_refused() {
    let (root, ds) = real();
    let index = load_index_of(&root, &ds.sources, TestMassSet::Sample).expect("index");
    let text =
        std::fs::read_to_string(fixtures_dir().join("horizons-testmasses-accuracy.csv")).unwrap();
    let fixture = parse_fixture(&text);
    assert!(entries_of(&index, &fixture, true).is_ok());
    let changed = text.replacen("#object,99942;,JPL#220,", "#object,99942;,JPL#221,", 1);
    assert_ne!(changed, text, "Apophis est dans la fixture avec JPL#220");
    let err = entries_of(&index, &parse_fixture(&changed), true).expect_err("autre solution");
    assert!(err.contains("JPL#221") && err.contains("JPL#220"), "{err}");
}

#[test]
fn a_command_repeated_in_the_fixture_counts_as_one_object() {
    let (root, ds) = real();
    let index = load_index_of(&root, &ds.sources, TestMassSet::Sample).expect("index");
    let text =
        std::fs::read_to_string(fixtures_dir().join("horizons-testmasses-accuracy.csv")).unwrap();
    let fixture = parse_fixture(&text);
    let once = entries_of(&index, &fixture, true).expect("fixture de l'échantillon");
    let n = distinct_commands(&once);
    assert_eq!(n, fixture.len(), "17 objets, 17 commandes distinctes");
    // Le bloc d'Apophis répété : 18 blocs, toujours 17 objets distincts.
    let apophis = fixture.iter().find(|o| o.command == "99942;").unwrap();
    let doubled_text = format!(
        "{text}#object,{},{},{},{}
{}
",
        apophis.command,
        apophis.jpl_source,
        apophis.solution_date,
        apophis.request_date,
        text.lines()
            .find(|l| l.starts_with("99942;,"))
            .expect("une ligne d'Apophis")
    );
    let doubled = parse_fixture(&doubled_text);
    let entries = entries_of(&index, &doubled, true).expect("fixture doublée");
    assert_eq!(entries.len(), n + 1, "un bloc de plus");
    assert_eq!(distinct_commands(&entries), n, "mais pas un objet de plus");
}

#[test]
#[ignore = "jeu complet data/testmasses/full/ (hors git) et fixture d'au moins 30 objets : voir l'en-tête du fichier"]
fn derived_states_match_horizons_on_the_full_set() {
    let fixture = std::env::var_os("PANDORA_ACCURACY_FIXTURE_FULL").map_or_else(
        || fixtures_dir().join("horizons-testmasses-accuracy-full.csv"),
        PathBuf::from,
    );
    // Objets de `full/` à AMRAT non nul : `TOL-39` ne les couvre pas, ils ne doivent pas entrer dans la fixture.
    let (root, ds) = real();
    let index = load_index_of(&root, &ds.sources, TestMassSet::Full).expect("index de full/");
    let amrat: Vec<&str> = index
        .entries
        .iter()
        .filter(|e| {
            e.non_gravitational
                .is_some_and(|n| n.amrat_m2_per_kg != 0.0)
        })
        .map(|e| e.designation.as_str())
        .collect();
    eprintln!(
        "objets de full/ à AMRAT non nul : {} sur {} {amrat:?}",
        amrat.len(),
        index.entries.len()
    );
    // Au moins 30 objets distincts (masses-tests-donnees.md § 5), dont Apophis 2029.
    let cases = run_accuracy(TestMassSet::Full, &fixture, 30, false);
    report(&cases);
    for c in &cases {
        assert!(
            c.gap_m <= c.bound_m,
            "{} : {} JD {:.1} : {} m > {} m",
            c.tol,
            c.command,
            c.jd,
            c.gap_m,
            c.bound_m
        );
    }
    assert!(
        cases
            .iter()
            .any(|c| c.command == "99942;" && c.jd == 2_462_137.5)
    );
}
