//! Arguments de la ligne de commande : une variante par sous-commande, ses arguments dans `<nom>_cmd.rs`
//! (lot P1 ; chaque lot P suivant ne touche que son fichier).

use clap::{Parser, Subcommand};

use crate::{
    bench_cmd, events_cmd, hash_cmd, impact_cmd, procgen_cmd, run_cmd, scenario_cmd, testmass_cmd,
    time_cmd,
};

#[derive(Debug, Parser)]
#[command(name = "pandora-sim")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    Run(run_cmd::Args),
    Bench(bench_cmd::Args),
    Procgen(procgen_cmd::Args),
    Hash(hash_cmd::Args),
    Testmass(testmass_cmd::Args),
    Time(time_cmd::Args),
    Events(events_cmd::Args),
    Impact(impact_cmd::Args),
    Scenario(scenario_cmd::Args),
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
