//! Exécutable `pandora-proto` (spec § 4.3). Squelette L0 : options analysées, application non implémentée (G1).
#![forbid(unsafe_code)]

use std::process::ExitCode;

use clap::Parser;

fn main() -> ExitCode {
    // clap termine le processus avec le code 2 sur arguments invalides.
    let options = pandora_app::cli::Options::parse();
    eprintln!("erreur : application non implémentée (lot G1), options : {options:?}");
    ExitCode::from(1)
}
