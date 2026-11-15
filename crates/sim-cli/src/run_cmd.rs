//! Sous-commande `run` (spec 002 § 4.2) : intègre une scène et écrit les états (`pandora-state/1`).
//! Lot P1, porté du prototype (`feat/proto-departage`).
//!
//! Échantillonnage : à chaque instant demandé, l'état est la SORTIE DENSE du pas naturel qui contient l'instant ;
//! la suite de pas n'est jamais coupée (pas de `step_to`), comme la référence TS. `--slices n` et
//! `--snapshot-at-years` ne font donc que découper la boucle d'avance : l'état final est identique (CA-15).
//!
//! Valeurs par défaut (écho dans la sortie, donc non silencieuses) : `--pn on`, `--kernel pairwise`,
//! `--threads 1` (la référence TS est 1PN, `pairwise`, 1 fil). `--sample-years` absent : aucun échantillon
//! intermédiaire (`samples` vide), seul `final` est écrit. `--threads` > 1 exige `--kernel per-target` (sinon refus,
//! code 2) ; l'état est bit-identique pour tout nombre de fils.
//!
//! Écart au prototype (D5, aucune horloge dans `sim-cli`) : la sortie ne porte plus `integrationWallS` ni
//! `yearsPerS` ; le temps d'exécution se mesure à l'extérieur du binaire.

use std::path::PathBuf;
use std::process::ExitCode;

use pandora_sim::constants::{DEFAULT_EPS, JULIAN_YEAR_S};
use pandora_sim::{ForceKernel, ForceModel, Ias15, Ias15Config, Integrator, SimError};
use serde_json::{Value, json};

use crate::args::{KernelArg, OnOff, eps_in_range, positive_finite, positive_int};
use crate::report::{GIT_COMMIT, build_profile, state_value, write_json};
use crate::scene_file::{self, SceneFile};

/// Nombre maximal d'échantillons d'une exécution (borne la mémoire de la sortie) ; au-delà, refus (code 2).
pub const RUN_MAX_SAMPLES: f64 = 1_000_000.0;

/// Nombre maximal de valeurs corps × états écrites (échantillons + état final) ; au-delà, refus (code 2). Borne la
/// mémoire de la sortie (de l'ordre de 300 octets par corps et par état en JSON).
pub const RUN_MAX_BODY_STATES: f64 = 2_000_000.0;

/// Durée maximale d'une exécution, années juliennes (au-delà, le temps f64 n'a plus de sens).
pub const RUN_MAX_YEARS: f64 = 1_000_000.0;

/// Tolérance relative sur le rapport durée / pas d'échantillonnage (absorbe l'arrondi de la division).
const RATIO_TOLERANCE: f64 = 1e-9;

#[derive(Debug, clap::Args)]
pub struct Args {
    /// Scène JSON (format `r1-massive.json`).
    #[arg(long)]
    pub scene: PathBuf,
    /// Durée, années juliennes.
    #[arg(long, value_parser = positive_finite)]
    pub years: f64,
    /// Tolérance du critère de pas, dans [1e-16 ; 1e-3].
    #[arg(long, default_value_t = DEFAULT_EPS, value_parser = eps_in_range)]
    pub eps: f64,
    /// Terme 1PN solaire (défaut : on).
    #[arg(long, value_enum)]
    pub pn: Option<OnOff>,
    /// Noyau de force (défaut : pairwise).
    #[arg(long, value_enum)]
    pub kernel: Option<KernelArg>,
    /// Fils du noyau per-target (défaut : 1).
    #[arg(long, value_parser = positive_int::<usize>)]
    pub threads: Option<usize>,
    /// Un échantillon tous les `sample-years` années.
    #[arg(long, value_parser = positive_finite)]
    pub sample_years: Option<f64>,
    /// Découpe la boucle d'avance en `slices` tranches (ne change pas l'état final).
    #[arg(long, value_parser = positive_int::<u32>)]
    pub slices: Option<u32>,
    /// Reprend un snapshot à cet instant dans une instance neuve (ne change pas l'état final).
    #[arg(long, value_parser = positive_finite)]
    pub snapshot_at_years: Option<f64>,
    #[arg(long)]
    pub out: PathBuf,
}

/// Échec de `run` : arguments inacceptables (code 2) ou erreur d'exécution (code 1).
#[derive(Debug)]
pub enum RunError {
    /// Arguments invalides, refusés explicitement (par exemple une durée nulle après arrondi au temps TDB).
    Usage(String),
    /// Erreur d'exécution (E/S, scène invalide, échec numérique).
    Runtime(String),
}

impl From<SimError> for RunError {
    fn from(e: SimError) -> Self {
        Self::Runtime(e.to_string())
    }
}

/// Point d'entrée de la sous-commande : code 0, 1 (exécution) ou 2 (usage).
pub fn run(args: Args) -> ExitCode {
    match execute(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(RunError::Usage(message)) => {
            eprintln!("erreur d'usage : {message}");
            ExitCode::from(2)
        }
        Err(RunError::Runtime(message)) => {
            eprintln!("erreur : {message}");
            ExitCode::from(1)
        }
    }
}

fn execute(args: &Args) -> Result<(), RunError> {
    args.validate().map_err(RunError::Usage)?;
    let scene = scene_file::load(&args.scene).map_err(RunError::Runtime)?;
    let report = build_report(args, &scene)?;
    write_json(&args.out, &report).map_err(RunError::Runtime)
}

impl Args {
    /// Contrôles inter-arguments (refus explicite, code 2).
    pub fn validate(&self) -> Result<(), String> {
        if self.years > RUN_MAX_YEARS {
            return Err(format!("--years dépasse {RUN_MAX_YEARS} ans"));
        }
        if let Some(s) = self.snapshot_at_years
            && s >= self.years
        {
            return Err("--snapshot-at-years doit être strictement inférieur à --years".into());
        }
        if let Some(step) = self.sample_years
            && self.years / step > RUN_MAX_SAMPLES
        {
            return Err(format!("plus de {RUN_MAX_SAMPLES} échantillons demandés"));
        }
        if self.slices.is_some_and(|s| f64::from(s) > RUN_MAX_SAMPLES) {
            return Err(format!("--slices dépasse {RUN_MAX_SAMPLES}"));
        }
        Ok(())
    }

    /// Taille de la sortie : (échantillons + état initial + état final) × corps borné (refus, code 2).
    pub fn check_output_size(&self, bodies: usize) -> Result<(), String> {
        let samples = self
            .sample_years
            .map_or(0.0, |step| (self.years / step).floor() + 1.0);
        let states = samples + 1.0;
        if states * bodies as f64 > RUN_MAX_BODY_STATES {
            return Err(format!(
                "{states} états × {bodies} corps dépassent {RUN_MAX_BODY_STATES} valeurs de sortie"
            ));
        }
        Ok(())
    }

    fn force_model(&self) -> ForceModel {
        ForceModel {
            kernel: self.kernel.map_or(ForceKernel::Pairwise, KernelArg::kernel),
            solar_1pn: self.pn.is_none_or(OnOff::enabled),
        }
    }
}

/// Un événement de la boucle d'avance.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Boundary {
    Slice,
    Snapshot,
}

/// Bornes intermédiaires (tranches et snapshot) strictement avant `t_end`, triées par instant.
fn boundaries(args: &Args, t0: f64, t_end: f64) -> Vec<(f64, Boundary)> {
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

/// Instants d'échantillonnage `t0 + (k * sample_years) * année julienne`, k = 1..=k_max avec
/// `k_max = floor(years / sample_years)` à l'arrondi près : le dernier échantillon tombe exactement sur `t_end`
/// quand `years` est un multiple du pas à l'arrondi près, et aucun échantillon ne dépasse `t_end`.
fn sample_times(args: &Args, t0: f64, t_end: f64) -> Vec<f64> {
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

/// Le runtime de l'échantillonnage : l'intégrateur et ses tampons de sortie dense.
struct Sampler<'a> {
    ids: &'a [String],
    pos: Vec<[f64; 3]>,
    vel: Vec<[f64; 3]>,
}

impl Sampler<'_> {
    /// État à `t` par sortie dense du dernier pas, au format `pandora-state/1`.
    fn capture(&mut self, it: &Ias15, t: f64) -> Result<Value, SimError> {
        it.dense_output_into(t, &mut self.pos, &mut self.vel)?;
        let mut state = it.state();
        state.t_tdb_s = t;
        for (i, b) in state.bodies.iter_mut().enumerate() {
            b.position_m = self.pos[i];
            b.velocity_m_per_s = self.vel[i];
        }
        Ok(state_value(self.ids, &state, it.accepted_step_count()))
    }
}

/// Intègre et construit le rapport JSON.
fn build_report(args: &Args, scene: &SceneFile) -> Result<Value, RunError> {
    let threads = args.threads.unwrap_or(1);
    let model = args.force_model();
    if threads > 1 && model.kernel != ForceKernel::PerTarget {
        return Err(RunError::Usage(format!(
            "--threads {threads} exige --kernel per-target (le noyau pairwise est séquentiel)"
        )));
    }
    args.check_output_size(scene.state.bodies.len())
        .map_err(RunError::Usage)?;
    if model.solar_1pn {
        scene.require_massive_primary().map_err(RunError::Usage)?;
    }
    let config = Ias15Config {
        eps: args.eps,
        threads,
        ..Ias15Config::default()
    };
    let mut it = Ias15::new(config)?;
    it.reset(&scene.state, model)?;
    let t0 = scene.state.t_tdb_s;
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
    let n = scene.state.bodies.len();
    let samples_at = sample_times(args, t0, t_end);
    let mut bounds = boundaries(args, t0, t_end).into_iter().peekable();
    let mut sampler = Sampler {
        ids: &scene.ids,
        pos: vec![[0.0; 3]; n],
        vel: vec![[0.0; 3]; n],
    };

    // `samples` : l'instant initial puis un échantillon par instant demandé (vide sans --sample-years).
    let mut samples = Vec::new();
    if args.sample_years.is_some() {
        samples.push(state_value(&scene.ids, &scene.state, 0));
    }
    let mut targets: Vec<(f64, bool)> = samples_at.iter().map(|t| (*t, true)).collect();
    if samples_at.last() != Some(&t_end) {
        targets.push((t_end, false));
    }
    let mut final_state = Value::Null;
    for (target, is_sample) in targets {
        while let Some(&(t_b, kind)) = bounds.peek() {
            if t_b >= target {
                break;
            }
            bounds.next();
            it.advance_past(t_b)?;
            if kind == Boundary::Snapshot {
                // CA-15 : reprise d'un snapshot à mi-parcours dans une instance neuve ; le résultat doit être identique.
                let snapshot = it.snapshot();
                it = Ias15::new(config)?;
                it.restore(&snapshot);
            }
        }
        it.advance_past(target)?;
        final_state = sampler.capture(&it, target)?;
        if is_sample {
            samples.push(final_state.clone());
        }
    }

    let steps = it.accepted_step_count();
    let iterations = it.iteration_count();
    Ok(json!({
        "schema": "pandora-state/1",
        "variant": "rs",
        "build": build_profile(),
        "gitCommit": GIT_COMMIT,
        "scene": scene.name,
        "eps": it.config().eps,
        "pn": if model.solar_1pn { "on" } else { "off" },
        "kernel": KernelArg::label(model.kernel),
        "threads": it.effective_threads(),
        "years": args.years,
        "samples": samples,
        "final": final_state,
        "stepCount": steps,
        "meanIterations": if steps > 0 { iterations as f64 / steps as f64 } else { 0.0 },
        "iterationCount": iterations,
        "rejectionCount": it.rejection_count(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCENE: &str = r#"{"formatVersion":1,"name":"mini","epochTdbS":0,"primaryIndex":0,"bodies":[
        {"id":"sun","name":"Sun","gmM3PerS2":1.32712440041279e20,"radiusM":7e8,"positionM":[0,0,0],"velocityMPerS":[0,0,0]},
        {"id":"earth","name":"Earth","gmM3PerS2":3.986004418e14,"radiusM":6.4e6,"positionM":[1.495978707e11,0,0],"velocityMPerS":[0,29784.7,0]},
        {"id":"mars","name":"Mars","gmM3PerS2":4.2828e13,"radiusM":3.4e6,"positionM":[0,2.279e11,0],"velocityMPerS":[-24130,0,0]}]}"#;

    fn args(years: f64) -> Args {
        Args {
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

    fn scene() -> SceneFile {
        scene_file::parse(SCENE).expect("scène de test")
    }

    fn final_sha(a: &Args) -> String {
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
        assert!(r.get("integrationWallS").is_none(), "aucune horloge (D5)");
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
        let scene = scene_file::parse(&SCENE.replace("\"epochTdbS\":0", "\"epochTdbS\":820497600"))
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
    fn inter_argument_limits_are_usage_errors() {
        assert!(args(RUN_MAX_YEARS * 2.0).validate().is_err());
        let mut snap = args(1.0);
        snap.snapshot_at_years = Some(1.0);
        assert!(snap.validate().is_err());
        let mut many = args(100.0);
        many.sample_years = Some(1e-9);
        assert!(many.validate().is_err());
        assert!(args(1.0).validate().is_ok());
    }

    #[test]
    fn output_size_and_slices_are_bounded() {
        let mut many = args(1000.0);
        many.sample_years = Some(1.0);
        assert!(many.check_output_size(3).is_ok());
        assert!(many.check_output_size(3000).is_err(), "samples × corps");
        assert!(
            args(1.0).check_output_size(2_000_001).is_err(),
            "état final seul, trop de corps"
        );
        let mut slices = args(1.0);
        slices.slices = Some(1_000_001);
        assert!(slices.validate().is_err());
        slices.slices = Some(1_000_000);
        assert!(slices.validate().is_ok());
    }

    #[test]
    fn a_massless_primary_with_the_1pn_is_a_usage_error_but_not_without() {
        let massless =
            scene_file::parse(&SCENE.replacen("1.32712440041279e20", "0", 1)).expect("scène");
        let err = build_report(&args(1.0), &massless);
        assert!(
            matches!(&err, Err(RunError::Usage(m)) if m.contains("--pn off")),
            "{err:?}"
        );
        let mut off = args(1.0);
        off.pn = Some(OnOff::Off);
        assert!(build_report(&off, &massless).is_ok());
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
