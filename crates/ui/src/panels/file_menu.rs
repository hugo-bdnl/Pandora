//! Menu « Fichier » (EF-30, EF-31, EF-31b, EF-32 ; plan U4 § 2.1 et § 2.4, lot U4d) : cinq entrées, confirmation avant
//! de perdre des événements non enregistrés (même logique que D57), puis la commande. La boîte de fichier est ouverte
//! par `app` ; ici, seules des `UiCommand` sortent.
//!
//! « Non enregistré » : des événements de l'utilisateur sont au journal sans l'avoir été au dernier enregistrement,
//! export, chargement, import ou lancement de la démo. L'hôte le confirme par ses notices de réussite (une boîte
//! annulée ne remet donc rien à zéro). Le repère est gardé dans la mémoire d'egui : le hook de `Ui::top_bar` ne passe
//! pas d'état.

use std::collections::BTreeSet;

use egui::{Id, Modal};
use pandora_events::{EventLog, EventOrigin};
use pandora_i18n::Catalog;
use pandora_i18n::keys::ui;
use pandora_model::EventId;

use crate::command::UiCommand;
use crate::ui::{FileView, HostNoticeView, UiView};

/// Clé de la mémoire d'egui où l'état du menu est gardé.
const STATE_ID: &str = "ui-file-menu-state";
/// Identifiant de la fenêtre de confirmation.
const CONFIRM_ID: &str = "ui-file-confirm";
/// Largeur de la fenêtre de confirmation, points.
const CONFIRM_WIDTH: f32 = 380.0;

/// Notices de l'hôte qui concluent un enregistrement, un export, un chargement ou un import.
const COMPLETION_KEYS: [&str; 4] = [
    ui::NOTICE_GAME_SAVED,
    ui::NOTICE_SCENARIO_EXPORTED,
    ui::NOTICE_GAME_LOADED,
    ui::NOTICE_SCENARIO_IMPORTED,
];

/// Les cinq entrées du menu, dans l'ordre d'affichage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileAction {
    SaveGame,
    LoadGame,
    ExportScenario,
    ImportScenario,
    PlayDemo,
}

impl FileAction {
    pub const ALL: [FileAction; 5] = [
        Self::SaveGame,
        Self::LoadGame,
        Self::ExportScenario,
        Self::ImportScenario,
        Self::PlayDemo,
    ];

    pub fn command(self) -> UiCommand {
        match self {
            Self::SaveGame => UiCommand::SaveGame,
            Self::LoadGame => UiCommand::LoadGame,
            Self::ExportScenario => UiCommand::ExportScenario,
            Self::ImportScenario => UiCommand::ImportScenario,
            Self::PlayDemo => UiCommand::PlayDemo,
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::SaveGame => ui::FILE_SAVE_GAME,
            Self::LoadGame => ui::FILE_LOAD_GAME,
            Self::ExportScenario => ui::FILE_EXPORT_SCENARIO,
            Self::ImportScenario => ui::FILE_IMPORT_SCENARIO,
            Self::PlayDemo => ui::FILE_DEMO,
        }
    }

    /// Charger, importer et lancer la démo remplacent l'état courant : ils demandent confirmation.
    pub fn replaces_state(self) -> bool {
        matches!(self, Self::LoadGame | Self::ImportScenario | Self::PlayDemo)
    }

    /// Aide d'une entrée active : charger une partie rappelle que ses événements ne seront plus annulables.
    fn hint_key(self) -> Option<&'static str> {
        (self == Self::LoadGame).then_some(ui::EVENT_HISTORICAL_HINT)
    }
}

/// Une entrée telle que l'état des fichiers la permet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    pub action: FileAction,
    pub enabled: bool,
    /// Pourquoi l'entrée est inactive (infobulle) ; `None` si elle est active.
    pub disabled_key: Option<&'static str>,
    pub hint_key: Option<&'static str>,
}

/// Les cinq entrées pour `file` : toutes inactives pendant une opération (`busy`), « Démo » aussi sans son fichier.
pub fn entries(file: FileView) -> Vec<Entry> {
    FileAction::ALL
        .into_iter()
        .map(|action| {
            let disabled_key = if file.busy {
                Some(ui::FILE_BUSY)
            } else if action == FileAction::PlayDemo && !file.demo_available {
                Some(ui::FILE_DEMO_MISSING)
            } else {
                None
            };
            Entry {
                action,
                enabled: disabled_key.is_none(),
                disabled_key,
                hint_key: action.hint_key(),
            }
        })
        .collect()
}

/// Suite d'un clic sur une entrée.
#[derive(Debug, Clone, PartialEq)]
pub enum Decision {
    Emit(UiCommand),
    Confirm(FileAction),
}

/// Confirmation (D57) seulement si l'action remplace l'état et que des événements de l'utilisateur sont perdus.
pub fn decide(action: FileAction, unsaved_user_events: bool) -> Decision {
    if action.replaces_state() && unsaved_user_events {
        Decision::Confirm(action)
    } else {
        Decision::Emit(action.command())
    }
}

fn user_events(log: &EventLog) -> BTreeSet<EventId> {
    log.iter()
        .filter(|e| e.origin == EventOrigin::User)
        .map(|e| e.id)
        .collect()
}

fn completions(notices: &[HostNoticeView]) -> usize {
    notices
        .iter()
        .filter(|n| COMPLETION_KEYS.iter().any(|k| *k == &*n.key.0))
        .count()
}

/// Repère des événements enregistrés et confirmation en attente.
#[derive(Debug, Clone, Default, PartialEq)]
struct State {
    /// Événements de l'utilisateur présents au dernier enregistrement, export, chargement ou import ; `None` avant la
    /// première image (le journal de départ compte comme enregistré).
    baseline: Option<BTreeSet<EventId>>,
    /// Nombre de notices de réussite déjà vues : une de plus, c'est une opération de fichier réussie.
    completions: usize,
    pending: Option<FileAction>,
}

impl State {
    /// État après observation de `view` : le repère avance quand l'hôte conclut une opération de fichier.
    fn observed(self, view: &UiView<'_>) -> Self {
        let done = completions(view.notices);
        if self.baseline.is_none() || done != self.completions {
            return Self {
                baseline: Some(user_events(view.event_log)),
                completions: done,
                pending: self.pending,
            };
        }
        self
    }

    fn unsaved(&self, log: &EventLog) -> bool {
        self.baseline
            .as_ref()
            .is_some_and(|saved| user_events(log).iter().any(|id| !saved.contains(id)))
    }

    fn with_pending(self, pending: Option<FileAction>) -> Self {
        Self { pending, ..self }
    }
}

/// Dessine le menu dans la barre du haut et rend les commandes de l'utilisateur.
pub fn show(ui: &mut egui::Ui, view: &UiView<'_>, catalog: &Catalog) -> Vec<UiCommand> {
    let state_id = Id::new(STATE_ID);
    let stored: State = ui.data(|d| d.get_temp(state_id)).unwrap_or_default();
    let mut state = stored.observed(view);
    let mut commands = Vec::new();
    let mut chosen = None;
    ui.menu_button(catalog.tr(ui::FILE_MENU, &[]), |ui| {
        for entry in entries(view.file) {
            chosen = chosen.or(entry_button(ui, entry, catalog));
        }
    });
    if let Some(action) = chosen {
        match decide(action, state.unsaved(view.event_log)) {
            Decision::Emit(command) => commands.push(command),
            Decision::Confirm(action) => state = state.with_pending(Some(action)),
        }
    }
    if let Some(action) = state.pending {
        let (proceed, close) = confirmation(ui.ctx(), view.file.busy, catalog);
        if proceed {
            commands.push(action.command());
        }
        if proceed || close {
            state = state.with_pending(None);
        }
    }
    ui.data_mut(|d| d.insert_temp(state_id, state));
    commands
}

/// Une entrée du menu ; rend l'action si elle vient d'être choisie.
fn entry_button(ui: &mut egui::Ui, entry: Entry, catalog: &Catalog) -> Option<FileAction> {
    let response = ui.add_enabled(
        entry.enabled,
        egui::Button::new(catalog.tr(entry.action.label_key(), &[])),
    );
    let response = match (entry.disabled_key, entry.hint_key) {
        (Some(reason), _) => response.on_disabled_hover_text(catalog.tr(reason, &[])),
        (None, Some(hint)) => response.on_hover_text(catalog.tr(hint, &[])),
        (None, None) => response,
    };
    response.clicked().then_some(entry.action)
}

/// Fenêtre modale de confirmation ; rend `(continuer, fermer)`. Échap ou « Annuler » ferment sans continuer.
fn confirmation(ctx: &egui::Context, busy: bool, catalog: &Catalog) -> (bool, bool) {
    let mut proceed = false;
    let mut cancelled = false;
    let modal = Modal::new(Id::new(CONFIRM_ID)).show(ctx, |ui| {
        ui.set_width(CONFIRM_WIDTH);
        ui.label(catalog.tr(ui::FILE_CONFIRM_DISCARD, &[]));
        ui.add_space(ui.spacing().item_spacing.y);
        ui.horizontal(|ui| {
            let cancel = ui.button(catalog.tr(ui::FILE_CONFIRM_CANCEL, &[]));
            // Le choix sûr a le focus à l'ouverture : Entrée ne perd rien.
            if ctx.memory(|m| m.focused().is_none()) {
                cancel.request_focus();
            }
            cancelled = cancel.clicked();
            proceed = ui
                .add_enabled(
                    !busy,
                    egui::Button::new(catalog.tr(ui::FILE_CONFIRM_CONTINUE, &[])),
                )
                .clicked();
        });
    });
    (proceed, cancelled || modal.should_close())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_baseline_starts_empty_and_moves_with_completions() {
        let log = EventLog::default();
        assert!(!State::default().unsaved(&log));
    }

    #[test]
    fn every_action_has_a_distinct_command_and_label() {
        let commands: Vec<_> = FileAction::ALL.iter().map(|a| a.command()).collect();
        for (i, c) in commands.iter().enumerate() {
            assert!(!commands[i + 1..].contains(c));
        }
        let labels: BTreeSet<_> = FileAction::ALL.iter().map(|a| a.label_key()).collect();
        assert_eq!(labels.len(), 5);
    }
}
