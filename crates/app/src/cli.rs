//! Options de ligne de commande de `pandora` : `[--root DIR] [--metrics DIR] [--present-mode ...]
//! [--force-no-adapter] [--validation] [--load-scene]` (lot R0). L'exécutable n'a pas de console : toute erreur de clap et toute
//! sortie `--help` / `--version` passent par la boîte de dialogue.

use std::ffi::OsString;
use std::path::PathBuf;

use clap::{Parser, ValueEnum};
use pandora_render::PresentModeRequest;
use pandora_win_dialog::DialogKind;

use crate::AppConfig;
use crate::e21_scene::E21Variant;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum PresentModeArg {
    Immediate,
    Mailbox,
    Fifo,
}

impl From<PresentModeArg> for PresentModeRequest {
    fn from(arg: PresentModeArg) -> Self {
        match arg {
            PresentModeArg::Immediate => Self::Immediate,
            PresentModeArg::Mailbox => Self::Mailbox,
            PresentModeArg::Fifo => Self::Fifo,
        }
    }
}

#[derive(Debug, Parser)]
#[command(
    name = "pandora",
    version,
    about = "Pandora : simulateur du système solaire"
)]
pub struct Cli {
    /// Dossier contenant `data/` et `assets/` (défaut : dossier de l'exécutable ou ses ancêtres).
    #[arg(long, value_name = "DIR")]
    pub root: Option<PathBuf>,
    /// Écrit `frames.csv` et `run.json` dans ce dossier.
    #[arg(long, value_name = "DIR")]
    pub metrics: Option<PathBuf>,
    #[arg(long, value_enum, default_value = "fifo")]
    pub present_mode: PresentModeArg,
    /// Test d'EF-34b : simule l'absence d'adaptateur compatible.
    #[arg(long)]
    pub force_no_adapter: bool,
    /// Couches de validation Vulkan.
    #[arg(long)]
    pub validation: bool,
    /// MODE DE MESURE (ENF-26, campagne de performance) : charge la scène de charge, 300 corps massifs et 10^4 masses-tests
    /// synthétiques (`load_scene.rs`), au 1980-01-01. Pas une fonction utilisateur ; sans elle, le produit est inchangé.
    #[arg(long)]
    pub load_scene: bool,
    /// MODE DE MESURE (CA-169, banc d'entrée d'E2.1) : ajoute au monde du produit les astres de la scène de référence E2.1
    /// (`reference`) ou de sa variante serrée (`tight`), au 1980-01-01 (`e21_scene.rs`). Pas une fonction utilisateur.
    #[arg(long, value_enum, value_name = "SCENE", conflicts_with = "load_scene")]
    pub e21_scene: Option<E21Variant>,
}

impl From<Cli> for AppConfig {
    fn from(cli: Cli) -> Self {
        Self {
            root: cli.root,
            metrics_dir: cli.metrics,
            present_mode: cli.present_mode.into(),
            force_no_adapter: cli.force_no_adapter,
            validation: cli.validation,
            load_scene: cli.load_scene,
            e21_scene: cli.e21_scene,
        }
    }
}

/// Analyse `args` (premier élément : nom du programme). Erreur de clap ou `--help` : le texte part vers `show` et
/// l'`Err` porte le code de sortie à rendre (0 pour l'aide).
pub fn parse_args<I, T>(args: I, show: &dyn Fn(DialogKind, &str, &str)) -> Result<AppConfig, i32>
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    match Cli::try_parse_from(args) {
        Ok(cli) => Ok(cli.into()),
        Err(e) => {
            let kind = if e.use_stderr() {
                DialogKind::Error
            } else {
                DialogKind::Warning
            };
            show(kind, "Pandora", &e.render().to_string());
            Err(e.exit_code())
        }
    }
}

/// Analyse `std::env::args_os` ; en cas d'erreur ou d'aide, affiche la boîte de dialogue et termine le processus.
pub fn parse_from_env() -> AppConfig {
    parse_args(std::env::args_os(), &pandora_win_dialog::show)
        .unwrap_or_else(|code| std::process::exit(code))
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;
    use std::cell::RefCell;

    #[test]
    fn cli_definition_is_consistent() {
        Cli::command().debug_assert();
    }

    #[test]
    fn defaults_are_the_product_defaults() {
        let cfg =
            parse_args(["pandora"], &|_, _, _| panic!("aucune boîte attendue")).expect("valide");
        assert_eq!(cfg.present_mode, PresentModeRequest::Fifo);
        assert!(
            !cfg.force_no_adapter
                && !cfg.validation
                && !cfg.load_scene
                && cfg.e21_scene.is_none()
                && cfg.root.is_none()
                && cfg.metrics_dir.is_none()
        );
    }

    #[test]
    fn every_option_is_read() {
        let cfg = parse_args(
            [
                "pandora",
                "--root",
                "d",
                "--metrics",
                "m",
                "--present-mode",
                "mailbox",
                "--force-no-adapter",
                "--validation",
                "--load-scene",
            ],
            &|_, _, _| panic!("aucune boîte attendue"),
        )
        .expect("valide");
        assert_eq!(cfg.root, Some(PathBuf::from("d")));
        assert_eq!(cfg.metrics_dir, Some(PathBuf::from("m")));
        assert_eq!(cfg.present_mode, PresentModeRequest::Mailbox);
        assert!(cfg.force_no_adapter && cfg.validation && cfg.load_scene);
    }

    #[test]
    fn the_e21_scene_is_read_and_excludes_the_load_scene() {
        let silent = |_: DialogKind, _: &str, _: &str| {};
        for (text, variant) in [
            ("reference", E21Variant::Reference),
            ("tight", E21Variant::Tight),
        ] {
            let cfg = parse_args(["pandora", "--e21-scene", text], &silent).expect("valide");
            assert_eq!(cfg.e21_scene, Some(variant));
            assert!(!cfg.load_scene);
        }
        for args in [
            vec!["pandora", "--e21-scene"],
            vec!["pandora", "--e21-scene", "other"],
            vec!["pandora", "--e21-scene", "tight", "--load-scene"],
        ] {
            assert_eq!(parse_args(args, &silent).map(|_| ()), Err(2));
        }
    }

    #[test]
    fn clap_errors_and_help_go_through_the_dialog() {
        let shown = RefCell::new(Vec::new());
        let record =
            |k: DialogKind, _: &str, body: &str| shown.borrow_mut().push((k, body.to_owned()));
        assert_eq!(
            parse_args(["pandora", "--bogus"], &record).map(|_| ()),
            Err(2)
        );
        assert_eq!(
            parse_args(["pandora", "--help"], &record).map(|_| ()),
            Err(0)
        );
        let shown = shown.into_inner();
        assert_eq!(shown[0].0, DialogKind::Error);
        assert!(shown[0].1.contains("--bogus"));
        assert_eq!(shown[1].0, DialogKind::Warning);
        assert!(shown[1].1.contains("--present-mode"));
    }
}
