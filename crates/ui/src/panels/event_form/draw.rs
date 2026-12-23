//! Dessin egui des formulaires : des fonctions fines au-dessus des modèles purs (plan U3 § 2.1). Chaque champ a un
//! nom accessible, une unité, la valeur relue et son refus ; Entrée dans un champ valide, Échap ferme.

use egui::text::{CCursor, CCursorRange};
use egui::{Align2, Color32, Id, Response, RichText};
use pandora_i18n::Catalog;
use pandora_i18n::keys::ui;
use pandora_model::{DynamicsRole, Fidelity, ObjectId, RegionId};

use crate::format::utc_text;
use crate::names::display_name;
use crate::panels::events;
use crate::ui::UiView;

use super::refusal::{Field, field_label};
use super::when::{WhenMode, WhenState};
use super::{Form, creator, draw_body, fidelity, remove};

/// Position de la fenêtre, points : à droite du panneau « Événements » (sa largeur, ses marges et un espace) et à la
/// hauteur de son bord haut, pour qu'elle ne passe jamais dessous (constat de la revue à l'écran d'U3g).
const WINDOW_OFFSET: [f32; 2] = [events::PANEL_WIDTH + 28.0, 52.0];
const WINDOW_WIDTH: f32 = 400.0;
const NUMBER_WIDTH: f32 = 120.0;
const COMPONENT_WIDTH: f32 = 86.0;
const DATE_WIDTH: f32 = 190.0;
/// Hauteur laissée sous le corps défilant : barre de titre, refus, boutons, marges, points.
const BODY_RESERVE: f32 = 150.0;
/// Hauteur minimale du corps défilant, points.
const MIN_BODY_HEIGHT: f32 = 160.0;
/// Couleur des indications d'avertissement (hors domaine), lisible sur fond sombre.
const WARNING_COLOR: Color32 = Color32::from_rgb(240, 190, 100);

/// Ce que l'utilisateur a demandé dans l'image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Action {
    #[default]
    None,
    Submit,
    Cancel,
    /// Met le temps en pause et garde le formulaire ouvert (refus « pause requise »).
    Pause,
}

/// Accumule l'action de l'image : Entrée dans un champ vaut « valider ».
#[derive(Debug, Default)]
pub struct Pane {
    pub action: Action,
}

impl Pane {
    pub fn set(&mut self, action: Action) {
        if self.action == Action::None {
            self.action = action;
        }
    }
}

/// Champ numérique : tout le texte est sélectionné quand le champ prend le focus (taper remplace la valeur).
pub fn number_edit(
    ui: &mut egui::Ui,
    pane: &mut Pane,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    text: &mut String,
    width: f32,
    enabled: bool,
    accessible_label: &str,
) -> Response {
    let output = ui
        .add_enabled_ui(enabled, |ui| {
            egui::TextEdit::singleline(text)
                .id_salt(id_salt)
                .desired_width(width)
                .show(ui)
        })
        .inner;
    let response = output.response.response;
    let name = accessible_label.to_owned();
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_label(name);
    });
    if response.gained_focus() {
        let mut state = output.state;
        let end = text.chars().count();
        state
            .cursor
            .set_char_range(Some(CCursorRange::two(CCursor::new(0), CCursor::new(end))));
        state.store(ui.ctx(), response.id);
    }
    if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        pane.set(Action::Submit);
    }
    response
}

/// Ligne « nom, champ, unité », puis la valeur relue et le refus éventuel.
#[allow(clippy::too_many_arguments)]
pub fn scalar_row(
    ui: &mut egui::Ui,
    pane: &mut Pane,
    id_salt: &str,
    label: &str,
    unit: &str,
    text: &mut String,
    readback: &str,
    error: Option<&str>,
    enabled: bool,
) {
    ui.horizontal(|ui| {
        ui.label(label);
        number_edit(ui, pane, id_salt, text, NUMBER_WIDTH, enabled, label);
        ui.weak(unit);
        if !readback.is_empty() {
            ui.weak(readback);
        }
    });
    if let Some(error) = error {
        ui.colored_label(ui.visuals().error_fg_color, error);
    }
}

/// Ligne d'un vecteur : trois champs x, y, z, et le refus éventuel. `field` nomme chaque composante.
#[allow(clippy::too_many_arguments)]
pub fn vector_row(
    ui: &mut egui::Ui,
    pane: &mut Pane,
    id_salt: &str,
    field: fn(usize) -> Field,
    catalog: &Catalog,
    unit: &str,
    texts: &mut [String; 3],
    label: &str,
    readbacks: &[String],
    error: Option<&str>,
    enabled: bool,
) {
    ui.label(label);
    ui.horizontal(|ui| {
        for (i, text) in texts.iter_mut().enumerate() {
            let name = field_label(field(i), catalog).unwrap_or_default();
            number_edit(
                ui,
                pane,
                (id_salt, i),
                text,
                COMPONENT_WIDTH,
                enabled,
                &name,
            );
        }
        ui.weak(unit);
    });
    if readbacks.iter().any(|r| !r.is_empty()) {
        ui.weak(readbacks.join("  "));
    }
    if let Some(error) = error {
        ui.colored_label(ui.visuals().error_fg_color, error);
    }
}

/// Section « Quand » : maintenant, ou à une date UTC.
pub fn when_section(
    ui: &mut egui::Ui,
    pane: &mut Pane,
    when: &mut WhenState,
    view: &UiView<'_>,
    catalog: &Catalog,
) {
    ui.horizontal(|ui| {
        ui.label(catalog.tr(ui::FORM_WHEN, &[]));
        ui.radio_value(
            &mut when.mode,
            WhenMode::Now,
            catalog.tr(ui::FORM_WHEN_NOW, &[]),
        );
        let date = ui.radio_value(
            &mut when.mode,
            WhenMode::Date,
            catalog.tr(ui::FORM_WHEN_DATE, &[]),
        );
        if date.clicked() && when.text.trim().is_empty() {
            when.text = utc_text(view.t_tdb_s, view.utc_of).unwrap_or_default();
        }
    });
    if when.mode == WhenMode::Date {
        ui.horizontal(|ui| {
            let label = catalog.tr(ui::FORM_DATE_LABEL, &[]);
            ui.label(&label);
            number_edit_text(ui, pane, "form-when-date", &mut when.text, &label);
        });
    }
}

/// Champ de texte libre (date) : même nom accessible et même règle d'Entrée que les champs numériques.
fn number_edit_text(
    ui: &mut egui::Ui,
    pane: &mut Pane,
    id_salt: &str,
    text: &mut String,
    accessible_label: &str,
) {
    let response = ui.add(
        egui::TextEdit::singleline(text)
            .id_salt(id_salt)
            .char_limit(crate::panels::time::MAX_DATE_CHARS)
            .desired_width(DATE_WIDTH),
    );
    let name = accessible_label.to_owned();
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_label(name);
    });
    if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        pane.set(Action::Submit);
    }
}

/// Liste déroulante de corps (hors masses-tests, D68) ; rend `true` si le choix a changé.
pub fn object_combo(
    ui: &mut egui::Ui,
    id_salt: &str,
    label: &str,
    choice: &mut Option<ObjectId>,
    view: &UiView<'_>,
    catalog: &Catalog,
) -> bool {
    let mut changed = false;
    let shown = choice
        .and_then(|id| view.objects.get(id))
        .map_or_else(String::new, |o| display_name(o, catalog));
    ui.horizontal(|ui| {
        ui.label(label);
        egui::ComboBox::from_id_salt(id_salt)
            .selected_text(shown)
            .show_ui(ui, |ui| {
                for object in view.objects.iter().filter(|o| {
                    view.categories
                        .get(&o.category)
                        .is_none_or(|c| c.dynamics_role() != DynamicsRole::TestMass)
                }) {
                    changed |= ui
                        .selectable_value(choice, Some(object.id), display_name(object, catalog))
                        .changed();
                }
            });
    });
    changed
}

/// Liste déroulante des régions (affichée seulement s'il y en a plusieurs).
pub fn region_combo(
    ui: &mut egui::Ui,
    id_salt: &str,
    label: &str,
    choice: &mut RegionId,
    regions: &[(RegionId, String)],
) -> bool {
    let mut changed = false;
    let shown = regions
        .iter()
        .find(|(id, _)| id == choice)
        .map(|(_, name)| name.clone())
        .unwrap_or_default();
    ui.horizontal(|ui| {
        ui.label(label);
        egui::ComboBox::from_id_salt(id_salt)
            .selected_text(shown)
            .show_ui(ui, |ui| {
                for (id, name) in regions {
                    changed |= ui.selectable_value(choice, *id, name).changed();
                }
            });
    });
    changed
}

/// Ligne d'indication non bloquante, en couleur d'avertissement quand `warning`.
pub fn hint(ui: &mut egui::Ui, text: &str, warning: bool) {
    if warning {
        ui.label(RichText::new(text).color(WARNING_COLOR));
    } else {
        ui.weak(text);
    }
}

/// Refus affiché au-dessus des boutons, puis « Valider » et « Annuler ». `pause_label` ajoute « Mettre en pause »
/// sous le refus quand celui-ci demande le temps en pause.
pub fn buttons(
    ui: &mut egui::Ui,
    pane: &mut Pane,
    primary_label: &str,
    cancel_label: &str,
    refusal: Option<&str>,
    pause_label: Option<&str>,
) {
    ui.separator();
    if let Some(message) = refusal {
        ui.colored_label(ui.visuals().error_fg_color, message);
        if let Some(label) = pause_label
            && ui.button(label).clicked()
        {
            pane.set(Action::Pause);
        }
    }
    ui.horizontal(|ui| {
        if ui.button(primary_label).clicked() {
            pane.set(Action::Submit);
        }
        if ui.button(cancel_label).clicked() {
            pane.set(Action::Cancel);
        }
    });
}

/// Fenêtre du formulaire ouvert ; rend l'action demandée.
pub fn window(
    ctx: &egui::Context,
    form: &mut Form,
    view: &UiView<'_>,
    catalog: &Catalog,
    refusal: Option<&str>,
    offer_pause: bool,
) -> Action {
    let title = match form {
        Form::Modify(s) => super::modify::model(s, view, catalog).title,
        Form::Spawn(_) => catalog.tr(ui::FORM_TITLE_SPAWN, &[]),
        Form::Remove(s) => remove::model(s, view, catalog).title,
        Form::Fidelity(_) => catalog.tr(ui::FORM_TITLE_FIDELITY, &[]),
        Form::Creator(s) => creator::model::title(s, view, catalog),
    };
    // Un refus déjà affiché sous son champ n'est pas répété au-dessus des boutons.
    let refusal =
        refusal.filter(|text| !live_errors(form, view, catalog).iter().any(|e| e == text));
    let mut pane = Pane::default();
    let max_body_height =
        (ctx.content_rect().height() - WINDOW_OFFSET[1] - BODY_RESERVE).max(MIN_BODY_HEIGHT);
    egui::Window::new(title)
        .id(Id::new("ui-event-form"))
        .anchor(Align2::LEFT_TOP, WINDOW_OFFSET)
        // Au-dessus du bandeau de notices (premier plan), qui tombe au centre en haut : le titre reste lisible.
        .order(egui::Order::Foreground)
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.set_width(WINDOW_WIDTH);
            egui::ScrollArea::vertical()
                .max_height(max_body_height)
                .show(ui, |ui| {
                    // Seulement si le temps est réellement en pause : sinon la ligne contredirait le refus.
                    if view.paused {
                        ui.weak(catalog.tr(ui::FORM_PAUSED_NOTE, &[]));
                    }
                    match form {
                        Form::Modify(s) => draw_body::modify(ui, &mut pane, s, view, catalog),
                        Form::Spawn(s) => draw_body::spawn(ui, &mut pane, s, view, catalog),
                        Form::Remove(s) => draw_remove(ui, &mut pane, s, view, catalog),
                        Form::Fidelity(s) => draw_fidelity(ui, &mut pane, s, view, catalog),
                        Form::Creator(s) => {
                            creator::draw::body(ui, &mut pane, s, view, catalog);
                        }
                    }
                });
            // Les boutons restent hors de la zone défilante : toujours entiers et atteignables (constat d'U3g).
            let (primary, cancel) = labels(form, view, catalog);
            let pause = offer_pause.then(|| catalog.tr(ui::FORM_PAUSE_BUTTON, &[]));
            buttons(ui, &mut pane, &primary, &cancel, refusal, pause.as_deref());
        });
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        pane.set(Action::Cancel);
    }
    pane.action
}

/// Refus affichés sous leur champ, à la saisie.
fn live_errors(form: &Form, view: &UiView<'_>, catalog: &Catalog) -> Vec<String> {
    match form {
        Form::Modify(s) => super::modify::model(s, view, catalog)
            .fields
            .into_iter()
            .filter_map(|f| f.error)
            .collect(),
        Form::Spawn(s) => {
            let m = super::spawn::model(s, view, catalog);
            [m.name_error, m.mass_error, m.radius_error]
                .into_iter()
                .flatten()
                .collect()
        }
        // Le refus du créateur s'affiche au-dessus des boutons : il est calculé par l'hôte.
        Form::Remove(_) | Form::Fidelity(_) | Form::Creator(_) => Vec::new(),
    }
}

fn labels(form: &Form, view: &UiView<'_>, catalog: &Catalog) -> (String, String) {
    let cancel = catalog.tr(ui::FORM_CANCEL, &[]);
    let primary = match form {
        Form::Modify(_) | Form::Fidelity(_) => catalog.tr(ui::FORM_APPLY, &[]),
        Form::Spawn(_) => catalog.tr(ui::FORM_CREATE, &[]),
        Form::Remove(s) => remove::model(s, view, catalog).remove_label,
        Form::Creator(s) if s.modify.is_some() => catalog.tr(ui::FORM_APPLY, &[]),
        Form::Creator(_) => catalog.tr(ui::FORM_CREATE, &[]),
    };
    (primary, cancel)
}

fn draw_remove(
    ui: &mut egui::Ui,
    pane: &mut Pane,
    state: &mut remove::RemoveState,
    view: &UiView<'_>,
    catalog: &Catalog,
) {
    when_section(ui, pane, &mut state.when, view, catalog);
}

fn draw_fidelity(
    ui: &mut egui::Ui,
    pane: &mut Pane,
    state: &mut fidelity::FidelityState,
    view: &UiView<'_>,
    catalog: &Catalog,
) {
    let model = fidelity::model(state, view, catalog);
    ui.weak(&model.advanced_label);
    let mut region = state.region;
    if model.regions.len() > 1
        && region_combo(
            ui,
            "form-fidelity-region",
            &model.region_label,
            &mut region,
            &model.regions,
        )
    {
        state.set_region(view, region);
    }
    ui.horizontal(|ui| {
        ui.label(&model.level_label);
        for (level, label) in &model.levels {
            ui.radio_value::<Fidelity>(&mut state.level, *level, label);
        }
    });
    ui.weak(&model.hint);
    when_section(ui, pane, &mut state.when, view, catalog);
}
