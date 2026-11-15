//! Harnais `egui_kittest` du lot U2e : pilote le vrai `Ui::frame` sans fenêtre ni GPU. Les commandes émises à
//! chaque image sont cumulées dans `App::commands`.

use egui_kittest::Harness;
use pandora_ui::{Ui, UiCommand, UiView};

use crate::support::{Scene, catalog};

pub struct App {
    pub ui: Ui,
    pub commands: Vec<UiCommand>,
}

/// Harnais 1920 x 1080 sur la scène de référence ; `tweak` règle la vue de chaque image (pause, notices, ...).
pub fn harness<'a>(
    scene: &'a Scene,
    selected: Option<pandora_model::ObjectId>,
    tweak: impl Fn(&mut UiView<'a>) + 'a,
) -> Harness<'a, App> {
    let app = App {
        ui: Ui::new(catalog(pandora_i18n::Lang::En)),
        commands: Vec::new(),
    };
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1920.0, 1080.0))
        .build_ui_state(
            move |ui, app: &mut App| {
                let mut view = scene.view(
                    selected,
                    selected.and_then(|id| scene.states.get(&id)),
                    true,
                );
                tweak(&mut view);
                let ctx = ui.ctx().clone();
                let commands = app.ui.frame(&ctx, &view);
                app.commands.extend(commands);
            },
            app,
        );
    harness.run();
    harness
}
