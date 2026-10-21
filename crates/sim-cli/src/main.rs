//! Binaire `pandora-sim` : sous-commandes `run`, `bench`, `procgen`, `hash`, puis celles des lots P suivants ;
//! sortie JSON sur stdout (lot P1).
#![forbid(unsafe_code)]

mod args;
mod bench_cmd;
mod events_cmd;
mod hash_cmd;
mod impact_cmd;
mod procgen_cmd;
mod run_cmd;
mod scenario_cmd;
mod testmass_cmd;
mod time_cmd;

use std::process::ExitCode;

use clap::Parser;

use args::{Cli, Command};

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Run(a) => run_cmd::run(a),
        Command::Bench(a) => bench_cmd::run(a),
        Command::Procgen(a) => procgen_cmd::run(a),
        Command::Hash(a) => hash_cmd::run(a),
        Command::Testmass(a) => testmass_cmd::run(a),
        Command::Time(a) => time_cmd::run(a),
        Command::Events(a) => events_cmd::run(a),
        Command::Impact(a) => impact_cmd::run(a),
        Command::Scenario(a) => scenario_cmd::run(a),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
