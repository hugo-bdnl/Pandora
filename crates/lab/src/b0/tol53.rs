//! Rejeu de `TOL-53` sur la scène E1.2 (D110, evenements-corps-massifs.md § 6.3) : masses-tests après un événement massif,
//! règle `dt_max` D61 appliquée à l'état global seul, contre une référence de pas plus fin, à + 20 ans.
//!
//! Quatre familles de cas : (1) les 21 événements du global, (2) événements sur un membre, (3) masses-tests proches
//! d'un système, (4) dissolution de Jupiter avec Callisto à 1,02 `v_esc`. Les jobs (cas, phase) sont indépendants et
//! tournent en parallèle sur des fils du banc ; chaque job est lui-même déterministe.

use std::fmt::Write as _;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use pandora_sim::State;
use pandora_sim::constants::JULIAN_YEAR_S;

use super::data::{Scene, T0_TDB_S};
use super::population::tol53_population;
use super::region::{Region, RegionOptions};
use super::systems::SystemBuild;

/// Diagnostic (`--e11`) : rejeu sur la scène d'E1.1 (sans sous-systèmes, sans P-B) pour isoler l'effet d'E1.2.
static E11_DIAGNOSTIC: AtomicBool = AtomicBool::new(false);

const DAY: f64 = 86_400.0;
const TOL53_M: f64 = 40.0;
const T_E_OFFSET_S: f64 = 137.3 * DAY;
const HORIZON_S: f64 = 20.0 * JULIAN_YEAR_S;

/// Événement appliqué au global à `t_e`.
#[derive(Debug, Clone)]
enum Event {
    None,
    /// GM du corps `index` multiplié par `factor` (0 : retrait).
    Scale {
        body: &'static str,
        factor: f64,
    },
    /// GM du barycentre d'un système modifié du GM d'un membre : `factor` x GM(membre).
    Member {
        system: &'static str,
        naif: u32,
        factor: f64,
    },
    /// Dissolution de Jupiter, Callisto portée à 1,02 `v_esc`.
    DissolveJupiter,
}

#[derive(Debug, Clone)]
struct Case {
    family: u8,
    label: String,
    event: Event,
    /// Pas entre phases (j).
    step_days: f64,
    /// Phases comparées (spec : 8 phases sans contact).
    phases: Vec<usize>,
    /// Valeurs de `dt_max` attendues (j) ; vide : pas d'attendu (consigné seulement).
    expected_days: Vec<f64>,
    /// Hors du domaine de `TOL-53` : présenté, sans verdict.
    out_of_domain: bool,
}

fn scale(body: &'static str, factor: f64, label: &str, step_days: f64, expected: &[f64]) -> Case {
    Case {
        family: 1,
        label: label.to_owned(),
        event: Event::Scale { body, factor },
        step_days,
        phases: (0..8).collect(),
        expected_days: expected.to_vec(),
        out_of_domain: false,
    }
}

fn cases() -> Vec<Case> {
    let mut v = vec![Case {
        family: 1,
        label: "Témoin (aucun événement)".to_owned(),
        event: Event::None,
        step_days: 3.415,
        phases: (0..8).collect(),
        expected_days: vec![32.0],
        out_of_domain: false,
    }];
    for (body, label) in [
        ("Mercury", "Retrait de Mercure"),
        ("Jupiter", "Retrait de Jupiter"),
        ("Earth", "Retrait de la Terre"),
        ("Moon", "Retrait de la Lune"),
        ("Sun", "Retrait du Soleil"),
    ] {
        let step = if body == "Earth" || body == "Moon" {
            3.415
        } else {
            11.0
        };
        v.push(scale(body, 0.0, label, step, &[32.0]));
    }
    v.push(scale("Jupiter", 10.0, "Jupiter x 10", 11.0, &[32.0]));
    v.push(scale("Sun", 0.75, "Soleil x 0,75", 11.0, &[32.0]));
    v.push(scale("Sun", 1.25, "Soleil x 1,25", 11.0, &[16.0]));
    v.push(scale("Sun", 1.5, "Soleil x 1,5", 11.0, &[8.0]));
    let mut s175 = scale("Sun", 1.75, "Soleil x 1,75", 11.0, &[8.0, 4.0]);
    s175.phases = vec![0, 1, 2, 3, 4, 5, 7, 8];
    v.push(s175);
    let mut s2 = scale("Sun", 2.0, "Soleil x 2", 11.0, &[4.0]);
    s2.phases = vec![1, 2, 3, 4, 5, 6, 8, 9];
    v.push(s2);
    v.push(scale("Mercury", 100.0, "Mercure x 100", 11.0, &[16.0]));
    v.push(scale("Mercury", 1000.0, "Mercure x 1000", 11.0, &[8.0]));
    v.push(scale("Moon", 10.0, "Lune x 10", 3.415, &[16.0]));
    v.push(scale("Moon", 30.0, "Lune x 30", 3.415, &[16.0, 8.0]));
    v.push(scale("Moon", 81.0, "Lune x 81", 3.415, &[4.0]));
    v.push(scale("Earth", 2.0, "Terre x 2", 3.415, &[8.0]));
    v.push(scale("Moon", 300.0, "Lune x 300", 3.415, &[1.0, 0.5]));
    v.push(scale("Moon", 1000.0, "Lune x 1000", 3.415, &[0.125]));
    let mut s10 = scale("Sun", 10.0, "Soleil x 10 (hors domaine)", 11.0, &[0.25]);
    s10.out_of_domain = true;
    s10.phases = vec![0, 1]; // « non balayé » (TOL-53, domaine) : deux phases, présentées sans verdict
    v.push(s10);
    for (system, naif, factor, label) in [
        ("Jupiter", 501, 10.0, "Io x 10"),
        ("Saturne", 606, 10.0, "Titan x 10"),
        ("Pluton", 901, 0.0, "Charon retiré"),
        ("Jupiter", 504, 0.1, "Callisto x 0,1"),
    ] {
        v.push(Case {
            family: 2,
            label: label.to_owned(),
            event: Event::Member {
                system,
                naif,
                factor,
            },
            step_days: 11.0,
            phases: (0..8).collect(),
            expected_days: vec![32.0],
            out_of_domain: false,
        });
    }
    v.push(Case {
        family: 4,
        label: "Dissolution de Jupiter, Callisto à 1,02 v_esc".to_owned(),
        event: Event::DissolveJupiter,
        step_days: 11.0,
        phases: (0..8).collect(),
        expected_days: vec![], // règle exacte sur S' par phase (implémentation indépendante),
        out_of_domain: false,
    });
    v
}

fn body_index(scene: &Scene, name: &str) -> Result<usize, String> {
    scene
        .bodies
        .iter()
        .position(|b| b.name.eq_ignore_ascii_case(name))
        .ok_or_else(|| {
            let names: Vec<_> = scene.bodies.iter().map(|b| b.name.as_str()).collect();
            format!("corps {name} absent de la scène : {names:?}")
        })
}

fn system_build<'a>(builds: &'a [SystemBuild], name: &str) -> Result<&'a SystemBuild, String> {
    builds
        .iter()
        .find(|b| b.source.name.eq_ignore_ascii_case(name))
        .ok_or_else(|| format!("système {name} absent"))
}

/// Résultat d'un job : `dt_max` de la règle (j), pire écart (m), sous-pas par an et par masse-test (règle).
#[derive(Debug, Clone, Copy)]
struct JobResult {
    dt_rule_days: f64,
    dt_ref_days: f64,
    worst_m: f64,
    substeps_per_year_per_mass: f64,
    /// `dt_max` exact de la règle D61 sur `S'` par une implémentation indépendante (j) ; NaN : pas d'attendu par phase.
    expected_days: f64,
    /// Écart du produit (référence) à la vérité « membres toujours vus » au pas de la référence (m) ; NaN : non calculé.
    truth_m: f64,
}

/// Applique l'événement à l'état global (dans `rebuild`), renvoie les systèmes à dissoudre.
fn apply(
    event: &Event,
    scene: &Scene,
    builds: &[SystemBuild],
    state: &mut State,
    dissolved_base: usize,
) -> Result<(), String> {
    match event {
        Event::None => {}
        Event::Scale { body, factor } => {
            let i = body_index(scene, body)?;
            state.bodies[i].gm_m3_per_s2 *= factor;
        }
        Event::Member {
            system,
            naif,
            factor,
        } => {
            let b = system_build(builds, system)?;
            let m = b
                .source
                .members
                .iter()
                .position(|(n, _)| n == naif)
                .ok_or("membre inconnu")?;
            let gm_member = b.init.gm_m3_per_s2[m + 1];
            state.bodies[b.source.global_index].gm_m3_per_s2 += (factor - 1.0) * gm_member;
        }
        Event::DissolveJupiter => {
            let b = system_build(builds, "Jupiter")?;
            let m = b
                .source
                .members
                .iter()
                .position(|(n, _)| *n == 504)
                .ok_or("Callisto absente")?;
            let planet = b.source.global_index;
            let c = dissolved_base + m;
            let mu: f64 = b.init.gm_m3_per_s2[0] + b.init.gm_m3_per_s2[m + 1];
            let rel_x: [f64; 3] = std::array::from_fn(|k| {
                state.bodies[c].position_m[k] - state.bodies[planet].position_m[k]
            });
            let rel_v: [f64; 3] = std::array::from_fn(|k| {
                state.bodies[c].velocity_m_per_s[k] - state.bodies[planet].velocity_m_per_s[k]
            });
            let r = (rel_x[0] * rel_x[0] + rel_x[1] * rel_x[1] + rel_x[2] * rel_x[2]).sqrt();
            let v = (rel_v[0] * rel_v[0] + rel_v[1] * rel_v[1] + rel_v[2] * rel_v[2]).sqrt();
            let k = 1.02 * (2.0 * mu / r).sqrt() / v;
            for (a, rv) in rel_v.iter().enumerate() {
                state.bodies[c].velocity_m_per_s[a] =
                    state.bodies[planet].velocity_m_per_s[a] + k * rv;
            }
        }
    }
    Ok(())
}

/// Résultat d'une exécution : positions finales, `dt_max` (j), sous-pas par an et par masse-test, saut sur l'ulp.
type RunOutcome = (Vec<[f64; 3]>, f64, f64, f64, Option<f64>);

/// Une exécution : région neuve, coupe exacte à `t_e`, événement, + 20 ans, coupe exacte. États `(x, v)` finaux.
fn run_once(
    scene: &Scene,
    builds: &[SystemBuild],
    masses: &(Vec<[f64; 3]>, Vec<[f64; 3]>),
    case: &Case,
    t_e: f64,
    dt_override_s: Option<f64>,
) -> Result<RunOutcome, String> {
    // Diagnostic `PANDORA_B0_DIAG=nopb` : P-B ne montre jamais les membres (`R_PB` = 1 m).
    let nopb: Vec<SystemBuild>;
    let diag = std::env::var("PANDORA_B0_DIAG").unwrap_or_default();
    let builds = if diag == "nopb" || diag == "always" {
        nopb = builds
            .iter()
            .cloned()
            .map(|mut b| {
                // `always` : P-B voit toujours les membres (`R_PB` infini), sans bascule : isole l'erreur de bascule.
                b.pb.r_pb_m = if diag == "always" { 1.0e30 } else { 1.0 };
                b
            })
            .collect();
        &nopb[..]
    } else {
        builds
    };
    let mut region = Region::new(
        scene,
        builds,
        masses,
        RegionOptions {
            subsystems: !E11_DIAGNOSTIC.load(Ordering::Relaxed),
            threads: 1,
            prune: true,
        },
    )?;
    region.advance_to(t_e - 40.0 * DAY)?;
    region.cut_to(t_e)?;
    region.set_dt_max_override_s(dt_override_s);
    // Référence : chaque sous-pas plafonné à 1 j ou au quart du plafond de la règle (`dt_max`, `dt_in`) (D118).
    region.set_inner_cap_scale(dt_override_s.map(|_| 0.25).or_else(|| {
        std::env::var("PANDORA_B0_INNER_SCALE")
            .ok()
            .and_then(|v| v.parse().ok())
    }));
    let base = region.global_state_at(t_e)?.bodies.len();
    // Un événement sur le GM d'un système change aussi celui de ses membres vus par les masses-tests (cohérence de `mu_S`).
    match &case.event {
        Event::Scale { body, factor } => {
            let i = body_index(scene, body)?;
            if builds.iter().any(|b| b.source.global_index == i) {
                region.scale_pb_gm(i, None, *factor);
            }
        }
        Event::Member {
            system,
            naif,
            factor,
        } => {
            let b = system_build(builds, system)?;
            let m = b
                .source
                .members
                .iter()
                .position(|(n, _)| n == naif)
                .ok_or("membre inconnu")?;
            region.scale_pb_gm(b.source.global_index, Some(m + 1), *factor);
        }
        _ => {}
    }
    let dissolve: Vec<usize> = if matches!(case.event, Event::DissolveJupiter) {
        vec![system_build(builds, "Jupiter")?.source.global_index]
    } else {
        Vec::new()
    };
    let mut failure = None;
    let mut expected = None;
    let report = region.rebuild(
        t_e,
        |state| {
            if let Err(e) = apply(&case.event, scene, builds, state, base) {
                failure = Some(e);
            }
            if matches!(case.event, Event::DissolveJupiter) {
                expected = Some(independent_dt_max_days(&state.bodies));
            }
        },
        &dissolve,
    )?;
    if let Some(e) = failure {
        return Err(e);
    }
    region.advance_to(t_e + HORIZON_S - 40.0 * DAY)?;
    region.cut_to(t_e + HORIZON_S)?;
    let stats = region.propagator().stats();
    let n = region.propagator().len();
    let positions = (0..n)
        .map(|i| region.propagator().validated_state(i).0)
        .collect();
    let per_mass = stats.steps as f64 / (HORIZON_S / JULIAN_YEAR_S) / n as f64;
    Ok((
        positions,
        report.dt_max_days,
        per_mass,
        report.max_jump_over_half_ulp,
        expected,
    ))
}

/// `dt_max` de la règle D61 (evenements-corps-massifs.md § 6.3) sur l'état massif `bodies`, en jours : implémentation
/// INDÉPENDANTE de `pandora_sim::testmass::dt_max` (formules du document, `powf` du système), primaire = corps 0.
fn independent_dt_max_days(bodies: &[pandora_sim::BodyState]) -> f64 {
    const AU: f64 = 149_597_870_700.0;
    let osc = |i: usize, k: usize| -> Option<(f64, f64, f64)> {
        let r: [f64; 3] =
            std::array::from_fn(|c| bodies[k].position_m[c] - bodies[i].position_m[c]);
        let v: [f64; 3] =
            std::array::from_fn(|c| bodies[k].velocity_m_per_s[c] - bodies[i].velocity_m_per_s[c]);
        let mu = bodies[i].gm_m3_per_s2 + bodies[k].gm_m3_per_s2;
        let d = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt();
        let eps = 0.5 * (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]) - mu / d;
        if eps.is_nan() || eps >= 0.0 {
            return None;
        }
        let h = [
            r[1] * v[2] - r[2] * v[1],
            r[2] * v[0] - r[0] * v[2],
            r[0] * v[1] - r[1] * v[0],
        ];
        let h2 = h[0] * h[0] + h[1] * h[1] + h[2] * h[2];
        let a = -mu / (2.0 * eps);
        let e = (1.0 + 2.0 * eps * h2 / (mu * mu)).max(0.0).sqrt();
        Some((a, e, std::f64::consts::TAU * (a.powi(3) / mu).sqrt()))
    };
    let f = |e: f64| (((1.0 - e).max(0.0)) / (1.0 - 0.2056)).powf(1.5).min(1.0);
    let mut best = 32.0 * DAY;
    for j in 1..bodies.len() {
        if bodies[j].gm_m3_per_s2 <= 0.0 {
            continue;
        }
        if let Some((a, e, p)) = osc(0, j) {
            let amp = bodies[j].gm_m3_per_s2 / bodies[0].gm_m3_per_s2 * a;
            if amp > 1000.0 {
                best = best.min(p / 2.7 * (10_000.0 / amp).powf(1.0 / 8.5).min(1.0) * f(e));
            }
        }
    }
    for i in 1..bodies.len() {
        for k in (i + 1)..bodies.len() {
            let (gi, gk) = (bodies[i].gm_m3_per_s2, bodies[k].gm_m3_per_s2);
            if gi <= 0.0 || gk <= 0.0 {
                continue;
            }
            if let Some((a, e, p)) = osc(i, k) {
                let mu = gi + gk;
                let xi = gi * gk / (mu * mu) * a * (a / AU).powi(4);
                best = best.min(p / 2.7 * f(e) * (10.0 / xi).powf(1.0 / 8.5));
            }
        }
    }
    let mut d = 32.0 * DAY;
    while d > best && d > 32.0 * DAY / 32_768.0 {
        d *= 0.5;
    }
    d / DAY
}

/// Cas pour lesquels le rapport donne « produit contre vérité » (informatif, sans seuil).
fn wants_truth(case: &Case) -> bool {
    matches!(
        case.label.as_str(),
        "Témoin (aucun événement)" | "Soleil x 1,5" | "Soleil x 1,75" | "Soleil x 2"
    )
}

/// Systèmes qui voient toujours leurs membres (`R_PB` infini : poids 1 partout) : la « vérité » du modèle.
fn always_builds(builds: &[SystemBuild]) -> Vec<SystemBuild> {
    builds
        .iter()
        .cloned()
        .map(|mut b| {
            b.pb.r_pb_m = 1.0e30;
            b
        })
        .collect()
}

fn max_distance(a: &[[f64; 3]], b: &[[f64; 3]]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(a, b)| {
            let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
        })
        .fold(0.0, f64::max)
}

fn run_job(
    scene: &Scene,
    builds: &[SystemBuild],
    masses: &(Vec<[f64; 3]>, Vec<[f64; 3]>),
    case: &Case,
    phase: usize,
) -> Result<JobResult, String> {
    let t_e = T0_TDB_S + T_E_OFFSET_S + phase as f64 * case.step_days * DAY;
    let (rule_pos, dt_rule_days, per_mass, _, expected) =
        run_once(scene, builds, masses, case, t_e, None)?;
    let ref_s = (DAY).min(dt_rule_days * DAY / 4.0);
    let (ref_pos, _, _, _, _) = run_once(scene, builds, masses, case, t_e, Some(ref_s))?;
    let errors: Vec<f64> = rule_pos
        .iter()
        .zip(&ref_pos)
        .map(|(a, b)| {
            let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
        })
        .collect();
    let worst_m = errors.iter().copied().fold(0.0, f64::max);
    if std::env::var("PANDORA_B0_DIAG").is_ok_and(|v| v == "worst") {
        let (k, _) = errors
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap_or((0, &0.0));
        eprintln!(
            "diag {} phase {phase} : pire masse {k} ({worst_m:.2} m)",
            case.label
        );
    }
    let truth_m = if wants_truth(case) {
        let always = always_builds(builds);
        let (truth_pos, _, _, _, _) = run_once(scene, &always, masses, case, t_e, Some(ref_s))?;
        max_distance(&ref_pos, &truth_pos)
    } else {
        f64::NAN
    };
    Ok(JobResult {
        truth_m,
        dt_rule_days,
        dt_ref_days: ref_s / DAY,
        expected_days: expected.unwrap_or(f64::NAN),
        worst_m,
        substeps_per_year_per_mass: per_mass,
    })
}

/// Cas 3 : quatre masses-tests à 0,5 et 1,5 `R_PB` de Jupiter et de Saturne, sans événement, règle contre référence 1 j,
/// puis P-B contre « membres toujours vus » (`R_PB` infini, `TOL-72`).
fn proximity(scene: &Scene, builds: &[SystemBuild]) -> Result<String, String> {
    let mut xs = Vec::new();
    let mut vs = Vec::new();
    for name in ["Jupiter", "Saturne"] {
        let b = system_build(builds, name)?;
        let bary = &scene.bodies[b.source.global_index];
        for f in [0.5, 1.5] {
            let d = f * b.pb.r_pb_m;
            let speed = (b.mu_system_m3_per_s2 / d).sqrt();
            // Direction : vers le Soleil ; vitesse relative circulaire, perpendiculaire au rayon et à z.
            let r = bary.position_m;
            let rn = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt();
            let e = [-r[0] / rn, -r[1] / rn, -r[2] / rn];
            let t = [-e[1], e[0], 0.0];
            let tn = (t[0] * t[0] + t[1] * t[1]).sqrt();
            xs.push(std::array::from_fn(|k| bary.position_m[k] + d * e[k]));
            vs.push(std::array::from_fn(|k| {
                bary.velocity_m_per_s[k] + speed * t[k] / tn
            }));
        }
    }
    let masses = (xs, vs);
    let case = Case {
        family: 3,
        label: "proximité".to_owned(),
        event: Event::None,
        step_days: 0.0,
        phases: vec![0],
        expected_days: vec![32.0],
        out_of_domain: false,
    };
    let t_e = T0_TDB_S + T_E_OFFSET_S;
    let (rule, dt_rule, per_mass, _, _) = run_once(scene, builds, &masses, &case, t_e, None)?;
    let (refp, _, _, _, _) = run_once(scene, builds, &masses, &case, t_e, Some(DAY))?;
    // Conditionnement du cas : la référence de 1 j contre une référence de 0,25 j (écart de convergence de la référence).
    let (fine, _, _, _, _) = run_once(scene, builds, &masses, &case, t_e, Some(DAY / 4.0))?;
    let mut always = builds.to_vec();
    for b in &mut always {
        b.pb.r_pb_m = 1.0e30;
    }
    let (seen, _, _, _, _) = run_once(scene, &always, &masses, &case, t_e, Some(DAY))?;
    let dist = |a: &[f64; 3], b: &[f64; 3]| {
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    };
    let mut s = String::new();
    let _ = writeln!(
        s,
        "| Masse-test | Écart règle contre référence 1 j (m) | Écart référence 1 j contre 0,25 j (m) | Écart P-B contre membres toujours vus, tous deux à 1 j (m, information) | Seuil TOL-53 | Verdict |\n|---|---|---|---|---|---|"
    );
    let names = [
        "Jupiter 0,5 R_PB",
        "Jupiter 1,5 R_PB",
        "Saturne 0,5 R_PB",
        "Saturne 1,5 R_PB",
    ];
    let mut ok = true;
    for (i, name) in names.iter().enumerate() {
        let e_ref = dist(&rule[i], &refp[i]);
        let e_seen = dist(&refp[i], &seen[i]);
        let e_conv = dist(&refp[i], &fine[i]);
        let pass = e_ref <= TOL53_M;
        ok &= pass;
        let _ = writeln!(
            s,
            "| {name} | {e_ref:.3} | {e_conv:.3} | {e_seen:.3} | <= 40 m | {} |",
            if pass { "PASS" } else { "FAIL" }
        );
    }
    let _ = writeln!(
        s,
        "\n`dt_max` de la règle : {dt_rule} j (attendu 32) ; sous-pas par an et par masse-test : {per_mass:.1}. Verdict du cas 3 : {}.",
        if ok && dt_rule == 32.0 {
            "PASS"
        } else {
            "FAIL"
        }
    );
    Ok(s)
}

/// Partie du rejeu à exécuter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Part {
    /// Tout : les 200 jobs puis le cas 3.
    All,
    /// Les 200 jobs des familles 1, 2 et 4.
    Jobs,
    /// Le cas 3 seul (masses-tests proches d'un système).
    Proximity,
}

/// Journal des jobs terminés : une ligne par job, relue avec `--resume` (une panne tardive ne perd plus les jobs).
struct JobLog {
    path: std::path::PathBuf,
    done: std::collections::BTreeMap<String, JobResult>,
}

impl JobLog {
    fn key(case: &Case, phase: usize) -> String {
        format!("{}|{phase}", case.label)
    }

    fn open(path: std::path::PathBuf, resume: bool) -> Self {
        let mut done = std::collections::BTreeMap::new();
        if resume && let Ok(text) = std::fs::read_to_string(&path) {
            for line in text.lines() {
                let f: Vec<&str> = line.split(';').collect();
                if let [k, a, b, c, d, e, g] = f[..]
                    && let (Ok(a), Ok(b), Ok(c), Ok(d), Ok(e), Ok(g)) = (
                        a.parse(),
                        b.parse(),
                        c.parse(),
                        d.parse(),
                        e.parse(),
                        g.parse(),
                    )
                {
                    done.insert(
                        k.to_owned(),
                        JobResult {
                            dt_rule_days: a,
                            dt_ref_days: b,
                            worst_m: c,
                            substeps_per_year_per_mass: d,
                            expected_days: e,
                            truth_m: g,
                        },
                    );
                }
            }
        } else if !resume {
            let _ = std::fs::write(&path, "");
        }
        Self { path, done }
    }

    fn append(&self, key: &str, r: &JobResult) {
        use std::io::Write as _;
        // `{:?}` : représentation exacte aller-retour des f64.
        let line = format!(
            "{key};{:?};{:?};{:?};{:?};{:?};{:?}\n",
            r.dt_rule_days,
            r.dt_ref_days,
            r.worst_m,
            r.substeps_per_year_per_mass,
            r.expected_days,
            r.truth_m
        );
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
        {
            let _ = f.write_all(line.as_bytes());
        }
    }
}

/// Options du rejeu : fils, partie, journal des jobs, reprise, filtre de cas, diagnostic E1.1.
#[derive(Debug, Clone)]
pub struct Tol53Options {
    pub workers: usize,
    pub part: Part,
    pub log_path: std::path::PathBuf,
    pub resume: bool,
    pub only: Option<String>,
    pub e11: bool,
}

/// Rapport complet du rejeu : tableaux et verdict. `log_path` : journal des jobs ; `resume` le relit.
///
/// # Errors
/// Échec d'une exécution.
pub fn tol53_report(
    scene: &Scene,
    builds: &[SystemBuild],
    options: &Tol53Options,
) -> Result<(String, bool), String> {
    let Tol53Options {
        workers,
        part,
        log_path,
        resume,
        only,
        e11,
    } = options.clone();
    let only = only.as_deref();
    E11_DIAGNOSTIC.store(e11, Ordering::Relaxed);
    if part == Part::Proximity {
        let near = proximity(scene, builds)?;
        let ok = !near.contains("FAIL");
        return Ok((
            format!(
                "### Cas 3 : masses-tests proches d'un système

{near}
"
            ),
            ok,
        ));
    }
    let masses = tol53_population(&scene.bodies[0]);
    let list: Vec<Case> = cases()
        .into_iter()
        // Hors domaine (Soleil x 10) : « non balayé » (TOL-53) ; planètes en plongée, mémoire non bornée (une exécution
        // a épuisé 9,6 Gio) : rejoué seulement sur demande (`--case`).
        .filter(|c| only.map_or(!c.out_of_domain, |o| c.label.contains(o)))
        .collect();
    if list.is_empty() {
        return Err("aucun cas ne correspond à --case".into());
    }
    let jobs: Vec<(usize, usize)> = list
        .iter()
        .enumerate()
        .flat_map(|(c, case)| case.phases.iter().map(move |&p| (c, p)))
        .collect();
    let log = Mutex::new(JobLog::open(log_path, resume));
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<Option<Result<JobResult, String>>>> = Mutex::new(vec![None; jobs.len()]);
    std::thread::scope(|scope| {
        for _ in 0..workers.max(1) {
            scope.spawn(|| {
                loop {
                    let k = next.fetch_add(1, Ordering::SeqCst);
                    let Some(&(c, p)) = jobs.get(k) else { break };
                    let key = JobLog::key(&list[c], p);
                    let cached = log.lock().ok().and_then(|l| l.done.get(&key).copied());
                    let r = if let Some(r) = cached {
                        Ok(r)
                    } else {
                        let r = run_job(scene, builds, &masses, &list[c], p);
                        if let (Ok(r), Ok(l)) = (&r, log.lock()) {
                            l.append(&key, r);
                        }
                        r
                    };
                    eprintln!("job {}/{} : {} phase {p}", k + 1, jobs.len(), list[c].label);
                    if let Ok(mut g) = results.lock() {
                        g[k] = Some(r);
                    }
                }
            });
        }
    });
    let results = results.into_inner().map_err(|e| e.to_string())?;
    let mut s = String::new();
    let _ = writeln!(
        s,
        "| Famille | Cas | `dt_max` de la règle (j, selon la phase) | `dt_max` attendu (j) | Référence (j) | Pire écart à + 20 ans (m) | Sous-pas par an et par masse-test | Seuil | Verdict | Produit contre vérité (m, information) |\n|---|---|---|---|---|---|---|---|---|---|"
    );
    let mut all_ok = true;
    for (c, case) in list.iter().enumerate() {
        let mut rows = Vec::new();
        let mut failure = None;
        for (k, &(cc, _)) in jobs.iter().enumerate() {
            if cc == c {
                match results[k].clone().ok_or("job manquant")? {
                    Ok(r) => rows.push(r),
                    Err(e) if case.out_of_domain => failure = Some(e),
                    Err(e) => return Err(format!("{} : {e}", case.label)),
                }
            }
        }
        if let Some(e) = failure {
            let _ = writeln!(
                s,
                "| {} | {} | - | {} | - | - | - | - | information (hors domaine) : intégration impossible ({e}) |",
                case.family,
                case.label,
                case.expected_days
                    .iter()
                    .map(|x| format!("{x}"))
                    .collect::<Vec<_>>()
                    .join(" ; "),
            );
            continue;
        }
        let mut rules: Vec<f64> = rows.iter().map(|r| r.dt_rule_days).collect();
        rules.sort_by(f64::total_cmp);
        rules.dedup();
        let mut refs: Vec<f64> = rows.iter().map(|r| r.dt_ref_days).collect();
        refs.sort_by(f64::total_cmp);
        refs.dedup();
        let worst = rows.iter().map(|r| r.worst_m).fold(0.0, f64::max);
        let steps: Vec<f64> = rows.iter().map(|r| r.substeps_per_year_per_mass).collect();
        let (lo, hi) = (
            steps.iter().copied().fold(f64::INFINITY, f64::min),
            steps.iter().copied().fold(0.0, f64::max),
        );
        let dt_ok = if rows.iter().any(|r| !r.expected_days.is_nan()) {
            rows.iter()
                .all(|r| r.expected_days.is_nan() || r.dt_rule_days == r.expected_days)
        } else {
            case.expected_days.is_empty() || rules.iter().all(|r| case.expected_days.contains(r))
        };
        let err_ok = worst <= TOL53_M;
        let truth = rows
            .iter()
            .map(|r| r.truth_m)
            .filter(|t| !t.is_nan())
            .fold(f64::NAN, f64::max);
        let truth_cell = if truth.is_nan() {
            "-".to_owned()
        } else {
            format!("{truth:.1}")
        };
        let verdict = if case.out_of_domain {
            "information (hors domaine)"
        } else if dt_ok && err_ok {
            "PASS"
        } else {
            all_ok = false;
            "FAIL"
        };
        let fmt = |v: &[f64]| {
            v.iter()
                .map(|x| format!("{x}"))
                .collect::<Vec<_>>()
                .join(" ; ")
        };
        let _ = writeln!(
            s,
            "| {} | {} | {} | {} | {} | {worst:.3} | {lo:.1} - {hi:.1} | <= 40 m | {verdict} | {truth_cell} |",
            case.family,
            case.label,
            fmt(&rules),
            if case.expected_days.is_empty() {
                "règle exacte sur S' (par phase)".to_owned()
            } else {
                fmt(&case.expected_days)
            },
            fmt(&refs),
        );
    }
    if part == Part::Jobs {
        let verdict = if all_ok { "PASS" } else { "FAIL" };
        return Ok((
            format!(
                "{s}
Verdict des familles 1, 2 et 4 : {verdict}
"
            ),
            all_ok,
        ));
    }
    let near = proximity(scene, builds)?;
    all_ok &= !near.contains("FAIL");
    if only.is_none() {
        s.push_str(
            "
Soleil x 10 (hors domaine de TOL-53, « non balayé », `--case \"Soleil x 10\"`) : non rejoué par défaut ; les planètes plongent, l'intégration de référence échoue (état non fini) ou épuise la mémoire (9,6 Gio demandés).
",
        );
    }
    let text = format!(
        "{s}\n### Cas 3 : masses-tests proches d'un système\n\n{near}\nVerdict D110 (cas 1, 2, 4 et 3) : {}\n",
        if all_ok { "PASS" } else { "FAIL" }
    );
    Ok((text, all_ok))
}

#[cfg(test)]
mod tests {
    use super::super::data::{default_data_root, load_horizons, load_scene};
    use super::super::systems::build_all;
    use super::*;

    #[test]
    fn the_replay_covers_202_jobs_and_every_case_has_an_expectation() {
        let list = cases();
        let jobs: usize = list.iter().map(|c| c.phases.len()).sum();
        assert_eq!(jobs, 202, "21 cas du global, 4 membres, 1 dissolution");
        assert!(list.iter().any(|c| c.out_of_domain));
        assert!(
            list.iter()
                .all(|c| !c.expected_days.is_empty() || c.family == 4)
        );
        assert_eq!(list.iter().filter(|c| c.out_of_domain).count(), 1);
    }

    #[test]
    fn events_change_the_global_gm_as_specified() {
        let scene = load_scene(&default_data_root()).unwrap();
        let builds = build_all(&load_horizons().unwrap()).unwrap();
        let mut state = scene.state(&[]);
        let jup = body_index(&scene, "Jupiter").unwrap();
        let gm0 = state.bodies[jup].gm_m3_per_s2;
        apply(
            &Event::Scale {
                body: "Jupiter",
                factor: 0.0,
            },
            &scene,
            &builds,
            &mut state,
            0,
        )
        .unwrap();
        assert_eq!(state.bodies[jup].gm_m3_per_s2, 0.0);
        // Io x 10 ajoute 9 GM(Io) au barycentre jovien.
        let mut state = scene.state(&[]);
        let b = system_build(&builds, "Jupiter").unwrap();
        let bary = b.source.global_index;
        let before = state.bodies[bary].gm_m3_per_s2;
        apply(
            &Event::Member {
                system: "Jupiter",
                naif: 501,
                factor: 10.0,
            },
            &scene,
            &builds,
            &mut state,
            0,
        )
        .unwrap();
        let io = b
            .source
            .members
            .iter()
            .position(|(n, _)| *n == 501)
            .unwrap();
        let expected = before + 9.0 * b.init.gm_m3_per_s2[io + 1];
        assert!((state.bodies[bary].gm_m3_per_s2 - expected).abs() <= 1e-9 * expected);
        assert!(gm0 > 0.0 && body_index(&scene, "Inconnu").is_err());
    }
}
