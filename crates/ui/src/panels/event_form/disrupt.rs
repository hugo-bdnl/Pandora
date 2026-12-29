//! Formulaire « Forcer la rupture » (EF-65, P3) : la prévision du moteur avant validation, puis la date. La charge utile
//! est `{ "object": id, "cause": "forced" }`.

use pandora_i18n::keys::{disruption as tx, events as ev, supernova as sn};
use pandora_i18n::{Arg, Catalog};
use pandora_model::ObjectId;
use serde_json::json;

use crate::disruption::{Forecast, ForecastError};
use crate::names::{display_name, is_cluster};
use crate::ui::UiView;

use super::draw::{Pane, hint, when_section};
use super::kinds;
use super::refusal::{Field, FormRefusal, Reason};
use super::when::{self, Submission, WhenMode, WhenState};

#[derive(Debug, Clone, PartialEq)]
pub struct DisruptState {
    pub object: ObjectId,
    pub when: WhenState,
    /// Dernière prévision de l'hôte pour cet astre ; `None` : pas encore reçue.
    pub forecast: Option<Forecast>,
    /// « Détruire » (EF-56 (7)) au lieu de « Forcer la rupture » : la même rupture, toujours « hors modèle ».
    pub destroy: bool,
}

impl DisruptState {
    pub fn new(object: ObjectId) -> Self {
        Self {
            object,
            when: WhenState::default(),
            forecast: None,
            destroy: false,
        }
    }

    pub fn destroy(object: ObjectId) -> Self {
        Self {
            destroy: true,
            ..Self::new(object)
        }
    }
}

/// Textes de la fenêtre.
#[derive(Debug, Clone, PartialEq)]
pub struct DisruptModel {
    pub title: String,
    /// Résultat annoncé avant validation, ligne par ligne ; `true` : à mettre en évidence.
    pub lines: Vec<(String, bool)>,
    pub submit_label: String,
}

fn name_of(state: &DisruptState, view: &UiView<'_>, catalog: &Catalog) -> String {
    view.objects.get(state.object).map_or_else(
        || format!("#{}", state.object.0),
        |o| display_name(o, catalog),
    )
}

fn refusal_text(error: ForecastError, name: &str, catalog: &Catalog) -> String {
    match error {
        ForecastError::RequiresNBody => {
            catalog.tr(ev::REQUIRES_N_BODY, &[("object", Arg::Str(name))])
        }
        ForecastError::Unavailable => catalog.tr(tx::UNAVAILABLE, &[]),
    }
}

fn lines(state: &DisruptState, name: &str, catalog: &Catalog) -> Vec<(String, bool)> {
    let Some(forecast) = state.forecast else {
        return vec![(catalog.tr(tx::PENDING, &[]), false)];
    };
    let view = match forecast.outcome {
        Ok(view) => view,
        Err(error) => return vec![(refusal_text(error, name, catalog), true)],
    };
    let two = view.clusters > 1;
    let count = if two {
        tx::TWO_CLUSTERS
    } else {
        tx::ONE_CLUSTER
    };
    let mut out = vec![(catalog.tr(count, &[]), false)];
    if two {
        out.push((catalog.tr(ev::WARNING_DISRUPTION_TWO_CLUSTERS, &[]), false));
    }
    out.push((catalog.tr(ev::WARNING_DISRUPTION_DISPERSAL, &[]), false));
    if view.off_model {
        out.push((catalog.tr(ev::WARNING_DISRUPTION_OFF_MODEL, &[]), true));
    }
    if state.when.mode == WhenMode::Date {
        out.push((catalog.tr(tx::AT_SHOWN_DATE, &[]), false));
    }
    out
}

pub fn model(state: &DisruptState, view: &UiView<'_>, catalog: &Catalog) -> DisruptModel {
    let name = name_of(state, view, catalog);
    let (title, submit) = if state.destroy {
        (sn::DESTROY_TITLE, sn::DESTROY_SUBMIT)
    } else {
        (tx::TITLE, tx::SUBMIT)
    };
    let mut lines = lines(state, &name, catalog);
    if state.destroy {
        lines.push((catalog.tr(sn::DESTROY_UNDO, &[]), false));
    }
    DisruptModel {
        title: catalog.tr(title, &[("name", Arg::Str(&name))]),
        lines,
        submit_label: catalog.tr(submit, &[]),
    }
}

/// Charge utile de `disruption`, ou refus : astre disparu ou déjà rompu, prévision absente ou refusée.
pub fn submission(state: &DisruptState, view: &UiView<'_>) -> Result<Submission, FormRefusal> {
    let refuse = |reason| Err(FormRefusal::new(Field::Form, reason));
    if view.objects.get(state.object).is_none_or(is_cluster) {
        return Err(FormRefusal::new(Field::Target, Reason::NoTarget));
    }
    // Sans prévision, ou refusée par le moteur : la fenêtre le dit déjà au-dessus, rien ne part.
    if !matches!(state.forecast.map(|f| f.outcome), Some(Ok(_))) {
        return refuse(Reason::Pending);
    }
    Ok(Submission {
        kind: kinds::DISRUPTION,
        payload: json!({
            "object": state.object.0,
            "cause": if state.destroy { "destroy" } else { "forced" },
        }),
        timing: when::resolve(&state.when, view)?,
    })
}

pub(super) fn draw(
    ui: &mut egui::Ui,
    pane: &mut Pane,
    state: &mut DisruptState,
    view: &UiView<'_>,
    catalog: &Catalog,
) {
    for (text, strong) in model(state, view, catalog).lines {
        hint(ui, &text, strong);
    }
    ui.add_space(ui.spacing().item_spacing.y);
    when_section(ui, pane, &mut state.when, view, catalog);
}
