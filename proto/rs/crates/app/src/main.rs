//! Executable `pandora-proto` (spec 4.3).
#![forbid(unsafe_code)]

use std::process::ExitCode;

use clap::Parser;

fn main() -> ExitCode {
    // clap termine le processus avec le code 2 sur arguments invalides.
    let options = pandora_app::cli::Options::parse();
    match pandora_app::window::run(options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("erreur : {message}");
            ExitCode::from(1)
        }
    }
}
