//! Directeur de la démonstration EF-30 (D83, A-34). Squelette de U4a : le type, son entrée et son crochet dans
//! `Ui::frame` existent ; le déroulé (tir en direct, suivi de l'impact, bilan) vient de U4e.

use pandora_model::ObjectId;

use crate::command::UiCommand;
use crate::event_index::EventIndex;
use crate::panels::event_form::ImpactWatch;
use crate::ui::{HostNoticeView, UiView};

/// Étape de la démonstration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// Partie de démonstration demandée à l'hôte (`PlayDemo`).
    Loading,
}

/// Directeur de démonstration : valeur remplacée à chaque image, jamais mutée en place.
#[derive(Debug, Clone, PartialEq)]
pub struct DemoDirector {
    stage: Stage,
}

/// Ce que le directeur lit à chaque image.
pub struct DemoInput<'a> {
    /// Date présentée (TDB, s).
    pub t_tdb_s: f64,
    pub view: &'a UiView<'a>,
    pub notices: &'a [HostNoticeView],
    pub index: &'a EventIndex,
    /// Objet atteint par la caméra à cette image.
    pub camera_arrived: Option<ObjectId>,
    /// Durée murale de l'image (s).
    pub wall_dt_s: f64,
}

impl DemoDirector {
    /// Directeur au premier instant, juste après `PlayDemo`.
    pub fn started() -> Self {
        Self {
            stage: Stage::Loading,
        }
    }

    /// Une image : le directeur suivant (`None` : démonstration terminée), les commandes à émettre et la surveillance
    /// d'impact à ajouter au formulaire. Squelette : la démonstration se termine aussitôt, sans commande.
    pub fn step(
        self,
        _input: &DemoInput<'_>,
    ) -> (Option<Self>, Vec<UiCommand>, Option<ImpactWatch>) {
        match self.stage {
            Stage::Loading => (None, Vec::new(), None),
        }
    }

    /// Une commande de l'utilisateur interrompt-elle la démonstration ? Le temps, la caméra, les événements et les
    /// chargements, oui ; la langue, la sélection, l'exposition et le menu « Fichier » (hors chargement), non.
    pub fn interrupted_by(commands: &[UiCommand]) -> bool {
        commands.iter().any(|c| {
            matches!(
                c,
                UiCommand::SetWarp(_)
                    | UiCommand::Pause(_)
                    | UiCommand::JumpUtc(_)
                    | UiCommand::JumpUtcConfirmed(_)
                    | UiCommand::Rewind(_)
                    | UiCommand::Submit { .. }
                    | UiCommand::SubmitNow { .. }
                    | UiCommand::Cancel(_)
                    | UiCommand::FlyTo(_)
                    | UiCommand::SetCameraMode(_)
                    | UiCommand::LoadGame
                    | UiCommand::ImportScenario
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_camera_event_and_load_commands_interrupt_the_demo() {
        for c in [
            UiCommand::Pause(true),
            UiCommand::SetWarp(60.0),
            UiCommand::Rewind(0.0),
            UiCommand::FlyTo(ObjectId(4)),
            UiCommand::LoadGame,
            UiCommand::ImportScenario,
        ] {
            assert!(
                DemoDirector::interrupted_by(std::slice::from_ref(&c)),
                "{c:?}"
            );
        }
    }

    #[test]
    fn language_selection_and_saving_do_not_interrupt_the_demo() {
        for c in [
            UiCommand::SetLang(pandora_i18n::Lang::Fr),
            UiCommand::Select(None),
            UiCommand::SetExposureBias(0.5),
            UiCommand::SaveGame,
            UiCommand::ExportScenario,
            UiCommand::PlayDemo,
        ] {
            assert!(
                !DemoDirector::interrupted_by(std::slice::from_ref(&c)),
                "{c:?}"
            );
        }
        assert!(!DemoDirector::interrupted_by(&[]));
    }
}
