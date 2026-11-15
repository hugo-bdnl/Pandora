//! Formulaire « Supprimer » (plan U3 § 2.4, EF-20) : aucun champ, le corps choisi ; la charge utile est `{ "object": id }`.
//! Aucune confirmation (plan § 3.2) : l'annulation du journal existe (D53).

use pandora_i18n::keys::ui;
use pandora_i18n::{Arg, Catalog};
use pandora_model::ObjectId;
use serde_json::json;

use crate::names::display_name;
use crate::ui::UiView;

use super::kinds;
use super::refusal::{Field, FormRefusal, Reason};
use super::when::{self, PauseInfo, Submission, WhenState};

#[derive(Debug, Clone, PartialEq)]
pub struct RemoveState {
    pub object: ObjectId,
    pub when: WhenState,
}

impl RemoveState {
    pub fn new(object: ObjectId) -> Self {
        Self {
            object,
            when: WhenState::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RemoveModel {
    pub title: String,
    pub remove_label: String,
    pub cancel_label: String,
}

pub fn model(state: &RemoveState, view: &UiView<'_>, catalog: &Catalog) -> RemoveModel {
    let name = view.objects.get(state.object).map_or_else(
        || format!("#{}", state.object.0),
        |o| display_name(o, catalog),
    );
    RemoveModel {
        title: catalog.tr(ui::FORM_TITLE_REMOVE, &[("name", Arg::Str(&name))]),
        remove_label: catalog.tr(ui::FORM_REMOVE, &[]),
        cancel_label: catalog.tr(ui::FORM_CANCEL, &[]),
    }
}

/// Charge utile de `remove-body`, ou refus si l'objet n'existe plus.
pub fn submission(state: &RemoveState, view: &UiView<'_>) -> Result<Submission, FormRefusal> {
    if view.objects.get(state.object).is_none() {
        return Err(FormRefusal::new(Field::Target, Reason::NoTarget));
    }
    Ok(Submission {
        kind: kinds::REMOVE_BODY,
        payload: json!({ "object": state.object.0 }),
        timing: when::resolve(&state.when, view)?,
    })
}

/// Commandes du formulaire selon la politique de « maintenant » (D76).
pub fn commands(
    state: &RemoveState,
    view: &UiView<'_>,
    pause: PauseInfo,
) -> Result<Vec<crate::command::UiCommand>, FormRefusal> {
    submission(state, view).map(|s| s.into_commands(when::NOW_POLICY, pause))
}
