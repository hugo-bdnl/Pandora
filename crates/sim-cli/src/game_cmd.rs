//! Sous-commande `game` (lot U4k, ADR-0027 point 11, D83, A-45) : la partie de démo EF-30.
//!
//! `game demo` lit le scénario de démo (`data/scenarios/demo-meteor-moon.pandora.json`), construit le monde du
//! système solaire à son `t0`, l'avance jusqu'à `DEMO_DATE` = instant d'impact du scénario - 6 h, et écrit une partie
//! (`World::to_game`) sans événement : en pause, facteur 3 600, sans vue, `build_id` vide (fichier lié à aucun build,
//! donc reproductible d'un commit à l'autre). Le tir du météore n'y est pas : le directeur de démo le fait en direct.
//!
//! La commande relit le fichier écrit, le recharge (`World::from_game`) et compare les hachages D7 : code 1 si la partie
//! ne se recharge pas à l'identique. Elle refuse aussi un fichier JSON de `data/` en fin de ligne CRLF : les empreintes
//! de la partie seraient celles de copies CRLF, pas celles des fichiers LF du dépôt (`.gitattributes`, SUIVIS).
//!
//! Aucune horloge dans ce fichier (règle D5) : la sortie est déterministe à binaire égal.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use pandora_data::DataRoot;
use pandora_data::testmasses::TestMassSet;
use pandora_model::FileDigest;
use pandora_scenario::save::{read_save, write_save};
use pandora_scenario::{ImportWarning, Scenario, Settings};
use pandora_sim::to_hex;
use pandora_world::time::check_sim_range_tdb_s;
use pandora_world::{GameMeta, World};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::events_cmd::{TestMasses, bounded_threads, finish, load_data, load_index, solar_build};
use crate::scenario_cmd::read as read_scenario;

/// Avance de la partie sur l'impact du scénario : la Lune est visée 6 h après le tir (plan U4, § 2.5).
const DEMO_LEAD_S: f64 = 6.0 * 3_600.0;
/// Facteur de temps de la partie de démo : 1 h simulée par seconde (plan U4, § 2.5).
const DEMO_WARP_S_PER_S: f64 = 3_600.0;
/// Scénario de démo, relatif à la racine des données.
const DEMO_SCENARIO: &str = "data/scenarios/demo-meteor-moon.pandora.json";

#[derive(Debug, clap::Args)]
pub struct Args {
    #[command(subcommand)]
    pub command: Sub,
}

#[derive(Debug, clap::Subcommand)]
pub enum Sub {
    /// Génère la partie de démo EF-30 (`data/saves/demo-meteor-moon.pandora-save`).
    Demo(DemoArgs),
}

#[derive(Debug, clap::Args)]
pub struct DemoArgs {
    /// Racine des données. Absente : recherche à partir du dossier de l'exécutable.
    #[arg(long)]
    pub data: Option<PathBuf>,
    /// Scénario de démo. Absent : `data/scenarios/demo-meteor-moon.pandora.json` sous la racine.
    #[arg(long)]
    pub scenario: Option<PathBuf>,
    /// Jeu de masses-tests de la partie (le produit : `full`).
    #[arg(long = "set", value_enum, default_value = "full")]
    pub set: TestMasses,
    /// Fils de calcul (la partie n'en dépend pas, ENF-08).
    #[arg(long, default_value = "1", value_parser = bounded_threads)]
    pub threads: usize,
    /// Fichier de sortie (`*.pandora-save`) ; le dossier est créé au besoin.
    #[arg(long)]
    pub out: PathBuf,
}

pub fn run(args: Args) -> ExitCode {
    match args.command {
        Sub::Demo(a) => finish(demo(&a), None),
    }
}

fn demo(args: &DemoArgs) -> Result<Value, String> {
    let (root, ds) = load_data(args.data.as_deref())?;
    let scenario_path = args
        .scenario
        .clone()
        .unwrap_or_else(|| root.dir().join(DEMO_SCENARIO));
    let (scenario, _) = read_scenario(&scenario_path)?.map_err(|e| {
        format!(
            "scénario de démo `{}` : {} ({:?})",
            scenario_path.display(),
            e.message_key(),
            e.message_args()
        )
    })?;
    let demo_tdb_s = demo_date_tdb_s(&scenario)?;
    let set = match args.set {
        TestMasses::Full => TestMassSet::Full,
        TestMasses::Sample => TestMassSet::Sample,
    };
    let index = load_index(&root, &ds, set)?;
    let build = solar_build(&root, &ds, Some(index), args.threads);
    let registries = Arc::new(pandora_content::builtin().map_err(|e| e.to_string())?);
    let mut world = World::new_solar(
        Arc::clone(&registries),
        &build,
        scenario.t0_tdb_s,
        &mut |_| {},
    )
    .map_err(|e| format!("{e:?}"))?;
    world.advance_to(demo_tdb_s).map_err(|e| format!("{e:?}"))?;
    check_lf_data(&root, world.data_digests())?;

    let meta = GameMeta {
        app_version: env!("CARGO_PKG_VERSION").to_owned(),
        build_id: String::new(),
        settings: Settings {
            solar_1pn: true,
            warp_s_per_s: DEMO_WARP_S_PER_S,
            paused: true,
        },
        view: None,
    };
    let file = world.to_game(&meta).map_err(|e| format!("{e:?}"))?;
    create_parent(&args.out)?;
    write_save(&args.out, &file).map_err(|e| format!("{} : {e}", args.out.display()))?;

    // Relecture par le chemin du produit : lecture bornée, puis chargement sans rejeu ; hachage D7 égal.
    let reread = read_save(&args.out).map_err(|e| format!("relecture : {e}"))?;
    let (reloaded, warnings) = World::from_game(registries, &build, &reread, &[])
        .map_err(|e| format!("rechargement : {} {:?}", e.message_key(), e.message_args()))?;
    if reloaded.state_hash() != world.state_hash() {
        return Err("la partie ne se recharge pas à l'identique (hachage D7 différent)".to_owned());
    }
    let bytes = std::fs::read(&args.out).map_err(|e| e.to_string())?;
    Ok(json!({
        "schema": "pandora-game-demo/1",
        "file": args.out.display().to_string(),
        "bytes": bytes.len(),
        "file_sha256": to_hex(Sha256::digest(&bytes).into()),
        "test_mass_set": reread.header.test_mass_set,
        "present_tdb_s": reread.header.present_tdb_s,
        "state_hash": to_hex(reloaded.state_hash()),
        "warnings": warnings.iter().map(ImportWarning::message_key).collect::<Vec<_>>(),
    }))
}

/// `DEMO_DATE` : instant d'impact du `spawn-body` visé du scénario, moins [`DEMO_LEAD_S`], dans la plage de simulation et
/// après `t0`.
fn demo_date_tdb_s(scenario: &Scenario) -> Result<f64, String> {
    let impact_tdb_s = scenario
        .events
        .iter()
        .filter(|e| e.kind.0 == "spawn-body")
        .find_map(|e| e.payload["trajectory"]["impact_epoch_tdb_s"].as_f64())
        .ok_or("scénario de démo : aucun `spawn-body` visé avec `impact_epoch_tdb_s`")?;
    let demo_tdb_s = impact_tdb_s - DEMO_LEAD_S;
    if demo_tdb_s.partial_cmp(&scenario.t0_tdb_s) != Some(std::cmp::Ordering::Greater) {
        return Err(format!(
            "scénario de démo : DEMO_DATE {demo_tdb_s:e} s TDB n'est pas après t0 {:e} s TDB",
            scenario.t0_tdb_s
        ));
    }
    check_sim_range_tdb_s(demo_tdb_s)
        .map_err(|_| format!("DEMO_DATE {demo_tdb_s:e} s TDB hors de la plage de simulation"))?;
    Ok(demo_tdb_s)
}

/// Refuse un fichier JSON de `data/` cité par les empreintes dont les fins de ligne sont CRLF (règle LF des SUIVIS).
fn check_lf_data(root: &DataRoot, digests: &[FileDigest]) -> Result<(), String> {
    for digest in digests.iter().filter(|d| d.path.ends_with(".json")) {
        let path = root.dir().join(&digest.path);
        let bytes = std::fs::read(&path).map_err(|e| format!("{} : {e}", path.display()))?;
        if bytes.windows(2).any(|w| w == b"\r\n") {
            return Err(format!(
                "{} : fins de ligne CRLF ; les empreintes doivent être celles des fichiers LF (`.gitattributes`, \
                 `git add --renormalize .`, puis nouvelle copie de travail)",
                path.display()
            ));
        }
    }
    Ok(())
}

fn create_parent(path: &Path) -> Result<(), String> {
    match path.parent().filter(|p| !p.as_os_str().is_empty()) {
        Some(dir) => std::fs::create_dir_all(dir).map_err(|e| format!("{} : {e}", dir.display())),
        None => Ok(()),
    }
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
    fn demo_parses_with_its_defaults() {
        let w = Wrapper::try_parse_from(["x", "demo", "--out", "o"]).unwrap();
        let Sub::Demo(a) = w.args.command;
        assert_eq!((a.threads, a.scenario, a.data), (1, None, None));
        assert!(matches!(a.set, TestMasses::Full));
        assert!(Wrapper::try_parse_from(["x", "demo"]).is_err());
        assert!(Wrapper::try_parse_from(["x", "demo", "--out", "o", "--set", "huge"]).is_err());
    }
}
