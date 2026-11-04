//! Lot P4b : fermeture § 3.4 de `docs/physics/masses-tests-donnees.md` sur le JEU COMPLET `data/testmasses/full/`
//! (10 000 objets, 101 années), tous les objets et toutes les paires, dans les deux sens.
//!
//! Ce contrôle est celui qui rattrape les rencontres absentes de `cad.api` (§ 3.2, « Comptage des rencontres »).
//! `p3_nbody_region.rs::stored_epochs_close_forward_and_backward` fait la même mesure sur l'échantillon de 18 objets
//! et 5 années ; ce fichier la fait sur tout `full/`.
//!
//! | Paires d'époques stockées consécutives d'un objet | Sens | Seuil (`tolerances.md`) |
//! |---|---|---|
//! | hors fenêtre, sans paramètre non gravitationnel | avant ET arrière | `TOL-40` : 3 km |
//! | hors fenêtre, avec paramètres non gravitationnels | avant ET arrière | `TOL-39` : `1 km + 3 x 1/2 \|A\| g(r_min) dt^2` |
//! | deux jours consécutifs d'une fenêtre, sans paramètre non gravitationnel | avant seulement | `TOL-48` : 1 km |
//! | deux jours consécutifs d'une fenêtre, avec paramètres non gravitationnels | avant seulement | `TOL-48` + terme de `TOL-39`, `dt` = 1 j |
//!
//! `r_min` est la plus petite distance au Soleil sur la sortie dense de la propagation AVANT (échantillon toutes les
//! 6 h), pour les deux sens. Comme l'échantillon surestime `r_min` sous ~0,1 au, la borne `g(r_min)` est alors
//! sous-estimée : l'erreur possible est un faux échec, jamais un faux succès.
//!
//! Le calcul est parallèle (une propagation par groupe de paires de mêmes époques, un seul fil par propagation) et
//! déterministe : les résultats sont rangés par indice de groupe, jamais par ordre d'arrivée, et leur empreinte
//! SHA-256 est affichée (`closure_is_deterministic_across_thread_counts` la compare pour 1 et N fils sur un sous-ensemble).
//!
//! Variables d'environnement : `PANDORA_CLOSURE_THREADS` (défaut : tous les cœurs), `PANDORA_CLOSURE_EXCEEDANCES`
//! (chemin d'un CSV listant tous les dépassements).
//!
//! Lancement (durée : voir le rapport de mesure `measurements/p4b/`) :
//! `cargo nextest run -p pandora-world --locked --release --run-ignored only -E 'test(closure_)'`

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use pandora_data::testmasses::{
    StoredEpoch, TestMassEntry, TestMassIndex, TestMassSet, load_index_of, load_year,
};
use pandora_data::{DataRoot, DataSet, load, locate_root};
use pandora_model::StateVector;
use pandora_sim::constants::{AU_M, DAY_S};
use pandora_sim::det_math;
use pandora_world::region::testmass_start::{propagate_test_masses, propagate_test_masses_tracked};
use sha2::{Digest, Sha256};

/// `TOL-40` : 3 km (`tolerances.md`).
const TOL_40_M: f64 = 3000.0;
/// `TOL-48` : 1 km ; terme constant de `TOL-39` : 1 km.
const TOL_BASE_M: f64 = 1000.0;
/// Au-delà de 365 j (+1 j bissextile), la paire sort du périmètre de `TOL-40` (§ 3.4) : anomalie de données.
const MAX_CLOSURE_SPAN_D: f64 = 366.0;
/// Sous cette distance héliocentrique, l'échantillonnage de 6 h de `r_min` peut surestimer le minimum.
const R_MIN_SAMPLING_LIMIT_AU: f64 = 0.1;

fn real() -> (DataRoot, DataSet) {
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = locate_root(Some(&dir), Path::new(".")).expect("racine des données");
    let ds = load(&root).expect("chargement");
    (root, ds)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
enum Tol {
    T40,
    T39,
    T48,
    T48With39,
}

impl Tol {
    const fn label(self) -> &'static str {
        match self {
            Self::T40 => "TOL-40",
            Self::T39 => "TOL-39",
            Self::T48 => "TOL-48",
            Self::T48With39 => "TOL-48+39",
        }
    }
}

struct Member {
    obj: usize,
    from: StateVector,
    to: StateVector,
}

/// Les paires de mêmes époques `(lo, hi)` de tous les objets qui en ont une : une seule intégration des corps massifs.
struct Job {
    window_days: bool,
    lo: f64,
    hi: f64,
    members: Vec<Member>,
}

struct Rec {
    obj: usize,
    lo: f64,
    hi: f64,
    backward: bool,
    tol: Tol,
    gap_m: f64,
    bound_m: f64,
    r_min_au: f64,
}

/// Anomalies de données relevées en construisant les paires (jamais ignorées : elles font échouer le test).
#[derive(Default)]
struct Census {
    closure_pairs: usize,
    window_pairs: usize,
    anomalies: Vec<String>,
}

fn gap(a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

/// Époques stockées d'un objet sur les 101 fichiers annuels, triées, sans doublon (les époques de bord sont dupliquées
/// d'un fichier à l'autre ; deux copies d'un même instant doivent être identiques bit à bit).
fn merged_epochs(
    per_year: &[pandora_data::testmasses::TestMassYear],
    entry: &TestMassEntry,
    census: &mut Census,
) -> Vec<StoredEpoch> {
    let mut all: Vec<StoredEpoch> = per_year
        .iter()
        .flat_map(|y| y.objects[&entry.id].iter().copied())
        .collect();
    all.sort_by(|a, b| a.t_tdb_s.total_cmp(&b.t_tdb_s));
    let mut out: Vec<StoredEpoch> = Vec::with_capacity(all.len());
    for e in all {
        match out.last() {
            Some(last) if last.t_tdb_s == e.t_tdb_s => {
                if last.state != e.state {
                    census.anomalies.push(format!(
                        "{} : deux états différents à t = {} s",
                        entry.designation, e.t_tdb_s
                    ));
                }
            }
            _ => out.push(e),
        }
    }
    out
}

fn build_jobs(index: &TestMassIndex, root: &DataRoot) -> (Vec<Job>, Census) {
    let per_year: Vec<_> = index
        .files
        .keys()
        .map(|&y| load_year(root, y, index).expect("fichier annuel"))
        .collect();
    let mut census = Census::default();
    let mut groups: BTreeMap<(bool, u64, u64), Vec<Member>> = BTreeMap::new();
    for (k, entry) in index.entries.iter().enumerate() {
        let epochs = merged_epochs(&per_year, entry, &mut census);
        for w in epochs.windows(2) {
            let (a, b) = (w[0], w[1]);
            let (lo, hi) = (a.t_tdb_s, b.t_tdb_s);
            let inside_window = entry.windows.iter().any(|&(w0, w1)| w0 <= lo && hi <= w1);
            let straddles = entry.windows.iter().any(|&(w0, w1)| lo < w1 && hi > w0);
            let window_days = if inside_window {
                if hi - lo != DAY_S {
                    census.anomalies.push(format!(
                        "{} : paire de fenêtre non journalière ({} j)",
                        entry.designation,
                        (hi - lo) / DAY_S
                    ));
                }
                census.window_pairs += 1;
                true
            } else if straddles {
                census.anomalies.push(format!(
                    "{} : paire [{lo}, {hi}] à cheval sur le bord d'une fenêtre",
                    entry.designation
                ));
                continue;
            } else {
                if (hi - lo) / DAY_S > MAX_CLOSURE_SPAN_D {
                    census.anomalies.push(format!(
                        "{} : paire de fermeture de {:.1} j (> 366 j), hors du périmètre de TOL-40",
                        entry.designation,
                        (hi - lo) / DAY_S
                    ));
                }
                census.closure_pairs += 1;
                false
            };
            groups
                .entry((window_days, lo.to_bits(), hi.to_bits()))
                .or_default()
                .push(Member {
                    obj: k,
                    from: a.state,
                    to: b.state,
                });
        }
    }
    let mut jobs: Vec<Job> = groups
        .into_iter()
        .map(|((window_days, lo, hi), members)| Job {
            window_days,
            lo: f64::from_bits(lo),
            hi: f64::from_bits(hi),
            members,
        })
        .collect();
    // Les plus lourds d'abord (équilibrage), ordre total et déterministe.
    jobs.sort_by(|a, b| {
        let cost = |j: &Job| j.members.len() as f64 * (j.hi - j.lo);
        cost(b)
            .total_cmp(&cost(a))
            .then(a.lo.total_cmp(&b.lo))
            .then(a.hi.total_cmp(&b.hi))
            .then(a.window_days.cmp(&b.window_days))
    });
    (jobs, census)
}

/// Seuil de la paire (`dt_d` en jours) : `Err` si l'objet relève d'un cas que le seuil ne couvre pas.
fn bound_of(
    entry: &TestMassEntry,
    window_days: bool,
    r_min_m: Option<f64>,
    dt_d: f64,
) -> Result<(Tol, f64), String> {
    if !entry.nongravitational() {
        return Ok(if window_days {
            (Tol::T48, TOL_BASE_M)
        } else {
            (Tol::T40, TOL_40_M)
        });
    }
    let n = entry.non_gravitational.ok_or_else(|| {
        format!(
            "{} : paramètres non gravitationnels absents",
            entry.designation
        )
    })?;
    if n.amrat_m2_per_kg != 0.0 {
        return Err(format!(
            "{} : AMRAT = {} non nul, que TOL-39 ne couvre pas",
            entry.designation, n.amrat_m2_per_kg
        ));
    }
    let law = n.law.ok_or_else(|| {
        format!(
            "{} : modèle g(r) absent de l'index (TOL-39)",
            entry.designation
        )
    })?;
    let r_min_m = r_min_m.ok_or("r_min non relevé")?;
    let bound = TOL_BASE_M
        + 3.0
            * 0.5
            * n.acceleration_scale_au_per_d2()
            * law.aln
            * det_math::pow(r_min_m / AU_M / law.r0_au, -law.nm)
            * dt_d
            * dt_d
            * AU_M;
    Ok((
        if window_days {
            Tol::T48With39
        } else {
            Tol::T39
        },
        bound,
    ))
}

/// Propagations d'un groupe : avant (relevée pour les objets à force non gravitationnelle) et, hors fenêtre, arrière.
fn run_job(
    root: &DataRoot,
    ds: &DataSet,
    index: &TestMassIndex,
    job: &Job,
) -> Result<Vec<Rec>, String> {
    let fail = |what: &str, e: pandora_world::WorldError| {
        format!(
            "{what} [{}, {}] ({} objets) : {e:?}",
            job.lo,
            job.hi,
            job.members.len()
        )
    };
    let dt_d = (job.hi - job.lo) / DAY_S;
    let (ng, clean): (Vec<&Member>, Vec<&Member>) = job
        .members
        .iter()
        .partition(|m| index.entries[m.obj].nongravitational());
    // (membre, état d'arrivée en avant, r_min en m)
    let mut forward: Vec<(&Member, StateVector, Option<f64>)> = Vec::new();
    if !clean.is_empty() {
        let from: Vec<_> = clean.iter().map(|m| m.from).collect();
        let out = propagate_test_masses(root, ds, job.lo, &from, job.hi, 1)
            .map_err(|e| fail("avant", e))?;
        forward.extend(clean.iter().zip(out).map(|(m, s)| (*m, s, None)));
    }
    if !ng.is_empty() {
        let from: Vec<_> = ng.iter().map(|m| m.from).collect();
        let out = propagate_test_masses_tracked(root, ds, job.lo, &from, job.hi, 1)
            .map_err(|e| fail("avant relevé", e))?;
        forward.extend(
            ng.iter()
                .zip(out.states)
                .zip(out.min_primary_distance_m)
                .map(|((m, s), r)| (*m, s, Some(r))),
        );
    }
    let backward: Option<Vec<StateVector>> = if job.window_days {
        None
    } else {
        let to: Vec<_> = job.members.iter().map(|m| m.to).collect();
        Some(
            propagate_test_masses(root, ds, job.hi, &to, job.lo, 1)
                .map_err(|e| fail("arrière", e))?,
        )
    };
    let mut recs = Vec::with_capacity(job.members.len() * 2);
    for (m, s, r_min_m) in forward {
        let entry = &index.entries[m.obj];
        let (tol, bound_m) = bound_of(entry, job.window_days, r_min_m, dt_d)?;
        let r_min_au = r_min_m.map_or(f64::NAN, |r| r / AU_M);
        recs.push(Rec {
            obj: m.obj,
            lo: job.lo,
            hi: job.hi,
            backward: false,
            tol,
            gap_m: gap(s.position_m, m.to.position_m),
            bound_m,
            r_min_au,
        });
        if let Some(back) = &backward {
            let pos = job
                .members
                .iter()
                .position(|x| x.obj == m.obj)
                .expect("membre");
            recs.push(Rec {
                obj: m.obj,
                lo: job.lo,
                hi: job.hi,
                backward: true,
                tol,
                gap_m: gap(back[pos].position_m, m.from.position_m),
                bound_m,
                r_min_au,
            });
        }
    }
    // Ordre canonique indépendant de l'ordre interne (propres/non gravitationnels) : par objet, avant puis arrière.
    recs.sort_by_key(|r| (r.obj, r.backward));
    Ok(recs)
}

type JobResult = Result<Vec<Rec>, String>;

/// Exécute les groupes sur `threads` fils ; sortie rangée par indice de groupe, donc indépendante de l'ordonnancement.
fn run_all(
    root: &DataRoot,
    ds: &DataSet,
    index: &TestMassIndex,
    jobs: &[&Job],
    threads: usize,
    progress: bool,
) -> Result<Vec<Rec>, Vec<String>> {
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let slots: Mutex<Vec<Option<JobResult>>> = Mutex::new((0..jobs.len()).map(|_| None).collect());
    let started = Instant::now();
    std::thread::scope(|scope| {
        for _ in 0..threads.max(1) {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= jobs.len() {
                        break;
                    }
                    let result = run_job(root, ds, index, jobs[i]);
                    slots.lock().expect("verrou")[i] = Some(result);
                    let n = done.fetch_add(1, Ordering::Relaxed) + 1;
                    if progress && (n.is_multiple_of(200) || n == jobs.len()) {
                        eprintln!(
                            "  {n}/{} groupes, {:.0} s",
                            jobs.len(),
                            started.elapsed().as_secs_f64()
                        );
                    }
                }
            });
        }
    });
    let mut recs = Vec::new();
    let mut errors = Vec::new();
    for slot in slots.into_inner().expect("verrou") {
        match slot.expect("groupe exécuté") {
            Ok(r) => recs.extend(r),
            Err(e) => errors.push(e),
        }
    }
    if errors.is_empty() {
        Ok(recs)
    } else {
        Err(errors)
    }
}

fn digest(recs: &[Rec]) -> String {
    let mut h = Sha256::new();
    for r in recs {
        h.update((r.obj as u64).to_le_bytes());
        h.update(r.lo.to_bits().to_le_bytes());
        h.update(r.hi.to_bits().to_le_bytes());
        h.update([u8::from(r.backward)]);
        h.update(r.gap_m.to_bits().to_le_bytes());
        h.update(r.bound_m.to_bits().to_le_bytes());
        h.update(r.r_min_au.to_bits().to_le_bytes());
    }
    h.finalize().iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

fn threads_from_env() -> usize {
    std::env::var("PANDORA_CLOSURE_THREADS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, usize::from))
}

fn describe(index: &TestMassIndex, r: &Rec) -> String {
    let e = &index.entries[r.obj];
    format!(
        "{} ({}, {}) [{:.1} -> {:.1}] JD, {} j, sens {}, {} : {:.4} km pour {:.4} km (rapport {:.3}{})",
        e.designation,
        e.population,
        r.tol.label(),
        r.lo / DAY_S + 2_451_545.0,
        r.hi / DAY_S + 2_451_545.0,
        (r.hi - r.lo) / DAY_S,
        if r.backward { "arrière" } else { "avant" },
        e.horizons_source,
        r.gap_m / 1000.0,
        r.bound_m / 1000.0,
        r.gap_m / r.bound_m,
        if r.r_min_au.is_nan() {
            String::new()
        } else {
            format!(", r_min {:.3} au", r.r_min_au)
        }
    )
}

fn quantile(sorted: &[f64], q: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * q).round() as usize]
}

fn report(index: &TestMassIndex, recs: &[Rec]) {
    for tol in [Tol::T40, Tol::T39, Tol::T48, Tol::T48With39] {
        for backward in [false, true] {
            let sel: Vec<&Rec> = recs
                .iter()
                .filter(|r| r.tol == tol && r.backward == backward)
                .collect();
            if sel.is_empty() {
                continue;
            }
            let objects = sel
                .iter()
                .map(|r| r.obj)
                .collect::<std::collections::BTreeSet<_>>()
                .len();
            let mut ratios: Vec<f64> = sel.iter().map(|r| r.gap_m / r.bound_m).collect();
            ratios.sort_by(f64::total_cmp);
            let worst_ratio = sel
                .iter()
                .max_by(|a, b| (a.gap_m / a.bound_m).total_cmp(&(b.gap_m / b.bound_m)))
                .expect("non vide");
            let worst_gap = sel
                .iter()
                .max_by(|a, b| a.gap_m.total_cmp(&b.gap_m))
                .expect("non vide");
            eprintln!(
                "{:>9} {:>7} : {} propagations, {} objets ; rapport écart/seuil médian {:.4}, p99 {:.4}, max {:.4}",
                tol.label(),
                if backward { "arrière" } else { "avant" },
                sel.len(),
                objects,
                quantile(&ratios, 0.5),
                quantile(&ratios, 0.99),
                ratios[ratios.len() - 1]
            );
            eprintln!(
                "            pire rapport : {}",
                describe(index, worst_ratio)
            );
            eprintln!("            pire écart   : {}", describe(index, worst_gap));
        }
    }
    // Pire écart absolu par population, sans force non gravitationnelle (TOL-40).
    let mut by_pop: BTreeMap<&str, &Rec> = BTreeMap::new();
    for r in recs.iter().filter(|r| r.tol == Tol::T40) {
        let p = index.entries[r.obj].population.as_str();
        if by_pop.get(p).is_none_or(|w| w.gap_m < r.gap_m) {
            by_pop.insert(p, r);
        }
    }
    for (p, r) in by_pop {
        eprintln!(
            "TOL-40, pire écart de la population {p} : {}",
            describe(index, r)
        );
    }
    // Recoupement avec l'échantillon (masses-tests-donnees.md § 3.3 et TOL-40 : 10 Hygiea 0,71 km sur 365 j, 3122 Florence
    // 0,80 km, Apophis 3,27 km pour 19,7 km sur 365 j, 1P 127,6 km pour 372,5 km sur 32 j) : mêmes objets, tout `full/`.
    for name in ["10", "433", "3122", "65803", "99942", "1P", "67P"] {
        let Some(k) = index.entries.iter().position(|e| e.designation == name) else {
            continue;
        };
        if let Some(w) = recs
            .iter()
            .filter(|r| r.obj == k && r.tol != Tol::T48 && r.tol != Tol::T48With39)
            .max_by(|a, b| a.gap_m.total_cmp(&b.gap_m))
        {
            eprintln!(
                "référence {name} : pire paire de fermeture : {}",
                describe(index, w)
            );
        }
    }
    let shallow = recs
        .iter()
        .filter(|r| !r.r_min_au.is_nan() && r.r_min_au < R_MIN_SAMPLING_LIMIT_AU)
        .count();
    eprintln!(
        "propagations avec r_min < {R_MIN_SAMPLING_LIMIT_AU} au (échantillonnage de 6 h pessimiste pour la borne) : {shallow}"
    );
}

fn write_exceedances(index: &TestMassIndex, over: &[&Rec]) {
    let Some(path) = std::env::var_os("PANDORA_CLOSURE_EXCEEDANCES") else {
        return;
    };
    let mut csv = String::from(
        "designation,population,tol,sens,jd_debut,jd_fin,duree_j,ecart_km,seuil_km,rapport,r_min_au\n",
    );
    for r in over {
        let e = &index.entries[r.obj];
        let _ = writeln!(
            csv,
            "{},{},{},{},{:.1},{:.1},{},{:.6},{:.6},{:.4},{}",
            e.designation,
            e.population,
            r.tol.label(),
            if r.backward { "arriere" } else { "avant" },
            r.lo / DAY_S + 2_451_545.0,
            r.hi / DAY_S + 2_451_545.0,
            (r.hi - r.lo) / DAY_S,
            r.gap_m / 1000.0,
            r.bound_m / 1000.0,
            r.gap_m / r.bound_m,
            r.r_min_au
        );
    }
    std::fs::write(&path, csv).expect("écriture du CSV de dépassements");
}

#[test]
#[ignore = "jeu complet data/testmasses/full/ : minutes de calcul parallèle, voir l'en-tête du fichier"]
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
    let (jobs, census) = build_jobs(&index, &root);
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
    let refs: Vec<&Job> = jobs.iter().collect();
    let threads = threads_from_env();
    eprintln!("calcul sur {threads} fils");
    let t0 = Instant::now();
    let recs = run_all(&root, &ds, &index, &refs, threads, true).unwrap_or_else(|errors| {
        panic!(
            "{} groupes en erreur, par exemple : {:?}",
            errors.len(),
            &errors[..errors.len().min(5)]
        )
    });
    eprintln!(
        "{} propagations comparées en {:.0} s ; empreinte SHA-256 des résultats : {}",
        recs.len(),
        t0.elapsed().as_secs_f64(),
        digest(&recs)
    );
    report(&index, &recs);
    // Chaque objet doit avoir au moins une paire de fermeture contrôlée dans les deux sens.
    let mut checked = vec![(0_usize, 0_usize); index.entries.len()];
    for r in &recs {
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
        .filter(|(_, c)| c.0 == 0 || c.1 == 0)
        .map(|(k, _)| index.entries[k].designation.as_str())
        .collect();
    let over: Vec<&Rec> = recs.iter().filter(|r| r.gap_m > r.bound_m).collect();
    write_exceedances(&index, &over);
    eprintln!("DÉPASSEMENTS : {}", over.len());
    let mut by_object: BTreeMap<usize, Vec<&Rec>> = BTreeMap::new();
    for r in &over {
        by_object.entry(r.obj).or_default().push(r);
    }
    eprintln!("objets en dépassement : {}", by_object.len());
    for (k, rs) in by_object.iter().take(100) {
        let worst = rs
            .iter()
            .max_by(|a, b| (a.gap_m / a.bound_m).total_cmp(&(b.gap_m / b.bound_m)))
            .expect("non vide");
        eprintln!(
            "  {} paires en dépassement pour {} ; pire : {}",
            rs.len(),
            index.entries[*k].designation,
            describe(&index, worst)
        );
    }
    assert!(census.anomalies.is_empty(), "{:?}", census.anomalies);
    assert!(amrat.is_empty(), "TOL-39 ne couvre pas AMRAT : {amrat:?}");
    assert!(
        uncovered.is_empty(),
        "objets sans fermeture contrôlée dans les deux sens : {uncovered:?}"
    );
    assert!(
        over.is_empty(),
        "{} propagations dépassent leur seuil sur {} objets (liste ci-dessus)",
        over.len(),
        by_object.len()
    );
}

#[test]
#[ignore = "jeu complet data/testmasses/full/ : voir l'en-tête du fichier"]
fn closure_is_deterministic_across_thread_counts() {
    let (root, ds) = real();
    let index = load_index_of(&root, &ds.sources, TestMassSet::Full).expect("index de full/");
    let (jobs, _) = build_jobs(&index, &root);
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
    let many = threads_from_env().max(2);
    let one = run_all(&root, &ds, &index, &subset, 1, false).expect("1 fil");
    let n = run_all(&root, &ds, &index, &subset, many, false).expect("N fils");
    let again = run_all(&root, &ds, &index, &subset, many, false).expect("N fils, deuxième fois");
    let (d1, dn, da) = (digest(&one), digest(&n), digest(&again));
    eprintln!(
        "{} groupes, {} propagations ; SHA-256 : 1 fil {d1} ; {many} fils {dn} ; {many} fils (2e passe) {da}",
        subset.len(),
        one.len()
    );
    assert!(one.iter().any(|r| r.tol == Tol::T40));
    assert!(one.iter().any(|r| r.tol == Tol::T39));
    assert!(
        one.iter()
            .any(|r| r.tol == Tol::T48 || r.tol == Tol::T48With39)
    );
    assert_eq!(d1, dn, "résultat dépendant du nombre de fils");
    assert_eq!(dn, da, "deux passes identiques diffèrent");
}
