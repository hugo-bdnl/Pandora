//! Binaire `pandora-b0` : banc d'entrée B0 de l'ADR-0029 (lot 0d de la spec 004). Prototype des sous-systèmes
//! planétocentriques, mesure de B0-1 à B0-7 sur les 12 lunes. Hors du chemin déterministe de la physique : il
//! chronomètre (`Instant`) et écrit des rapports ; tous les calculs d'état sont dans `pandora-sim`.
//!
//! Usage : `pandora-b0 <commande> [--out DIR]`, voir `--help` ; la campagne officielle est `pandora-b0 all`
//! (`measurements/b0/README.md`).
#![forbid(unsafe_code)]
#![allow(clippy::disallowed_methods)] // hors chemin déterministe (clippy.toml)

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

mod ablation;
mod data;
mod det;
mod farcheck;
mod perf;
mod population;
mod read;
mod region;
mod report;
mod scheme;
mod systems;
mod tol53;

#[derive(Debug, Parser)]
#[command(
    name = "pandora-b0",
    version,
    about = "Banc d'entrée B0 de l'ADR-0029 (lunes en sous-systèmes)"
)]
struct Options {
    /// Dossier de sortie (rapports Markdown et CSV).
    #[arg(
        long,
        value_name = "DIR",
        default_value = "measurements/b0/runs/dev",
        global = true
    )]
    out: PathBuf,
    /// Piste (b) de lunes-et-aplatissement.md § 5.3 : quadripôle moyen des systèmes au-delà de `R_PB` (désactivée par défaut).
    #[arg(long, global = true)]
    far: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Campagne complète (B0-1 à B0-7, D110), paramètres officiels ; un rapport par commande.
    All,
    /// B0-1 : pas par an du global et de chaque système, contre l'oracle.
    Steps {
        #[arg(long, default_value_t = 1.0)]
        years: f64,
    },
    /// B0-3 : écart sous-systèmes contre bloc à 1 et 10 ans (TOL-66), et écart des lunes à Horizons.
    Scheme,
    /// Sensibilité des pas par an et de l'écart à Horizons à chaque terme du modèle (explication des écarts d'oracle).
    Ablation,
    /// B0-2 : débit physique (E1 + 12 lunes + masses-tests), à 1 fil et à N fils.
    Throughput {
        #[arg(long, default_value_t = 10_000)]
        test_masses: usize,
        #[arg(long, default_value_t = 6)]
        threads: usize,
        #[arg(long, default_value_t = 3)]
        repeats: usize,
        #[arg(long, default_value_t = 1.0)]
        years: f64,
    },
    /// B0-4 : déterminisme (hachages à 1, 2, 3 et 6 fils ; global avec ou sans sous-systèmes).
    Det {
        #[arg(long, default_value_t = 2_000)]
        test_masses: usize,
        #[arg(long, default_value_t = 1.0)]
        years: f64,
    },
    /// Contrôle d'accélération de la piste (b) à `R_PB` et 2 `R_PB` (lunes-et-aplatissement.md § 5.3).
    FarCheck,
    /// B0-7 : coût de lecture d'un membre et taille d'une place de snapshot.
    Read {
        #[arg(long, default_value_t = 10_000)]
        test_masses: usize,
    },
    /// D110 : rejeu de TOL-53 sur la scène E1.2 (règle D61 sur l'état global seul).
    Tol53 {
        #[arg(long, default_value_t = 10)]
        workers: usize,
        /// Partie à rejouer (les jobs sont journalisés dans `b0-5-tol53-jobs.txt`).
        #[arg(long, value_enum, default_value = "all")]
        part: tol53::Part,
        /// Reprendre les jobs déjà journalisés au lieu de les refaire.
        #[arg(long)]
        resume: bool,
        /// Ne rejouer que les cas dont l'intitulé contient ce texte (diagnostic).
        #[arg(long)]
        case: Option<String>,
        /// Diagnostic : rejeu sans sous-systèmes ni P-B (scène d'E1.1), journal séparé conseillé (`--out`).
        #[arg(long)]
        e11: bool,
    },
    /// B0-5 : coût des masses-tests avec P-B contre E1.1.
    TmCost {
        #[arg(long, default_value_t = 10_000)]
        test_masses: usize,
        #[arg(long, default_value_t = 6)]
        threads: usize,
        #[arg(long, default_value_t = 5)]
        repeats: usize,
        /// Durée réelle minimale (s) de la phase des masses-tests d'E1.1 dans chaque mesure : la fenêtre simulée est
        /// calibrée pour l'atteindre.
        #[arg(long, default_value_t = 1.0)]
        target_s: f64,
    },
    /// B0-6 : dissolution d'un système (par défaut Jupiter).
    Dissolve {
        #[arg(long, default_value = "Jupiter")]
        system: String,
        #[arg(long, default_value_t = 10_000)]
        test_masses: usize,
        #[arg(long, default_value_t = 6)]
        threads: usize,
    },
}

fn main() -> ExitCode {
    let options = Options::parse();
    match run(&options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("erreur : {e}");
            ExitCode::from(2)
        }
    }
}

fn run(options: &Options) -> Result<(), String> {
    region::QUADRUPOLE_FAR.store(options.far, std::sync::atomic::Ordering::Relaxed);
    let scene = data::load_scene(&data::default_data_root())?;
    let horizons = data::load_horizons()?;
    let builds = systems::build_all(&horizons)?;
    let info = report::run_info();
    if matches!(options.command, Command::All) {
        if !info.official() {
            eprintln!(
                "avertissement : mesure non officielle (PANDORA_MACHINE absente, arbre modifié ou profil debug)"
            );
        }
        for command in campaign() {
            execute(&command, &options.out, &scene, &horizons, &builds, &info)?;
        }
        return Ok(());
    }
    execute(
        &options.command,
        &options.out,
        &scene,
        &horizons,
        &builds,
        &info,
    )
}

/// Les commandes de la campagne officielle, dans l'ordre, avec leurs paramètres par défaut.
fn campaign() -> Vec<Command> {
    vec![
        Command::Steps { years: 1.0 },
        Command::Scheme,
        Command::Ablation,
        Command::Throughput {
            test_masses: 10_000,
            threads: 6,
            repeats: 3,
            years: 1.0,
        },
        Command::Det {
            test_masses: 2_000,
            years: 1.0,
        },
        Command::Read {
            test_masses: 10_000,
        },
        Command::TmCost {
            test_masses: 10_000,
            threads: 6,
            repeats: 7,
            target_s: 1.0,
        },
        Command::Dissolve {
            system: "Jupiter".to_owned(),
            test_masses: 10_000,
            threads: 6,
        },
        Command::Tol53 {
            workers: 6,
            part: tol53::Part::All,
            resume: false,
            case: None,
            e11: false,
        },
    ]
}

/// Ce que le prototype ne porte pas et que les rapports de coût (B0-2, B0-5) doivent dire en tête.
const J2_NOT_CARRIED_NOTE: &str = "J2 de la Terre et de Mars sur les masses-tests (D113) non porté par le prototype : coût final prouvé par CA-150.";

/// Rapport de coût : titre, identité du run, limite du prototype, tableau.
fn perf_report_text(title: &str, info: &report::RunInfo, table: &str) -> String {
    format!(
        "## {title}

{}
{J2_NOT_CARRIED_NOTE}

{table}",
        info.markdown()
    )
}

fn execute(
    command: &Command,
    out: &std::path::Path,
    scene: &data::Scene,
    horizons: &data::Horizons,
    builds: &[systems::SystemBuild],
    info: &report::RunInfo,
) -> Result<(), String> {
    match *command {
        Command::All => {}
        Command::Steps { years } => {
            let counts = scheme::count_steps(scene, builds, years)?;
            let text = format!(
                "## B0-1 : pas par an\n\n{}\n{}",
                info.markdown(),
                counts.markdown()
            );
            report::emit(out, "b0-1-steps.md", &text);
        }
        Command::Scheme => {
            let rep = scheme::compare_schemes(scene, builds, horizons)?;
            let text = format!(
                "## B0-3 : sous-systèmes contre bloc\n\n{}\n{}",
                info.markdown(),
                rep.markdown()
            );
            report::emit(out, "b0-3-scheme.md", &text);
        }
        Command::Ablation => {
            let text = format!(
                "## Sensibilité du modèle\n\n{}\n{}",
                info.markdown(),
                ablation::ablation_report(scene, builds, horizons)?
            );
            report::emit(out, "b0-1-ablation.md", &text);
        }
        Command::Throughput {
            test_masses,
            threads,
            repeats,
            years,
        } => {
            let mut fils = vec![1];
            if threads > 1 {
                fils.push(threads);
            }
            let (table, _) =
                perf::throughput_report(scene, builds, test_masses, &fils, repeats, years)?;
            let text = perf_report_text("B0-2 : débit", info, &table);
            report::emit(out, "b0-2-throughput.md", &text);
        }
        Command::Det { test_masses, years } => {
            let (table, _) = det::determinism_report(scene, builds, test_masses, years)?;
            let text = format!("## B0-4 : déterminisme\n\n{}\n{table}", info.markdown());
            report::emit(out, "b0-4-det.md", &text);
        }
        Command::FarCheck => {
            let (table, _, _) = farcheck::farcheck_report(scene, builds)?;
            let text = format!(
                "## Piste (b) : contrôle d'accélération

{}
{table}",
                info.markdown()
            );
            report::emit(out, "b0-far-accel.md", &text);
        }
        Command::Read { test_masses } => {
            let (table, _) = read::read_report(scene, builds, test_masses)?;
            let text = format!(
                "## B0-7 : lecture et snapshot\n\n{}\n{table}",
                info.markdown()
            );
            report::emit(out, "b0-7-read.md", &text);
        }
        Command::Tol53 {
            workers,
            part,
            resume,
            ref case,
            e11,
        } => {
            std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
            let log = out.join("b0-5-tol53-jobs.txt");
            let options = tol53::Tol53Options {
                workers,
                part,
                log_path: log,
                resume,
                only: case.clone(),
                e11,
            };
            let (table, _) = tol53::tol53_report(scene, builds, &options)?;
            let text = format!(
                "## D110 : rejeu de TOL-53

{}
{table}",
                info.markdown()
            );
            let name = match part {
                tol53::Part::All => "b0-5-tol53.md",
                tol53::Part::Jobs => "b0-5-tol53-part-jobs.md",
                tol53::Part::Proximity => "b0-5-tol53-part-proximity.md",
            };
            report::emit(out, name, &text);
        }
        Command::TmCost {
            test_masses,
            threads,
            repeats,
            target_s,
        } => {
            let mut fils = vec![1];
            if threads > 1 {
                fils.push(threads);
            }
            let (table, _) =
                perf::test_mass_cost_report(scene, builds, test_masses, &fils, repeats, target_s)?;
            let text = perf_report_text("B0-5 : coût des masses-tests", info, &table);
            report::emit(out, "b0-5-tmcost.md", &text);
        }
        Command::Dissolve {
            ref system,
            test_masses,
            threads,
        } => {
            let b = builds
                .iter()
                .find(|b| b.source.name == system.as_str())
                .ok_or_else(|| format!("système inconnu : {system}"))?;
            let table = perf::dissolution_report(
                scene,
                builds,
                test_masses,
                threads,
                &[b.source.global_index],
                system,
            )?;
            let text = format!(
                "## B0-6 : dissolution

{}
{table}",
                info.markdown()
            );
            report::emit(out, "b0-6-dissolve.md", &text);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cost_reports_state_that_the_prototype_does_not_carry_the_j2_of_earth_and_mars() {
        let info = report::run_info();
        for title in ["B0-2 : débit", "B0-5 : coût des masses-tests"] {
            let text = perf_report_text(title, &info, "| tableau |");
            assert!(text.starts_with(&format!("## {title}")));
            assert!(
                text.contains(
                    "J2 de la Terre et de Mars sur les masses-tests (D113) non porté par le prototype : coût final prouvé par CA-150"
                ),
                "{text}"
            );
            // L'en-tête précède le tableau.
            assert!(text.find("CA-150").unwrap() < text.find("| tableau |").unwrap());
        }
    }
}
