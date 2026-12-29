//! Formulaire « Avancer… » (lot A1.5, CA-223) : durée ou date d'arrivée, attente estimée, état de chaque groupe de
//! corps (ADR-0033 § 3), case des lunes au-delà de 100 ans. Modèle pur, puis dessin.

use pandora_i18n::keys::ui;
use pandora_i18n::keys::visitor as visitor_tx;
use pandora_i18n::{Arg, Catalog};

use crate::advance::{Estimates, Wait, wait_text};
use crate::command::UiCommand;
use crate::events_view::DateInput;
use crate::format::shown_date;
use crate::ui::{UiView, UtcView};

use super::draw::{Pane, field_row, number_edit_text};
use super::refusal::{Field, FormRefusal, Reason};

/// Année julienne en secondes (`constantes.md`).
const YEAR_S: f64 = 31_557_600.0;
/// Au-delà, l'hôte suspend lunes et astéroïdes : égal à `world::LONG_ADVANCE_THRESHOLD_S` (testé dans `app`).
pub const LONG_ADVANCE_S: f64 = 100.0 * YEAR_S;
/// Au-delà, la position de la Lune n'est plus prédite (EVA § 5.2).
const MOON_UNPREDICTED_S: f64 = 3_000.0 * YEAR_S;
/// Durées proposées, années juliennes.
pub const SPANS: [(&str, f64); 3] = [
    (ui::ADVANCE_SPAN_100, 100.0),
    (ui::ADVANCE_SPAN_1000, 1_000.0),
    (ui::ADVANCE_SPAN_10000, 10_000.0),
];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AdvanceState {
    /// Date d'arrivée UTC saisie, lue par `UiView::tdb_of_text`.
    pub text: String,
    pub follow_moons: bool,
    /// Attentes estimées par l'hôte, posées avant le dessin.
    pub estimates: Option<Estimates>,
    /// Départ de la partie pour le système solaire (`state_anchor_tdb_s` de la Lune), posé de même.
    pub departure_tdb_s: Option<f64>,
}

/// Date d'arrivée `span_years` années civiles après la date présentée : même jour, même heure (29 février absent à
/// l'arrivée : 28). « + 100 ans » reste une avance courte.
pub fn date_after(view: &UiView<'_>, span_years: f64) -> Option<String> {
    let u = (view.utc_of)(view.t_tdb_s)?;
    let year = u.year + span_years as i32;
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let day = if u.month == 2 && u.day == 29 && !leap {
        28
    } else {
        u.day
    };
    let civil = date_text(&UtcView { year, day, ..u });
    // Les secondes intercalaires peuvent faire dépasser le seuil de quelques secondes à 100 ans tout juste.
    let over = matches!((view.tdb_of_text)(&civil), DateInput::Tdb(t) if t - view.t_tdb_s > LONG_ADVANCE_S);
    if over && span_years * YEAR_S <= LONG_ADVANCE_S {
        return (view.utc_of)(view.t_tdb_s + LONG_ADVANCE_S).map(|u| date_text(&u));
    }
    Some(civil)
}

/// À la seconde inférieure.
fn date_text(u: &UtcView) -> String {
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        u.year, u.month, u.day, u.hour, u.minute, u.second as u32
    )
}

impl AdvanceState {
    /// `target` : date déjà demandée (TX-24, TX-31) ; sinon 100 ans.
    pub fn new(view: &UiView<'_>, target: Option<f64>) -> Self {
        let text = match target {
            Some(t) => crate::format::utc_text(t, view.utc_of),
            None => date_after(view, SPANS[0].1),
        };
        Self {
            text: text.unwrap_or_default(),
            follow_moons: false,
            estimates: None,
            departure_tdb_s: None,
        }
    }
}

/// Date d'arrivée saisie, après la date présentée et dans la plage de simulation.
pub fn target_of(state: &AdvanceState, view: &UiView<'_>) -> Result<f64, FormRefusal> {
    let refuse = |reason| Err(FormRefusal::new(Field::Date, reason));
    let text = state.text.trim();
    match (view.tdb_of_text)(text) {
        DateInput::Tdb(t) if t > view.t_tdb_s => Ok(t),
        DateInput::Tdb(t) => Err(FormRefusal::new(
            Field::Form,
            Reason::AdvanceNotFuture {
                t_tdb_s: shown_date_args(t, view),
                present: shown_date_args(view.t_tdb_s, view),
            },
        )),
        DateInput::Format => refuse(Reason::DateFormat),
        DateInput::Invalid => refuse(Reason::DateInvalid),
        DateInput::BeyondLimit => Err(FormRefusal::new(Field::Form, Reason::BeyondLimit)),
        DateInput::OutOfRange { min, max } => refuse(Reason::DateOutOfRange {
            date: text.to_owned(),
            min,
            max,
        }),
    }
}

fn shown_date_args(t_tdb_s: f64, view: &UiView<'_>) -> String {
    crate::format::utc_text(t_tdb_s, view.utc_of)
        .and_then(|s| s.split('.').next().map(str::to_owned))
        .unwrap_or_default()
}

/// Commande de la validation.
pub fn command(state: &AdvanceState, view: &UiView<'_>) -> Result<UiCommand, FormRefusal> {
    let t_tdb_s = target_of(state, view)?;
    Ok(UiCommand::Advance {
        t_tdb_s,
        // La case n'est offerte qu'au-delà de 100 ans : elle ne vaut rien en dessous.
        follow_moons: state.follow_moons && t_tdb_s - view.t_tdb_s > LONG_ADVANCE_S,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdvanceModel {
    pub title: String,
    pub target_tdb_s: Option<f64>,
    pub error: Option<String>,
    /// TX-25, ou pourquoi il n'y a pas de nombre ; `None` sans date valide.
    pub wait: Option<String>,
    /// (groupe de corps, état) : table d'ADR-0033 § 3.
    pub groups: Vec<(String, String)>,
    pub moon_note: Option<String>,
    /// TX-27 ; `None` jusqu'à 100 ans.
    pub follow_label: Option<String>,
}

fn groups(long: bool, follow: bool, visitors: bool, catalog: &Catalog) -> Vec<(String, String)> {
    let moons = match (long, follow) {
        (false, _) => ui::ADVANCE_TRACKED,
        (true, false) => ui::ADVANCE_KEPT,
        (true, true) => ui::ADVANCE_UNMEASURED,
    };
    let asteroids = if long {
        ui::ADVANCE_NOT_TRACKED
    } else {
        ui::ADVANCE_TRACKED
    };
    // Un visiteur réel reste calculé, quelle que soit la durée.
    let visitors = visitors.then_some((visitor_tx::ADVANCE_GROUP, ui::ADVANCE_TRACKED));
    [
        (ui::ADVANCE_GROUP_COMPUTED, ui::ADVANCE_TRACKED),
        (ui::ADVANCE_GROUP_CREATED, ui::ADVANCE_TRACKED),
        (ui::ADVANCE_GROUP_MOONS, moons),
        (ui::ADVANCE_GROUP_ASTEROIDS, asteroids),
    ]
    .into_iter()
    .chain(visitors)
    .map(|(group, state)| (catalog.tr(group, &[]), catalog.tr(state, &[])))
    .collect()
}

pub fn model(state: &AdvanceState, view: &UiView<'_>, catalog: &Catalog) -> AdvanceModel {
    let target = target_of(state, view);
    let t = target.as_ref().ok().copied();
    let long = t.is_some_and(|t| t - view.t_tdb_s > LONG_ADVANCE_S);
    // Une estimation d'une autre date n'est pas montrée.
    let fresh = state
        .estimates
        .filter(|e| Some(e.target_tdb_s.to_bits()) == t.map(f64::to_bits));
    let (kept, followed) = fresh.map_or_else(Default::default, |e| (e.kept, e.followed));
    let follow = long && state.follow_moons;
    let wait = t.map(|_| match if follow { followed } else { kept } {
        Wait::Pending => catalog.tr(ui::ADVANCE_WAIT_PENDING, &[]),
        Wait::Unknown => catalog.tr(ui::ADVANCE_WAIT_UNKNOWN, &[]),
        Wait::Known(s) => catalog.tr(
            ui::ADVANCE_WAIT,
            &[("duration", Arg::Str(&wait_text(s, catalog)))],
        ),
    });
    let follow_label = long.then(|| {
        let duration = match followed {
            Wait::Unknown => return catalog.tr(ui::ADVANCE_FOLLOW_MOONS_UNKNOWN, &[]),
            Wait::Pending => "…".to_owned(),
            Wait::Known(s) => wait_text(s, catalog),
        };
        catalog.tr(
            ui::ADVANCE_FOLLOW_MOONS,
            &[("duration", Arg::Str(&duration))],
        )
    });
    AdvanceModel {
        title: catalog.tr(ui::ADVANCE_TITLE, &[]),
        target_tdb_s: t,
        error: target.err().map(|r| r.message(catalog)),
        wait,
        groups: if t.is_some() {
            groups(
                long,
                follow,
                crate::visitor::any_real_present(view.objects),
                catalog,
            )
        } else {
            Vec::new()
        },
        // Même origine que la fiche de la Lune.
        moon_note: t
            .zip(state.departure_tdb_s)
            .filter(|(t, departure)| long && t - departure > MOON_UNPREDICTED_S)
            .map(|_| catalog.tr(ui::ADVANCE_MOON_UNPREDICTED, &[])),
        follow_label,
    }
}

pub(super) fn draw(
    ui: &mut egui::Ui,
    pane: &mut Pane,
    state: &mut AdvanceState,
    view: &UiView<'_>,
    catalog: &Catalog,
) {
    ui.weak(catalog.tr(ui::ADVANCE_HINT, &[]));
    ui.weak(shown_date(view.t_tdb_s, view.utc_of, catalog));
    field_row(ui, &catalog.tr(ui::ADVANCE_SPAN, &[]), |ui, _| {
        for (key, years) in SPANS {
            if ui.button(catalog.tr(key, &[])).clicked()
                && let Some(text) = date_after(view, years)
            {
                state.text = text;
            }
        }
    });
    let label = catalog.tr(ui::ADVANCE_DATE, &[]);
    field_row(ui, &label, |ui, _| {
        number_edit_text(ui, pane, "form-advance-date", &mut state.text, &label);
    });
    let model = model(state, view, catalog);
    if let Some(error) = &model.error {
        ui.colored_label(ui.visuals().error_fg_color, error);
    }
    if let Some(follow) = &model.follow_label {
        ui.checkbox(&mut state.follow_moons, follow);
    }
    if let Some(wait) = &model.wait {
        ui.add_space(ui.spacing().item_spacing.y);
        ui.label(wait);
    }
    ui.add_space(ui.spacing().item_spacing.y);
    for (group, what) in &model.groups {
        ui.label(egui::RichText::new(group).strong());
        ui.label(what);
    }
    if let Some(note) = &model.moon_note {
        ui.label(note);
    }
}
