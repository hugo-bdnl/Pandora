//! Machinerie de la fermeture § 3.4 de `docs/physics/masses-tests-donnees.md` sur `data/testmasses/full/` (CA-26,
//! décision D59), partagée par `p4b_closure_full.rs` : paires d'époques stockées, propagations parallèles et
//! déterministes, bornes `TOL-39` / `TOL-40` / `TOL-48`, recensement des milieux de paires (`TOL-38`).
//!
//! Le calcul est parallèle (une propagation par groupe de paires de mêmes époques, un seul fil par propagation) et
//! déterministe : les résultats sont rangés par indice de groupe, jamais par ordre d'arrivée.
#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use pandora_data::testmasses::{
    StoredEpoch, TestMassEntry, TestMassIndex, TestMassKind, load_year,
};
use pandora_data::{DataRoot, DataSet};
use pandora_model::StateVector;
use pandora_sim::ZonalField;
use pandora_sim::constants::{AU_M, DAY_S};
use pandora_world::region::testmass_start::{
    MassiveExtension, ProductModel, propagate_test_masses_tracked_with, propagate_test_masses_with,
};
use std::sync::Arc;

use sha2::{Digest, Sha256};

use crate::tol39_common;

/// `TOL-40` : 3 km (`tolerances.md`).
pub const TOL_40_M: f64 = 3000.0;
/// `TOL-48` : 1 km (terme constant de `TOL-39` : `tol39_common::BASE_M`).
pub const TOL_48_M: f64 = 1000.0;
/// Au-delà de 365 j (+1 j bissextile), la paire sort du périmètre de `TOL-40` (§ 3.4) : anomalie de données.
pub const MAX_CLOSURE_SPAN_D: f64 = 366.0;
/// Sous cette distance héliocentrique, l'échantillonnage de 6 h de `r_min` peut surestimer le minimum.
pub const R_MIN_SAMPLING_LIMIT_AU: f64 = 0.1;
/// Un milieu de paire sur `YEAR_SAMPLE_STRIDE` sert à mesurer l'écart à + 1 an depuis un T0 dérivé.
pub const YEAR_SAMPLE_STRIDE: usize = 10;
/// Durée de l'écart « à + 1 an », jours.
pub const YEAR_SPAN_D: f64 = 365.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Tol {
    T40,
    T39,
    T48,
    T48With39,
}

impl Tol {
    pub const fn label(self) -> &'static str {
        match self {
            Self::T40 => "TOL-40",
            Self::T39 => "TOL-39",
            Self::T48 => "TOL-48",
            Self::T48With39 => "TOL-48+39",
        }
    }
}

#[derive(Clone)]
pub struct Member {
    pub obj: usize,
    pub from: StateVector,
    pub to: StateVector,
}

/// Les paires de mêmes époques `(lo, hi)` de tous les objets qui en ont une : une seule intégration des corps massifs.
#[derive(Clone)]
pub struct Job {
    pub window_days: bool,
    pub lo: f64,
    pub hi: f64,
    pub members: Vec<Member>,
}

#[derive(Clone)]
pub struct Rec {
    pub obj: usize,
    pub lo: f64,
    pub hi: f64,
    pub backward: bool,
    pub tol: Tol,
    pub gap_m: f64,
    pub bound_m: f64,
    /// Borne avant le retard `DT` (R1) : `r_min` de l'intervalle seul, pour le bilan par étape.
    pub bound0_m: f64,
    /// Plus petite distance au Soleil sur l'intervalle (sortie dense, avant), au ; NaN sans force non gravitationnelle.
    pub r_min_au: f64,
}

/// Anomalies de données relevées en construisant les paires (jamais ignorées : elles font échouer le test).
#[derive(Default)]
pub struct Census {
    pub closure_pairs: usize,
    pub window_pairs: usize,
    pub anomalies: Vec<String>,
}

pub fn gap(a: [f64; 3], b: [f64; 3]) -> f64 {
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

/// Indices (dans l'index) des objets de `designations` présents dans le jeu.
pub fn indices_of(index: &TestMassIndex, designations: &[&str]) -> BTreeSet<usize> {
    index
        .entries
        .iter()
        .enumerate()
        .filter(|(_, e)| designations.contains(&e.designation.as_str()))
        .map(|(k, _)| k)
        .collect()
}

/// Les groupes de `jobs` privés des objets de `excluded` (les groupes vides disparaissent, l'ordre est conservé).
pub fn without(jobs: &[Job], excluded: &BTreeSet<usize>) -> Vec<Job> {
    jobs.iter()
        .filter_map(|j| {
            let members: Vec<Member> = j
                .members
                .iter()
                .filter(|m| !excluded.contains(&m.obj))
                .cloned()
                .collect();
            (!members.is_empty()).then(|| Job {
                members,
                ..j.clone()
            })
        })
        .collect()
}

/// Vrai si `gap_m` dépasse `limit_m`. Un écart NaN (ou une borne NaN) DÉPASSE : il ne doit jamais passer le contrôle.
pub fn exceeds(gap_m: f64, limit_m: f64) -> bool {
    // `!(a <= b)` et non `a > b` : vrai aussi quand un des deux est NaN.
    !matches!(
        gap_m.partial_cmp(&limit_m),
        Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)
    )
}

/// Paires de fermeture et de jours de fenêtre, regroupées par époques. Les objets de `excluded` (indices) n'y sont pas.
pub fn build_jobs(
    index: &TestMassIndex,
    root: &DataRoot,
    excluded: &BTreeSet<usize>,
) -> (Vec<Job>, Census) {
    let per_year: Vec<_> = index
        .files
        .keys()
        .map(|&y| load_year(root, y, index).expect("fichier annuel"))
        .collect();
    let mut census = Census::default();
    let mut groups: BTreeMap<(bool, u64, u64), Vec<Member>> = BTreeMap::new();
    for (k, entry) in index.entries.iter().enumerate() {
        if excluded.contains(&k) {
            continue;
        }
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

/// Seuil de la paire (`dt_d` en jours), avec `r_min` propre à l'intervalle : le retard `DT` s'ajoute après coup
/// ([`apply_delay`]). `Err` si l'objet relève d'un cas que le seuil ne couvre pas.
fn bound_of(
    entry: &TestMassEntry,
    window_days: bool,
    r_min_m: Option<f64>,
    dt_d: f64,
) -> Result<(Tol, f64), String> {
    if !entry.nongravitational() {
        return Ok(if window_days {
            (Tol::T48, TOL_48_M)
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
    let r_min_m = r_min_m.ok_or("r_min non relevé")?;
    let bound = tol39_common::bound_m(&n, r_min_m, dt_d)
        .map_err(|e| format!("{} : {e}", entry.designation))?;
    Ok((
        if window_days {
            Tol::T48With39
        } else {
            Tol::T39
        },
        bound,
    ))
}

/// Propagations d'un groupe sous `model` : avant (relevée pour les objets à force non gravitationnelle) et, hors
/// fenêtre, arrière.
pub fn run_job(
    root: &DataRoot,
    ds: &DataSet,
    index: &TestMassIndex,
    job: &Job,
    model: &dyn MassiveExtension,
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
        let out = propagate_test_masses_with(root, ds, job.lo, &from, job.hi, 1, model)
            .map_err(|e| fail("avant", e))?;
        forward.extend(clean.iter().zip(out).map(|(m, s)| (*m, s, None)));
    }
    if !ng.is_empty() {
        let from: Vec<_> = ng.iter().map(|m| m.from).collect();
        let out = propagate_test_masses_tracked_with(root, ds, job.lo, &from, job.hi, 1, model)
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
            propagate_test_masses_with(root, ds, job.hi, &to, job.lo, 1, model)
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
            bound0_m: bound_m,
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
                bound0_m: bound_m,
                r_min_au,
            });
        }
    }
    // Ordre canonique indépendant de l'ordre interne (propres/non gravitationnels) : par objet, avant puis arrière.
    recs.sort_by_key(|r| (r.obj, r.backward));
    Ok(recs)
}

/// Milieu d'une paire fermée : `lo` plus la moitié de la durée arrondie au jour (nœud de grille), `None` si la paire
/// est trop courte pour en avoir un.
pub fn mid_of(lo: f64, hi: f64) -> Option<f64> {
    let mid = lo + ((hi - lo) / DAY_S / 2.0).round() * DAY_S;
    (mid > lo && mid < hi).then_some(mid)
}

/// Écart du produit à la référence au milieu d'une paire (`TOL-38`, `TOL-39` (b)).
#[derive(Clone)]
pub struct MidRec {
    pub obj: usize,
    pub lo: f64,
    pub hi: f64,
    pub mid: f64,
    /// Pire des deux sens (avant depuis `lo`, arrière depuis `hi`), m.
    pub gap_m: f64,
}

/// Écart à + 1 an depuis un T0 dérivé au milieu de la paire : produit contre référence, chacun parti de SON état dérivé.
#[derive(Clone)]
pub struct YearRec {
    pub obj: usize,
    pub lo: f64,
    pub mid: f64,
    pub gap_m: f64,
}

/// Milieux de paires : produit contre référence depuis le même état stocké, vers l'avant depuis `lo` et vers l'arrière
/// depuis `hi`. Pour un membre sur `YEAR_SAMPLE_STRIDE` (objets sans force non gravitationnelle seulement), poursuit de
/// `YEAR_SPAN_D` jours chaque modèle depuis son propre état de milieu.
pub fn run_mid_job(
    root: &DataRoot,
    ds: &DataSet,
    index: &TestMassIndex,
    job_number: usize,
    job: &Job,
    reference: &dyn MassiveExtension,
    year_limit_tdb_s: f64,
) -> Result<(Vec<MidRec>, Vec<YearRec>), String> {
    let Some(mid) = mid_of(job.lo, job.hi) else {
        return Ok((Vec::new(), Vec::new()));
    };
    let from: Vec<_> = job.members.iter().map(|m| m.from).collect();
    let to: Vec<_> = job.members.iter().map(|m| m.to).collect();
    let err = |what: &str, e: pandora_world::WorldError| {
        format!("{what} [{}, {}] : {e:?}", job.lo, job.hi)
    };
    let prod_model = product_model();
    let prod = &prod_model;
    let pf = propagate_test_masses_with(root, ds, job.lo, &from, mid, 1, prod)
        .map_err(|e| err("produit avant", e))?;
    let rf = propagate_test_masses_with(root, ds, job.lo, &from, mid, 1, reference)
        .map_err(|e| err("référence avant", e))?;
    let pb = propagate_test_masses_with(root, ds, job.hi, &to, mid, 1, prod)
        .map_err(|e| err("produit arrière", e))?;
    let rb = propagate_test_masses_with(root, ds, job.hi, &to, mid, 1, reference)
        .map_err(|e| err("référence arrière", e))?;
    let mids = job
        .members
        .iter()
        .enumerate()
        .map(|(i, m)| MidRec {
            obj: m.obj,
            lo: job.lo,
            hi: job.hi,
            mid,
            gap_m: gap(pf[i].position_m, rf[i].position_m)
                .max(gap(pb[i].position_m, rb[i].position_m)),
        })
        .collect();
    let mut years = Vec::new();
    let end = mid + YEAR_SPAN_D * DAY_S;
    let sampled: Vec<usize> = (0..job.members.len())
        .filter(|i| (job_number + i).is_multiple_of(YEAR_SAMPLE_STRIDE))
        .filter(|&i| {
            let e = &index.entries[job.members[i].obj];
            !e.nongravitational() && e.kind == TestMassKind::Asteroid
        })
        .collect();
    if !sampled.is_empty() && end <= year_limit_tdb_s {
        let p0: Vec<_> = sampled.iter().map(|&i| pf[i]).collect();
        let r0: Vec<_> = sampled.iter().map(|&i| rf[i]).collect();
        let p1 = propagate_test_masses_with(root, ds, mid, &p0, end, 1, prod)
            .map_err(|e| err("produit + 1 an", e))?;
        let r1 = propagate_test_masses_with(root, ds, mid, &r0, end, 1, reference)
            .map_err(|e| err("référence + 1 an", e))?;
        for (k, &i) in sampled.iter().enumerate() {
            years.push(YearRec {
                obj: job.members[i].obj,
                lo: job.lo,
                mid,
                gap_m: gap(p1[k].position_m, r1[k].position_m),
            });
        }
    }
    Ok((mids, years))
}

/// Exécute `f` sur chaque groupe, sur `threads` fils ; sortie rangée par indice de groupe, donc indépendante de
/// l'ordonnancement.
type JobFn<'a, R> = &'a (dyn Fn(usize, &Job) -> Result<Vec<R>, String> + Sync);
type Slots<R> = Mutex<Vec<Option<Result<Vec<R>, String>>>>;

pub fn run_all<R: Send>(
    jobs: &[&Job],
    threads: usize,
    label: Option<&str>,
    f: JobFn<'_, R>,
) -> Result<Vec<R>, Vec<String>> {
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let slots: Slots<R> = Mutex::new((0..jobs.len()).map(|_| None).collect());
    let started = Instant::now();
    std::thread::scope(|scope| {
        for _ in 0..threads.max(1) {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= jobs.len() {
                        break;
                    }
                    let result = f(i, jobs[i]);
                    slots.lock().expect("verrou")[i] = Some(result);
                    let n = done.fetch_add(1, Ordering::Relaxed) + 1;
                    if let Some(label) = label
                        && (n.is_multiple_of(2000) || n == jobs.len())
                    {
                        eprintln!(
                            "  {label} : {n}/{} groupes, {:.0} s",
                            jobs.len(),
                            started.elapsed().as_secs_f64()
                        );
                    }
                }
            });
        }
    });
    let mut out = Vec::new();
    let mut errors = Vec::new();
    for slot in slots.into_inner().expect("verrou") {
        match slot.expect("groupe exécuté") {
            Ok(r) => out.extend(r),
            Err(e) => errors.push(e),
        }
    }
    if errors.is_empty() {
        Ok(out)
    } else {
        Err(errors)
    }
}

fn hex(h: Sha256) -> String {
    h.finalize().iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

pub fn digest(recs: &[Rec]) -> String {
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
    hex(h)
}

pub fn digest_mid(mids: &[MidRec], years: &[YearRec]) -> String {
    let mut h = Sha256::new();
    for r in mids {
        h.update((r.obj as u64).to_le_bytes());
        h.update(r.lo.to_bits().to_le_bytes());
        h.update(r.mid.to_bits().to_le_bytes());
        h.update(r.gap_m.to_bits().to_le_bytes());
    }
    for r in years {
        h.update((r.obj as u64).to_le_bytes());
        h.update(r.lo.to_bits().to_le_bytes());
        h.update(r.gap_m.to_bits().to_le_bytes());
    }
    hex(h)
}

/// Statistiques du retard `DT` (R1) appliqué par [`apply_delay`].
#[derive(Default, Debug)]
pub struct DelayStats {
    pub objects: usize,
    pub pairs: usize,
    pub with_neighbours: usize,
    pub conic_fallback: usize,
}

/// `TOL-39` avec le retard de dégazage `DT` (R1, D59) : pour chaque paire d'un objet à `DT` non nul, recalcule la
/// borne avec `r_min` = plus petite de `r(t)` et de `r(t - DT)` sur l'intervalle. `r(t - DT)` se lit sur les `r_min` des
/// intervalles voisins du même objet qui recouvrent la fenêtre `[lo - DT, hi - DT]` ; sans recouvrement complet (bord de
/// la plage, voisin absent), la plus petite distance de la conique héliocentrique osculatrice à l'état stocké du bord
/// de la paire (6 h d'échantillon) s'y ajoute. La borne n'est jamais plus serrée qu'avec `r(t)` seul.
pub fn apply_delay(
    root: &DataRoot,
    ds: &DataSet,
    index: &TestMassIndex,
    jobs: &[&Job],
    recs: &mut [Rec],
) -> Result<DelayStats, String> {
    let mut stats = DelayStats::default();
    // Intervalles avant relevés des objets à retard : (lo, hi, r_min en m).
    let mut chains: BTreeMap<usize, Vec<(f64, f64, f64)>> = BTreeMap::new();
    for r in recs.iter().filter(|r| !r.backward && !r.r_min_au.is_nan()) {
        if index.entries[r.obj]
            .non_gravitational
            .and_then(|n| tol39_common::delay_d(&n))
            .is_some()
        {
            chains
                .entry(r.obj)
                .or_default()
                .push((r.lo, r.hi, r.r_min_au * AU_M));
        }
    }
    stats.objects = chains.len();
    if chains.is_empty() {
        return Ok(stats);
    }
    for pairs in chains.values_mut() {
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    }
    // États de bord des paires de ces objets (pour le repli par la conique).
    let mut edges: HashMap<(usize, u64, u64), (StateVector, StateVector)> = HashMap::new();
    for job in jobs {
        for m in &job.members {
            if chains.contains_key(&m.obj) {
                edges.insert((m.obj, job.lo.to_bits(), job.hi.to_bits()), (m.from, m.to));
            }
        }
    }
    let mut delayed: HashMap<(usize, u64, u64), f64> = HashMap::new();
    for rec in recs.iter_mut() {
        let Some(pairs) = chains.get(&rec.obj) else {
            continue;
        };
        let entry = &index.entries[rec.obj];
        let n = entry.non_gravitational.expect("paramètres");
        let delay_d = tol39_common::delay_d(&n).expect("retard");
        let key = (rec.obj, rec.lo.to_bits(), rec.hi.to_bits());
        let delayed_m = if let Some(d) = delayed.get(&key) {
            *d
        } else {
            stats.pairs += 1;
            let mut best = tol39_common::delayed_r_min_m(delay_d, rec.lo, rec.hi, pairs);
            if tol39_common::window_covered(delay_d, rec.lo, rec.hi, pairs) {
                stats.with_neighbours += 1;
            } else {
                stats.conic_fallback += 1;
                let (from, to) = edges[&key];
                // Fenêtre antérieure (DT > 0) : conique depuis le début de la paire ; postérieure : depuis la fin.
                let (t_edge, state) = if delay_d > 0.0 {
                    (rec.lo, from)
                } else {
                    (rec.hi, to)
                };
                let c = tol39_common::conic_delayed_r_min_m(
                    root, ds, delay_d, t_edge, state, rec.lo, rec.hi,
                )?;
                best = Some(best.map_or(c, |b| b.min(c)));
            }
            let d = best.unwrap_or(f64::INFINITY);
            delayed.insert(key, d);
            d
        };
        let own_m = rec.r_min_au * AU_M;
        let r_eff = tol39_common::effective_r_min_m(own_m, Some(delayed_m));
        let dt_d = (rec.hi - rec.lo) / DAY_S;
        let bound = tol39_common::bound_m(&n, r_eff, dt_d)
            .map_err(|e| format!("{} : {e}", entry.designation))?;
        rec.bound_m = rec.bound_m.max(bound);
    }
    Ok(stats)
}

pub fn quantile(sorted: &[f64], q: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * q).round() as usize]
}

/// `(médiane, p99, p99,9, max)` d'une série.
pub fn distribution(values: &mut [f64]) -> (f64, f64, f64, f64) {
    assert!(
        values.iter().all(|v| v.is_finite()),
        "série contenant une valeur non finie"
    );
    values.sort_by(f64::total_cmp);
    (
        quantile(values, 0.5),
        quantile(values, 0.99),
        quantile(values, 0.999),
        values[values.len() - 1],
    )
}

pub fn describe(index: &TestMassIndex, r: &Rec) -> String {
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

pub fn write_exceedances(path: &std::ffi::OsStr, index: &TestMassIndex, over: &[&Rec]) {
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
    std::fs::write(path, csv).expect("écriture du CSV de dépassements");
}

/// Lot 1b d'E1.2, CA-114 (b) : rejouer les tolérances de masses-tests AVEC le J2 terrestre actif (D113). Variable
/// d'environnement `PANDORA_J2_EARTH=1` : les modèles de produit et de référence de ces contrôles prennent le champ zonal de
/// la Terre seule (J2 de `constantes.md`, pôle IAU, rayon d'application de lunes § 5.2), sur la scène d'E1.1 (14 corps). Sans
/// elle, rien ne change (E1.1, bit à bit).
pub fn j2_earth_zonal() -> Option<Arc<ZonalField>> {
    static CELL: std::sync::OnceLock<Option<Arc<ZonalField>>> = std::sync::OnceLock::new();
    CELL.get_or_init(build_j2_earth_zonal).clone()
}

fn build_j2_earth_zonal() -> Option<Arc<ZonalField>> {
    if std::env::var_os("PANDORA_J2_EARTH").is_none_or(|v| v != "1") {
        return None;
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = pandora_data::locate_root(Some(&dir), std::path::Path::new(".")).expect("racine");
    let full = pandora_data::load(&root).expect("jeu de données d'E1.2");
    let e11 = pandora_data::load_e11_scene(&root).expect("scène d'E1.1");
    let earth: Vec<_> = pandora_data::oblate::oblate_bodies(&full)
        .expect("corps aplatis")
        .into_iter()
        .filter(|b| b.horizons_id == "399")
        .collect();
    assert_eq!(earth.len(), 1, "la Terre est aplatie");
    let ids: Vec<_> = e11.bodies.iter().map(|b| b.id).collect();
    pandora_world::zonal::zonal_field_for_ids(&ids, &earth).expect("champ zonal")
}

/// Un modèle de massif auquel on impose le champ zonal du lot 1b (`PANDORA_J2_EARTH`) ; sans champ, il transmet l'original.
pub struct Tuned<'a> {
    inner: &'a dyn MassiveExtension,
    zonal: Option<Arc<ZonalField>>,
}

impl MassiveExtension for Tuned<'_> {
    fn extend(
        &self,
        node_tdb_s: f64,
        massive: &mut pandora_sim::State,
    ) -> Result<(), pandora_world::WorldError> {
        self.inner.extend(node_tdb_s, massive)
    }
    fn resync_interval_d(&self) -> f64 {
        self.inner.resync_interval_d()
    }
    fn zonal(&self) -> Option<Arc<ZonalField>> {
        self.zonal.clone()
    }
}

/// `inner` avec le J2 terrestre si `PANDORA_J2_EARTH=1`.
pub fn tuned(inner: &dyn MassiveExtension) -> Tuned<'_> {
    Tuned {
        inner,
        zonal: j2_earth_zonal(),
    }
}

/// Le modèle du produit (14 corps, sans recalage) avec le J2 terrestre si `PANDORA_J2_EARTH=1`.
pub fn product_model() -> Tuned<'static> {
    tuned(&ProductModel)
}
