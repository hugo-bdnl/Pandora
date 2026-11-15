//! Formulaires d'événement (lot U3c, plan U3 § 2.4) : modifier un corps, créer un objet, supprimer un corps, régler la
//! fidélité (section « Avancé », décision Q2). Chaque formulaire a un modèle pur (`model`) et une charge utile pure
//! (`submission`, `commands`) ; `show` dessine la fenêtre et rend les commandes, que l'hôte route (le formulaire
//! n'applique rien lui-même).
//!
//! Le temps se met en pause pendant la saisie (D76) : `open` émet `Pause(true)` si le temps défilait, `submit` et
//! `close` émettent `Pause(false)` si c'est ce formulaire qui avait mis la pause.

pub mod draw;
mod draw_body;
pub mod fidelity;
pub mod input;
pub mod modify;
pub mod number;
pub mod refusal;
pub mod remove;
pub mod spawn;
pub mod when;

use pandora_i18n::Catalog;
use pandora_model::{ObjectId, Selection};

use crate::command::UiCommand;
use crate::ui::UiView;

pub use number::parse_number;
pub use refusal::{Field, FormRefusal, Reason};

use self::draw::Action;
use self::when::{NOW_POLICY, NowPolicy, PauseInfo, Submission};

/// Types d'événement que les formulaires produisent : égaux aux `KIND` de `content` (test d2 du lot U3d).
pub mod kinds {
    pub const MODIFY_BODY: &str = "modify-body";
    pub const SPAWN_BODY: &str = "spawn-body";
    pub const REMOVE_BODY: &str = "remove-body";
    pub const SET_FIDELITY: &str = "set-fidelity";
}

/// Formulaire à ouvrir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormRequest {
    /// Modifier l'objet (EF-16 à EF-19).
    Modify(ObjectId),
    /// Créer un corps (EF-21 à EF-23).
    Spawn,
    /// Créer un projectile visé sur l'objet (EF-23).
    Aim(ObjectId),
    /// Supprimer l'objet (EF-20).
    Remove(ObjectId),
    /// Fidélité de la région (décision Q2).
    Fidelity,
}

fn request_id() -> egui::Id {
    egui::Id::new("pandora-ui-form-request")
}

/// Demande l'ouverture d'un formulaire depuis un autre panneau (inspecteur, onglet « Créer ») : la demande est lue par
/// `show` dans la même image ou la suivante.
pub fn request_open(ctx: &egui::Context, request: FormRequest) {
    ctx.data_mut(|data| data.insert_temp(request_id(), Some(request)));
}

/// Formulaire ouvert.
#[derive(Debug, Clone, PartialEq)]
pub enum Form {
    Modify(modify::ModifyState),
    Spawn(spawn::SpawnState),
    Remove(remove::RemoveState),
    Fidelity(fidelity::FidelityState),
}

/// Q4 : un corps créé avec la case « Mettre en pause à l'impact » cochée. Lu par le lot U3f, qui met le temps en pause
/// quand la date affichée atteint l'impact.
#[derive(Debug, Clone, PartialEq)]
pub struct ImpactWatch {
    /// Nom saisi du corps créé.
    pub name: String,
    /// Date d'impact d'un tir visé ; `None` pour une trajectoire libre ou relative (l'impact est alors inconnu).
    pub impact_epoch_tdb_s: Option<f64>,
}

/// Pause du temps mise par le formulaire (D76) et ce qui l'annule.
#[derive(Debug, Default, Clone, PartialEq)]
struct PauseTracking {
    paused_by_form: bool,
    /// L'hôte a appliqué la pause (la commande joue à l'image suivante).
    seen_paused: bool,
    /// Date et vitesse notées quand la pause est apparue ; un changement est une action de l'utilisateur.
    baseline: Option<(f64, f64)>,
}

/// Formulaire ouvert et ses champs ; fermé par défaut.
#[derive(Debug, Default, PartialEq)]
pub struct FormState {
    form: Option<Form>,
    pause: PauseTracking,
    watches: Vec<ImpactWatch>,
    refusal: Option<FormRefusal>,
}

fn build(request: FormRequest, view: &UiView<'_>, catalog: &Catalog) -> Option<Form> {
    let selected = match view.selected {
        Some(Selection::Object(id)) => Some(id),
        _ => None,
    };
    let exists = |id: ObjectId| view.objects.get(id).is_some().then_some(id);
    Some(match request {
        FormRequest::Modify(id) => Form::Modify(modify::ModifyState::new(view, id)?),
        FormRequest::Spawn => {
            Form::Spawn(spawn::SpawnState::new(view, selected).with_default_name(catalog))
        }
        FormRequest::Aim(id) => {
            Form::Spawn(spawn::SpawnState::aimed_at(view, exists(id)?).with_default_name(catalog))
        }
        FormRequest::Remove(id) => Form::Remove(remove::RemoveState::new(exists(id)?)),
        FormRequest::Fidelity => Form::Fidelity(fidelity::FidelityState::new(view)?),
    })
}

impl FormState {
    /// Formulaire ouvert, s'il y en a un.
    pub fn form(&self) -> Option<&Form> {
        self.form.as_ref()
    }

    pub fn form_mut(&mut self) -> Option<&mut Form> {
        self.form.as_mut()
    }

    /// Corps créés avec la case « Mettre en pause à l'impact » cochée (Q4), dans l'ordre de création.
    pub fn impact_watches(&self) -> &[ImpactWatch] {
        &self.watches
    }

    /// Dernier refus local, affiché dans la fenêtre.
    pub fn refusal(&self) -> Option<&FormRefusal> {
        self.refusal.as_ref()
    }

    /// Ouvre (ou remplace) le formulaire de `request`. Rend `Pause(true)` quand le temps défile et que la politique
    /// est « pause pendant la saisie » (D76). Un objet disparu ouvre rien.
    pub fn open(
        &mut self,
        request: FormRequest,
        view: &UiView<'_>,
        catalog: &Catalog,
    ) -> Vec<UiCommand> {
        let Some(form) = build(request, view, catalog) else {
            return Vec::new();
        };
        let was_open = self.form.is_some();
        self.form = Some(form);
        self.refusal = None;
        if was_open || NOW_POLICY != NowPolicy::PauseWhileEditing || view.paused {
            return Vec::new();
        }
        self.pause = PauseTracking {
            paused_by_form: true,
            ..PauseTracking::default()
        };
        vec![UiCommand::Pause(true)]
    }

    /// Lit la demande déposée par `request_open` et ouvre le formulaire.
    pub fn take_request(
        &mut self,
        ctx: &egui::Context,
        view: &UiView<'_>,
        catalog: &Catalog,
    ) -> Vec<UiCommand> {
        match ctx.data_mut(|data| {
            data.remove_temp::<Option<FormRequest>>(request_id())
                .flatten()
        }) {
            Some(request) => self.open(request, view, catalog),
            None => Vec::new(),
        }
    }

    /// Ferme sans créer. Rend `Pause(false)` si c'est ce formulaire qui avait mis la pause.
    pub fn close(&mut self) -> Vec<UiCommand> {
        if self.form.take().is_none() {
            return Vec::new();
        }
        self.refusal = None;
        let resume = std::mem::take(&mut self.pause).paused_by_form;
        if resume {
            vec![UiCommand::Pause(false)]
        } else {
            Vec::new()
        }
    }

    /// Suit le temps pendant la saisie : une action de l'utilisateur (reprise, saut, vitesse) retire la reprise
    /// automatique (D76).
    pub fn observe(&mut self, view: &UiView<'_>) {
        if !self.pause.paused_by_form {
            return;
        }
        if view.paused {
            self.pause.seen_paused = true;
            let baseline = self
                .pause
                .baseline
                .get_or_insert((view.t_tdb_s, view.warp_s_per_s));
            if *baseline != (view.t_tdb_s, view.warp_s_per_s) {
                self.pause.paused_by_form = false;
            }
        } else if self.pause.seen_paused {
            self.pause.paused_by_form = false;
        }
    }

    /// Un objet visé qui n'existe plus ferme le formulaire.
    fn drop_if_target_gone(&mut self, view: &UiView<'_>) -> Vec<UiCommand> {
        let gone = match &self.form {
            Some(Form::Modify(s)) => view.objects.get(s.object).is_none(),
            Some(Form::Remove(s)) => view.objects.get(s.object).is_none(),
            _ => false,
        };
        if gone { self.close() } else { Vec::new() }
    }

    fn submission(&self, view: &UiView<'_>) -> Result<Submission, FormRefusal> {
        match &self.form {
            Some(Form::Modify(s)) => modify::submission(s, view),
            Some(Form::Spawn(s)) => spawn::submission(s, view),
            Some(Form::Remove(s)) => remove::submission(s, view),
            Some(Form::Fidelity(s)) => fidelity::submission(s, view),
            None => Err(FormRefusal::new(Field::Form, Reason::NothingChanged)),
        }
    }

    /// Valide le formulaire. Refus : message gardé pour la fenêtre, aucune commande, le formulaire reste ouvert.
    /// Succès : commandes du § 2.4 (reprise du temps comprise), formulaire fermé.
    pub fn submit(&mut self, view: &UiView<'_>) -> Result<Vec<UiCommand>, FormRefusal> {
        let submission = match self.submission(view) {
            Ok(submission) => submission,
            Err(refusal) => {
                self.refusal = Some(refusal.clone());
                return Err(refusal);
            }
        };
        let pause = PauseInfo {
            running: !view.paused,
            paused_by_form: self.pause.paused_by_form,
        };
        if let Some(Form::Spawn(state)) = &self.form
            && state.pause_at_impact
        {
            self.watches.push(ImpactWatch {
                name: state.name.trim().to_owned(),
                impact_epoch_tdb_s: submission.payload["trajectory"]["impact_epoch_tdb_s"].as_f64(),
            });
        }
        let commands = submission.into_commands(NOW_POLICY, pause);
        self.form = None;
        self.refusal = None;
        self.pause = PauseTracking::default();
        Ok(commands)
    }
}

/// Fenêtre du formulaire ouvert (U3c) : ouvre une demande en attente, dessine, rend les commandes.
pub fn show(
    ctx: &egui::Context,
    state: &mut FormState,
    view: &UiView<'_>,
    catalog: &Catalog,
) -> Vec<UiCommand> {
    let mut commands = state.take_request(ctx, view, catalog);
    commands.extend(state.drop_if_target_gone(view));
    state.observe(view);
    let refusal = state.refusal.as_ref().map(|r| r.message(catalog));
    let Some(form) = state.form.as_mut() else {
        return commands;
    };
    match draw::window(ctx, form, view, catalog, refusal.as_deref()) {
        Action::None => {}
        Action::Cancel => commands.extend(state.close()),
        Action::Submit => commands.extend(state.submit(view).unwrap_or_default()),
    }
    commands
}

/// Choix du type d'événement à créer (onglet « Créer », lot U3e) : « Créer un corps » ; et, dans la section
/// « Avancé » (décision Q2), « Fidélité de la région ». Un clic dépose une demande d'ouverture.
pub fn chooser(ui: &mut egui::Ui, catalog: &Catalog) {
    use pandora_i18n::keys::ui as keys;
    if ui.button(catalog.tr(keys::FORM_TITLE_SPAWN, &[])).clicked() {
        request_open(ui.ctx(), FormRequest::Spawn);
    }
    egui::CollapsingHeader::new(catalog.tr(keys::FORM_FIDELITY_ADVANCED, &[]))
        .id_salt("ui-form-advanced")
        .show(ui, |ui| {
            if ui
                .button(catalog.tr(keys::FORM_TITLE_FIDELITY, &[]))
                .clicked()
            {
                request_open(ui.ctx(), FormRequest::Fidelity);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_seam_state_starts_closed() {
        assert_eq!(FormState::default(), FormState::default());
        assert!(FormState::default().form().is_none());
    }

    #[test]
    fn the_form_kinds_are_the_event_kinds() {
        assert_eq!(kinds::SPAWN_BODY, "spawn-body");
    }
}
