//! Arguments de la ligne de commande (spec § 4.2).

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};

#[derive(Debug, Parser)]
#[command(name = "pandora-sim", version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Intègre une scène et écrit les états (`pandora-state/1`).
    Run(RunArgs),
    /// Génère la galaxie factice et écrit le hachage (`pandora-procgen/1`).
    Procgen(ProcgenArgs),
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum OnOff {
    On,
    Off,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum KernelArg {
    Pairwise,
    PerTarget,
}

#[derive(Debug, Args)]
pub struct RunArgs {
    #[arg(long)]
    pub scene: PathBuf,
    #[arg(long)]
    pub years: f64,
    #[arg(long, default_value_t = 1e-9)]
    pub eps: f64,
    #[arg(long, value_enum)]
    pub pn: Option<OnOff>,
    #[arg(long, value_enum)]
    pub kernel: Option<KernelArg>,
    #[arg(long)]
    pub threads: Option<usize>,
    #[arg(long)]
    pub sample_years: Option<f64>,
    #[arg(long)]
    pub slices: Option<u32>,
    #[arg(long)]
    pub snapshot_at_years: Option<f64>,
    #[arg(long)]
    pub out: PathBuf,
}

#[derive(Debug, Args)]
pub struct ProcgenArgs {
    #[arg(long)]
    pub seed: u64,
    #[arg(long)]
    pub regions: u64,
    #[arg(long)]
    pub per_region: u64,
    #[arg(long)]
    pub version: u32,
    /// `forward`, `reverse` ou `shuffle:<graine>`.
    #[arg(long)]
    pub order: String,
    #[arg(long)]
    pub out: PathBuf,
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn module_is_declared() {}

    #[test]
    fn cli_definition_is_consistent() {
        Cli::command().debug_assert();
    }
}
