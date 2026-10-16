//! CLI `pandora-sim` (spec 002 § 4.2) : sous-commandes `run` et `procgen`. Arguments invalides : code 2 ; erreur
//! d'exécution : code 1.
#![forbid(unsafe_code)]

mod args;
mod procgen_cmd;
mod run_cmd;

use std::process::ExitCode;

use clap::error::ErrorKind;
use clap::{CommandFactory, Parser};

/// Refus explicite d'arguments : message clap et code de sortie 2 (spec § 4.2).
fn usage_error(message: String) -> ! {
    args::Cli::command()
        .error(ErrorKind::ValueValidation, message)
        .exit()
}

fn main() -> ExitCode {
    // clap termine le processus avec le code 2 sur arguments invalides (spec § 4.2).
    let cli = args::Cli::parse();
    let result = match cli.command {
        args::Command::Run(a) => {
            if let Err(message) = a.validate() {
                usage_error(message);
            }
            run_cmd::execute(&a).map_err(|e| match e {
                run_cmd::RunError::Usage(message) => usage_error(message),
                run_cmd::RunError::Runtime(message) => message,
            })
        }
        args::Command::Procgen(a) => {
            if let Err(message) = a.validate() {
                usage_error(message);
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
