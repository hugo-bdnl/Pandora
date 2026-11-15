//! Fichiers du produit (EF-30, EF-31, EF-31b, EF-32) : couture de U4a. Reste à U4c : les boîtes de dialogue natives
//! (`FileFlow::Dialog`) et le routage de `SaveGame`, `LoadGame`, `ExportScenario` et `ImportScenario`.

use std::borrow::Cow;
use std::path::Path;

use pandora_model::MessageKey;
use pandora_ui::{FileView, HostNoticeView, NoticeSeverity};
use pandora_world::HostNotice;
use pandora_world::host::ScenarioConfig;

use crate::metrics::GIT_COMMIT;

/// Partie de démonstration livrée (EF-30, D83), relative à la racine des données.
pub const DEMO_GAME_PATH: &str = "data/saves/demo-meteor-moon.pandora-save";

// Clés des notices de fichier, enregistrées dans `i18n::keys::ui` et les `.ftl` par U4b (`ui-notice-*`, A-30). En
// attendant, elles sont ici : l'UI affiche la clé brute si le texte manque.
pub const NOTICE_SCENARIO_IMPORTED: &str = "ui-notice-scenario-imported";
pub const NOTICE_SCENARIO_EXPORTED: &str = "ui-notice-scenario-exported";
pub const NOTICE_GAME_SAVED: &str = "ui-notice-game-saved";
pub const NOTICE_GAME_LOADED: &str = "ui-notice-game-loaded";

/// Ce que l'hôte doit savoir pour exporter, importer et valider un fichier (A-35) : version, commit du build, clés de
/// message de `i18n`. Installée au démarrage, avant toute commande.
///
/// Générateurs : liste vide. Leur seule source est une crate que le graphe du lot (`lab/tests/workspace_graph.rs`) et
/// CA-64 interdisent à `app` ; un fichier qui en cite un est donc refusé jusqu'à ce que `world` réexporte le couple
/// (identifiant, version) ou que le graphe l'admette (écart à W-9, signalé à l'orchestrateur).
pub fn scenario_config() -> ScenarioConfig {
    ScenarioConfig {
        app_version: env!("CARGO_PKG_VERSION").to_owned(),
        build_id: GIT_COMMIT.to_owned(),
        known_message_keys: pandora_i18n::keys::ALL,
        known_generators: Vec::new(),
    }
}

/// Opération de fichier en cours (A-32), valeur remplacée à chaque notice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileFlow {
    Idle,
    /// Une commande de fichier est partie à l'hôte ; `file` est le nom affiché dans la notice de fin.
    Working {
        file: String,
    },
}

impl FileFlow {
    /// Le flux après une notice de l'hôte : toute issue d'un fichier, réussie ou refusée, le ramène au repos.
    pub fn after(self, notice: &HostNotice) -> Self {
        match notice {
            HostNotice::Imported(_)
            | HostNotice::GameLoaded(_)
            | HostNotice::Exported(_)
            | HostNotice::GameSaved(_)
            | HostNotice::Rejected { .. } => Self::Idle,
            _ => self,
        }
    }

    /// Nom du fichier en cours de traitement.
    pub fn file(&self) -> Option<&str> {
        match self {
            Self::Idle => None,
            Self::Working { file } => Some(file),
        }
    }

    /// `FileView` de l'image (A-29) ; `demo_available` : la partie livrée existe sur disque.
    pub fn view(&self, demo_available: bool) -> FileView {
        FileView {
            busy: matches!(self, Self::Working { .. }),
            demo_available,
        }
    }
}

/// Nom de fichier d'un chemin, sans dossier.
pub fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

fn notice(key: &'static str, file: &str, severity: NoticeSeverity) -> HostNoticeView {
    HostNoticeView {
        key: MessageKey(Cow::Borrowed(key)),
        args: vec![("file".to_owned(), file.to_owned())],
        severity,
        report: None,
        event: None,
    }
}

fn warnings(list: &[pandora_scenario::ImportWarning]) -> impl Iterator<Item = HostNoticeView> + '_ {
    list.iter().map(|w| HostNoticeView {
        key: MessageKey(Cow::Borrowed(w.message_key())),
        args: w.message_args(),
        severity: NoticeSeverity::Warning,
        report: None,
        event: None,
    })
}

/// A-30 : notices de fichier d'une notice de l'hôte. `Imported` et `GameLoaded` donnent une `Info` (argument `file` : le
/// nom en cours, `file`) puis une `Warning` par avertissement ; `Exported` et `GameSaved` une `Info` portant le nom du
/// fichier écrit. Toute autre notice : rien (`product::notice_view` s'en charge).
pub fn file_notice_views(notice_in: &HostNotice, file: Option<&str>) -> Vec<HostNoticeView> {
    let current = file.unwrap_or_default();
    match notice_in {
        HostNotice::Imported(w) => std::iter::once(notice(
            NOTICE_SCENARIO_IMPORTED,
            current,
            NoticeSeverity::Info,
        ))
        .chain(warnings(w))
        .collect(),
        HostNotice::GameLoaded(w) => {
            std::iter::once(notice(NOTICE_GAME_LOADED, current, NoticeSeverity::Info))
                .chain(warnings(w))
                .collect()
        }
        HostNotice::Exported(p) => vec![notice(
            NOTICE_SCENARIO_EXPORTED,
            &file_name(p),
            NoticeSeverity::Info,
        )],
        HostNotice::GameSaved(p) => vec![notice(
            NOTICE_GAME_SAVED,
            &file_name(p),
            NoticeSeverity::Info,
        )],
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pandora_scenario::ImportWarning;
    use pandora_ui::NoticeSeverity;
    use pandora_world::HostNotice;
    use std::path::PathBuf;

    #[test]
    fn the_scenario_config_matches_the_cli_limits() {
        let c = scenario_config();
        assert_eq!(c.build_id, crate::metrics::GIT_COMMIT);
        assert_eq!(c.known_message_keys, pandora_i18n::keys::ALL);
        assert_eq!(c.app_version, env!("CARGO_PKG_VERSION"));
    }

    fn digest() -> ImportWarning {
        ImportWarning::DataDigestMismatch {
            path: "data/sources.json".to_owned(),
        }
    }

    #[test]
    fn file_notices_become_info_and_warnings() {
        let imported = file_notice_views(&HostNotice::Imported(Vec::new()), Some("a.pandora.json"));
        assert_eq!(imported.len(), 1);
        assert_eq!(imported[0].severity, NoticeSeverity::Info);
        assert_eq!(imported[0].key.0, "ui-notice-scenario-imported");
        assert_eq!(
            imported[0].args,
            vec![("file".to_owned(), "a.pandora.json".to_owned())]
        );

        let loaded = file_notice_views(
            &HostNotice::GameLoaded(vec![digest()]),
            Some("b.pandora-save"),
        );
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].severity, NoticeSeverity::Info);
        assert_eq!(loaded[0].key.0, "ui-notice-game-loaded");
        assert_eq!(loaded[1].severity, NoticeSeverity::Warning);
        assert_eq!(loaded[1].key.0, digest().message_key());
        assert_eq!(loaded[1].args, digest().message_args());

        let exported = file_notice_views(
            &HostNotice::Exported(PathBuf::from("dir").join("s.pandora.json")),
            None,
        );
        assert_eq!(exported.len(), 1);
        assert_eq!(exported[0].key.0, "ui-notice-scenario-exported");
        assert_eq!(
            exported[0].args,
            vec![("file".to_owned(), "s.pandora.json".to_owned())]
        );

        let saved = file_notice_views(
            &HostNotice::GameSaved(PathBuf::from("dir").join("g.pandora-save")),
            None,
        );
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].severity, NoticeSeverity::Info);
        assert_eq!(saved[0].key.0, "ui-notice-game-saved");
        assert_eq!(
            saved[0].args,
            vec![("file".to_owned(), "g.pandora-save".to_owned())]
        );
    }

    #[test]
    fn other_notices_give_no_file_notice() {
        assert!(
            file_notice_views(
                &HostNotice::Progress {
                    replay_fraction: 0.5
                },
                None
            )
            .is_empty()
        );
    }

    #[test]
    fn the_flow_is_busy_only_while_working_and_ends_on_any_file_outcome() {
        assert!(!FileFlow::Idle.view(true).busy);
        let working = FileFlow::Working {
            file: "x".to_owned(),
        };
        assert!(working.view(true).busy);
        assert!(working.view(true).demo_available);
        assert!(!working.view(false).demo_available);
        for done in [
            HostNotice::Imported(Vec::new()),
            HostNotice::GameLoaded(Vec::new()),
            HostNotice::Exported(PathBuf::from("a")),
            HostNotice::GameSaved(PathBuf::from("a")),
            HostNotice::Rejected {
                key: pandora_model::MessageKey::from_static("world-command-unavailable"),
                args: Vec::new(),
            },
        ] {
            assert_eq!(working.clone().after(&done), FileFlow::Idle, "{done:?}");
        }
        let progress = HostNotice::Progress {
            replay_fraction: 0.5,
        };
        assert_eq!(working.clone().after(&progress), working);
    }

    #[test]
    fn the_demo_game_lives_under_data_saves() {
        assert_eq!(DEMO_GAME_PATH, "data/saves/demo-meteor-moon.pandora-save");
    }
}
