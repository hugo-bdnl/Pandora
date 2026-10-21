//! Sous-commande `scenario` (lot P8). Ses arguments et son corps sont dans ce fichier seulement.
#![expect(unused_variables)]

use std::process::ExitCode;

#[derive(Debug, clap::Args)]
pub struct Args {}

pub fn run(args: Args) -> ExitCode {
    unimplemented!("lot P8")
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
