//! Lot P4b puis CA-26 (décision owner D59) : contrôles des masses-tests sur le JEU COMPLET `data/testmasses/full/`
//! (10 000 objets, 101 années), tous les objets et toutes les paires, dans les deux sens.
//!
//! Protocole : `docs/physics/validation.md` (« Exactitude et fermeture des masses-tests (D59) »), seuils :
//! `docs/physics/tolerances.md` (`TOL-38` à `TOL-40b`, `TOL-48`), arbitrage :
//! `docs/physics/arbitrage-ca26-fermeture.md`.
//!
//! | Contrôle | Modèle | Couverture | Seuil | Bloquant |
//! |---|---|---|---|---|
//! | Fermeture des données, sans paramètre non gravitationnel | RÉFÉRENCE 27 corps, massif recalé | paires hors fenêtre, avant ET arrière | `TOL-40` : 3 km | oui |
//! | Fermeture des données, avec paramètres | idem | idem | `TOL-39` (a) : `1 km + B`, `r_min` avec `DT` | oui |
//! | Cohérence des fenêtres | PRODUCTION | deux jours consécutifs d'une fenêtre, avant | `TOL-48` : 1 km (+ `B` avec paramètres) | oui |
//! | Exactitude à T0 | production contre référence depuis le même état | milieu de chaque paire, pire des deux sens | `TOL-38` : p99 <= 1 km, p99,9 <= 3 km, max <= 100 km ; avec paramètres, `TOL-39` (b) : le même barème sur l'écart BRUT (sans soustraire `B`) | oui |
//! | Écart à + 1 an | PRODUCTION (14 corps) | astéroïdes sans paramètres, paires hors fenêtre | `TOL-40b` : p99 <= 1,5 km, p99,9 <= 5 km, max <= 200 km | non (information) |
//! | Écart à + 1 an depuis un T0 dérivé | production contre référence, chacun depuis son état de milieu de paire | 1 milieu sur 10, astéroïdes sans paramètres | seuils de `TOL-40b` | non (information) |
//!
//! `r_min` est la plus petite distance au Soleil sur la sortie dense de la propagation AVANT (échantillon toutes les
//! 6 h), pour les deux sens, puis (R1) la plus petite de `r(t)` et de `r(t - DT)` (`closure_common::apply_delay`). Comme
//! l'échantillon surestime `r_min` sous ~0,1 au, la borne `g(r_min)` est alors sous-estimée : l'erreur possible est un
//! faux échec, jamais un faux succès.
//!
//! Les 13 perturbateurs de SB441-N16 ajoutés au modèle de référence (`reference27`) sortent du contrôle : ils sont
//! des corps massifs du modèle de référence, pas des masses-tests.
//!
//! Variables d'environnement : `PANDORA_CLOSURE_THREADS` (défaut : tous les cœurs), `PANDORA_SB441_N16` (SPK des
//! perturbateurs, voir `reference27`), `PANDORA_CLOSURE_EXCEEDANCES` (CSV des dépassements du modèle de PRODUCTION,
//! lu par `p4b_closure_diagnosis.rs`), `PANDORA_CLOSURE_REFERENCE_EXCEEDANCES` (CSV des dépassements de la référence).
//!
//! Lancement (durée : voir le rapport de mesure `measurements/p4b/`) :
//! `cargo nextest run -p pandora-world --locked --release --run-ignored only -E 'test(closure_)'`

mod closure_common;
mod reference27;
mod tol39_common;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Instant;

use closure_common::{
    Job, MidRec, Rec, Tol, YearRec, apply_delay, build_jobs, describe, digest, digest_mid,
    distribution, exceeds, indices_of, run_all, run_job, run_mid_job, without, write_exceedances,
};
use pandora_data::testmasses::{TestMassIndex, TestMassKind, TestMassSet, load_index_of};
// Scène d'E1.1 (`load_e11_scene`, 14 corps) : les tables de clôture des masses-tests (T16) sont figées sur la scène à 14 corps.
use pandora_data::{DataRoot, DataSet, calendar, load_e11_scene as load, locate_root};
use pandora_sim::constants::DAY_S;
use pandora_world::region::testmass_start::MassiveExtension;
use reference27::{PERTURBERS, Reference27};

/// `TOL-38` : centiles et maximum de l'écart du produit à la référence (m).
const TOL_38_P99_M: f64 = 1000.0;
const TOL_38_P999_M: f64 = 3000.0;
const TOL_38_MAX_M: f64 = 100_000.0;
/// `TOL-40b` (information) : centiles et maximum de l'écart à + 1 an (m).
const TOL_40B_P99_M: f64 = 1500.0;
const TOL_40B_P999_M: f64 = 5000.0;
const TOL_40B_MAX_M: f64 = 200_000.0;

fn real() -> (DataRoot, DataSet) {
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = locate_root(Some(&dir), Path::new(".")).expect("racine des données");
    let ds = load(&root).expect("chargement");
    (root, ds)
}

fn threads_from_env() -> usize {
    std::env::var("PANDORA_CLOSURE_THREADS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, usize::from))
}

/// Dépassement SIGNALÉ et non exclu (décision D59, `tolerances.md` `TOL-39` : « 137052 signalé »,
/// `arbitrage-ca26-fermeture.md` § 6) : une paire précise d'un objet, un seuil, un plafond d'écart.
struct Signalled {
    designation: &'static str,
    tol: Tol,
    /// Bornes de la paire, en secondes TDB depuis J2000 (les époques stockées sont des jours entiers : exactes).
    lo_tdb_s: f64,
    hi_tdb_s: f64,
    ceiling_m: f64,
    note: &'static str,
}

/// 137052, paire [JD 2458301,5 ; 2458666,5] : 1,33 km pour 1,23 km. JPL a re-résolu l'orbite après l'extraction
/// (`JPL#318` stocké, `JPL#319` servi le 2026-11-03) : c'est la raison de ne pas re-requêter (deux solutions
/// seraient mélangées dans le jeu, arbitrage § 7), non la cause de l'écart, qui n'est pas établie. L'objet reste
/// contrôlé : l'écart de CETTE paire ne doit pas dépasser le plafond, et toute autre paire de l'objet doit passer.
const SIGNALLED: [Signalled; 1] = [Signalled {
    designation: "137052",
    tol: Tol::T39,
    lo_tdb_s: (2_458_301.5 - 2_451_545.0) * DAY_S,
    hi_tdb_s: (2_458_666.5 - 2_451_545.0) * DAY_S,
    ceiling_m: 1_400.0,
    note: "solution JPL#318 stockée, JPL#319 servie depuis le 2026-11-03 : pas de re-requête ; cause de l'écart non établie",
}];

/// La paire `r` de l'objet `designation` est-elle signalée dans `table` et son écart sous le plafond ?
fn signalled_in(table: &[Signalled], designation: &str, r: &Rec) -> bool {
    table.iter().any(|s| {
        s.designation == designation
            && s.tol == r.tol
            && s.lo_tdb_s == r.lo
            && s.hi_tdb_s == r.hi
            && r.gap_m <= s.ceiling_m
    })
}

/// La paire `r` est-elle signalée et son écart sous le plafond ?
fn is_signalled(index: &TestMassIndex, r: &Rec) -> bool {
    signalled_in(&SIGNALLED, &index.entries[r.obj].designation, r)
}

fn perturber_designations() -> Vec<String> {
    PERTURBERS.iter().map(|p| p.number.to_string()).collect()
}

/// Dernier instant où une propagation de + 1 an peut partir d'un milieu de paire : la fin de la grille du massif.
fn year_limit_tdb_s() -> f64 {
    calendar::jan_1_tdb_s(2077)
}

/// Fermeture des données : modèle `model_label`, groupes `jobs`, bornes avec le retard `DT`.
fn closure(
    root: &DataRoot,
    ds: &DataSet,
    index: &TestMassIndex,
    jobs: &[&Job],
    model: &dyn MassiveExtension,
    threads: usize,
    label: &str,
) -> Vec<Rec> {
    let started = Instant::now();
    let mut recs = run_all(jobs, threads, Some(label), &|_, job| {
        run_job(root, ds, index, job, model)
    })
    .unwrap_or_else(|errors| {
        panic!(
            "{label} : {} groupes en erreur, par exemple : {:?}",
            errors.len(),
            &errors[..errors.len().min(5)]
        )
    });
    let n = recs.len();
    let stats = apply_delay(root, ds, index, jobs, &mut recs)
        .unwrap_or_else(|e| panic!("{label} : retard DT : {e}"));
    eprintln!(
        "{label} : {n} propagations en {:.0} s ; retard DT : {} objets, {} paires ({} lues sur les voisins, {} avec repli par la conique) ; empreinte SHA-256 {}",
        started.elapsed().as_secs_f64(),
        stats.objects,
        stats.pairs,
        stats.with_neighbours,
        stats.conic_fallback,
        digest(&recs)
    );
    recs
}

fn report(label: &str, index: &TestMassIndex, recs: &[Rec]) {
    for tol in [Tol::T40, Tol::T39, Tol::T48, Tol::T48With39] {
        for backward in [false, true] {
            let sel: Vec<&Rec> = recs
                .iter()
                .filter(|r| r.tol == tol && r.backward == backward)
                .collect();
            if sel.is_empty() {
                continue;
            }
            let objects = sel.iter().map(|r| r.obj).collect::<BTreeSet<_>>().len();
            let mut ratios: Vec<f64> = sel.iter().map(|r| r.gap_m / r.bound_m).collect();
            let (med, p99, _, max) = distribution(&mut ratios);
            let worst_ratio = sel
                .iter()
                .max_by(|a, b| (a.gap_m / a.bound_m).total_cmp(&(b.gap_m / b.bound_m)))
                .expect("non vide");
            let worst_gap = sel
                .iter()
                .max_by(|a, b| a.gap_m.total_cmp(&b.gap_m))
                .expect("non vide");
            eprintln!(
                "[{label}] {:>9} {:>7} : {} propagations, {} objets ; rapport écart/seuil médian {med:.4}, p99 {p99:.4}, max {max:.4}",
                tol.label(),
                if backward { "arrière" } else { "avant" },
                sel.len(),
                objects,
            );
            eprintln!("    pire rapport : {}", describe(index, worst_ratio));
            eprintln!("    pire écart   : {}", describe(index, worst_gap));
        }
    }
    let mut by_pop: BTreeMap<&str, &Rec> = BTreeMap::new();
    for r in recs.iter().filter(|r| r.tol == Tol::T40) {
        let p = index.entries[r.obj].population.as_str();
        if by_pop.get(p).is_none_or(|w| w.gap_m < r.gap_m) {
            by_pop.insert(p, r);
        }
    }
    for (p, r) in by_pop {
        eprintln!(
            "[{label}] TOL-40, pire écart de la population {p} : {}",
            describe(index, r)
        );
    }
    for name in ["10", "433", "3122", "65803", "99942", "1P", "67P", "7P"] {
        let Some(k) = index.entries.iter().position(|e| e.designation == name) else {
            continue;
        };
        if let Some(w) = recs
            .iter()
            .filter(|r| r.obj == k && r.tol != Tol::T48 && r.tol != Tol::T48With39)
            .max_by(|a, b| a.gap_m.total_cmp(&b.gap_m))
        {
            eprintln!(
                "[{label}] référence {name} : pire paire de fermeture : {}",
                describe(index, w)
            );
        }
    }
}

/// Dépassements de la fermeture (écart au-delà de la borne), avec le retard `DT` si `with_delay`.
fn exceedances(recs: &[Rec], with_delay: bool) -> Vec<&Rec> {
    recs.iter()
        .filter(|r| exceeds(r.gap_m, if with_delay { r.bound_m } else { r.bound0_m }))
        .collect()
}

fn summarise_exceedances(label: &str, index: &TestMassIndex, over: &[&Rec]) {
    let objects = over.iter().map(|r| r.obj).collect::<BTreeSet<_>>();
    let by_tol = |t: Tol| over.iter().filter(|r| r.tol == t).count();
    eprintln!(
        "[{label}] DÉPASSEMENTS : {} propagations, {} objets (TOL-40 {}, TOL-39 {}, TOL-48 {}, TOL-48+39 {})",
        over.len(),
        objects.len(),
        by_tol(Tol::T40),
        by_tol(Tol::T39),
        by_tol(Tol::T48),
        by_tol(Tol::T48With39)
    );
    let mut by_object: BTreeMap<usize, Vec<&Rec>> = BTreeMap::new();
    for r in over {
        by_object.entry(r.obj).or_default().push(r);
    }
    for (k, rs) in by_object.iter().take(60) {
        let worst = rs
            .iter()
            .max_by(|a, b| (a.gap_m / a.bound_m).total_cmp(&(b.gap_m / b.bound_m)))
            .expect("non vide");
        eprintln!(
            "    {} paires en dépassement pour {} ; pire : {}",
            rs.len(),
            index.entries[*k].designation,
            describe(index, worst)
        );
    }
}

/// Écart du produit à la référence aux milieux : distributions par population et seuils de `TOL-38` / `TOL-39` (b).
/// Retourne les violations du barème.
fn check_mid_gaps(index: &TestMassIndex, mids: &[MidRec], reference_recs: &[Rec]) -> Vec<String> {
    // Terme non gravitationnel B de la paire au milieu : `B ~ Dt²` à `r_min` effectif constant.
    let mut b_pair: BTreeMap<(usize, u64, u64), f64> = BTreeMap::new();
    for r in reference_recs
        .iter()
        .filter(|r| !r.backward && r.tol == Tol::T39)
    {
        b_pair.insert(
            (r.obj, r.lo.to_bits(), r.hi.to_bits()),
            r.bound_m - tol39_common::BASE_M,
        );
    }
    let mut clean_ast = Vec::new();
    let mut clean_comet = Vec::new();
    let mut ng_raw = Vec::new();
    let mut ng_excess = Vec::new();
    let mut worst_clean: Vec<(f64, usize, f64)> = Vec::new();
    for m in mids {
        let e = &index.entries[m.obj];
        if e.nongravitational() {
            let b = b_pair[&(m.obj, m.lo.to_bits(), m.hi.to_bits())];
            let dt_mid = (m.mid - m.lo).max(m.hi - m.mid);
            let scale = dt_mid / (m.hi - m.lo);
            let b_mid = b * scale * scale;
            ng_raw.push(m.gap_m);
            ng_excess.push((m.gap_m - b_mid).max(0.0));
        } else if e.kind == TestMassKind::Asteroid {
            clean_ast.push(m.gap_m);
            worst_clean.push((m.gap_m, m.obj, m.lo));
        } else {
            clean_comet.push(m.gap_m);
        }
    }
    worst_clean.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (g, k, lo) in worst_clean.iter().take(12) {
        eprintln!(
            "    pire écart à T0 : {} (JD {:.1}) {:.3} km",
            index.entries[*k].designation,
            lo / DAY_S + 2_451_545.0,
            g / 1000.0
        );
    }
    let mut violations = Vec::new();
    for (label, mut values) in [
        ("TOL-38 astéroïdes sans paramètres", clean_ast),
        ("TOL-38 comètes sans paramètres", clean_comet),
        ("TOL-39 (b) avec paramètres, écart brut", ng_raw),
        ("TOL-39 (b) avec paramètres, écart - B", ng_excess),
    ] {
        let n = values.len();
        let (med, p99, p999, max) = distribution(&mut values);
        eprintln!(
            "[exactitude à T0] {label} : {n} milieux ; médiane {:.4} km, p99 {:.4} km, p99,9 {:.4} km, max {:.4} km (seuils {} / {} / {} km)",
            med / 1000.0,
            p99 / 1000.0,
            p999 / 1000.0,
            max / 1000.0,
            TOL_38_P99_M / 1000.0,
            TOL_38_P999_M / 1000.0,
            TOL_38_MAX_M / 1000.0
        );
        // `TOL-39` (b) s'applique à l'écart BRUT (tolerances.md, lecture (b) revue le 2026-11-04) : ni le produit ni la
        // référence n'ont de force non gravitationnelle, `B` ne décrit rien dans cette différence. L'écart moins `B`
        // reste imprimé, en information.
        if label.contains("écart - B") {
            continue;
        }
        for (name, v, limit) in [
            ("p99", p99, TOL_38_P99_M),
            ("p99,9", p999, TOL_38_P999_M),
            ("max", max, TOL_38_MAX_M),
        ] {
            if exceeds(v, limit) {
                violations.push(format!("{label} : {name} {v:.1} m > {limit} m"));
            }
        }
    }
    violations
}

/// `TOL-40b` (information) sur une série d'écarts : une ligne PASS/FAIL par seuil, sans échec.
fn information_40b(label: &str, mut values: Vec<f64>) {
    if values.is_empty() {
        eprintln!("[{label}] aucune mesure");
        return;
    }
    let n = values.len();
    let (med, p99, p999, max) = distribution(&mut values);
    let flag = |v: f64, limit: f64| {
        if !exceeds(v, limit) {
            "PASS"
        } else {
            "FAIL (information)"
        }
    };
    eprintln!(
        "[{label}] {n} mesures ; médiane {:.4} km ; p99 {:.4} km ({}), p99,9 {:.4} km ({}), max {:.4} km ({}) ; seuils {} / {} / {} km",
        med / 1000.0,
        p99 / 1000.0,
        flag(p99, TOL_40B_P99_M),
        p999 / 1000.0,
        flag(p999, TOL_40B_P999_M),
        max / 1000.0,
        flag(max, TOL_40B_MAX_M),
        TOL_40B_P99_M / 1000.0,
        TOL_40B_P999_M / 1000.0,
        TOL_40B_MAX_M / 1000.0
    );
}

fn mid_and_year(
    root: &DataRoot,
    ds: &DataSet,
    index: &TestMassIndex,
    reference: &dyn MassiveExtension,
    jobs: &[&Job],
    threads: usize,
    label: Option<&str>,
) -> (Vec<MidRec>, Vec<YearRec>) {
    let parts = run_all(jobs, threads, label, &|number, job| {
        run_mid_job(root, ds, index, number, job, reference, year_limit_tdb_s()).map(|p| vec![p])
    })
    .unwrap_or_else(|errors| {
        panic!(
            "milieux : {} groupes en erreur, par exemple : {:?}",
            errors.len(),
            &errors[..errors.len().min(5)]
        )
    });
    let (mut mids, mut years) = (Vec::new(), Vec::new());
    for (m, y) in parts {
        mids.extend(m);
        years.extend(y);
    }
    (mids, years)
}

#[test]
#[ignore = "jeu complet data/testmasses/full/ et sb441-n16.bsp : minutes de calcul parallèle, voir l'en-tête du fichier"]
fn closure_holds_on_the_full_set_for_every_object_and_pair() {
    let started = Instant::now();
    let (root, ds) = real();
    let index = load_index_of(&root, &ds.sources, TestMassSet::Full).expect("index de full/");
    assert_eq!(
        index.set,
        TestMassSet::Full,
        "jeu complet exigé, pas de repli"
    );
    assert_eq!(index.entries.len(), 10_000);
    assert_eq!(index.files.len(), 101);
    let reference = Reference27::load().unwrap_or_else(|e| panic!("modèle de référence : {e}"));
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
        "objets à AMRAT non nul dans full/ : {} {amrat:?}",
        amrat.len()
    );
    let ng = index
        .entries
        .iter()
        .filter(|e| e.nongravitational())
        .count();
    eprintln!(
        "{} objets, dont {ng} avec paramètres non gravitationnels (TOL-39) et {} sans (TOL-40)",
        index.entries.len(),
        index.entries.len() - ng
    );
    // Les 13 perturbateurs du modèle de référence sortent du contrôle.
    let names = perturber_designations();
    let names_ref: Vec<&str> = names.iter().map(String::as_str).collect();
    let excluded = indices_of(&index, &names_ref);
    let found: Vec<&str> = excluded
        .iter()
        .map(|&k| index.entries[k].designation.as_str())
        .collect();
    assert_eq!(
        found.len(),
        13,
        "les 13 perturbateurs doivent tous figurer dans full/ : {found:?}"
    );
    eprintln!(
        "perturbateurs de SB441-N16 du modèle de référence, sortis du contrôle : {} sur 13 présents dans full/ : {found:?} ({})",
        found.len(),
        PERTURBERS
            .iter()
            .map(|p| format!("{} {}", p.number, p.name))
            .collect::<Vec<_>>()
            .join(", ")
    );
    // Production : tous les objets (TOL-48 sur toutes les paires). Référence : sans les 13 perturbateurs.
    let (jobs, census) = build_jobs(&index, &root, &BTreeSet::new());
    eprintln!(
        "paires : {} de fermeture (hors fenêtre), {} de jours consécutifs de fenêtre ; {} groupes d'époques ; {} anomalies de données ; construction {:.0} s",
        census.closure_pairs,
        census.window_pairs,
        jobs.len(),
        census.anomalies.len(),
        started.elapsed().as_secs_f64()
    );
    for a in census.anomalies.iter().take(50) {
        eprintln!("ANOMALIE : {a}");
    }
    let all: Vec<&Job> = jobs.iter().collect();
    let ref_jobs = without(&jobs, &excluded);
    let closed: Vec<&Job> = ref_jobs.iter().filter(|j| !j.window_days).collect();
    let threads = threads_from_env();
    eprintln!("calcul sur {threads} fils");

    // 1. Fermeture des données sur le modèle de RÉFÉRENCE (hors fenêtres).
    let ref_recs = closure(
        &root,
        &ds,
        &index,
        &closed,
        &closure_common::tuned(&reference),
        threads,
        "référence 27 corps",
    );
    report("référence", &index, &ref_recs);
    let ref_over = exceedances(&ref_recs, true);
    let ref_over_no_delay = exceedances(&ref_recs, false);
    eprintln!(
        "[référence] dépassements sans le retard DT : {} ; avec : {}",
        ref_over_no_delay.len(),
        ref_over.len()
    );
    summarise_exceedances("référence", &index, &ref_over);
    // Signalés (plafonnés) et dépassements inattendus.
    let (signalled, unexpected): (Vec<&Rec>, Vec<&Rec>) =
        ref_over.iter().partition(|r| is_signalled(&index, r));
    for r in &signalled {
        let note = SIGNALLED
            .iter()
            .find(|s| s.designation == index.entries[r.obj].designation)
            .map_or("", |s| s.note);
        eprintln!("[référence] SIGNALÉ : {} ; {note}", describe(&index, r));
    }
    eprintln!(
        "[référence] dépassements : {} signalés, {} à corriger",
        signalled.len(),
        unexpected.len()
    );
    if let Some(path) = std::env::var_os("PANDORA_CLOSURE_REFERENCE_EXCEEDANCES") {
        write_exceedances(&path, &index, &ref_over);
    }

    // 2. Modèle de PRODUCTION : fenêtres (TOL-48, bloquant) et écart à + 1 an (TOL-40b, information).
    let prod_recs = closure(
        &root,
        &ds,
        &index,
        &all,
        &closure_common::product_model(),
        threads,
        "production 14 corps",
    );
    report("production", &index, &prod_recs);
    let prod_over = exceedances(&prod_recs, true);
    let prod_over_no_delay = exceedances(&prod_recs, false);
    eprintln!(
        "[production] fermeture au seuil de TOL-40 / TOL-39 (information : ce n'est plus le contrôle des données) : {} dépassements sans DT, {} avec DT",
        prod_over_no_delay.len(),
        prod_over.len()
    );
    summarise_exceedances("production", &index, &prod_over);
    if let Some(path) = std::env::var_os("PANDORA_CLOSURE_EXCEEDANCES") {
        write_exceedances(&path, &index, &prod_over);
    }
    // Lot 1b, CA-114 (b) : toutes les paires de fenêtre (TOL-48, TOL-48+39), pas seulement les dépassements, pour comparer
    // objet par objet avec et sans le J2 terrestre (`PANDORA_J2_EARTH`).
    if let Some(path) = std::env::var_os("PANDORA_CLOSURE_WINDOWS") {
        let windows: Vec<&Rec> = prod_recs
            .iter()
            .filter(|r| matches!(r.tol, Tol::T48 | Tol::T48With39))
            .collect();
        write_exceedances(&path, &index, &windows);
    }
    let window_over: Vec<&Rec> = prod_recs
        .iter()
        .filter(|r| matches!(r.tol, Tol::T48 | Tol::T48With39) && exceeds(r.gap_m, r.bound_m))
        .collect();
    information_40b(
        "TOL-40b écart à + 1 an depuis un état JPL, astéroïdes sans paramètres, production",
        prod_recs
            .iter()
            .filter(|r| r.tol == Tol::T40 && index.entries[r.obj].kind == TestMassKind::Asteroid)
            .map(|r| r.gap_m)
            .collect(),
    );

    // 3. Exactitude à T0 (milieux de paires) et écart à + 1 an depuis un T0 dérivé.
    let t = Instant::now();
    let (mids, years) = mid_and_year(
        &root,
        &ds,
        &index,
        &closure_common::tuned(&reference),
        &closed,
        threads,
        Some("milieux"),
    );
    eprintln!(
        "{} milieux et {} départs à + 1 an en {:.0} s ; empreinte SHA-256 {}",
        mids.len(),
        years.len(),
        t.elapsed().as_secs_f64(),
        digest_mid(&mids, &years)
    );
    let violations = check_mid_gaps(&index, &mids, &ref_recs);
    information_40b(
        "TOL-40b écart à + 1 an depuis un T0 dérivé à mi-paire, production contre référence",
        years.iter().map(|y| y.gap_m).collect(),
    );

    // Couverture : chaque objet a au moins une paire de fermeture contrôlée dans les deux sens (référence).
    let mut checked = vec![(0_usize, 0_usize); index.entries.len()];
    for r in &ref_recs {
        if r.tol == Tol::T40 || r.tol == Tol::T39 {
            if r.backward {
                checked[r.obj].1 += 1;
            } else {
                checked[r.obj].0 += 1;
            }
        }
    }
    let uncovered: Vec<&str> = checked
        .iter()
        .enumerate()
        .filter(|(k, c)| !excluded.contains(k) && (c.0 == 0 || c.1 == 0))
        .map(|(k, _)| index.entries[k].designation.as_str())
        .collect();
    eprintln!("durée totale {:.0} s", started.elapsed().as_secs_f64());

    assert!(census.anomalies.is_empty(), "{:?}", census.anomalies);
    assert!(amrat.is_empty(), "TOL-39 ne couvre pas AMRAT : {amrat:?}");
    assert!(
        uncovered.is_empty(),
        "objets sans fermeture contrôlée dans les deux sens : {uncovered:?}"
    );
    assert!(
        window_over.is_empty(),
        "{} paires de fenêtre dépassent TOL-48 (production) : {:?}",
        window_over.len(),
        window_over
            .iter()
            .take(5)
            .map(|r| describe(&index, r))
            .collect::<Vec<_>>()
    );
    assert!(
        violations.is_empty(),
        "TOL-38 / TOL-39 (b) : {violations:?}"
    );
    assert!(
        unexpected.is_empty(),
        "{} propagations dépassent leur seuil sur le modèle de référence, {} objets (liste ci-dessus)",
        unexpected.len(),
        unexpected
            .iter()
            .map(|r| r.obj)
            .collect::<BTreeSet<_>>()
            .len()
    );
}

#[test]
#[ignore = "jeu complet data/testmasses/full/ et sb441-n16.bsp : voir l'en-tête du fichier"]
fn closure_is_deterministic_across_thread_counts() {
    let (root, ds) = real();
    let index = load_index_of(&root, &ds.sources, TestMassSet::Full).expect("index de full/");
    let reference = Reference27::load().unwrap_or_else(|e| panic!("modèle de référence : {e}"));
    let names = perturber_designations();
    let names_ref: Vec<&str> = names.iter().map(String::as_str).collect();
    let excluded = indices_of(&index, &names_ref);
    let (all_jobs, _) = build_jobs(&index, &root, &BTreeSet::new());
    let jobs = all_jobs;
    // Un groupe sur 60, plus le premier groupe de chaque nature (fermeture sans/avec force non gravitationnelle,
    // jours de fenêtre) pour exercer TOL-40, TOL-39 et TOL-48.
    let mut subset: Vec<&Job> = jobs.iter().step_by(60).collect();
    for window_days in [false, true] {
        if let Some(j) = jobs.iter().find(|j| {
            j.window_days == window_days
                && j.members
                    .iter()
                    .any(|m| index.entries[m.obj].nongravitational())
        }) && !subset.iter().any(|s| std::ptr::eq(*s, j))
        {
            subset.push(j);
        }
    }
    let owned: Vec<Job> = subset.iter().map(|j| (*j).clone()).collect();
    let ref_owned = without(&owned, &excluded);
    let closed: Vec<&Job> = ref_owned.iter().filter(|j| !j.window_days).collect();
    let run = |threads: usize| {
        let prod = closure(
            &root,
            &ds,
            &index,
            &subset,
            &closure_common::product_model(),
            threads,
            "production",
        );
        let refr = closure(
            &root,
            &ds,
            &index,
            &closed,
            &closure_common::tuned(&reference),
            threads,
            "référence",
        );
        let (mids, years) = mid_and_year(
            &root,
            &ds,
            &index,
            &closure_common::tuned(&reference),
            &closed,
            threads,
            None,
        );
        Digests {
            production: digest(&prod),
            reference: digest(&refr),
            mids: digest_mid(&mids, &years),
            production_recs: prod,
        }
    };
    let max = threads_from_env().max(6);
    // 1, 2, 3 et 6 fils, puis tous les cœurs deux fois (deuxième passe identique).
    let results: Vec<(usize, Digests)> = [1, 2, 3, 6, max, max]
        .into_iter()
        .map(|t| (t, run(t)))
        .collect();
    for (t, d) in &results {
        eprintln!(
            "{t} fils : production {} ; référence {} ; milieux {}",
            d.production, d.reference, d.mids
        );
    }
    let first = &results[0].1;
    assert!(first.production_recs.iter().any(|r| r.tol == Tol::T40));
    assert!(first.production_recs.iter().any(|r| r.tol == Tol::T39));
    assert!(
        first
            .production_recs
            .iter()
            .any(|r| r.tol == Tol::T48 || r.tol == Tol::T48With39)
    );
    for (t, d) in &results[1..] {
        assert_eq!(
            first.production, d.production,
            "production dépendante du nombre de fils ({t})"
        );
        assert_eq!(
            first.reference, d.reference,
            "référence dépendante du nombre de fils ({t})"
        );
        assert_eq!(
            first.mids, d.mids,
            "milieux dépendants du nombre de fils ({t})"
        );
    }
}

/// Empreintes SHA-256 d'une passe du test de déterminisme.
struct Digests {
    production: String,
    reference: String,
    mids: String,
    production_recs: Vec<Rec>,
}

#[test]
fn a_nan_gap_or_bound_is_an_exceedance() {
    assert!(exceeds(f64::NAN, 1.0));
    assert!(exceeds(1.0, f64::NAN));
    assert!(exceeds(f64::NAN, f64::NAN));
    assert!(exceeds(f64::INFINITY, 1.0));
    assert!(exceeds(2.0, 1.0));
    assert!(!exceeds(1.0, 1.0));
    assert!(!exceeds(0.5, 1.0));
}

#[test]
#[should_panic(expected = "non finie")]
fn a_distribution_refuses_a_nan() {
    let mut v = vec![1.0, f64::NAN, 2.0];
    let _ = distribution(&mut v);
}

#[test]
fn the_signalled_exception_is_bound_to_its_pair() {
    let s = &SIGNALLED[0];
    assert_eq!(s.lo_tdb_s, 6_756.5 * DAY_S);
    assert_eq!(s.hi_tdb_s, 7_121.5 * DAY_S);
    assert_eq!(s.ceiling_m, 1_400.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(tol: Tol, lo: f64, hi: f64, gap_m: f64) -> Rec {
        Rec {
            obj: 0,
            lo,
            hi,
            backward: false,
            tol,
            gap_m,
            bound_m: 0.0,
            bound0_m: 0.0,
            r_min_au: f64::NAN,
        }
    }

    /// `is_signalled` : seule la paire exacte de 137052, au seuil `TOL-39`, sous le plafond de 1 400 m.
    #[test]
    fn only_the_exact_pair_of_the_exact_object_under_its_ceiling_is_signalled() {
        let s = &SIGNALLED[0];
        let table = &SIGNALLED[..];
        let exact = |gap_m| pair(s.tol, s.lo_tdb_s, s.hi_tdb_s, gap_m);
        assert!(signalled_in(table, "137052", &exact(1_326.8)));
        // Au plafond (inclus) et au-dessus : non signalée (écart > 1 400 m).
        assert!(signalled_in(table, "137052", &exact(1_400.0)));
        assert!(!signalled_in(table, "137052", &exact(1_400.1)));
        assert!(!signalled_in(table, "137052", &exact(5_000.0)));
        // Autre objet, même paire.
        assert!(!signalled_in(table, "99942", &exact(1_300.0)));
        // Même objet, autre paire (borne basse, borne haute décalées d'un jour).
        let day = DAY_S;
        assert!(!signalled_in(
            table,
            "137052",
            &pair(s.tol, s.lo_tdb_s + day, s.hi_tdb_s, 1_300.0)
        ));
        assert!(!signalled_in(
            table,
            "137052",
            &pair(s.tol, s.lo_tdb_s, s.hi_tdb_s + day, 1_300.0)
        ));
        assert!(!signalled_in(
            table,
            "137052",
            &pair(s.tol, s.lo_tdb_s - day, s.hi_tdb_s - day, 1_300.0)
        ));
        // Même objet, même paire, autre seuil.
        for other in [Tol::T40, Tol::T48, Tol::T48With39] {
            assert!(
                !signalled_in(
                    table,
                    "137052",
                    &pair(other, s.lo_tdb_s, s.hi_tdb_s, 1_300.0)
                ),
                "{other:?}"
            );
        }
    }
}
