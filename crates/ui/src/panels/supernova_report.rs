//! Rapport d'une supernova (EF-56 (4), (7)) : trois onglets, pour rester lisible à 1080p. « Explosion » : mentions,
//! masses et impulsion. « Énergie reçue » : une ligne par planète et lune citée (TX-50, TX-51, TX-54), avec
//! « Détruire… » (PO-9). « Avant et après » : le tableau du système. TX-40 au pied de chaque onglet. Rien n'est calculé
//! ici : les valeurs viennent de l'événement enregistré par le moteur.

use std::sync::Arc;

use pandora_events::{EventEnvelope, SystemReport};
use pandora_i18n::keys::{supernova as tx, system as stx, ui as keys};
use pandora_i18n::{Arg, Catalog};
use pandora_model::{EventId, ObjectId};
use serde_json::Value;

use crate::format::{DisplayUnit, MISSING, format_value, scientific, significant};
use crate::names::{is_cluster, shown_name};
use crate::panels::event_form::{FormRequest, kinds, request_open};
use crate::panels::impact_report::{self, ReportModel};
use crate::panels::system_report::{self, draw, state::SystemState};
use crate::ui::UiView;

/// Sous cette longueur (0,01 au), une distance se lit en km.
const SHORT_LENGTH_M: f64 = 0.01 * crate::format::AU_M;
const RATIO_DIGITS: usize = 3;
const PLAIN_RATIO: std::ops::Range<f64> = 1.0e-3..1.0e5;
/// Plus petite largeur de la fenêtre et marge gardée avec les bords, points.
const MIN_WIDTH: f32 = 600.0;
const SCREEN_MARGIN: f32 = 32.0;
/// Hauteur gardée autour d'un onglet (position, titre, onglets, pied, barre du temps), points.
const WINDOW_RESERVE: f32 = 330.0;
const MIN_TAB_HEIGHT: f32 = 160.0;
/// Catégories que « Détruire » propose.
const DESTRUCTIBLE: [&str; 3] = ["planet", "moon", "dwarf_planet"];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Explosion,
    Energy,
    System,
}

/// Une ligne du tableau « Énergie reçue ».
#[derive(Debug, Clone, PartialEq)]
pub struct EnergyRow {
    pub object: ObjectId,
    pub name: String,
    pub distance: String,
    /// En nombre de fois l'énergie qui disperserait l'astre.
    pub energy: String,
    /// TX-51 et TX-54, une par ligne ; vide sinon.
    pub note: String,
    pub destroy: bool,
}

fn received(envelope: &EventEnvelope) -> Option<&Vec<Value>> {
    envelope.payload.pointer("/record/received")?.as_array()
}

/// L'objet est-il encore un astre que « Détruire » accepte ?
fn destructible(view: &UiView<'_>, id: ObjectId) -> bool {
    view.objects
        .get(id)
        .is_some_and(|o| !is_cluster(o) && DESTRUCTIBLE.contains(&o.category.0.as_str()))
}

/// Une supernova appliquée à la date affichée cite-t-elle cet astre, encore destructible (PO-9) ?
pub fn cited_by_supernova(view: &UiView<'_>, id: ObjectId) -> bool {
    destructible(view, id)
        && view.event_log.iter().any(|e| {
            e.kind.0 == kinds::SUPERNOVA
                && e.epoch_tdb_s <= view.t_tdb_s
                && !view.event_statuses.skipped.contains_key(&e.id)
                && received(e).is_some_and(|rows| {
                    rows.iter()
                        .any(|r| r.get("object").and_then(Value::as_u64) == Some(id.0))
                })
        })
}

fn distance_text(value_m: f64, catalog: &Catalog) -> String {
    let unit = if value_m.abs() < SHORT_LENGTH_M {
        DisplayUnit::Km
    } else {
        DisplayUnit::Au
    };
    format_value(value_m, unit, catalog.lang())
}

fn ratio_text(ratio: f64, catalog: &Catalog) -> String {
    let lang = catalog.lang();
    let value = if PLAIN_RATIO.contains(&ratio) {
        significant(ratio, RATIO_DIGITS, lang)
    } else {
        scientific(ratio, RATIO_DIGITS, lang)
    };
    catalog.tr(tx::TIMES, &[("value", Arg::Str(&value))])
}

/// Les lignes du tableau, la plus grande énergie reçue d'abord.
pub fn energy_rows(event: EventId, view: &UiView<'_>, catalog: &Catalog) -> Vec<EnergyRow> {
    let Some(rows) = view.event_log.get(event).and_then(received) else {
        return Vec::new();
    };
    let mut out: Vec<(f64, EnergyRow)> = rows
        .iter()
        .filter_map(|r| {
            let id = r.get("object")?.as_u64()?;
            let ratio = r.get("ratio")?.as_f64()?;
            let flag = |key: &str| r.get(key).and_then(Value::as_bool) == Some(true);
            let note = [
                ("destruction_possible", tx::DESTRUCTION_POSSIBLE),
                ("inside_max_radius", tx::INSIDE_MAX_RADIUS),
            ]
            .iter()
            .filter(|(field, _)| flag(field))
            .map(|(_, key)| catalog.tr(key, &[]))
            .collect::<Vec<_>>()
            .join("\n");
            let row = EnergyRow {
                object: ObjectId(id),
                name: shown_name(view, catalog, id),
                distance: r
                    .get("distance_m")
                    .and_then(Value::as_f64)
                    .map_or_else(|| MISSING.to_owned(), |d| distance_text(d, catalog)),
                energy: ratio_text(ratio, catalog),
                note,
                destroy: destructible(view, ObjectId(id)),
            };
            Some((ratio, row))
        })
        .collect();
    out.sort_by(|a, b| b.0.total_cmp(&a.0));
    out.into_iter().map(|(_, row)| row).collect()
}

fn destroy_button(ui: &mut egui::Ui, row: &EnergyRow, catalog: &Catalog) {
    let locked = crate::advance::locked(ui.ctx());
    let button = ui.add_enabled(!locked, egui::Button::new(catalog.tr(tx::DESTROY, &[])));
    // Le même libellé sur chaque ligne : un lecteur d'écran entend l'astre visé.
    let name = catalog.tr(tx::DESTROY_NAMED, &[("name", Arg::Str(&row.name))]);
    ui.ctx().accesskit_node_builder(button.id, |node| {
        node.set_label(name);
    });
    if button.clicked() {
        request_open(ui.ctx(), FormRequest::Destroy(row.object));
    }
}

fn energy_table(ui: &mut egui::Ui, rows: &[EnergyRow], catalog: &Catalog) {
    if rows.is_empty() {
        ui.label(catalog.tr(tx::ENERGY_NONE, &[]));
        return;
    }
    egui::Grid::new("ui-supernova-energy")
        .num_columns(5)
        .striped(true)
        .show(ui, |ui| {
            for key in [tx::COL_BODY, tx::COL_DISTANCE, tx::COL_ENERGY, tx::COL_NOTE] {
                ui.strong(catalog.tr(key, &[]));
            }
            ui.end_row();
            for row in rows {
                ui.strong(&row.name);
                ui.label(&row.distance);
                ui.label(&row.energy);
                ui.label(egui::RichText::new(&row.note).color(draw_note_color()));
                if row.destroy {
                    destroy_button(ui, row, catalog);
                }
                ui.end_row();
            }
        });
}

fn draw_note_color() -> egui::Color32 {
    super::event_form::supernova::OFF_MODEL_COLOR
}

fn scroll(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui)) {
    let height = (ui.ctx().content_rect().height() - WINDOW_RESERVE).max(MIN_TAB_HEIGHT);
    egui::ScrollArea::vertical()
        .id_salt(id)
        .max_height(height)
        // Sans cela, la zone défilante d'un cadre flottant reste à la hauteur par défaut d'egui.
        .min_scrolled_height(height)
        .show(ui, add);
}

fn tabs(ui: &mut egui::Ui, tab: &mut Tab, system: bool, catalog: &Catalog) {
    ui.horizontal(|ui| {
        let mut all = vec![
            (Tab::Explosion, tx::TAB_EXPLOSION),
            (Tab::Energy, tx::TAB_ENERGY),
        ];
        if system {
            all.push((Tab::System, tx::TAB_SYSTEM));
        }
        for (value, key) in all {
            ui.selectable_value(tab, value, catalog.tr(key, &[]));
        }
    });
    ui.separator();
}

/// Fenêtre du rapport d'une supernova ; vrai si elle se ferme.
#[allow(clippy::too_many_arguments)]
pub(crate) fn window(
    ctx: &egui::Context,
    state: &mut SystemState,
    m: &ReportModel,
    system: Option<&Arc<SystemReport>>,
    view: &UiView<'_>,
    catalog: &Catalog,
) -> bool {
    let tab_id = egui::Id::new(("ui-supernova-tab", m.event.0));
    let mut tab: Tab = ctx.data(|d| d.get_temp(tab_id)).unwrap_or_default();
    let table = system.map(|report| state.table(report, catalog, view.utc_of));
    let rows = energy_rows(m.event, view, catalog);
    let mut open = true;
    let mut close = false;
    egui::Window::new(&m.title)
        .id(egui::Id::new("ui-supernova-window"))
        .default_pos(system_report::WINDOW_POS)
        .resizable(false)
        .order(egui::Order::Foreground)
        .open(&mut open)
        .show(ctx, |ui| {
            let most = ui.ctx().content_rect().width() - SCREEN_MARGIN;
            let wanted = table.as_ref().map_or(MIN_WIDTH, |t| {
                draw::table_width(ui, t, state.all_elements, catalog)
            });
            ui.set_width(wanted.max(MIN_WIDTH).min(most));
            impact_report::heading(ui, m);
            tabs(ui, &mut tab, table.is_some(), catalog);
            match (tab, &table) {
                (Tab::System, Some(table)) => {
                    draw::table(ui, table, &mut state.all_elements, catalog, |_| {});
                }
                (Tab::Energy, _) => {
                    ui.label(catalog.tr(tx::ENERGY_CAPTION, &[]));
                    ui.weak(catalog.tr(tx::ENERGY_LIMITS, &[]));
                    scroll(ui, "ui-supernova-energy-scroll", |ui| {
                        energy_table(ui, &rows, catalog);
                    });
                    ui.separator();
                    ui.label(catalog.tr(stx::FOOTER, &[]));
                }
                _ => {
                    scroll(ui, "ui-supernova-explosion-scroll", |ui| {
                        // Ce que le modèle prévoit d'abord : marques et avertissements, puis les grandeurs.
                        impact_report::warnings(ui, m, catalog);
                        ui.separator();
                        impact_report::values(ui, m, catalog);
                    });
                    ui.separator();
                    ui.label(catalog.tr(stx::FOOTER, &[]));
                }
            }
            ui.separator();
            close = ui.button(catalog.tr(keys::REPORT_CLOSE, &[])).clicked();
        });
    ctx.data_mut(|d| d.insert_temp(tab_id, tab));
    !open || close
}
