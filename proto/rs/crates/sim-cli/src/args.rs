//! Arguments de la ligne de commande (spec § 4.2).

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};
use pandora_procgen::VisitOrder;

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
    #[arg(long, value_parser = positive_finite)]
    pub years: f64,
    #[arg(long, default_value_t = 1e-9, value_parser = positive_finite)]
    pub eps: f64,
    #[arg(long, value_enum)]
    pub pn: Option<OnOff>,
    #[arg(long, value_enum)]
    pub kernel: Option<KernelArg>,
    #[arg(long, value_parser = positive_int::<usize>)]
    pub threads: Option<usize>,
    #[arg(long, value_parser = positive_finite)]
    pub sample_years: Option<f64>,
    #[arg(long, value_parser = positive_int::<u32>)]
    pub slices: Option<u32>,
    #[arg(long, value_parser = positive_finite)]
    pub snapshot_at_years: Option<f64>,
    #[arg(long)]
    pub out: PathBuf,
}

#[derive(Debug, Args)]
pub struct ProcgenArgs {
    #[arg(long)]
    pub seed: u64,
    #[arg(long, value_parser = clap::value_parser!(u64).range(1..))]
    pub regions: u64,
    #[arg(long, value_parser = clap::value_parser!(u64).range(1..))]
    pub per_region: u64,
    #[arg(long)]
    pub version: u32,
    /// `forward`, `reverse` ou `shuffle:<graine>`.
    #[arg(long, value_parser = parse_order)]
    pub order: VisitOrder,
    #[arg(long)]
    pub out: PathBuf,
}

/// Nombre maximal d'objets d'une exécution `procgen` (2^24 : 64 octets par objet, ~1 Gio + permutation 128 Mio) ; au-delà, refus (code 2).
pub const PROCGEN_MAX_COUNT: u64 = 1 << 24;

/// Nombre maximal d'échantillons d'une exécution `run` (borne la mémoire de la sortie) ; au-delà, refus (code 2).
pub const RUN_MAX_SAMPLES: f64 = 1_000_000.0;

/// Durée maximale d'une exécution `run`, années juliennes (au-delà, l'éphéméride et le temps f64 n'ont plus de sens).
pub const RUN_MAX_YEARS: f64 = 1_000_000.0;

impl RunArgs {
    /// Contrôles inter-arguments (refus explicite, code 2).
    pub fn validate(&self) -> Result<(), String> {
        if self.years > RUN_MAX_YEARS {
            return Err(format!("--years dépasse {RUN_MAX_YEARS} ans"));
        }
        if let Some(s) = self.snapshot_at_years
            && s >= self.years
        {
            return Err("--snapshot-at-years doit être strictement inférieur à --years".into());
        }
        if let Some(step) = self.sample_years
            && self.years / step > RUN_MAX_SAMPLES
        {
            return Err(format!("plus de {RUN_MAX_SAMPLES} échantillons demandés"));
        }
        Ok(())
    }
}

impl ProcgenArgs {
    /// Contrôle inter-arguments (refus explicite, code 2) : `regions × per_region` borné.
    pub fn validate(&self) -> Result<(), String> {
        match self.regions.checked_mul(self.per_region) {
            Some(n) if n <= PROCGEN_MAX_COUNT => Ok(()),
            _ => Err(format!(
                "regions × per-region dépasse {PROCGEN_MAX_COUNT} objets"
            )),
        }
    }
}

/// Flottant fini strictement positif (refus par clap, code de sortie 2).
fn positive_finite(text: &str) -> Result<f64, String> {
    let value: f64 = text
        .parse()
        .map_err(|_| format!("`{text}` n'est pas un nombre"))?;
    if value.is_finite() && value > 0.0 {
        Ok(value)
    } else {
        Err(format!("`{text}` doit être fini et strictement positif"))
    }
}

/// Entier >= 1 (refus par clap, code de sortie 2).
fn positive_int<T: TryFrom<u64>>(text: &str) -> Result<T, String> {
    let value: u64 = text
        .parse()
        .map_err(|_| format!("`{text}` n'est pas un entier"))?;
    if value == 0 {
        return Err("doit être >= 1".to_string());
    }
    T::try_from(value).map_err(|_| format!("`{text}` hors plage"))
}

fn parse_order(text: &str) -> Result<VisitOrder, String> {
    match text {
        "forward" => Ok(VisitOrder::Forward),
        "reverse" => Ok(VisitOrder::Reverse),
        other => other
            .strip_prefix("shuffle:")
            .and_then(|seed| seed.parse::<u64>().ok())
            .map(VisitOrder::Shuffle)
            .ok_or_else(|| format!("ordre `{other}` invalide (forward, reverse, shuffle:<u64>)")),
    }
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

    fn parse(args: &[&str]) -> Result<Cli, clap::Error> {
        Cli::try_parse_from(std::iter::once("pandora-sim").chain(args.iter().copied()))
    }

    #[test]
    fn invalid_arguments_are_rejected_by_clap_with_exit_code_2() {
        let base = ["run", "--scene", "s.json", "--out", "o.json"];
        for bad in [
            ["--years", "-1"],
            ["--years", "NaN"],
            ["--years", "inf"],
            ["--eps", "0"],
            ["--threads", "0"],
            ["--slices", "0"],
        ] {
            let args: Vec<&str> = base.iter().copied().chain(bad).collect();
            let err = parse(&args).expect_err("doit être refusé");
            assert_eq!(err.exit_code(), 2, "{bad:?}");
        }
        let err = parse(&[
            "procgen",
            "--seed",
            "1",
            "--regions",
            "1",
            "--per-region",
            "1",
            "--version",
            "0",
            "--order",
            "foo",
            "--out",
            "o.json",
        ])
        .expect_err("ordre invalide");
        assert_eq!(err.exit_code(), 2);
    }

    #[test]
    fn valid_orders_are_parsed() {
        assert_eq!(parse_order("forward"), Ok(VisitOrder::Forward));
        assert_eq!(parse_order("reverse"), Ok(VisitOrder::Reverse));
        assert_eq!(parse_order("shuffle:42"), Ok(VisitOrder::Shuffle(42)));
        assert!(parse_order("shuffle:x").is_err());
    }
}
