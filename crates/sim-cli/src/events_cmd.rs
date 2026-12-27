//! Sous-commande `events` (lots P5 et P6f) : joue un script d'événements dans le monde du système solaire (14 corps
//! massifs et jeu de masses-tests choisi), le fait avancer jusqu'à la fin, puis rend en JSON (`pandora-events/1`) le
//! hachage D7 de l'état du monde, les compteurs et le journal. C'est la sortie de CLI de CA-23 (volet événements) et de
//! la démo EF-30 (ADR-0014 § Preuves P6).
//!
//! Script : tableau JSON croissant de `{ "offset_days", "kind", "payload" }`. Pour chaque entrée la commande fait avancer
//! le monde à `t0 + offset_days` jours (86 400 s, TDB) puis saisit l'événement à cette époque exacte : ajout au journal
//! seul, jamais de rejeu. Les identifiants d'objets créés sont attribués par le monde (ADR-0021 règle 7) : le premier
//! corps créé est `4294967296`, le suivant `4294967297`, etc. ; les corps massifs du système solaire ont les
//! identifiants 0 (Soleil) à 13 (Vesta), les masses-tests commencent à `1048576`.
//!
//! Aucune horloge dans ce fichier (chronométrage externe, règle D5).

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use pandora_data::testmasses::{TestMassIndex, TestMassSet, load_index_of};
use pandora_data::{DataRoot, DataSet};
use pandora_sim::constants::{DAY_S, JULIAN_YEAR_S};
use pandora_sim::to_hex;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::time::{
    SIM_MAX_TDB_S, T0_MAX_TDB_S, T0_MIN_TDB_S, check_sim_range_tdb_s, check_start_range_tdb_s,
};
use pandora_world::{AdvanceReport, EventStatus, SolarBuild, World, WorldConfig};
use serde_json::{Value, json};

use crate::args::{positive_finite, positive_int};
use crate::report::{GIT_COMMIT, build_profile, write_json};
use crate::run_cmd::RUN_MAX_YEARS;

/// Date de départ par défaut : 2026-01-01 00:00 TDB (celle du produit, `DEFAULT_T0_TDB_S`).
const DEFAULT_T0_TDB_S: f64 = 820_497_600.0;
/// Clés d'une entrée de script, et elles seules.
const ENTRY_KEYS: [&str; 3] = ["offset_days", "kind", "payload"];
/// Borne haute de `--threads` : au-delà, aucun gain et un risque d'épuiser les ressources du processus.
const MAX_THREADS: usize = 256;

#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub enum TestMasses {
    /// Les 10 000 masses-tests de `data/testmasses/full/` ; absent : erreur, jamais de repli.
    Full,
    /// L'échantillon versionné de 18 masses-tests.
    Sample,
}

#[derive(Debug, clap::Args)]
pub struct Args {
    /// Racine des données. Absente : recherche à partir du dossier de l'exécutable.
    #[arg(long)]
    pub data: Option<PathBuf>,
    /// Date de départ, secondes TDB depuis J2000 (défaut : 2026-01-01 00:00 TDB).
    #[arg(long, default_value_t = DEFAULT_T0_TDB_S, allow_negative_numbers = true)]
    pub t0: f64,
    /// Script d'événements (JSON, voir l'en-tête du module).
    #[arg(long)]
    pub script: PathBuf,
    /// Durée simulée, années juliennes de 365,25 j.
    #[arg(long, value_parser = positive_finite)]
    pub years: f64,
    /// Fils de calcul (le hachage ne doit pas en dépendre, ENF-08).
    #[arg(long, default_value = "1", value_parser = bounded_threads)]
    pub threads: usize,
    /// Jeu de masses-tests.
    #[arg(long, value_enum, default_value = "full")]
    pub testmasses: TestMasses,
    /// Écrit le rapport dans ce fichier au lieu de la sortie standard.
    #[arg(long)]
    pub out: Option<PathBuf>,
}

/// Une entrée du script : époque en jours après `t0`, type et charge utile.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub offset_days: f64,
    pub kind: String,
    pub payload: Value,
}

/// `--threads` : entier >= 1 et <= `MAX_THREADS` (refus par clap, code de sortie 2).
pub(crate) fn bounded_threads(text: &str) -> Result<usize, String> {
    let threads = positive_int::<usize>(text)?;
    if threads > MAX_THREADS {
        return Err(format!("`{text}` dépasse le maximum de {MAX_THREADS} fils"));
    }
    Ok(threads)
}

pub fn run(args: Args) -> ExitCode {
    finish(execute(&args), args.out.as_deref())
}

/// Écrit le rapport (stdout ou `--out`) ; erreur : message sur stderr, code 1.
pub(crate) fn finish(result: Result<Value, String>, out: Option<&Path>) -> ExitCode {
    let result = result.and_then(|report| match out {
        Some(path) => write_json(path, &report),
        None => {
            println!("{report}");
            Ok(())
        }
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("erreur : {message}");
            ExitCode::from(1)
        }
    }
}

/// Lit le script : tableau d'objets à trois clés exactement, époques finies, positives, non décroissantes.
pub fn parse_script(text: &str) -> Result<Vec<Entry>, String> {
    let doc: Value = serde_json::from_str(text).map_err(|e| format!("script : JSON : {e}"))?;
    let items = doc.as_array().ok_or("script : un tableau est attendu")?;
    let mut entries: Vec<Entry> = Vec::with_capacity(items.len());
    for (i, item) in items.iter().enumerate() {
        let entry = parse_entry(item).map_err(|e| format!("script : entrée {i} : {e}"))?;
        if entries
            .last()
            .is_some_and(|p| entry.offset_days < p.offset_days)
        {
            return Err(format!("script : entrée {i} : époques non croissantes"));
        }
        entries.push(entry);
    }
    Ok(entries)
}

fn parse_entry(item: &Value) -> Result<Entry, String> {
    let object = item.as_object().ok_or("un objet est attendu")?;
    if let Some(extra) = object.keys().find(|k| !ENTRY_KEYS.contains(&k.as_str())) {
        return Err(format!("clé inconnue `{extra}`"));
    }
    let offset_days = object
        .get("offset_days")
        .and_then(Value::as_f64)
        .filter(|d| d.is_finite() && *d >= 0.0)
        .ok_or("`offset_days` : nombre fini >= 0 attendu")?;
    let kind = object
        .get("kind")
        .and_then(Value::as_str)
        .filter(|k| !k.is_empty())
        .ok_or("`kind` : chaîne non vide attendue")?;
    let payload = object.get("payload").ok_or("`payload` absent")?.clone();
    Ok(Entry {
        offset_days,
        kind: kind.to_owned(),
        payload,
    })
}

fn execute(args: &Args) -> Result<Value, String> {
    let text = std::fs::read_to_string(&args.script)
        .map_err(|e| format!("lecture de `{}` : {e}", args.script.display()))?;
    let entries = parse_script(&text)?;
    let t_end_tdb_s = checked_end_tdb_s(args.t0, args.years)?;
    if let Some(last) = entries.last()
        && args.t0 + last.offset_days * DAY_S > t_end_tdb_s
    {
        return Err("script : une entrée tombe après la fin de la durée demandée".to_owned());
    }
    let mut world = build_world(args.data.as_deref(), args.t0, args.threads, args.testmasses)?;
    let (reports, ids) = play(&mut world, &entries, args.t0, t_end_tdb_s)?;
    let header = RunHeader {
        threads: args.threads,
        testmasses: format!("{:?}", args.testmasses).to_lowercase(),
        t0_tdb_s: args.t0,
    };
    Ok(report_value(&header, &world, &reports, &ids))
}

/// Instant final demandé, refusé avant toute construction du monde s'il est invalide : durée au-delà de
/// `RUN_MAX_YEARS`, départ hors de la plage de départ ou fin hors de la plage de simulation (EF-07, ADR-0033 § 2).
pub(crate) fn checked_end_tdb_s(t0_tdb_s: f64, years: f64) -> Result<f64, String> {
    if years > RUN_MAX_YEARS {
        return Err(format!("--years dépasse {RUN_MAX_YEARS} ans"));
    }
    let t_end_tdb_s = t0_tdb_s + years * JULIAN_YEAR_S;
    check_start_range_tdb_s(t0_tdb_s).map_err(|_| {
        format!(
            "--t0 = {t0_tdb_s:e} s TDB hors de la plage de départ \
             [{T0_MIN_TDB_S:e} ; {T0_MAX_TDB_S:e}]"
        )
    })?;
    check_sim_range_tdb_s(t_end_tdb_s).map_err(|_| {
        format!(
            "fin (--t0 + --years) = {t_end_tdb_s:e} s TDB hors de la plage de simulation \
             [{T0_MIN_TDB_S:e} ; {SIM_MAX_TDB_S:e}]"
        )
    })?;
    Ok(t_end_tdb_s)
}

/// Racine des données (`--data` ou recherche depuis l'exécutable) et données chargées.
pub(crate) fn load_data(data: Option<&Path>) -> Result<(DataRoot, DataSet), String> {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_default();
    let root = pandora_data::locate_root(data, &exe_dir).map_err(|e| e.to_string())?;
    let ds = pandora_data::load(&root).map_err(|e| e.to_string())?;
    Ok((root, ds))
}

/// Index du jeu de masses-tests désigné, sans repli (jeu complet absent : erreur).
pub(crate) fn load_index(
    root: &DataRoot,
    ds: &DataSet,
    set: TestMassSet,
) -> Result<TestMassIndex, String> {
    load_index_of(root, &ds.sources, set).map_err(|e| e.to_string())
}

/// Construction du monde solaire : données, index (ou aucun) et fils de calcul.
pub(crate) fn solar_build<'a>(
    root: &'a DataRoot,
    ds: &'a DataSet,
    index: Option<TestMassIndex>,
    threads: usize,
) -> SolarBuild<'a> {
    SolarBuild {
        root,
        ds,
        test_masses: index.map(Arc::new),
        origin: pandora_model::galactic::solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads,
        },
    }
}

pub(crate) fn build_world(
    data: Option<&Path>,
    t0_tdb_s: f64,
    threads: usize,
    testmasses: TestMasses,
) -> Result<World, String> {
    let (root, ds) = load_data(data)?;
    let set = match testmasses {
        TestMasses::Full => TestMassSet::Full,
        TestMasses::Sample => TestMassSet::Sample,
    };
    let index = load_index(&root, &ds, set)?;
    let registries = Arc::new(pandora_content::builtin().map_err(|e| e.to_string())?);
    let build = solar_build(&root, &ds, Some(index), threads);
    World::new_solar(registries, &build, t0_tdb_s, &mut |_| {}).map_err(|e| format!("{e:?}"))
}

/// Joue le script : avance, saisit, puis avance jusqu'à `t_end_tdb_s`. Rend les rapports des événements appliqués et les
/// identifiants d'événement attribués, dans l'ordre du script.
fn play(
    world: &mut World,
    entries: &[Entry],
    t0_tdb_s: f64,
    t_end_tdb_s: f64,
) -> Result<(Vec<AdvanceReport>, Vec<u64>), String> {
    let kinds: Vec<_> = pandora_content::builtin()
        .map_err(|e| e.to_string())?
        .events
        .kinds()
        .cloned()
        .collect();
    let mut reports = Vec::new();
    let mut ids = Vec::new();
    for (i, entry) in entries.iter().enumerate() {
        let epoch_tdb_s = t0_tdb_s + entry.offset_days * DAY_S;
        reports.push(
            world
                .advance_to(epoch_tdb_s)
                .map_err(|e| format!("{e:?}"))?,
        );
        let kind = kinds
            .iter()
            .find(|k| k.0 == entry.kind)
            .cloned()
            .ok_or_else(|| {
                let known: Vec<_> = kinds.iter().map(|k| k.0.as_str()).collect();
                format!(
                    "script : entrée {i} : type `{}` inconnu ({known:?})",
                    entry.kind
                )
            })?;
        let id = world
            .submit(kind, epoch_tdb_s, entry.payload.clone())
            .map_err(|e| format!("script : entrée {i} ({}) refusée : {e:?}", entry.kind))?;
        ids.push(id.0);
    }
    reports.push(
        world
            .advance_to(t_end_tdb_s)
            .map_err(|e| format!("{e:?}"))?,
    );
    Ok((reports, ids))
}

fn status_value(status: Option<EventStatus>) -> Value {
    match status {
        Some(EventStatus::Applied) => json!({ "status": "applied" }),
        Some(EventStatus::Pending) => json!({ "status": "pending" }),
        Some(EventStatus::Skipped(reason)) => json!({
            "status": "skipped",
            "skip_key": reason.key,
            "skip_args": reason.args.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(),
        }),
        None => json!({ "status": "unknown" }),
    }
}

/// Journal : un objet par événement (id, seq, époque, type, origine, statut), dans l'ordre des clés du journal.
fn journal_value(world: &World) -> Vec<Value> {
    world
        .event_log()
        .iter()
        .map(|e| {
            let mut entry = json!({
                "id": e.id.0,
                "seq": e.seq,
                "epoch_tdb_s": e.epoch_tdb_s,
                "kind": e.kind.0,
                "origin": format!("{:?}", e.origin).to_lowercase(),
            });
            if let (Some(map), Some(status)) = (
                entry.as_object_mut(),
                status_value(world.event_status(e.id)).as_object().cloned(),
            ) {
                map.extend(status);
            }
            entry
        })
        .collect()
}

/// Rapports des événements appliqués (impacts, avertissements de Roche, spawn...) : titre, grandeurs SI et mentions.
pub(crate) fn reports_value(reports: &[AdvanceReport]) -> Vec<Value> {
    reports
        .iter()
        .flat_map(|r| &r.reports)
        .map(|(id, report)| {
            json!({
                "event": id.0,
                "title": report.title.0,
                "items": report.items.iter().map(|(key, q)| json!({
                    "key": key.0, "value": q.value_si, "unit": format!("{:?}", q.unit),
                })).collect::<Vec<_>>(),
                "warnings": report.warnings.iter().map(|w| &w.0).collect::<Vec<_>>(),
            })
        })
        .collect()
}

fn count_where(journal: &[Value], pred: impl Fn(&Value) -> bool) -> usize {
    journal.iter().filter(|e| pred(e)).count()
}

/// En-tête du rapport `pandora-events/1` : ce que le monde ne sait pas dire de sa propre exécution.
pub(crate) struct RunHeader {
    pub threads: usize,
    /// `"full"`, `"sample"` ou `"none"`.
    pub testmasses: String,
    pub t0_tdb_s: f64,
}

pub(crate) fn report_value(
    header: &RunHeader,
    world: &World,
    reports: &[AdvanceReport],
    ids: &[u64],
) -> Value {
    let journal = journal_value(world);
    let is = |e: &Value, field: &str, value: &str| e[field] == value;
    json!({
        "schema": "pandora-events/1",
        "commit": GIT_COMMIT,
        "profile": build_profile(),
        "threads": header.threads,
        "testmasses": header.testmasses,
        "t0_tdb_s": header.t0_tdb_s,
        "t_end_tdb_s": world.time_tdb_s(),
        "state_hash": to_hex(world.state_hash()),
        "submitted": ids,
        "counters": {
            "events": journal.len(),
            "applied": count_where(&journal, |e| is(e, "status", "applied")),
            "skipped": count_where(&journal, |e| is(e, "status", "skipped")),
            "impacts": count_where(&journal, |e| is(e, "kind", "impact")),
            "tidal_warnings": count_where(&journal, |e| is(e, "kind", "tidal-warning")),
        },
        "journal": journal,
        "reports": reports_value(reports),
    })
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
    fn a_valid_script_is_read_in_order() {
        let text = r#"[{"offset_days":0,"kind":"a","payload":{}},{"offset_days":2.5,"kind":"b","payload":[1]}]"#;
        let entries = parse_script(text).expect("script");
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[1].offset_days, 2.5);
        assert_eq!(entries[1].kind, "b");
        assert!(parse_script("[]").expect("vide").is_empty());
    }

    #[test]
    fn malformed_scripts_are_refused() {
        let cases = [
            "{}",
            "[1]",
            r#"[{"offset_days":-1,"kind":"a","payload":{}}]"#,
            r#"[{"offset_days":"x","kind":"a","payload":{}}]"#,
            r#"[{"offset_days":1,"kind":"","payload":{}}]"#,
            r#"[{"offset_days":1,"kind":"a"}]"#,
            r#"[{"offset_days":1,"kind":"a","payload":{},"extra":1}]"#,
            r#"[{"offset_days":2,"kind":"a","payload":{}},{"offset_days":1,"kind":"a","payload":{}}]"#,
            "pas du json",
        ];
        for bad in cases {
            assert!(parse_script(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn arguments_have_the_documented_defaults_and_refusals() {
        let ok = Wrapper::try_parse_from(["x", "--script", "s.json", "--years", "1"]).unwrap();
        assert_eq!(ok.args.threads, 1);
        assert_eq!(ok.args.t0, DEFAULT_T0_TDB_S);
        assert!(matches!(ok.args.testmasses, TestMasses::Full));
        for bad in [
            ["x", "--script", "s.json", "--years", "0"],
            ["x", "--script", "s.json", "--years", "-1"],
        ] {
            assert!(Wrapper::try_parse_from(bad).is_err(), "{bad:?}");
        }
        assert!(
            Wrapper::try_parse_from(["x", "--years", "1"]).is_err(),
            "script requis"
        );
        assert!(
            Wrapper::try_parse_from(["x", "--script", "s", "--years", "1", "--threads", "0"])
                .is_err()
        );
    }

    #[test]
    fn threads_above_the_ceiling_are_refused_with_a_clear_message() {
        let parse = |n: &str| {
            Wrapper::try_parse_from(["x", "--script", "s", "--years", "1", "--threads", n])
        };
        assert_eq!(parse("256").unwrap().args.threads, MAX_THREADS);
        let error = parse("257").unwrap_err().to_string();
        assert!(error.contains("256"), "{error}");
        assert!(parse("1000000000").is_err());
    }
}
