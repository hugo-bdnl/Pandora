//! Modes de caméra et d'échelle (lot U2e, EF-09, EF-12) : un modèle pur (`model`), puis un dessin egui fin (`show`).

use pandora_i18n::Catalog;
use pandora_i18n::keys::ui;
use pandora_navigation::CameraModeRequest;

use crate::command::{ScaleMode, UiCommand};
use crate::ui::UiView;

/// Un bouton exclusif : le mode actif est marqué `selected`.
#[derive(Debug, Clone, PartialEq)]
pub struct ModeButton {
    pub label: String,
    pub selected: bool,
    pub command: UiCommand,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ViewModel {
    pub camera_label: String,
    pub cameras: Vec<ModeButton>,
    pub scale_label: String,
    pub scales: Vec<ModeButton>,
}

/// Modèle du panneau de vue : orbite, suivi, libre ; échelle réelle ou agrandie.
pub fn model(view: &UiView<'_>, catalog: &Catalog) -> ViewModel {
    let camera = |key: &str, mode: CameraModeRequest| ModeButton {
        label: catalog.tr(key, &[]),
        selected: view.camera_mode == mode,
        command: UiCommand::SetCameraMode(mode),
    };
    let scale = |key: &str, mode: ScaleMode| ModeButton {
        label: catalog.tr(key, &[]),
        selected: view.scale_mode == mode,
        command: UiCommand::SetScaleMode(mode),
    };
    ViewModel {
        camera_label: catalog.tr(ui::VIEW_CAMERA, &[]),
        cameras: vec![
            camera(ui::VIEW_CAMERA_ORBIT, CameraModeRequest::Orbit),
            camera(ui::VIEW_CAMERA_FOLLOW, CameraModeRequest::Follow),
            camera(ui::VIEW_CAMERA_FREE, CameraModeRequest::Free),
        ],
        scale_label: catalog.tr(ui::VIEW_SCALE, &[]),
        scales: vec![
            scale(ui::VIEW_SCALE_REAL, ScaleMode::Real),
            scale(ui::VIEW_SCALE_ENLARGED, ScaleMode::Enlarged),
        ],
    }
}

fn show_group(ui: &mut egui::Ui, label: &str, buttons: &[ModeButton], out: &mut Vec<UiCommand>) {
    ui.horizontal(|ui| {
        ui.weak(label);
        for button in buttons {
            if ui
                .selectable_label(button.selected, &button.label)
                .clicked()
                && !button.selected
            {
                out.push(button.command.clone());
            }
        }
    });
}

/// Dessine le panneau ; un clic sur le mode déjà actif n'émet rien.
pub fn show(ui: &mut egui::Ui, model: &ViewModel) -> Vec<UiCommand> {
    let mut out = Vec::new();
    show_group(ui, &model.camera_label, &model.cameras, &mut out);
    show_group(ui, &model.scale_label, &model.scales, &mut out);
    out
}
