//! Sous-commande `run` (spec 002 § 4.2) : intègre une scène et écrit les états (`pandora-state/1`).
//!
//! Échantillonnage : à chaque instant demandé, l'état est la SORTIE DENSE du pas naturel qui contient l'instant ;
//! la suite de pas n'est jamais coupée (pas de `step_to`), comme la référence TS (`gen-reference.ts`). `--slices n`
//! et `--snapshot-at-years` ne font donc que découper la boucle d'avance : l'état final est identique (CA-15).
//!
//! Valeurs par défaut (écho dans la sortie, donc non silencieuses) : `--pn on`, `--kernel pairwise`,
//! `--threads 1` (la référence TS est 1PN, `pairwise`, 1 fil). `--sample-years` absent : aucun échantillon
//! intermédiaire (`samples` vide), seul `final` est écrit. `--threads` > 1 exige `--kernel per-target` (sinon refus, code 2) ; l'état est bit-identique pour tout nombre de fils.

use std::io::BufWriter;
use std::time::Instant;

use pandora_sim::constants::JULIAN_YEAR_S;
use pandora_sim::{
    ForceKernel, Ias15, Ias15Config, Scene, SimError, State, load_scene, state_hash, to_hex,
};
use serde_json::{Value, json};

use crate::args::{KernelArg, OnOff, RunArgs};

const GIT_COMMIT: &str = env!("PANDORA_GIT_COMMIT");

/// Échec de `run` : arguments inacceptables (code 2) ou erreur d'exécution (code 1).
#[derive(Debug)]
pub enum RunError {
    /// Arguments invalides, refusés explicitement (par exemple une durée nulle après arrondi au temps TDB).
    Usage(String),
    /// Erreur d'exécution (E/S, scène invalide, échec numérique).
    Runtime(String),
}

impl From<String> for RunError {
    fn from(message: String) -> Self {
        Self::Runtime(message)
    }
}

/// Écrit la sortie `pandora-state/1` dans `--out`.
pub fn execute(args: &RunArgs) -> Result<(), RunError> {
    let scene = load_scene(&args.scene).map_err(|e| RunError::Runtime(e.to_string()))?;
    let report = build_report(args, &scene)?;
    let file = std::fs::File::create(&args.out)
        .map_err(|e| RunError::Runtime(format!("création de `{}` : {e}", args.out.display())))?;
    serde_json::to_writer(BufWriter::new(file), &report)
        .map_err(|e| RunError::Runtime(format!("écriture de `{}` : {e}", args.out.display())))
}

fn state_value(state: &State, steps_so_far: u64) -> Value {
    json!({
        "tTdbS": state.t_tdb_s,
        "stepsSoFar": steps_so_far,
        "stateSha256": to_hex(state_hash(state)),
        "bodies": state.bodies.iter().map(|b| json!({
            "id": b.id,
            "positionM": b.position_m,
            "velocityMPerS": b.velocity_m_per_s,
        })).collect::<Vec<_>>(),
    })
}

/// Un événement de la boucle d'avance.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Boundary {
    Slice,
    Snapshot,
}

/// Bornes intermédiaires (tranches et snapshot) strictement avant `t_end`, triées par instant.
fn boundaries(args: &RunArgs, t0: f64, t_end: f64) -> Vec<(f64, Boundary)> {
    let mut out = Vec::new();
    if let Some(n) = args.slices {
        let span = t_end - t0;
        out.extend((1..n).map(|j| (t0 + span * (f64::from(j) / f64::from(n)), Boundary::Slice)));
    }
    if let Some(years) = args.snapshot_at_years {
        out.push((t0 + years * JULIAN_YEAR_S, Boundary::Snapshot));
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// Tolérance relative sur le rapport durée / pas d'échantillonnage (absorbe l'arrondi de la division).
const RATIO_TOLERANCE: f64 = 1e-9;

/// Instants d'échantillonnage `t0 + (k * sample_years) * année julienne`, k = 1..=k_max avec
/// `k_max = floor(years / sample_years)` à l'arrondi près : le dernier échantillon tombe exactement sur `t_end`
/// quand `years` est un multiple du pas à l'arrondi près, et aucun échantillon ne dépasse `t_end`.
fn sample_times(args: &RunArgs, t0: f64, t_end: f64) -> Vec<f64> {
    let Some(step) = args.sample_years else {
        return Vec::new();
    };
    let k_max = ((args.years / step) * (1.0 + RATIO_TOLERANCE)).floor() as u64;
    let on_the_end = (k_max as f64 * step - args.years).abs() <= RATIO_TOLERANCE * args.years;
    (1..=k_max)
        .map(|k| {
            if on_the_end && k == k_max {
                t_end
            } else {
                (t0 + (k as f64 * step) * JULIAN_YEAR_S).min(t_end)
            }
        })
        .collect()
}

fn config_of(args: &RunArgs) -> Result<Ias15Config, String> {
    let threads = args.threads.unwrap_or(1);
    let kernel = match args.kernel {
        Some(KernelArg::PerTarget) => ForceKernel::PerTarget,
        _ => ForceKernel::Pairwise,
    };
    if threads > 1 && kernel != ForceKernel::PerTarget {
        return Err(format!(
            "--threads {threads} exige --kernel per-target (le noyau pairwise est séquentiel)"
        ));
    }
    Ok(Ias15Config {
        eps: args.eps,
        pn: !matches!(args.pn, Some(OnOff::Off)),
        kernel,
        threads,
    })
}

fn sim_err(e: SimError) -> String {
    e.to_string()
}

/// Intègre et construit le rapport JSON.
fn build_report(args: &RunArgs, scene: &Scene) -> Result<Value, RunError> {
    let config = config_of(args).map_err(RunError::Usage)?;
    let mut it = Ias15::new(config).map_err(sim_err)?;
    it.reset(&scene.initial_state()).map_err(sim_err)?;
    let t0 = scene.epoch_tdb_s;
    let t_end = t0 + args.years * JULIAN_YEAR_S;
    // Durée ou pas d'échantillonnage nuls une fois arrondis au temps TDB : refus explicite (code 2).
    if t_end <= t0 {
        return Err(RunError::Usage(format!(
            "--years {} est nul après arrondi au temps TDB",
            args.years
        )));
    }
    if let Some(step) = args.sample_years
        && t0 + step * JULIAN_YEAR_S <= t0
    {
        return Err(RunError::Usage(format!(
            "--sample-years {step} est nul après arrondi au temps TDB"
        )));
    }
    let n = scene.bodies.len();
    let samples_at = sample_times(args, t0, t_end);
    let mut bounds = boundaries(args, t0, t_end).into_iter().peekable();
    let (mut pos, mut vel) = (vec![[0.0; 3]; n], vec![[0.0; 3]; n]);

    // `samples` : l'instant initial puis un échantillon par instant demandé (vide sans --sample-years).
    let mut samples = Vec::new();
    if args.sample_years.is_some() {
        samples.push(state_value(&scene.initial_state(), 0));
    }
    let capture =
        |it: &Ias15, t: f64, pos: &mut [[f64; 3]], vel: &mut [[f64; 3]]| -> Result<Value, String> {
            it.dense_output_into(t, pos, vel).map_err(sim_err)?;
            let mut state = it.state().map_err(sim_err)?;
            state.t_tdb_s = t;
            for (i, b) in state.bodies.iter_mut().enumerate() {
                b.position_m = pos[i];
                b.velocity_m_per_s = vel[i];
            }
            Ok(state_value(
                &state,
                it.accepted_step_count().map_err(sim_err)?,
            ))
        };

    let mut targets: Vec<(f64, bool)> = samples_at.iter().map(|t| (*t, true)).collect();
    if samples_at.last() != Some(&t_end) {
        targets.push((t_end, false));
    }
    let mut final_state = Value::Null;
    let wall = Instant::now();
    for (target, is_sample) in targets {
        while let Some(&(t_b, kind)) = bounds.peek() {
            if t_b >= target {
                break;
            }
            bounds.next();
            it.advance_past(t_b).map_err(sim_err)?;
            if kind == Boundary::Snapshot {
                // CA-15 : reprise d'un snapshot à mi-parcours dans une instance neuve ; le résultat doit être identique.
                let snapshot = it.snapshot().map_err(sim_err)?;
                it = Ias15::new(config).map_err(sim_err)?;
                it.restore(&snapshot);
            }
        }
        it.advance_past(target).map_err(sim_err)?;
        final_state = capture(&it, target, &mut pos, &mut vel)?;
        if is_sample {
            samples.push(final_state.clone());
        }
    }
    let integration_wall_s = wall.elapsed().as_secs_f64();

    let steps = it.accepted_step_count().map_err(sim_err)?;
    let iterations = it.iteration_count().map_err(sim_err)?;
    Ok(json!({
        "schema": "pandora-state/1",
        "variant": "rs",
        "build": if cfg!(debug_assertions) { "debug" } else { "release" },
        "gitCommit": GIT_COMMIT,
        "scene": scene.name,
        "eps": config.eps,
        "pn": if config.pn { "on" } else { "off" },
        "kernel": match config.kernel { ForceKernel::Pairwise => "pairwise", ForceKernel::PerTarget => "per-target" },
        "threads": it.effective_threads(),
        "years": args.years,
        "samples": samples,
        "final": final_state,
        "stepCount": steps,
        "meanIterations": if steps > 0 { iterations as f64 / steps as f64 } else { 0.0 },
        "iterationCount": iterations,
        "rejectionCount": it.rejection_count().map_err(sim_err)?,
        "integrationWallS": integration_wall_s,
        "yearsPerS": args.years / integration_wall_s,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    use pandora_sim::parse_scene;

    const SCENE: &str = r#"{"formatVersion":1,"name":"mini","epochTdbS":0,"primaryIndex":0,"bodies":[
        {"id":"sun","name":"Sun","gmM3PerS2":1.32712440041279e20,"radiusM":7e8,"positionM":[0,0,0],"velocityMPerS":[0,0,0]},
        {"id":"earth","name":"Earth","gmM3PerS2":3.986004418e14,"radiusM":6.4e6,"positionM":[1.495978707e11,0,0],"velocityMPerS":[0,29784.7,0]},
        {"id":"mars","name":"Mars","gmM3PerS2":4.2828e13,"radiusM":3.4e6,"positionM":[0,2.279e11,0],"velocityMPerS":[-24130,0,0]}]}"#;

    fn args(years: f64) -> RunArgs {
        RunArgs {
            scene: PathBuf::new(),
            years,
            eps: 1e-9,
            pn: None,
            kernel: None,
            threads: None,
            sample_years: None,
            slices: None,
            snapshot_at_years: None,
            out: PathBuf::new(),
        }
    }

    fn scene() -> Scene {
        parse_scene(SCENE).expect("scène de test")
    }

    fn final_sha(a: &RunArgs) -> String {
        let r = build_report(a, &scene()).expect("rapport");
        r["final"]["stateSha256"].as_str().expect("sha").to_string()
    }

    #[test]
    fn report_has_the_spec_fields() {
        let mut a = args(2.0);
        a.sample_years = Some(1.0);
        let r = build_report(&a, &scene()).expect("rapport");
        assert_eq!(r["schema"], "pandora-state/1");
        assert_eq!(r["variant"], "rs");
        assert_eq!(
            (r["pn"].as_str(), r["kernel"].as_str()),
            (Some("on"), Some("pairwise"))
        );
        assert_eq!(r["threads"], 1);
        let samples = r["samples"].as_array().expect("samples");
        assert_eq!(samples.len(), 3, "t0, +1 an, +2 ans");
        assert_eq!(samples[0]["stepsSoFar"], 0);
        assert_eq!(samples[2]["stateSha256"], r["final"]["stateSha256"]);
        assert_eq!(r["final"]["tTdbS"], 2.0 * JULIAN_YEAR_S);
        assert!(r["stepCount"].as_u64().expect("pas") > 0);
        assert!(r["integrationWallS"].as_f64().expect("t") > 0.0);
    }

    #[test]
    fn without_sample_years_samples_are_empty() {
        let r = build_report(&args(1.0), &scene()).expect("rapport");
        assert!(r["samples"].as_array().expect("samples").is_empty());
        assert!(r["final"]["bodies"].as_array().expect("corps").len() == 3);
    }

    #[test]
    fn slices_and_snapshot_do_not_change_the_final_state() {
        let reference = final_sha(&args(3.0));
        let mut sliced = args(3.0);
        sliced.slices = Some(500);
        assert_eq!(final_sha(&sliced), reference, "tranches");
        let mut snap = args(3.0);
        snap.snapshot_at_years = Some(1.37);
        assert_eq!(final_sha(&snap), reference, "snapshot à mi-parcours");
        let mut both = args(3.0);
        both.slices = Some(7);
        both.snapshot_at_years = Some(2.5);
        both.sample_years = Some(1.0);
        assert_eq!(
            final_sha(&both),
            reference,
            "tranches, snapshot et échantillons"
        );
    }

    #[test]
    fn per_target_kernel_gives_the_same_result_as_pairwise() {
        let mut a = args(2.0);
        a.kernel = Some(KernelArg::PerTarget);
        assert_eq!(final_sha(&a), final_sha(&args(2.0)));
    }

    #[test]
    fn per_target_threads_give_the_same_result_for_any_thread_count() {
        let reference = final_sha(&args(2.0));
        for threads in [1, 2, 3, 6] {
            let mut a = args(2.0);
            a.kernel = Some(KernelArg::PerTarget);
            a.threads = Some(threads);
            assert_eq!(final_sha(&a), reference, "{threads} fil(s)");
            let r = build_report(&a, &scene()).expect("rapport");
            assert_eq!(r["threads"], threads);
        }
    }

    #[test]
    fn pn_off_changes_the_result_and_pairwise_refuses_several_threads() {
        let mut off = args(2.0);
        off.pn = Some(OnOff::Off);
        assert_ne!(final_sha(&off), final_sha(&args(2.0)));
        let mut many = args(1.0);
        many.threads = Some(4);
        assert!(matches!(
            build_report(&many, &scene()),
            Err(RunError::Usage(_))
        ));
    }

    #[test]
    fn durations_that_vanish_after_tdb_rounding_are_usage_errors() {
        // Époque réaliste (2026) : à ~8e8 s, l'ulp du temps TDB vaut ~1e-7 s.
        let scene = parse_scene(&SCENE.replace("\"epochTdbS\":0", "\"epochTdbS\":820497600"))
            .expect("scène de test");
        let tiny_years = build_report(&args(1e-15), &scene);
        assert!(
            matches!(tiny_years, Err(RunError::Usage(_))),
            "{tiny_years:?}"
        );
        let mut tiny_step = args(1.0);
        tiny_step.sample_years = Some(1e-15);
        assert!(matches!(
            build_report(&tiny_step, &scene),
            Err(RunError::Usage(_))
        ));
    }

    #[test]
    fn last_sample_lands_on_the_end_despite_rounding() {
        let t_end = 0.3 * JULIAN_YEAR_S;
        let mut a = args(0.3);
        a.sample_years = Some(0.1);
        let times = sample_times(&a, 0.0, t_end);
        assert_eq!(times.len(), 3);
        assert_eq!(*times.last().expect("dernier"), t_end);
        assert!(times.iter().all(|t| *t <= t_end));
        let mut b = args(100.0);
        b.sample_years = Some(1.0);
        assert_eq!(sample_times(&b, 0.0, 100.0 * JULIAN_YEAR_S).len(), 100);
        // Pas qui ne divise pas la durée : pas d'échantillon au-delà, et le final reste hors de `samples`.
        let mut c = args(1.0);
        c.sample_years = Some(0.3);
        let times = sample_times(&c, 0.0, JULIAN_YEAR_S);
        assert_eq!(times.len(), 3);
        assert!(times.iter().all(|t| *t < JULIAN_YEAR_S));
        let r = build_report(&a, &scene()).expect("rapport");
        assert_eq!(r["samples"].as_array().expect("samples").len(), 4);
        assert_eq!(r["samples"][3]["stateSha256"], r["final"]["stateSha256"]);
    }

    #[test]
    fn boundaries_and_sample_times_are_ordered() {
        let mut a = args(10.0);
        a.slices = Some(4);
        a.snapshot_at_years = Some(3.0);
        a.sample_years = Some(2.5);
        let t_end = 10.0 * JULIAN_YEAR_S;
        let b = boundaries(&a, 0.0, t_end);
        assert_eq!(b.len(), 4, "3 tranches intermédiaires + le snapshot");
        assert!(b.windows(2).all(|w| w[0].0 <= w[1].0));
        let s = sample_times(&a, 0.0, t_end);
        assert_eq!(s.len(), 4);
        assert_eq!(*s.last().expect("dernier"), t_end);
    }
}
