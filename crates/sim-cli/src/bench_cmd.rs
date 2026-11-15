//! Sous-commande `bench` (lot P1, CA-23 / ENF-08) : la même scène intégrée avec le noyau `per-target` pour chaque
//! nombre de fils demandé (défaut 1, 2, 3, 6), hachages D7 des états finaux comparés (`pandora-bench/1`).
//!
//! Le code de sortie est 1 si les hachages diffèrent : c'est une violation de D4 (résultat dépendant du nombre de
//! fils), jamais un résultat de mesure. Écart au contrat de mesure (D5) : `crates/lab/tests/static_rules.rs`
//! interdit toute horloge (`Instant`, `SystemTime`) dans `sim-cli` ; la sortie ne contient donc pas de durée. Le
//! temps de chaque configuration se mesure à l'extérieur (le harnais chronomètre un processus par nombre de fils :
//! `pandora-sim bench --threads N`) ou avec le test `parallel_kernel::ca23_speedup_*` de `sim`, qui chronomètre
//! dans le processus de test. Demande d'évolution : exempter ce seul fichier de la règle, comme
//! `world/src/host.rs`, pour que `bench` écrive lui-même `wallS` et l'accélération.

use std::path::PathBuf;
use std::process::ExitCode;

use pandora_sim::constants::{DEFAULT_EPS, JULIAN_YEAR_S};
use pandora_sim::{
    ForceKernel, ForceModel, Ias15, Ias15Config, Integrator, SimError, state_hash, to_hex,
};
use serde_json::{Value, json};

use crate::args::{OnOff, eps_in_range, positive_finite, positive_int};
use crate::report::{GIT_COMMIT, build_profile, write_json};
use crate::scene_file::{self, SceneFile};

/// Nombres de fils de CA-23.
const DEFAULT_THREADS: [usize; 4] = [1, 2, 3, 6];

#[derive(Debug, clap::Args)]
pub struct Args {
    /// Scène JSON (par exemple la scène `bench`, 300 corps).
    #[arg(long)]
    pub scene: PathBuf,
    /// Durée, années juliennes (CA-23 : 10 ans).
    #[arg(long, default_value_t = 10.0, value_parser = positive_finite)]
    pub years: f64,
    /// Tolérance du critère de pas, dans [1e-16 ; 1e-3].
    #[arg(long, default_value_t = DEFAULT_EPS, value_parser = eps_in_range)]
    pub eps: f64,
    /// Terme 1PN solaire (défaut : on).
    #[arg(long, value_enum)]
    pub pn: Option<OnOff>,
    /// Nombres de fils, séparés par des virgules (sans doublon).
    #[arg(long, value_delimiter = ',', default_values_t = DEFAULT_THREADS, value_parser = positive_int::<usize>)]
    pub threads: Vec<usize>,
    /// Ajoute une exécution du noyau `pairwise` (séquentiel) dont le hachage doit aussi être identique.
    #[arg(long)]
    pub pairwise_reference: bool,
    /// Écrit le rapport dans ce fichier au lieu de la sortie standard.
    #[arg(long)]
    pub out: Option<PathBuf>,
}

impl Args {
    /// Contrôle inter-arguments (refus explicite, code 2) : pas de nombre de fils en double.
    pub fn validate(&self) -> Result<(), String> {
        for (i, n) in self.threads.iter().enumerate() {
            if self.threads[..i].contains(n) {
                return Err(format!("--threads : `{n}` apparaît deux fois"));
            }
        }
        Ok(())
    }
}

/// Point d'entrée : code 0, 1 (erreur d'exécution, ou hachages différents) ou 2 (usage).
pub fn run(args: Args) -> ExitCode {
    if let Err(message) = args.validate() {
        eprintln!("erreur d'usage : {message}");
        return ExitCode::from(2);
    }
    let scene = match scene_file::load(&args.scene) {
        Ok(scene) => scene,
        Err(message) => {
            eprintln!("erreur : {message}");
            return ExitCode::from(1);
        }
    };
    if args.pn.is_none_or(OnOff::enabled)
        && let Err(message) = scene.require_massive_primary()
    {
        eprintln!("erreur d'usage : {message}");
        return ExitCode::from(2);
    }
    let outcome = bench(&args, &scene);
    match outcome {
        Ok((report, identical)) => {
            let written = match &args.out {
                Some(path) => write_json(path, &report),
                None => {
                    println!("{report}");
                    Ok(())
                }
            };
            if let Err(message) = written {
                eprintln!("erreur : {message}");
                return ExitCode::from(1);
            }
            if identical {
                ExitCode::SUCCESS
            } else {
                eprintln!("erreur : hachages D7 différents selon le nombre de fils (D4 violé)");
                ExitCode::from(1)
            }
        }
        Err(message) => {
            eprintln!("erreur : {message}");
            ExitCode::from(1)
        }
    }
}

/// Une exécution : état final après `years` années de pas naturels.
struct Outcome {
    threads: usize,
    steps: u64,
    t_tdb_s: f64,
    sha256: String,
}

fn integrate(
    scene: &SceneFile,
    config: Ias15Config,
    model: ForceModel,
    t_end_tdb_s: f64,
) -> Result<Outcome, SimError> {
    let mut it = Ias15::new(config)?;
    it.reset(&scene.state, model)?;
    it.advance_past(t_end_tdb_s)?;
    let state = it.state();
    Ok(Outcome {
        threads: it.effective_threads(),
        steps: it.accepted_step_count(),
        t_tdb_s: state.t_tdb_s,
        sha256: to_hex(state_hash(&state)),
    })
}

fn run_value(o: &Outcome, requested_threads: usize) -> Value {
    json!({
        "threads": requested_threads,
        "effectiveThreads": o.threads,
        "stepCount": o.steps,
        "tTdbS": o.t_tdb_s,
        "stateSha256": o.sha256,
    })
}

/// Exécute le banc et construit le rapport ; le booléen est vrai si tous les hachages sont identiques.
fn bench(args: &Args, scene: &SceneFile) -> Result<(Value, bool), String> {
    let t_end = scene.state.t_tdb_s + args.years * JULIAN_YEAR_S;
    if t_end <= scene.state.t_tdb_s {
        return Err(format!(
            "--years {} est nul après arrondi au temps TDB",
            args.years
        ));
    }
    let solar_1pn = args.pn.is_none_or(OnOff::enabled);
    let per_target = ForceModel {
        kernel: ForceKernel::PerTarget,
        solar_1pn,
    };
    let sim_err = |e: SimError| e.to_string();
    let mut runs = Vec::new();
    let mut hashes = Vec::new();
    for &threads in &args.threads {
        let config = Ias15Config {
            eps: args.eps,
            threads,
            ..Ias15Config::default()
        };
        let o = integrate(scene, config, per_target, t_end).map_err(sim_err)?;
        runs.push(run_value(&o, threads));
        hashes.push(o.sha256);
    }
    let mut pairwise = Value::Null;
    if args.pairwise_reference {
        let model = ForceModel {
            kernel: ForceKernel::Pairwise,
            solar_1pn,
        };
        let config = Ias15Config {
            eps: args.eps,
            threads: 1,
            ..Ias15Config::default()
        };
        let o = integrate(scene, config, model, t_end).map_err(sim_err)?;
        pairwise = json!({"stepCount": o.steps, "stateSha256": o.sha256});
        hashes.push(o.sha256);
    }
    let identical = hashes.windows(2).all(|w| w[0] == w[1]);
    Ok((
        json!({
            "schema": "pandora-bench/1",
            "variant": "rs",
            "build": build_profile(),
            "gitCommit": GIT_COMMIT,
            "scene": scene.name,
            "bodies": scene.state.bodies.len(),
            "years": args.years,
            "eps": args.eps,
            "pn": if solar_1pn { "on" } else { "off" },
            "kernel": "per-target",
            "runs": runs,
            "pairwise": pairwise,
            "hashesIdentical": identical,
            "timing": "externe : aucune horloge dans sim-cli (D5)",
        }),
        identical,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCENE: &str = r#"{"formatVersion":1,"name":"mini","epochTdbS":0,"primaryIndex":0,"bodies":[
        {"id":"sun","name":"Sun","gmM3PerS2":1.32712440041279e20,"radiusM":7e8,"positionM":[0,0,0],"velocityMPerS":[0,0,0]},
        {"id":"earth","name":"Earth","gmM3PerS2":3.986004418e14,"radiusM":6.4e6,"positionM":[1.495978707e11,0,0],"velocityMPerS":[0,29784.7,0]},
        {"id":"mars","name":"Mars","gmM3PerS2":4.2828e13,"radiusM":3.4e6,"positionM":[0,2.279e11,0],"velocityMPerS":[-24130,0,0]},
        {"id":"venus","name":"Venus","gmM3PerS2":3.2486e14,"radiusM":6.0e6,"positionM":[-1.08e11,0,0],"velocityMPerS":[0,-35020,0]}]}"#;

    fn args(years: f64, threads: Vec<usize>) -> Args {
        Args {
            scene: PathBuf::new(),
            years,
            eps: DEFAULT_EPS,
            pn: None,
            threads,
            pairwise_reference: false,
            out: None,
        }
    }

    #[test]
    fn hashes_are_identical_for_1_2_3_6_threads_and_equal_the_pairwise_reference() {
        let scene = scene_file::parse(SCENE).expect("scène");
        let mut a = args(1.5, vec![1, 2, 3, 6]);
        a.pairwise_reference = true;
        let (report, identical) = bench(&a, &scene).expect("banc");
        assert!(identical);
        assert_eq!(report["hashesIdentical"], true);
        let runs = report["runs"].as_array().expect("runs");
        assert_eq!(runs.len(), 4);
        let first = &runs[0]["stateSha256"];
        for (run, threads) in runs.iter().zip([1, 2, 3, 6]) {
            assert_eq!(&run["stateSha256"], first, "{threads} fil(s)");
            assert_eq!(run["effectiveThreads"], threads);
            assert_eq!(run["stepCount"], runs[0]["stepCount"]);
        }
        assert_eq!(&report["pairwise"]["stateSha256"], first);
        assert_eq!(report["schema"], "pandora-bench/1");
        assert_eq!(report["kernel"], "per-target");
    }

    #[test]
    fn the_report_changes_with_the_physics_but_not_with_the_thread_count() {
        let scene = scene_file::parse(SCENE).expect("scène");
        let hash = |a: &Args| bench(a, &scene).expect("banc").0["runs"][0]["stateSha256"].clone();
        let one = hash(&args(1.0, vec![1]));
        assert_eq!(one, hash(&args(1.0, vec![4])));
        assert_ne!(one, hash(&args(2.0, vec![1])), "durée");
        let mut no_pn = args(1.0, vec![1]);
        no_pn.pn = Some(OnOff::Off);
        assert_ne!(one, hash(&no_pn), "1PN");
    }

    #[test]
    fn duplicate_thread_counts_are_usage_errors() {
        assert!(args(1.0, vec![1, 2, 1]).validate().is_err());
        assert!(args(1.0, vec![1, 2, 3, 6]).validate().is_ok());
    }

    #[test]
    fn a_duration_that_vanishes_after_tdb_rounding_is_an_error() {
        let scene = scene_file::parse(&SCENE.replace("\"epochTdbS\":0", "\"epochTdbS\":820497600"))
            .expect("scène");
        assert!(bench(&args(1e-15, vec![1]), &scene).is_err());
    }
}
