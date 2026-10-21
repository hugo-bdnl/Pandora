//! Sous-commande `impact` (lot P6). Ses arguments et son corps sont dans ce fichier seulement.
#![expect(unused_variables)]

use std::process::ExitCode;

#[derive(Debug, clap::Args)]
pub struct Args {}

pub fn run(args: Args) -> ExitCode {
    unimplemented!("lot P6")
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
