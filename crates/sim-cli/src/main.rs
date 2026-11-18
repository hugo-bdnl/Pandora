//! Binaire `pandora-sim` : sous-commandes `run`, `bench`, `procgen`, `hash`, puis celles des lots P suivants ;
//! sortie JSON (stdout ou `--out`). Arguments invalides : code 2 ; erreur d'exécution : code 1 (lot P1).
#![forbid(unsafe_code)]

mod args;
mod bench_cmd;
mod events_cmd;
mod game_cmd;
mod hash_cmd;
mod impact_cmd;
mod procgen_cmd;
mod report;
mod run_cmd;
mod scenario_cmd;
mod scene_file;
mod testmass_cmd;
mod time_cmd;

use std::process::ExitCode;

use clap::Parser;

use args::{Cli, Command};

fn main() -> ExitCode {
    // clap termine le processus avec le code 2 sur arguments invalides (spec 002 § 4.2).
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
        Command::Game(a) => game_cmd::run(a),
    }
}
