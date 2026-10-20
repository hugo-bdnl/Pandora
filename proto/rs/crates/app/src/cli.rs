//! Options de `pandora-proto` (spec § 4.3).

use std::path::PathBuf;

use clap::{Parser, ValueEnum};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ScenarioKind {
    Path,
    Free,
    Jitter,
    Zfight,
    Drawcalls,
    Shots,
    Stars,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum PresentMode {
    Immediate,
    Fifo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Toggle {
    On,
    Off,
}

#[derive(Debug, Parser)]
#[command(name = "pandora-proto", version)]
pub struct Options {
    #[arg(long, value_enum)]
    pub scenario: ScenarioKind,
    #[arg(long, default_value = "r1")]
    pub scene: String,
    #[arg(long, default_value_t = 60.0)]
    pub duration_s: f64,
    #[arg(long, default_value_t = 10.0)]
    pub warmup_s: f64,
    #[arg(long, value_enum, default_value = "immediate")]
    pub present: PresentMode,
    #[arg(long, value_enum, default_value = "off")]
    pub validation: Toggle,
    /// Absent : défaut du scénario (1 an/s pour path, jitter, free ; 0 sinon), voir `scenario::warp_years_per_s`.
    #[arg(long)]
    pub warp_years_per_s: Option<f64>,
    #[arg(long, default_value = "pandora-out")]
    pub out_dir: PathBuf,
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn module_is_declared() {}

    #[test]
    fn cli_definition_is_consistent() {
        Options::command().debug_assert();
    }

    #[test]
    fn defaults_match_the_spec() {
        let o = Options::parse_from(["pandora-proto", "--scenario", "path"]);
        assert_eq!(o.scenario, ScenarioKind::Path);
        assert_eq!(o.scene, "r1");
        assert_eq!(o.duration_s, 60.0);
        assert_eq!(o.warmup_s, 10.0);
        assert_eq!(o.present, PresentMode::Immediate);
        assert_eq!(o.validation, Toggle::Off);
    }
}
