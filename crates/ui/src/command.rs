//! Commandes émises par l'UI, traitées entièrement par `app::dispatch` (lot U2). Variante nouvelle : demande à
//! l'orchestrateur.

use pandora_i18n::Lang;
use pandora_model::{EventId, ObjectId, Selection};
use pandora_navigation::CameraModeRequest;

/// EF-12.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScaleMode {
    Real,
    Enlarged,
}

#[derive(Debug, Clone, PartialEq)]
pub enum UiCommand {
    SetWarp(f64),
    Pause(bool),
    JumpUtc(String),
    /// Saut confirmé (D57) : journal et objets ajoutés abandonnés (A-4).
    JumpUtcConfirmed(String),
    Rewind(f64),
    Submit {
        kind: String,
        epoch_tdb_s: f64,
        payload: serde_json::Value,
    },
    /// A-20 : événement à l'instant du monde (en pause : la date présentée), ADR-0022 point 5.
    SubmitNow {
        kind: String,
        payload: serde_json::Value,
    },
    Cancel(EventId),
    Select(Option<Selection>),
    FlyTo(ObjectId),
    SetCameraMode(CameraModeRequest),
    SetScaleMode(ScaleMode),
    SetLang(Lang),
    SetExposureBias(f64),
    /// EF-31b : `app` ouvre « Enregistrer sous » (`*.pandora-save`), puis envoie `HostCommand::SaveGame`.
    SaveGame,
    /// EF-31b : `app` ouvre « Ouvrir », puis envoie `HostCommand::LoadGame` ; émis après confirmation (§ 2.4).
    LoadGame,
    /// EF-31 : « Enregistrer sous » (`*.pandora.json`), puis `HostCommand::ExportWithView`.
    ExportScenario,
    /// EF-32 : « Ouvrir », puis `HostCommand::Import` ; émis après confirmation.
    ImportScenario,
    /// EF-30 : `app` charge la partie de démonstration livrée ; l'interface démarre `demo::DemoDirector`.
    PlayDemo,
    Quit,
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
