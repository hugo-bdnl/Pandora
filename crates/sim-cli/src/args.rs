//! Arguments de la ligne de commande : une variante par sous-commande, ses arguments dans `<nom>_cmd.rs`
//! (lot P1 ; chaque lot P suivant ne touche que son fichier). Les analyseurs de valeurs communs sont ici.
//!
//! Codes de sortie (spec 002 § 4.2) : arguments invalides = 2 (clap, ou refus explicite d'une combinaison),
//! erreur d'exécution = 1, succès = 0.

use clap::{Parser, Subcommand, ValueEnum};
use pandora_procgen::VisitOrder;
use pandora_sim::ForceKernel;

use crate::{
    bench_cmd, events_cmd, game_cmd, hash_cmd, impact_cmd, procgen_cmd, run_cmd, scenario_cmd,
    testmass_cmd, time_cmd,
};

#[derive(Debug, Parser)]
#[command(name = "pandora-sim", version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Intègre une scène et écrit les états (`pandora-state/1`).
    Run(run_cmd::Args),
    /// Banc déterministe : même scène, 1, 2, 3 et 6 fils, hachages D7 comparés (`pandora-bench/1`, CA-23).
    Bench(bench_cmd::Args),
    /// Génère la table procédurale de test et écrit son hachage (`pandora-procgen/1`).
    Procgen(procgen_cmd::Args),
    /// Hachage D7 de l'état initial d'une scène, ou contrôle du hachage d'un fichier d'états (`pandora-hash/1`).
    Hash(hash_cmd::Args),
    Testmass(testmass_cmd::Args),
    Time(time_cmd::Args),
    Events(events_cmd::Args),
    Impact(impact_cmd::Args),
    Scenario(scenario_cmd::Args),
    /// Parties instantanées : génère la partie de démo EF-30 (ADR-0027).
    Game(game_cmd::Args),
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum OnOff {
    On,
    Off,
}

impl OnOff {
    pub fn enabled(self) -> bool {
        matches!(self, Self::On)
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum KernelArg {
    Pairwise,
    PerTarget,
}

impl KernelArg {
    pub fn kernel(self) -> ForceKernel {
        match self {
            Self::Pairwise => ForceKernel::Pairwise,
            Self::PerTarget => ForceKernel::PerTarget,
        }
    }

    pub fn label(kernel: ForceKernel) -> &'static str {
        match kernel {
            ForceKernel::Pairwise => "pairwise",
            ForceKernel::PerTarget => "per-target",
        }
    }
}

/// Flottant fini strictement positif (refus par clap, code de sortie 2).
pub fn positive_finite(text: &str) -> Result<f64, String> {
    let value: f64 = text
        .parse()
        .map_err(|_| format!("`{text}` n'est pas un nombre"))?;
    if value.is_finite() && value > 0.0 {
        Ok(value)
    } else {
        Err(format!("`{text}` doit être fini et strictement positif"))
    }
}

/// Bornes documentées de `--eps` (tolérance IAS15) : en deçà, le critère de pas n'a plus de sens en double précision
/// (bruit d'arrondi) ; au-delà, l'intégration est trop grossière pour être utile. Couvre `DEFAULT_EPS` (1e-9).
pub const EPS_MIN: f64 = 1e-16;
pub const EPS_MAX: f64 = 1e-3;

/// `--eps` : fini et dans [`EPS_MIN`, `EPS_MAX`] (refus par clap, code de sortie 2).
pub fn eps_in_range(text: &str) -> Result<f64, String> {
    let value = positive_finite(text)?;
    if (EPS_MIN..=EPS_MAX).contains(&value) {
        Ok(value)
    } else {
        Err(format!(
            "`{text}` hors de la plage [{EPS_MIN:e} ; {EPS_MAX:e}]"
        ))
    }
}

/// Entier >= 1 (refus par clap, code de sortie 2).
pub fn positive_int<T: TryFrom<u64>>(text: &str) -> Result<T, String> {
    let value: u64 = text
        .parse()
        .map_err(|_| format!("`{text}` n'est pas un entier"))?;
    if value == 0 {
        return Err("doit être >= 1".to_string());
    }
    T::try_from(value).map_err(|_| format!("`{text}` hors plage"))
}

pub fn parse_order(text: &str) -> Result<VisitOrder, String> {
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
            ["--eps", "1e-17"],
            ["--eps", "0.01"],
            ["--slices", "1000001"],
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
        for bad in ["0", "1,x", "", "-3", "1,,2"] {
            let err = parse(&["bench", "--scene", "s.json", "--threads", bad])
                .expect_err("liste de fils invalide");
            assert_eq!(err.exit_code(), 2, "{bad:?}");
        }
    }

    #[test]
    fn valid_orders_are_parsed() {
        assert_eq!(parse_order("forward"), Ok(VisitOrder::Forward));
        assert_eq!(parse_order("reverse"), Ok(VisitOrder::Reverse));
        assert_eq!(parse_order("shuffle:42"), Ok(VisitOrder::Shuffle(42)));
        assert!(parse_order("shuffle:x").is_err());
    }

    #[test]
    fn labels_follow_the_kernel() {
        assert_eq!(
            KernelArg::label(KernelArg::PerTarget.kernel()),
            "per-target"
        );
        assert_eq!(KernelArg::label(KernelArg::Pairwise.kernel()), "pairwise");
        assert!(OnOff::On.enabled() && !OnOff::Off.enabled());
    }
}
