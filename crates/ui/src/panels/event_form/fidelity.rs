//! Formulaire « Fidélité de la région » (plan U3 § 2.4, décision Q2 = oui, section « Avancé ») : région et niveau
//! (N-corps, analytique, figé). Charge utile `{ "region", "level" }` ; le monde juge la région et le niveau à
//! l'application.

use pandora_i18n::Catalog;
use pandora_i18n::keys::ui;
use pandora_model::{Fidelity, Region, RegionId, Selection};
use serde_json::json;

use crate::format::translate_if_known;
use crate::ui::UiView;

use super::kinds;
use super::refusal::{Field, FormRefusal, Reason};
use super::when::{self, PauseInfo, Submission, WhenState};

#[derive(Debug, Clone, PartialEq)]
pub struct FidelityState {
    pub region: RegionId,
    pub level: Fidelity,
    pub when: WhenState,
}

impl FidelityState {
    /// Première région de la vue, au niveau en vigueur ; `None` sans région.
    pub fn new(view: &UiView<'_>) -> Option<Self> {
        // La région de l'astre sélectionné, sinon le système solaire (première de la liste).
        let selected = match view.selected {
            Some(Selection::Object(id)) => view.objects.get(id).map(|o| o.region),
            _ => None,
        };
        let region = view
            .regions
            .iter()
            .find(|r| Some(r.id) == selected)
            .or_else(|| view.regions.first())?;
        Some(Self {
            region: region.id,
            level: region.fidelity,
            when: WhenState::default(),
        })
    }

    /// Change de région : le niveau proposé est celui en vigueur dans cette région.
    pub fn set_region(&mut self, view: &UiView<'_>, region: RegionId) {
        if let Some(r) = view.regions.iter().find(|r| r.id == region) {
            self.region = region;
            self.level = r.fidelity;
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FidelityModel {
    pub title: String,
    pub advanced_label: String,
    pub region_label: String,
    pub regions: Vec<(RegionId, String)>,
    pub level_label: String,
    pub levels: Vec<(Fidelity, String)>,
    /// Explication des niveaux, et rappel que l'événement s'annule.
    pub hint: String,
    pub apply_label: String,
    pub cancel_label: String,
}

fn region_name(region: &Region, catalog: &Catalog) -> String {
    translate_if_known(catalog, &format!("ui-region-{}", region.name))
        .unwrap_or_else(|| region.name.clone())
}

pub fn model(_state: &FidelityState, view: &UiView<'_>, catalog: &Catalog) -> FidelityModel {
    FidelityModel {
        title: catalog.tr(ui::FORM_TITLE_FIDELITY, &[]),
        advanced_label: catalog.tr(ui::FORM_FIDELITY_ADVANCED, &[]),
        region_label: catalog.tr(ui::FORM_FIDELITY_REGION, &[]),
        regions: view
            .regions
            .iter()
            .map(|r| (r.id, region_name(r, catalog)))
            .collect(),
        level_label: catalog.tr(ui::FORM_FIDELITY_LEVEL, &[]),
        levels: [
            (Fidelity::NBody, ui::FIDELITY_NBODY),
            (Fidelity::Analytic, ui::FIDELITY_ANALYTIC),
            (Fidelity::Frozen, ui::FIDELITY_FROZEN),
        ]
        .into_iter()
        .map(|(level, key)| (level, catalog.tr(key, &[])))
        .collect(),
        hint: catalog.tr(ui::FORM_FIDELITY_HINT, &[]),
        apply_label: catalog.tr(ui::FORM_APPLY, &[]),
        cancel_label: catalog.tr(ui::FORM_CANCEL, &[]),
    }
}

/// Charge utile de `set-fidelity` ; le niveau déjà en vigueur n'est pas un changement.
pub fn submission(state: &FidelityState, view: &UiView<'_>) -> Result<Submission, FormRefusal> {
    let region = view
        .regions
        .iter()
        .find(|r| r.id == state.region)
        .ok_or_else(|| FormRefusal::new(Field::Target, Reason::NoTarget))?;
    if region.fidelity == state.level {
        return Err(FormRefusal::new(Field::Form, Reason::NothingChanged));
    }
    Ok(Submission {
        kind: kinds::SET_FIDELITY,
        payload: json!({ "region": state.region.0, "level": state.level }),
        timing: when::resolve(&state.when, view)?,
    })
}

/// Commandes du formulaire selon la politique de « maintenant » (D76).
pub fn commands(
    state: &FidelityState,
    view: &UiView<'_>,
    pause: PauseInfo,
) -> Result<Vec<crate::command::UiCommand>, FormRefusal> {
    submission(state, view).map(|s| s.into_commands(when::NOW_POLICY, pause))
}
