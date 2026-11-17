//! Fichiers du produit (EF-30, EF-31, EF-31b, EF-32, U4c) : l'enchaînement boîte de fichier, ordre à l'hôte, notice de
//! fin (`FileFlow`), sans fenêtre ni hôte : les boîtes natives sont injectées (`file_dialog`), l'ordre est rendu à
//! l'appelant (`product.rs`), ce qui permet de tester tout l'enchaînement avec un hôte réel et sans écran.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use pandora_i18n::keys::ui as ui_keys;
use pandora_model::MessageKey;
use pandora_scenario::ViewState;
use pandora_ui::{FileView, HostNoticeView, NoticeSeverity, UiCommand};
use pandora_world::host::ScenarioConfig;
use pandora_world::{HostCommand, HostNotice};

use crate::file_dialog::{DialogKind, FileKind, PendingConfirm, PendingDialog, protected_folder};
use crate::metrics::GIT_COMMIT;

/// Partie de démonstration livrée (EF-30, D83), relative à la racine des données.
pub const DEMO_GAME_PATH: &str = "data/saves/demo-meteor-moon.pandora-save";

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

/// Opération de fichier en cours (A-32), valeur remplacée à chaque étape.
#[derive(Debug)]
pub enum FileFlow {
    Idle,
    /// Boîte de choix du fichier ouverte (rendu et simulation continuent).
    Dialog(PendingDialog),
    /// Le nom normalisé désigne un autre fichier qui existe : la confirmation d'écrasement est ouverte.
    Overwrite {
        kind: FileKind,
        path: PathBuf,
        answer: PendingConfirm,
    },
    /// Une commande de fichier est partie à l'hôte ; `file` est le nom affiché dans la notice de fin.
    Working {
        file: String,
    },
}

/// Compteurs monotones des issues de fichier, transmis dans `FileView` (le bandeau, borné, ne sert pas de mémoire).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FileCounters {
    /// Enregistrements, exports, chargements et imports réussis.
    pub completed: u64,
    /// Refus ou échecs d'une opération de fichier.
    pub refused: u64,
}

impl FileCounters {
    /// Compteurs après une notice de l'hôte. `working` : une commande de fichier est partie à l'hôte et n'a pas
    /// encore reçu d'issue ; un refus qui arrive alors est celui de cette commande (c'est la règle de `FileFlow::after`).
    pub fn after(self, notice: &HostNotice, working: bool) -> Self {
        match notice {
            HostNotice::Imported(_)
            | HostNotice::GameLoaded(_)
            | HostNotice::Exported(_)
            | HostNotice::GameSaved(_) => Self {
                completed: self.completed.saturating_add(1),
                ..self
            },
            HostNotice::Rejected { .. } if working => Self {
                refused: self.refused.saturating_add(1),
                ..self
            },
            _ => self,
        }
    }

    /// Un refus décidé localement (chemin protégé).
    pub fn refused_locally(self, count: usize) -> Self {
        Self {
            refused: self.refused.saturating_add(count as u64),
            ..self
        }
    }

    /// `FileView` de l'image : l'état du flux et les compteurs.
    pub fn view_of(self, flow: &FileFlow, demo_available: bool) -> FileView {
        FileView {
            completed_ops: self.completed,
            refused_ops: self.refused,
            ..flow.view(demo_available)
        }
    }
}

/// Ordre de fichier prêt pour l'hôte, une fois le chemin choisi et validé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileOrder {
    Save(PathBuf),
    Load(PathBuf),
    Export(PathBuf),
    Import(PathBuf),
}

impl FileOrder {
    pub fn path(&self) -> &Path {
        match self {
            Self::Save(p) | Self::Load(p) | Self::Export(p) | Self::Import(p) => p,
        }
    }

    pub fn kind(&self) -> FileKind {
        match self {
            Self::Save(_) | Self::Load(_) => FileKind::Game,
            Self::Export(_) | Self::Import(_) => FileKind::Scenario,
        }
    }

    /// Ordre pour l'hôte ; `view` (caméra, cible) n'accompagne que les enregistrements.
    pub fn command(self, view: Option<ViewState>) -> HostCommand {
        match self {
            Self::Save(path) => HostCommand::SaveGame { path, view },
            Self::Load(path) => HostCommand::LoadGame(path),
            Self::Export(path) => match view {
                Some(view) => HostCommand::ExportWithView { path, view },
                None => HostCommand::Export(path),
            },
            Self::Import(path) => HostCommand::Import(path),
        }
    }

    fn save(kind: FileKind, path: PathBuf) -> Self {
        match kind {
            FileKind::Game => Self::Save(path),
            FileKind::Scenario => Self::Export(path),
        }
    }

    fn open(kind: FileKind, path: PathBuf) -> Self {
        match kind {
            FileKind::Game => Self::Load(path),
            FileKind::Scenario => Self::Import(path),
        }
    }
}

/// Résultat d'un pas de `FileFlow::step`.
#[derive(Debug)]
pub struct Stepped {
    pub flow: FileFlow,
    /// Ordre à envoyer à l'hôte maintenant ; le flux est alors `Working`.
    pub order: Option<FileOrder>,
    /// Refus décidés ici (chemin protégé), jamais accompagnés d'un ordre.
    pub notices: Vec<HostNoticeView>,
}

impl Stepped {
    fn idle(notices: Vec<HostNoticeView>) -> Self {
        Self {
            flow: FileFlow::Idle,
            order: None,
            notices,
        }
    }

    fn waiting(flow: FileFlow) -> Self {
        Self {
            flow,
            order: None,
            notices: Vec::new(),
        }
    }

    fn send(order: FileOrder) -> Self {
        Self {
            flow: FileFlow::Working {
                file: file_name(order.path()),
            },
            order: Some(order),
            notices: Vec::new(),
        }
    }
}

/// Nom proposé par la boîte « Enregistrer sous » : `partie-AAAA-MM-JJ` ou `scenario-AAAA-MM-JJ`, sans suffixe.
pub fn suggested_name(kind: FileKind, days_since_epoch: i64) -> String {
    let prefix = match kind {
        FileKind::Game => "partie",
        FileKind::Scenario => "scenario",
    };
    let (year, month, day) = civil_from_days(days_since_epoch);
    format!("{prefix}-{year:04}-{month:02}-{day:02}")
}

/// Date civile (calendrier grégorien proleptique) d'un nombre de jours depuis 1970-01-01 (algorithme de H. Hinnant,
/// `civil_from_days`).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let mp = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// Jours écoulés depuis 1970-01-01 (UTC) à l'horloge murale ; 0 si l'horloge est avant 1970.
pub fn days_since_epoch_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| (d.as_secs() / 86_400) as i64)
}

/// Boîte demandée par une commande de fichier de l'interface ; `None` pour toute autre commande.
pub fn dialog_kind_of(command: &UiCommand, days_since_epoch: i64) -> Option<DialogKind> {
    let save = |kind| DialogKind::Save {
        kind,
        suggested: suggested_name(kind, days_since_epoch),
    };
    match command {
        UiCommand::SaveGame => Some(save(FileKind::Game)),
        UiCommand::ExportScenario => Some(save(FileKind::Scenario)),
        UiCommand::LoadGame => Some(DialogKind::Open {
            kind: FileKind::Game,
        }),
        UiCommand::ImportScenario => Some(DialogKind::Open {
            kind: FileKind::Scenario,
        }),
        _ => None,
    }
}

/// Les cinq commandes de fichier (boîte ou démo) sont ignorées tant qu'une opération est en cours (c5).
pub fn is_file_command(command: &UiCommand) -> bool {
    dialog_kind_of(command, 0).is_some() || *command == UiCommand::PlayDemo
}

/// Clé du titre de la boîte.
pub fn title_key(kind: &DialogKind) -> &'static str {
    match kind {
        DialogKind::Save {
            kind: FileKind::Game,
            ..
        } => ui_keys::FILE_SAVE_GAME_TITLE,
        DialogKind::Save {
            kind: FileKind::Scenario,
            ..
        } => ui_keys::FILE_EXPORT_SCENARIO_TITLE,
        DialogKind::Open {
            kind: FileKind::Game,
        } => ui_keys::FILE_LOAD_GAME_TITLE,
        DialogKind::Open {
            kind: FileKind::Scenario,
        } => ui_keys::FILE_IMPORT_SCENARIO_TITLE,
    }
}

/// Clé du nom du filtre de la boîte.
pub fn filter_key(kind: FileKind) -> &'static str {
    match kind {
        FileKind::Game => ui_keys::FILE_FILTER_GAME,
        FileKind::Scenario => ui_keys::FILE_FILTER_SCENARIO,
    }
}

/// Dernier dossier utilisé pour chaque type, gardé le temps de la session (rien n'est écrit sur le disque).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastDirs {
    game: PathBuf,
    scenario: PathBuf,
}

impl LastDirs {
    /// Dossiers par défaut : `<user>/saves` et `<user>/scenarios`.
    pub fn new(user_dir: &Path) -> Self {
        Self {
            game: user_dir.join("saves"),
            scenario: user_dir.join("scenarios"),
        }
    }

    pub fn of(&self, kind: FileKind) -> &Path {
        match kind {
            FileKind::Game => &self.game,
            FileKind::Scenario => &self.scenario,
        }
    }

    /// Dossiers après l'ordre `order` : le dossier du fichier devient celui de son type.
    pub fn after(self, order: &FileOrder) -> Self {
        let Some(dir) = order.path().parent().filter(|d| !d.as_os_str().is_empty()) else {
            return self;
        };
        let dir = dir.to_path_buf();
        match order.kind() {
            FileKind::Game => Self { game: dir, ..self },
            FileKind::Scenario => Self {
                scenario: dir,
                ..self
            },
        }
    }
}

fn protected_notice(folder: &str) -> HostNoticeView {
    HostNoticeView {
        key: MessageKey(Cow::Borrowed(ui_keys::FILE_PATH_PROTECTED)),
        args: vec![("folder".to_owned(), folder.to_owned())],
        severity: NoticeSeverity::Warning,
        report: None,
        event: None,
    }
}

impl FileFlow {
    /// Le flux après une notice de l'hôte : toute issue d'un fichier, réussie ou refusée, ferme `Working`. Une boîte
    /// encore ouverte n'est pas touchée par la notice d'une autre commande.
    pub fn after(self, notice: &HostNotice) -> Self {
        match (self, notice) {
            (
                Self::Working { .. },
                HostNotice::Imported(_)
                | HostNotice::GameLoaded(_)
                | HostNotice::Exported(_)
                | HostNotice::GameSaved(_)
                | HostNotice::Rejected { .. },
            ) => Self::Idle,
            (other, _) => other,
        }
    }

    /// Nom du fichier en cours de traitement.
    pub fn file(&self) -> Option<&str> {
        match self {
            Self::Working { file } => Some(file),
            Self::Idle | Self::Dialog(_) | Self::Overwrite { .. } => None,
        }
    }

    pub fn is_idle(&self) -> bool {
        matches!(self, Self::Idle)
    }

    /// `FileView` de l'image (A-29) ; `demo_available` : la partie livrée existe sur disque. Occupé de l'ouverture de
    /// la boîte à la notice de fin.
    pub fn view(&self, demo_available: bool) -> FileView {
        FileView {
            busy: !self.is_idle(),
            demo_available,
            completed_ops: 0,
            refused_ops: 0,
        }
    }

    /// Ouvre une boîte si rien n'est en cours ; sinon la commande est ignorée et `open` n'est pas appelée (c5).
    pub fn begun(self, open: impl FnOnce() -> PendingDialog) -> Self {
        match self {
            Self::Idle => Self::Dialog(open()),
            busy => busy,
        }
    }

    /// Démarre la démo : seulement au repos.
    pub fn demo_begun(self, file: String) -> Self {
        match self {
            Self::Idle => Self::Working { file },
            busy => busy,
        }
    }

    /// Un pas par image : sonde la boîte ou la confirmation ouverte. `root` : racine de l'application (chemins
    /// protégés) ; `confirm` ouvre la confirmation d'écrasement du chemin normalisé.
    pub fn step(
        self,
        root: &Path,
        confirm: impl FnOnce(FileKind, &Path) -> PendingConfirm,
    ) -> Stepped {
        match self {
            Self::Idle | Self::Working { .. } => Stepped::waiting(self),
            Self::Dialog(dialog) => {
                let kind = dialog.kind().clone();
                match dialog.poll() {
                    Err(dialog) => Stepped::waiting(Self::Dialog(dialog)),
                    Ok(None) => Stepped::idle(Vec::new()),
                    Ok(Some(picked)) => chosen(&kind, picked, root, confirm),
                }
            }
            Self::Overwrite { kind, path, answer } => match answer.poll() {
                Err(answer) => Stepped::waiting(Self::Overwrite { kind, path, answer }),
                Ok(true) => Stepped::send(FileOrder::save(kind, path)),
                Ok(false) => Stepped::idle(Vec::new()),
            },
        }
    }
}

/// Suite d'une boîte validée : « Ouvrir » part tel quel (toute la validation est dans l'hôte) ; « Enregistrer »
/// normalise le suffixe, refuse `data/` et `assets/`, demande confirmation si la normalisation désigne un autre
/// fichier existant (la boîte de Windows ne confirme que le nom qu'elle a vu).
fn chosen(
    kind: &DialogKind,
    picked: PathBuf,
    root: &Path,
    confirm: impl FnOnce(FileKind, &Path) -> PendingConfirm,
) -> Stepped {
    let DialogKind::Save { kind: file, .. } = kind else {
        return Stepped::send(FileOrder::open(kind.kind(), picked));
    };
    let path = crate::file_dialog::normalized_save_path(&picked, *file);
    if let Some(folder) = protected_folder(&path, root) {
        return Stepped::idle(vec![protected_notice(folder)]);
    }
    if path != picked && path.exists() {
        let answer = confirm(*file, &path);
        return Stepped::waiting(FileFlow::Overwrite {
            kind: *file,
            path,
            answer,
        });
    }
    Stepped::send(FileOrder::save(*file, path))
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
            ui_keys::NOTICE_SCENARIO_IMPORTED,
            current,
            NoticeSeverity::Info,
        ))
        .chain(warnings(w))
        .collect(),
        HostNotice::GameLoaded(w) => std::iter::once(notice(
            ui_keys::NOTICE_GAME_LOADED,
            current,
            NoticeSeverity::Info,
        ))
        .chain(warnings(w))
        .collect(),
        HostNotice::Exported(p) => vec![notice(
            ui_keys::NOTICE_SCENARIO_EXPORTED,
            &file_name(p),
            NoticeSeverity::Info,
        )],
        HostNotice::GameSaved(p) => vec![notice(
            ui_keys::NOTICE_GAME_SAVED,
            &file_name(p),
            NoticeSeverity::Info,
        )],
        _ => Vec::new(),
    }
}

/// Une notice de l'hôte qui remplace le monde : le produit restaure la vue et vide la sélection (§ 2.4).
pub fn replaces_world(notice: &HostNotice) -> bool {
    matches!(notice, HostNotice::Imported(_) | HostNotice::GameLoaded(_))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file_dialog::FileKind::{Game, Scenario};
    use pandora_scenario::ImportWarning;
    use pandora_ui::NoticeSeverity;
    use pandora_world::HostNotice;
    use std::cell::Cell;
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

    fn working() -> FileFlow {
        FileFlow::Working {
            file: "x".to_owned(),
        }
    }

    #[test]
    fn the_flow_is_busy_from_the_dialog_to_the_final_notice() {
        assert!(!FileFlow::Idle.view(true).busy);
        assert!(working().view(true).busy);
        assert!(working().view(true).demo_available);
        assert!(!working().view(false).demo_available);
        let open = PendingDialog::answered(DialogKind::Open { kind: Game }, None);
        assert!(FileFlow::Dialog(open).view(true).busy);
        let asking = FileFlow::Overwrite {
            kind: Game,
            path: PathBuf::from("a"),
            answer: PendingConfirm::answered(true),
        };
        assert!(asking.view(true).busy);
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
            assert!(working().after(&done).is_idle(), "{done:?}");
        }
        let progress = HostNotice::Progress {
            replay_fraction: 0.5,
        };
        assert!(matches!(
            working().after(&progress),
            FileFlow::Working { .. }
        ));
        // Le refus d'une autre commande ne ferme pas une boîte encore ouverte.
        let open = PendingDialog::new(DialogKind::Open { kind: Game }, std::future::pending());
        let rejected = HostNotice::Rejected {
            key: pandora_model::MessageKey::from_static("time-invalid-warp"),
            args: Vec::new(),
        };
        assert!(matches!(
            FileFlow::Dialog(open).after(&rejected),
            FileFlow::Dialog(_)
        ));
    }

    #[test]
    fn counters_never_depend_on_the_bandeau() {
        let done = [
            HostNotice::Imported(Vec::new()),
            HostNotice::GameLoaded(Vec::new()),
            HostNotice::Exported(PathBuf::from("a")),
            HostNotice::GameSaved(PathBuf::from("a")),
        ];
        let mut counters = FileCounters::default();
        for (i, notice) in done.iter().enumerate() {
            counters = counters.after(notice, true);
            assert_eq!(counters.completed, i as u64 + 1);
        }
        let rejected = HostNotice::Rejected {
            key: pandora_model::MessageKey::from_static("world-command-unavailable"),
            args: Vec::new(),
        };
        // Un refus sans opération de fichier en cours n'est pas un refus de fichier.
        assert_eq!(counters.after(&rejected, false).refused, 0);
        let counters = counters.after(&rejected, true).refused_locally(2);
        assert_eq!((counters.completed, counters.refused), (4, 3));
        let progress = HostNotice::Progress {
            replay_fraction: 0.5,
        };
        assert_eq!(counters.after(&progress, true), counters);
        let view = counters.view_of(&FileFlow::Idle, true);
        assert_eq!((view.completed_ops, view.refused_ops), (4, 3));
        assert!(view.demo_available && !view.busy);
    }

    #[test]
    fn the_demo_game_lives_under_data_saves() {
        assert_eq!(DEMO_GAME_PATH, "data/saves/demo-meteor-moon.pandora-save");
    }

    // --- U4c : enchaînement boîte, ordre, refus ---------------------------------------------------------------

    fn root() -> PathBuf {
        let root = std::env::temp_dir().join(format!("pandora-flow-{}", std::process::id()));
        std::fs::create_dir_all(root.join("data")).expect("data");
        std::fs::create_dir_all(root.join("assets")).expect("assets");
        std::fs::create_dir_all(root.join("user")).expect("user");
        root
    }

    fn never_confirm(_: FileKind, _: &Path) -> PendingConfirm {
        panic!("aucune confirmation attendue");
    }

    fn dialog(kind: DialogKind, answer: Option<PathBuf>) -> FileFlow {
        FileFlow::Idle.begun(|| PendingDialog::answered(kind, answer))
    }

    fn save(kind: FileKind) -> DialogKind {
        DialogKind::Save {
            kind,
            suggested: "s".to_owned(),
        }
    }

    #[test]
    fn open_dialogs_send_the_chosen_file_as_is_and_the_flow_works() {
        let root = root();
        for (kind, order) in [
            (Game, FileOrder::Load as fn(PathBuf) -> FileOrder),
            (Scenario, FileOrder::Import),
        ] {
            // Aucune normalisation à l'ouverture, même d'un chemin sous `data/` (la démo y vit).
            let picked = root.join("data").join("quelconque.bin");
            let step =
                dialog(DialogKind::Open { kind }, Some(picked.clone())).step(&root, never_confirm);
            assert_eq!(step.order, Some(order(picked)));
            assert!(step.notices.is_empty());
            assert_eq!(step.flow.file(), Some("quelconque.bin"));
        }
    }

    #[test]
    fn a_cancelled_dialog_returns_to_idle_without_order_or_notice() {
        let root = root();
        for kind in [save(Game), save(Scenario), DialogKind::Open { kind: Game }] {
            let step = dialog(kind, None).step(&root, never_confirm);
            assert!(step.flow.is_idle() && step.order.is_none() && step.notices.is_empty());
        }
    }

    #[test]
    fn an_open_dialog_stays_open_until_answered() {
        let root = root();
        let kind = DialogKind::Open { kind: Game };
        let flow = FileFlow::Idle.begun(|| PendingDialog::new(kind, std::future::pending()));
        let step = flow.step(&root, never_confirm);
        assert!(matches!(step.flow, FileFlow::Dialog(_)) && step.order.is_none());
        assert!(step.flow.view(true).busy);
    }

    #[test]
    fn c4_saves_get_the_suffix_and_start_with_the_view() {
        let root = root();
        let dir = root.join("user");
        let step = dialog(save(Game), Some(dir.join("a.json"))).step(&root, never_confirm);
        let order = step.order.expect("ordre");
        assert_eq!(order, FileOrder::Save(dir.join("a.pandora-save")));
        let view = ViewState {
            target: None,
            camera: pandora_model::galactic::solar_system_origin(),
            orientation_xyzw: [0.0, 0.0, 0.0, 1.0],
        };
        assert!(matches!(
            order.command(Some(view)),
            HostCommand::SaveGame { path, view: Some(_) } if path == dir.join("a.pandora-save")
        ));
        let step = dialog(save(Scenario), Some(dir.join("b"))).step(&root, never_confirm);
        let order = step.order.expect("ordre");
        assert_eq!(order, FileOrder::Export(dir.join("b.pandora.json")));
        assert!(matches!(
            order.command(Some(view)),
            HostCommand::ExportWithView { .. }
        ));
        assert_eq!(
            FileOrder::Load(dir.join("a")).command(Some(view)),
            HostCommand::LoadGame(dir.join("a"))
        );
        assert_eq!(
            FileOrder::Import(dir.join("a")).command(Some(view)),
            HostCommand::Import(dir.join("a"))
        );
    }

    #[test]
    fn c3_saving_under_data_or_assets_is_refused_locally() {
        let root = root();
        for kind in [Game, Scenario] {
            for folder in ["data", "assets"] {
                let picked = root.join(folder).join("x");
                let step = dialog(save(kind), Some(picked)).step(&root, never_confirm);
                assert!(step.order.is_none(), "{kind:?} {folder}");
                assert!(step.flow.is_idle());
                assert_eq!(step.notices.len(), 1);
                assert_eq!(step.notices[0].key.0, "ui-file-path-protected");
                assert_eq!(step.notices[0].severity, NoticeSeverity::Warning);
                assert_eq!(
                    step.notices[0].args,
                    vec![("folder".to_owned(), folder.to_owned())]
                );
            }
        }
    }

    #[test]
    fn e8_a_normalised_name_that_exists_asks_before_replacing() {
        let root = root();
        let dir = root.join("user");
        let existing = dir.join("e8.pandora-save");
        std::fs::write(&existing, b"x").expect("fichier");
        let asked = Cell::new(None);
        let step = dialog(save(Game), Some(dir.join("e8.json"))).step(&root, |_, p| {
            asked.set(Some(p.to_path_buf()));
            PendingConfirm::answered(false)
        });
        assert_eq!(asked.take(), Some(existing.clone()));
        assert!(step.order.is_none() && step.flow.view(true).busy);
        // Refus : retour au repos, rien n'est envoyé.
        let step = step.flow.step(&root, never_confirm);
        assert!(step.flow.is_idle() && step.order.is_none());
        // Accord : l'ordre part vers le fichier normalisé.
        let step = dialog(save(Game), Some(dir.join("e8.json")))
            .step(&root, |_, _| PendingConfirm::answered(true))
            .flow
            .step(&root, never_confirm);
        assert_eq!(step.order, Some(FileOrder::Save(existing.clone())));
        // Sans changement de nom, la boîte de Windows a déjà demandé : aucune seconde question.
        let step = dialog(save(Game), Some(existing.clone())).step(&root, never_confirm);
        assert_eq!(step.order, Some(FileOrder::Save(existing.clone())));
        // Nom normalisé qui n'existe pas : aucune question.
        let step = dialog(save(Game), Some(dir.join("e8-neuf.json"))).step(&root, never_confirm);
        assert!(step.order.is_some());
        let _ = std::fs::remove_file(existing);
    }

    #[test]
    fn c5_no_second_dialog_or_demo_while_busy() {
        let opened = Cell::new(0_u32);
        let open = || {
            opened.set(opened.get() + 1);
            PendingDialog::answered(DialogKind::Open { kind: Game }, None)
        };
        let busy = FileFlow::Idle.begun(open);
        assert_eq!(opened.get(), 1);
        let busy = busy.begun(open);
        assert_eq!(opened.get(), 1, "la seconde boîte n'est pas ouverte");
        assert!(matches!(
            busy.demo_begun("d".to_owned()),
            FileFlow::Dialog(_)
        ));
        assert!(matches!(working().begun(open), FileFlow::Working { .. }));
        assert_eq!(opened.get(), 1);
        assert!(matches!(
            working().demo_begun("d".to_owned()),
            FileFlow::Working { file } if file == "x"
        ));
        assert!(matches!(
            FileFlow::Idle.demo_begun("d".to_owned()),
            FileFlow::Working { file } if file == "d"
        ));
        for command in [
            UiCommand::SaveGame,
            UiCommand::LoadGame,
            UiCommand::ExportScenario,
            UiCommand::ImportScenario,
            UiCommand::PlayDemo,
        ] {
            assert!(is_file_command(&command), "{command:?}");
        }
        assert!(!is_file_command(&UiCommand::Pause(true)));
        assert!(!is_file_command(&UiCommand::Quit));
    }

    #[test]
    fn commands_choose_their_dialog_and_proposed_name() {
        // 2026-01-01 = 20 454 jours après 1970-01-01.
        assert_eq!(
            dialog_kind_of(&UiCommand::SaveGame, 20_454),
            Some(DialogKind::Save {
                kind: Game,
                suggested: "partie-2026-01-01".to_owned()
            })
        );
        assert_eq!(
            dialog_kind_of(&UiCommand::ExportScenario, 20_454),
            Some(DialogKind::Save {
                kind: Scenario,
                suggested: "scenario-2026-01-01".to_owned()
            })
        );
        assert_eq!(
            dialog_kind_of(&UiCommand::LoadGame, 0),
            Some(DialogKind::Open { kind: Game })
        );
        assert_eq!(
            dialog_kind_of(&UiCommand::ImportScenario, 0),
            Some(DialogKind::Open { kind: Scenario })
        );
        assert_eq!(dialog_kind_of(&UiCommand::PlayDemo, 0), None);
        assert_eq!(suggested_name(Game, 0), "partie-1970-01-01");
        // 2024-02-29 (année bissextile) = 19 782 ; 2000-03-01 = 11 017.
        assert_eq!(suggested_name(Game, 19_782), "partie-2024-02-29");
        assert_eq!(suggested_name(Game, 11_017), "partie-2000-03-01");
        assert_eq!(suggested_name(Game, -1), "partie-1969-12-31");
    }

    #[test]
    fn every_dialog_text_is_a_registered_key() {
        for kind in [
            save(Game),
            save(Scenario),
            DialogKind::Open { kind: Game },
            DialogKind::Open { kind: Scenario },
        ] {
            assert!(pandora_i18n::keys::ALL.contains(&title_key(&kind)));
            assert!(pandora_i18n::keys::ALL.contains(&filter_key(kind.kind())));
        }
    }

    #[test]
    fn the_last_folder_of_each_kind_is_remembered() {
        let user = PathBuf::from("user");
        let dirs = LastDirs::new(&user);
        assert_eq!(dirs.of(Game), user.join("saves"));
        assert_eq!(dirs.of(Scenario), user.join("scenarios"));
        let elsewhere = PathBuf::from("ailleurs");
        let dirs = dirs.after(&FileOrder::Load(elsewhere.join("a.pandora-save")));
        assert_eq!(dirs.of(Game), elsewhere);
        assert_eq!(dirs.of(Scenario), user.join("scenarios"));
        let dirs = dirs.after(&FileOrder::Export(elsewhere.join("sous").join("s.json")));
        assert_eq!(dirs.of(Scenario), elsewhere.join("sous"));
        // Un nom sans dossier ne change rien.
        let same = dirs.clone().after(&FileOrder::Save(PathBuf::from("nu")));
        assert_eq!(same, dirs);
    }

    #[test]
    fn a_world_replacing_notice_is_an_import_or_a_loaded_game() {
        assert!(replaces_world(&HostNotice::Imported(Vec::new())));
        assert!(replaces_world(&HostNotice::GameLoaded(Vec::new())));
        assert!(!replaces_world(&HostNotice::Exported(PathBuf::from("a"))));
        assert!(!replaces_world(&HostNotice::GameSaved(PathBuf::from("a"))));
    }
}
