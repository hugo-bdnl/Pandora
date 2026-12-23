//! Binaire `pandora-lab` : scénarios de mesure `path|jitter|zfight|drawcalls|stars` (ADR-0017), lot R0. Appelle
//! `pandora_app::run` avec un `Driver` : même boucle, même rendu que le produit, sans données, `World` ni hôte.
//! Définitions de la spec 002 § 4.3 à 4.5 à l'identique. Jamais copié dans le dossier portable.
#![forbid(unsafe_code)]
#![allow(clippy::disallowed_methods)] // hors chemin déterministe (clippy.toml)

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, ValueEnum};
use pandora_app::{AppConfig, PresentModeRequest};

mod bodies;
mod scenarios;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ScenarioKind {
    Path,
    Jitter,
    Zfight,
    Drawcalls,
    Stars,
}

impl ScenarioKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Path => "path",
            Self::Jitter => "jitter",
            Self::Zfight => "zfight",
            Self::Drawcalls => "drawcalls",
            Self::Stars => "stars",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum PresentArg {
    Immediate,
    Mailbox,
    Fifo,
}

#[derive(Debug, Parser)]
#[command(
    name = "pandora-lab",
    version,
    about = "Scénarios de mesure de Pandora (ADR-0017)"
)]
pub struct Options {
    #[arg(long, value_enum)]
    pub scenario: ScenarioKind,
    /// Dossier de sortie : `frames.csv`, `run.json`, fichiers du scénario, captures.
    #[arg(long, value_name = "DIR")]
    pub out: PathBuf,
    /// Scène de la fixture embarquée : `r1` (14 corps, E1.1, défaut) ou `e12` (contenu d'E1.2 : 26 corps dont 12 lunes,
    /// aplatissement pck00011, ombres actives ; `path` seulement).
    #[arg(long, default_value = "r1")]
    pub scene: String,
    #[arg(long, default_value_t = 60.0)]
    pub duration_s: f64,
    #[arg(long, default_value_t = 10.0)]
    pub warmup_s: f64,
    #[arg(long, value_enum, default_value = "immediate")]
    pub present: PresentArg,
    #[arg(long)]
    pub validation: bool,
    /// Années simulées par seconde murale ; absent : 1 pour `path` et `jitter`, 0 pour les autres.
    #[arg(long)]
    pub warp_years_per_s: Option<f64>,
    /// `path` : capture PNG de la première frame à ce temps mesuré (s, après la chauffe).
    #[arg(long)]
    pub capture_s: Option<f64>,
}

impl Options {
    pub fn validate(&self) -> Result<(), String> {
        if !(self.duration_s.is_finite() && self.duration_s > 0.0) {
            return Err(format!("--duration-s invalide : {}", self.duration_s));
        }
        if !(self.warmup_s.is_finite() && self.warmup_s >= 0.0) {
            return Err(format!("--warmup-s invalide : {}", self.warmup_s));
        }
        if let Some(w) = self.warp_years_per_s
            && !(w.is_finite() && w >= 0.0)
        {
            return Err(format!("--warp-years-per-s invalide : {w}"));
        }
        if let Some(c) = self.capture_s
            && !(c.is_finite() && c >= 0.0)
        {
            return Err(format!("--capture-s invalide : {c}"));
        }
        if !bodies::SCENE_NAMES.contains(&self.scene.as_str()) {
            return Err(format!(
                "scène inconnue : `{}` (parmi {:?})",
                self.scene,
                bodies::SCENE_NAMES
            ));
        }
        if self.scene != "r1" && self.scenario != ScenarioKind::Path {
            return Err(format!(
                "la scène `{}` n'existe que pour le scénario `path`",
                self.scene
            ));
        }
        Ok(())
    }

    /// Cadence de la physique : l'option explicite l'emporte, sinon 1 an/s pour `path` et `jitter` (spec 002 § 4.3).
    pub fn warp_years_per_s(&self) -> f64 {
        self.warp_years_per_s.unwrap_or(match self.scenario {
            ScenarioKind::Path | ScenarioKind::Jitter => 1.0,
            _ => 0.0,
        })
    }
}

fn main() -> ExitCode {
    let options = Options::parse();
    if let Err(e) = options.validate() {
        eprintln!("erreur : {e}");
        return ExitCode::from(2);
    }
    let driver = match scenarios::create(&options) {
        Ok(driver) => driver,
        Err(e) => {
            eprintln!("erreur : {e}");
            return ExitCode::from(2);
        }
    };
    let cfg = AppConfig {
        root: None,
        metrics_dir: Some(options.out.clone()),
        present_mode: match options.present {
            PresentArg::Immediate => PresentModeRequest::Immediate,
            PresentArg::Mailbox => PresentModeRequest::Mailbox,
            PresentArg::Fifo => PresentModeRequest::Fifo,
        },
        force_no_adapter: false,
        validation: options.validation,
        load_scene: false,
        e21_scene: None,
    };
    pandora_app::run(cfg, Some(driver))
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn cli_definition_is_consistent() {
        Options::command().debug_assert();
    }

    fn parse(args: &[&str]) -> Options {
        Options::parse_from(
            ["pandora-lab", "--out", "o"]
                .into_iter()
                .chain(args.iter().copied()),
        )
    }

    #[test]
    fn defaults_follow_the_spec_and_the_scenario() {
        let o = parse(&["--scenario", "path"]);
        assert_eq!(
            (o.duration_s, o.warmup_s, o.scene.as_str()),
            (60.0, 10.0, "r1")
        );
        assert_eq!(o.warp_years_per_s(), 1.0);
        assert_eq!(parse(&["--scenario", "zfight"]).warp_years_per_s(), 0.0);
        assert_eq!(
            parse(&["--scenario", "zfight", "--warp-years-per-s", "2.5"]).warp_years_per_s(),
            2.5
        );
    }

    #[test]
    fn invalid_options_are_refused() {
        for bad in [
            "--duration-s=0",
            "--warmup-s=-1",
            "--scene=r2",
            "--warp-years-per-s=-1",
            "--capture-s=-2",
        ] {
            let o = parse(&["--scenario", "path", bad]);
            assert!(o.validate().is_err(), "{bad}");
        }
        assert!(parse(&["--scenario", "path"]).validate().is_ok());
        assert!(
            parse(&["--scenario", "path", "--scene", "e12"])
                .validate()
                .is_ok()
        );
        assert!(
            parse(&["--scenario", "jitter", "--scene", "e12"])
                .validate()
                .is_err(),
            "e12 n'existe que pour path"
        );
    }
}
