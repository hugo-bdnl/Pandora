//! Lot P4b : diagnostic des dépassements de la fermeture § 3.4 sur le jeu complet (`p4b_closure_full.rs`).
//!
//! Hypothèse à éprouver : un écart de fermeture au-delà de `TOL-40` / `TOL-39` vient d'une rencontre de l'objet avec un
//! corps que le modèle de Pandora n'attire pas (les 13 autres perturbateurs massifs de la liste SB441-N16 d'Horizons ;
//! Pandora n'a que Cérès, Pallas, Vesta) ou d'une rencontre planétaire absente de `cad.api`. Hypothèse CONFIRMÉE par
//! l'arbitrage CA-26 (`docs/physics/arbitrage-ca26-fermeture.md` § 2.2 : 2 863 -> 88 dépassements avec les 13 corps) ;
//! le contrôle des données se fait depuis sur le modèle de référence à 27 corps (`p4b_closure_full.rs`).
//!
//! Méthode (mesure, pas calcul de seuil) : pour chaque paire en dépassement lue dans le CSV de
//! `PANDORA_CLOSURE_EXCEEDANCES`, l'objet et 13 perturbateurs candidats (traités comme masses-tests, états stockés à
//! l'époque de départ) sont propagés jour par jour par `propagate_test_masses` (reprise de l'état à chaque nœud). On relève
//! la plus petite distance nœud-à-nœud de l'objet à chaque candidat et aux 14 corps massifs. Témoins : mêmes dates, objets
//! de la même population qui ne dépassent pas. La liste des 13 candidats (3, 7, 10, 15, 16, 31, 52, 65, 87, 88, 107, 511, 704)
//! est celle de SB441-N16 moins Cérès, Pallas et Vesta, lue dans le mémo JPL IOM 392R-21-005 (table 1) et dans les
//! identifiants SPICE de `sb441-n16.bsp` (voir `tests/reference27/mod.rs`). Une version antérieure de ce test portait
//! 324 Bamberga à la place de 7 Iris (liste « de mémoire », fausse d'un objet) : 5433 s'expliquait par Iris.
//!
//! Le CSV lu est celui des dépassements du modèle de PRODUCTION (`PANDORA_CLOSURE_EXCEEDANCES` de `p4b_closure_full.rs`).
//!
//! La distance est échantillonnée toutes les 24 h : à 3 km/s relatifs, 0,0017 au entre deux échantillons.
//!
//! `cargo test -p pandora-world --locked --release --test p4b_closure_diagnosis -- --ignored --nocapture`

mod reference27;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use pandora_data::testmasses::{StoredEpoch, TestMassSet, load_index_of, load_year};
// Scène d'E1.1 (`load_e11_scene`, 14 corps) : les tables de clôture des masses-tests (T16) sont figées sur la scène à 14 corps.
use pandora_data::{DataRoot, DataSet, initial_conditions, load_e11_scene as load, locate_root};
use pandora_model::StateVector;
use pandora_sim::constants::{AU_M, DAY_S};
use pandora_world::region::testmass_start::propagate_test_masses;

/// SB441-N16 moins Cérès (1), Pallas (2) et Vesta (4), déjà dans le massif du produit (IOM 392R-21-005, § 2.1).
const PERTURBERS: [&str; 13] = [
    "3", "7", "10", "15", "16", "31", "52", "65", "87", "88", "107", "511", "704",
];
const J2000_JD: f64 = 2_451_545.0;
/// Seuil de « rencontre » pour le bilan, au.
const ENCOUNTER_AU: f64 = 0.01;

fn real() -> (DataRoot, DataSet) {
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = locate_root(Some(&dir), Path::new(".")).expect("racine des données");
    let ds = load(&root).expect("chargement");
    (root, ds)
}

#[derive(Clone)]
struct Case {
    designation: String,
    population: String,
    lo: f64,
    hi: f64,
    ratio: f64,
    control: bool,
}

struct Finding {
    case: Case,
    /// (désignation, distance au, jour JD) du perturbateur candidat le plus proche.
    perturber: Option<(String, f64, f64)>,
    /// (nom, distance au, jour JD) du corps massif le plus proche.
    massive: (String, f64, f64),
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

fn read_cases(path: &Path) -> Vec<Case> {
    let text = std::fs::read_to_string(path).expect("CSV des dépassements");
    let mut best: BTreeMap<(String, u64, u64), Case> = BTreeMap::new();
    for line in text.lines().skip(1) {
        let f: Vec<&str> = line.split(',').collect();
        let lo = (f[4].parse::<f64>().unwrap() - J2000_JD) * DAY_S;
        let hi = (f[5].parse::<f64>().unwrap() - J2000_JD) * DAY_S;
        let ratio: f64 = f[9].parse().unwrap();
        let case = Case {
            designation: f[0].to_owned(),
            population: f[1].to_owned(),
            lo,
            hi,
            ratio,
            control: false,
        };
        let key = (case.designation.clone(), lo.to_bits(), hi.to_bits());
        match best.get(&key) {
            Some(c) if c.ratio >= ratio => {}
            _ => {
                best.insert(key, case);
            }
        }
    }
    best.into_values().collect()
}

fn analyse(
    root: &DataRoot,
    ds: &DataSet,
    case: &Case,
    states_at_lo: &[(String, StateVector)],
) -> Result<Finding, String> {
    // states_at_lo[0] : l'objet ; ensuite les perturbateurs disponibles à lo.
    let mut states: Vec<StateVector> = states_at_lo.iter().map(|s| s.1).collect();
    let mut t = case.lo;
    let mut perturber: Option<(String, f64, f64)> = None;
    let mut massive: Option<(String, f64, f64)> = None;
    loop {
        // Mesure au nœud t.
        let init = initial_conditions(root, ds, t).map_err(|e| format!("{e:?}"))?;
        if init.grid_epoch_tdb_s != t {
            return Err(format!("{t} n'est pas un nœud"));
        }
        for (o, s) in &init.objects {
            let d = dist(states[0].position_m, s.position_m) / AU_M;
            if massive.as_ref().is_none_or(|m| d < m.1) {
                massive = Some((o.name.clone(), d, t / DAY_S + J2000_JD));
            }
        }
        for (k, p) in states.iter().enumerate().skip(1) {
            let d = dist(states[0].position_m, p.position_m) / AU_M;
            if perturber.as_ref().is_none_or(|m| d < m.1) {
                perturber = Some((states_at_lo[k].0.clone(), d, t / DAY_S + J2000_JD));
            }
        }
        if t >= case.hi {
            break;
        }
        let next = (t + DAY_S).min(case.hi);
        states =
            propagate_test_masses(root, ds, t, &states, next, 1).map_err(|e| format!("{e:?}"))?;
        t = next;
    }
    Ok(Finding {
        case: case.clone(),
        perturber,
        massive: massive.expect("au moins un nœud"),
    })
}

#[test]
#[ignore = "jeu complet data/testmasses/full/ et CSV de dépassements (PANDORA_CLOSURE_EXCEEDANCES) : voir l'en-tête"]
fn closure_exceedances_are_explained_by_encounters() {
    let (root, ds) = real();
    let csv = std::env::var_os("PANDORA_CLOSURE_EXCEEDANCES").expect("CSV de dépassements");
    let index = load_index_of(&root, &ds.sources, TestMassSet::Full).expect("index de full/");
    let max_cases: usize = std::env::var("PANDORA_DIAG_MAX")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(300);
    let mut exceeding = read_cases(Path::new(&csv));
    exceeding.sort_by(|a, b| b.ratio.total_cmp(&a.ratio));
    let total_pairs = exceeding.len();
    // Les `max_cases / 2` pires, puis un échantillon régulier du reste.
    let head = max_cases / 2;
    let rest: Vec<Case> = exceeding.split_off(head.min(exceeding.len()));
    let stride = (rest.len() / (max_cases - head).max(1)).max(1);
    exceeding.extend(rest.into_iter().step_by(stride).take(max_cases - head));
    let exceeding_designations: BTreeSet<String> = read_cases(Path::new(&csv))
        .into_iter()
        .map(|c| c.designation)
        .collect();

    // Époques stockées utiles : cibles, témoins, perturbateurs.
    let by_designation: BTreeMap<&str, usize> = index
        .entries
        .iter()
        .enumerate()
        .map(|(k, e)| (e.designation.as_str(), k))
        .collect();
    let mut cases: Vec<Case> = exceeding.clone();
    for c in &exceeding {
        let pool: Vec<usize> = index
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                e.population == c.population
                    && !exceeding_designations.contains(&e.designation)
                    && !PERTURBERS.contains(&e.designation.as_str())
            })
            .map(|(k, _)| k)
            .collect();
        let control = pool[(c.lo.to_bits() as usize ^ c.hi.to_bits() as usize) % pool.len()];
        cases.push(Case {
            designation: index.entries[control].designation.clone(),
            control: true,
            ..c.clone()
        });
    }
    let needed: BTreeSet<usize> = cases
        .iter()
        .map(|c| by_designation[c.designation.as_str()])
        .chain(PERTURBERS.iter().map(|p| by_designation[p]))
        .collect();
    let mut epochs: BTreeMap<usize, Vec<StoredEpoch>> = BTreeMap::new();
    for &y in index.files.keys() {
        let file = load_year(&root, y, &index).expect("année");
        for &k in &needed {
            epochs
                .entry(k)
                .or_default()
                .extend(file.objects[&index.entries[k].id].iter().copied());
        }
    }
    let state_at = |k: usize, t: f64| -> Option<StateVector> {
        epochs[&k].iter().find(|e| e.t_tdb_s == t).map(|e| e.state)
    };
    let inputs: Vec<(Case, Vec<(String, StateVector)>)> = cases
        .iter()
        .filter_map(|c| {
            let k = by_designation[c.designation.as_str()];
            let own = state_at(k, c.lo)?;
            let mut v = vec![(c.designation.clone(), own)];
            for p in PERTURBERS {
                if p != c.designation
                    && let Some(s) = state_at(by_designation[p], c.lo)
                {
                    v.push((p.to_owned(), s));
                }
            }
            Some((c.clone(), v))
        })
        .collect();
    eprintln!(
        "{} paires en dépassement au total ; {} analysées + autant de témoins ({} cas calculables)",
        total_pairs,
        exceeding.len(),
        inputs.len()
    );
    let next = AtomicUsize::new(0);
    let out: Mutex<Vec<Option<Result<Finding, String>>>> =
        Mutex::new((0..inputs.len()).map(|_| None).collect());
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= inputs.len() {
                        break;
                    }
                    let r = analyse(&root, &ds, &inputs[i].0, &inputs[i].1);
                    out.lock().unwrap()[i] = Some(r);
                    if (i + 1).is_multiple_of(100) {
                        eprintln!("  {} cas", i + 1);
                    }
                }
            });
        }
    });
    let mut findings = Vec::new();
    for r in out.into_inner().unwrap() {
        findings.push(r.unwrap().unwrap_or_else(|e| panic!("diagnostic : {e}")));
    }
    for control in [false, true] {
        let sel: Vec<&Finding> = findings
            .iter()
            .filter(|f| f.case.control == control)
            .collect();
        let near_p = sel
            .iter()
            .filter(|f| f.perturber.as_ref().is_some_and(|p| p.1 < ENCOUNTER_AU))
            .count();
        let near_m = sel.iter().filter(|f| f.massive.1 < 0.05).count();
        let near_any = sel
            .iter()
            .filter(|f| {
                f.perturber.as_ref().is_some_and(|p| p.1 < ENCOUNTER_AU) || f.massive.1 < 0.05
            })
            .count();
        eprintln!(
            "{} : {} cas ; perturbateur candidat à < {ENCOUNTER_AU} au : {near_p} ; corps massif à < 0,05 au : {near_m} ; l'un ou l'autre : {near_any}",
            if control {
                "TÉMOINS (ne dépassent pas)"
            } else {
                "DÉPASSEMENTS"
            },
            sel.len()
        );
    }
    // Distance minimale au perturbateur candidat le plus proche (au), quartiles, par classe.
    let quartiles = |mut v: Vec<f64>| {
        v.sort_by(f64::total_cmp);
        let q = |x: f64| v[((v.len() - 1) as f64 * x).round() as usize];
        (q(0.0), q(0.25), q(0.5), q(0.75))
    };
    for (label, control, lo, hi) in [
        ("dépassements, rapport >= 5", false, 5.0, f64::INFINITY),
        ("dépassements, rapport 2 à 5", false, 2.0, 5.0),
        ("dépassements, rapport 1 à 2", false, 1.0, 2.0),
        ("témoins", true, 0.0, f64::INFINITY),
    ] {
        let v: Vec<f64> = findings
            .iter()
            .filter(|f| f.case.control == control && f.case.ratio >= lo && f.case.ratio < hi)
            .filter_map(|f| f.perturber.as_ref().map(|p| p.1))
            .collect();
        if !v.is_empty() {
            let (min, q1, med, q3) = quartiles(v.clone());
            eprintln!(
                "distance minimale au perturbateur candidat le plus proche, {label} ({} cas) : min {min:.4}, Q1 {q1:.4}, médiane {med:.4}, Q3 {q3:.4} au",
                v.len()
            );
        }
    }
    eprintln!("-- 30 pires dépassements (rapport écart/seuil décroissant) --");
    for f in findings.iter().filter(|f| !f.case.control).take(30) {
        let p = f.perturber.as_ref();
        eprintln!(
            "{:>8} {:<12} JD {:.1} rapport {:7.2} : perturbateur le plus proche {} à {:.4} au (JD {:.1}) ; corps massif le plus proche {} à {:.4} au (JD {:.1})",
            f.case.designation,
            f.case.population,
            f.case.lo / DAY_S + J2000_JD,
            f.case.ratio,
            p.map_or("-", |p| p.0.as_str()),
            p.map_or(f64::NAN, |p| p.1),
            p.map_or(f64::NAN, |p| p.2),
            f.massive.0,
            f.massive.1,
            f.massive.2
        );
    }
    // Les distances par classe de rapport.
    for (label, lo, hi) in [
        ("rapport 1 à 2", 1.0, 2.0),
        ("rapport 2 à 5", 2.0, 5.0),
        ("rapport >= 5", 5.0, f64::INFINITY),
    ] {
        let sel: Vec<&Finding> = findings
            .iter()
            .filter(|f| !f.case.control && f.case.ratio >= lo && f.case.ratio < hi)
            .collect();
        if sel.is_empty() {
            continue;
        }
        let near = sel
            .iter()
            .filter(|f| {
                f.perturber.as_ref().is_some_and(|p| p.1 < ENCOUNTER_AU) || f.massive.1 < 0.05
            })
            .count();
        eprintln!("{label} : {} cas, dont {near} avec rencontre", sel.len());
    }
}

/// La liste du diagnostic est celle du modèle de référence (SB441-N16 moins les 3 du produit), pas une liste de mémoire.
#[test]
fn the_candidate_list_is_sb441_n16_minus_the_three_of_the_product() {
    let mut mine: Vec<u32> = PERTURBERS.iter().map(|p| p.parse().unwrap()).collect();
    mine.sort_unstable();
    let mut table: Vec<u32> = reference27::PERTURBERS.iter().map(|p| p.number).collect();
    table.sort_unstable();
    assert_eq!(mine, table);
    assert!(mine.contains(&7), "7 Iris (5433) en fait partie");
    assert!(
        !mine.contains(&324),
        "324 Bamberga n'est pas dans SB441-N16"
    );
}
