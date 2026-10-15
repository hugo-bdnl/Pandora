//! CLI `pandora-sim` (spec § 4.2). Squelette L0 : sous-commandes déclarées, non implémentées (P1/P2).
#![forbid(unsafe_code)]

mod args;
mod procgen_cmd;
mod run_cmd;

use std::process::ExitCode;

use clap::error::ErrorKind;
use clap::{CommandFactory, Parser};

fn main() -> ExitCode {
    // clap termine le processus avec le code 2 sur arguments invalides (spec § 4.2).
    let cli = args::Cli::parse();
    let result = match cli.command {
        args::Command::Run(a) => {
            if let Err(message) = a.validate() {
                args::Cli::command()
                    .error(ErrorKind::ValueValidation, message)
                    .exit();
            }
            run_cmd::execute(&a)
        }
        args::Command::Procgen(a) => {
            if let Err(message) = a.validate() {
                args::Cli::command()
                    .error(ErrorKind::ValueValidation, message)
                    .exit();
            }
            procgen_cmd::execute(&a)
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("erreur : {message}");
            ExitCode::from(1)
        }
    }
}
