//! Sous-commande `scenario` (lot P8c) : EF-31 en ligne de commande, comme `events` l'a fait pour P6.
//!
//! - `export` : monde à `t0`, toutes les entrées du script saisies à `t0` pour leur époque (ajout seul, jamais de
//!   rejeu), avance jusqu'à `t0 + present-days`, puis `World::to_scenario` et `write_file`. Sortie : le hachage D7 du
//!   monde exporté, pour le comparer à celui du rejeu.
//! - `run` : `read_file` (limites du produit, aucune clé de message, générateur de test, build courant), index du jeu
//!   désigné par le fichier (sans repli), `World::from_scenario`, avance jusqu'à `t0 + years` ; sortie = celle de
//!   `events` (`pandora-events/1`) plus `"warnings"` (clés i18n).
//! - `check` : `read_file` seul ; `{ "ok": true, "warnings" }` ou `{ "ok": false, "key", "args" }` et code 1.
//!
//! Les arguments sont validés avant toute construction du monde. Aucune horloge dans ce fichier (règle D5).

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use pandora_data::FIRST_RUNTIME_OBJECT_ID;
use pandora_data::testmasses::TestMassSet;
use pandora_scenario::{
    ImportError, ImportLimits, ImportWarning, Scenario, Settings, TestMassSetName, read_file,
    write_file,
};
use pandora_sim::constants::DAY_S;
use pandora_sim::to_hex;
use pandora_world::time::{
    SIM_MAX_TDB_S, T0_MAX_TDB_S, T0_MIN_TDB_S, check_sim_range_tdb_s, check_start_range_tdb_s,
};
use pandora_world::{ScenarioMeta, World, WorldError};
use serde_json::{Value, json};

use crate::args::positive_finite;
use crate::events_cmd::{
    Entry, RunHeader, TestMasses, bounded_threads, build_world, checked_end_tdb_s, finish,
    load_data, load_index, parse_script, report_value, reports_value, solar_build,
};
use crate::report::GIT_COMMIT;

/// Date de départ par défaut : 2026-01-01 00:00 TDB (celle du produit).
const DEFAULT_T0_TDB_S: f64 = 820_497_600.0;
/// Réglages écrits dans un fichier exporté par la CLI : 1PN actif, facteur 1, en pause (pas d'horloge ici).
const EXPORT_SETTINGS: Settings = Settings {
    solar_1pn: true,
    warp_s_per_s: 1.0,
    paused: true,
};

#[derive(Debug, clap::Args)]
pub struct Args {
    #[command(subcommand)]
    pub command: Sub,
}

#[derive(Debug, clap::Subcommand)]
pub enum Sub {
    /// Exporte un scénario depuis un script d'événements.
    Export(ExportArgs),
    /// Rejoue un fichier de scénario et rend le rapport `pandora-events/1`.
    Run(RunArgs),
    /// Vérifie un fichier de scénario (analyse seule).
    Check(CheckArgs),
}

#[derive(Debug, clap::Args)]
pub struct ExportArgs {
    /// Racine des données. Absente : recherche à partir du dossier de l'exécutable.
    #[arg(long)]
    pub data: Option<PathBuf>,
    /// Date de départ, secondes TDB depuis J2000 (défaut : 2026-01-01 00:00 TDB).
    #[arg(long, default_value_t = DEFAULT_T0_TDB_S, allow_negative_numbers = true)]
    pub t0: f64,
    /// Script d'événements (format de `events`).
    #[arg(long)]
    pub script: PathBuf,
    /// Jeu de masses-tests.
    #[arg(long, value_enum, default_value = "full")]
    pub testmasses: TestMasses,
    /// Fils de calcul.
    #[arg(long, default_value = "1", value_parser = bounded_threads)]
    pub threads: usize,
    /// Jours simulés entre `t0` et la date présentée du fichier (0 : `present = t0`).
    #[arg(long, default_value_t = 0.0, value_parser = non_negative_finite)]
    pub present_days: f64,
    /// `build_id` vide : fichier lié à aucun build (fichier de démo reproductible d'un commit à l'autre).
    #[arg(long)]
    pub neutral_build: bool,
    /// Fichier de sortie (`*.pandora.json`).
    #[arg(long)]
    pub out: PathBuf,
}

#[derive(Debug, clap::Args)]
pub struct RunArgs {
    /// Racine des données. Absente : recherche à partir du dossier de l'exécutable.
    #[arg(long)]
    pub data: Option<PathBuf>,
    /// Fichier de scénario.
    #[arg(long)]
    pub file: PathBuf,
    /// Durée simulée depuis `t0` du fichier, années juliennes. La commande avance jusqu'à `t0 + years` sans tenir
    /// compte de la date enregistrée (`present_tdb_s`) : pour reprendre à cette date, compter les années jusqu'à elle.
    #[arg(long, value_parser = positive_finite)]
    pub years: f64,
    /// Fils de calcul (le hachage ne doit pas en dépendre, ENF-08).
    #[arg(long, default_value = "1", value_parser = bounded_threads)]
    pub threads: usize,
    /// Écrit le rapport dans ce fichier au lieu de la sortie standard.
    #[arg(long)]
    pub out: Option<PathBuf>,
}

#[derive(Debug, clap::Args)]
pub struct CheckArgs {
    /// Fichier de scénario.
    #[arg(long)]
    pub file: PathBuf,
}

/// Flottant fini >= 0 (refus par clap, code de sortie 2).
fn non_negative_finite(text: &str) -> Result<f64, String> {
    let value: f64 = text
        .parse()
        .map_err(|_| format!("`{text}` n'est pas un nombre"))?;
    if value.is_finite() && value >= 0.0 {
        Ok(value)
    } else {
        Err(format!("`{text}` doit être fini et >= 0"))
    }
}

pub fn run(args: Args) -> ExitCode {
    match args.command {
        Sub::Export(a) => finish(export(&a), None),
        Sub::Run(a) => finish(replay(&a), a.out.as_deref()),
        Sub::Check(a) => check(&a),
    }
}

/// Message d'erreur en clair : clé i18n puis arguments.
fn keyed(key: &str, args: &[(String, String)]) -> String {
    let list: Vec<String> = args.iter().map(|(k, v)| format!("{k}={v}")).collect();
    format!("{key} ({})", list.join(", "))
}

fn import_message(e: &ImportError) -> String {
    keyed(e.message_key(), &e.message_args())
}

fn world_message(e: &WorldError) -> String {
    keyed(e.message_key(), &e.message_args())
}

/// Lecture et validation du fichier ; l'erreur externe est celle des registres livrés, l'interne celle du fichier.
pub(crate) fn read(
    path: &Path,
) -> Result<Result<(Scenario, Vec<ImportWarning>), ImportError>, String> {
    let registries = pandora_content::builtin().map_err(|e| e.to_string())?;
    Ok(read_file(path, &registries, &limits()))
}

fn limits() -> ImportLimits<'static> {
    ImportLimits {
        t_min_tdb_s: T0_MIN_TDB_S,
        t0_max_tdb_s: T0_MAX_TDB_S,
        t_max_tdb_s: SIM_MAX_TDB_S,
        first_runtime_object_id: FIRST_RUNTIME_OBJECT_ID,
        known_message_keys: &[],
        known_generators: &[(
            pandora_procgen::GENERATOR_ID,
            pandora_procgen::GENERATOR_VERSION,
        )],
        current_build_id: GIT_COMMIT,
    }
}

fn warning_keys(warnings: &[ImportWarning]) -> Vec<&'static str> {
    warnings.iter().map(ImportWarning::message_key).collect()
}

// ------------------------------------------------------------------------------------------------------ export

fn export(args: &ExportArgs) -> Result<Value, String> {
    let text = std::fs::read_to_string(&args.script)
        .map_err(|e| format!("lecture de `{}` : {e}", args.script.display()))?;
    let entries = parse_script(&text)?;
    let present_tdb_s = args.t0 + args.present_days * DAY_S;
    check_dates(args.t0, present_tdb_s, &entries)?;
    let mut world = build_world(args.data.as_deref(), args.t0, args.threads, args.testmasses)?;
    submit_at_anchor(&mut world, &entries, args.t0)?;
    if present_tdb_s > args.t0 {
        world
            .advance_to(present_tdb_s)
            .map_err(|e| world_message(&e))?;
    }
    let meta = ScenarioMeta {
        app_version: env!("CARGO_PKG_VERSION").to_owned(),
        build_id: if args.neutral_build {
            String::new()
        } else {
            GIT_COMMIT.to_owned()
        },
        present_tdb_s,
        settings: EXPORT_SETTINGS,
        view: None,
    };
    let scenario = world.to_scenario(&meta).map_err(|e| world_message(&e))?;
    write_file(&args.out, &scenario).map_err(|e| keyed(e.message_key(), &e.message_args()))?;
    Ok(json!({
        "schema": "pandora-scenario-export/1",
        "commit": GIT_COMMIT,
        "file": args.out.display().to_string(),
        "build_id": scenario.build_id,
        "t0_tdb_s": scenario.t0_tdb_s,
        "present_tdb_s": scenario.present_tdb_s,
        "events": scenario.events.len(),
        "state_hash": to_hex(world.state_hash()),
    }))
}

/// Départ dans la plage de départ (EF-07), date présentée et dernière époque du script dans la plage de simulation, avant
/// tout calcul.
fn check_dates(t0_tdb_s: f64, present_tdb_s: f64, entries: &[Entry]) -> Result<(), String> {
    check_start_range_tdb_s(t0_tdb_s).map_err(|_| {
        format!(
            "--t0 = {t0_tdb_s:e} s TDB hors de la plage de départ \
             [{T0_MIN_TDB_S:e} ; {T0_MAX_TDB_S:e}]"
        )
    })?;
    let last = entries.last().map(|e| t0_tdb_s + e.offset_days * DAY_S);
    let dates = [("--t0 + --present-days", present_tdb_s)]
        .into_iter()
        .chain(last.map(|t| ("dernière entrée du script", t)));
    for (name, t_tdb_s) in dates {
        check_sim_range_tdb_s(t_tdb_s).map_err(|_| {
            format!(
                "{name} = {t_tdb_s:e} s TDB hors de la plage de simulation \
                 [{T0_MIN_TDB_S:e} ; {SIM_MAX_TDB_S:e}]"
            )
        })?;
    }
    Ok(())
}

/// Saisit chaque entrée à l'ancre pour son époque : ajout au journal seul, le monde reste à `t0`.
fn submit_at_anchor(world: &mut World, entries: &[Entry], t0_tdb_s: f64) -> Result<(), String> {
    let kinds: Vec<_> = pandora_content::builtin()
        .map_err(|e| e.to_string())?
        .events
        .kinds()
        .cloned()
        .collect();
    for (i, entry) in entries.iter().enumerate() {
        let kind = kinds
            .iter()
            .find(|k| k.0 == entry.kind)
            .cloned()
            .ok_or_else(|| format!("script : entrée {i} : type `{}` inconnu", entry.kind))?;
        let epoch_tdb_s = t0_tdb_s + entry.offset_days * DAY_S;
        world
            .submit(kind, epoch_tdb_s, entry.payload.clone())
            .map_err(|e| format!("script : entrée {i} ({}) refusée : {e:?}", entry.kind))?;
    }
    Ok(())
}

// --------------------------------------------------------------------------------------------------------- run

fn replay(args: &RunArgs) -> Result<Value, String> {
    // Durée contrôlée avant toute lecture ou construction ; la plage de la fin l'est dès que `t0` est connu.
    checked_end_tdb_s(0.0, args.years)?;
    let (scenario, warnings) = read(&args.file)?.map_err(|e| import_message(&e))?;
    let t_end_tdb_s = checked_end_tdb_s(scenario.t0_tdb_s, args.years)?;
    let (mut world, data_warnings) = import_world(args, &scenario)?;
    let advanced = world
        .advance_to(t_end_tdb_s)
        .map_err(|e| world_message(&e))?;
    let header = RunHeader {
        threads: args.threads,
        testmasses: set_label(scenario.test_mass_set).to_owned(),
        t0_tdb_s: scenario.t0_tdb_s,
    };
    let mut report = report_value(&header, &world, &[], &[]);
    report["reports"] = Value::Array(reports_value(&[advanced]));
    let mut keys = warning_keys(&warnings);
    keys.extend(warning_keys(&data_warnings));
    report["warnings"] = json!(keys);
    Ok(report)
}

fn set_label(set: Option<TestMassSetName>) -> &'static str {
    match set {
        Some(TestMassSetName::Full) => "full",
        Some(TestMassSetName::Sample) => "sample",
        None => "none",
    }
}

/// Monde à l'ancre du fichier : données, jeu de masses-tests désigné (sans repli), `from_scenario`.
fn import_world(
    args: &RunArgs,
    scenario: &Scenario,
) -> Result<(World, Vec<ImportWarning>), String> {
    let (root, ds) = load_data(args.data.as_deref())?;
    let index = match scenario.test_mass_set {
        Some(TestMassSetName::Full) => Some(load_index(&root, &ds, TestMassSet::Full)?),
        Some(TestMassSetName::Sample) => Some(load_index(&root, &ds, TestMassSet::Sample)?),
        None => None,
    };
    let build = solar_build(&root, &ds, index, args.threads);
    let registries = Arc::new(pandora_content::builtin().map_err(|e| e.to_string())?);
    World::from_scenario(registries, &build, scenario, &mut |_| {}).map_err(|e| world_message(&e))
}

// ------------------------------------------------------------------------------------------------------ check

fn check(args: &CheckArgs) -> ExitCode {
    let report = match read(&args.file) {
        Ok(Ok((_, warnings))) => json!({ "ok": true, "warnings": warning_keys(&warnings) }),
        Ok(Err(e)) => refusal(&e),
        Err(message) => {
            eprintln!("erreur : {message}");
            return ExitCode::from(1);
        }
    };
    println!("{report}");
    if report["ok"] == true {
        ExitCode::SUCCESS
    } else {
        eprintln!("erreur : {}", import_message_of(&report));
        ExitCode::from(1)
    }
}

/// `{ "ok": false, "key", "args": { nom: valeur } }`.
fn refusal(e: &ImportError) -> Value {
    let args: serde_json::Map<String, Value> = e
        .message_args()
        .into_iter()
        .map(|(k, v)| (k, Value::String(v)))
        .collect();
    json!({ "ok": false, "key": e.message_key(), "args": args })
}

fn import_message_of(report: &Value) -> String {
    format!("{} {}", report["key"], report["args"])
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[derive(Debug, Parser)]
    struct Wrapper {
        #[command(flatten)]
        args: Args,
    }

    #[test]
    fn non_negative_values_are_checked() {
        assert_eq!(non_negative_finite("0"), Ok(0.0));
        assert!(non_negative_finite("-1").is_err());
        assert!(non_negative_finite("inf").is_err());
        assert!(non_negative_finite("x").is_err());
    }

    #[test]
    fn subcommands_parse_with_their_defaults() {
        let w = Wrapper::try_parse_from([
            "x",
            "export",
            "--script",
            "s",
            "--out",
            "o",
            "--testmasses",
            "sample",
        ])
        .unwrap();
        let Sub::Export(a) = w.args.command else {
            panic!("export attendu");
        };
        assert_eq!(
            (a.present_days, a.threads, a.neutral_build),
            (0.0, 1, false)
        );
        assert!(Wrapper::try_parse_from(["x", "run", "--file", "f"]).is_err());
        assert!(Wrapper::try_parse_from(["x", "check"]).is_err());
    }

    #[test]
    fn keyed_messages_name_the_key_and_arguments() {
        let m = keyed("scenario-io", &[("detail".to_owned(), "x".to_owned())]);
        assert_eq!(m, "scenario-io (detail=x)");
    }
}
