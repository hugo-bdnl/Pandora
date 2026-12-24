//! Panneau « Rapports » (lot 5c, EF-62) : tous les rapports de données de la partie, le plus récent en tête, filtrés par
//! type, ouverts d'un clic dans la fenêtre du rapport. Les rapports ne vivent qu'en mémoire (`impact_report`, 256 au
//! plus) : un événement du journal dont le rapport manque est dit « non disponible ».
//!
//! Coût : la liste se reconstruit quand le journal ou les rapports gardés changent, jamais à chaque image ; une image
//! ne met en forme que les lignes visibles. Panneau fermé : rien.

use std::collections::BTreeMap;

use pandora_events::EventEnvelope;
use pandora_i18n::keys::{events as event_keys, ui};
use pandora_i18n::{Arg, Catalog, Lang};
use pandora_model::EventId;
use serde_json::Value;

use crate::event_index::{EventIndex, KIND_IMPACT, KIND_TIDAL_WARNING, tidal_pair};
use crate::format::MISSING;
use crate::names::{party_name, shown_name};
use crate::panels::event_form::kinds;
use crate::panels::events::journal::utc_text;
use crate::panels::events::{self, BOTTOM_RESERVE, MARGIN, PANEL_WIDTH, TOP_OFFSET};
use crate::panels::impact_report::{ReportsState, parties};
use crate::ui::UiView;

/// Types d'événement qui rendent toujours un rapport, et le titre de celui-ci : sans eux, un rapport perdu ne se saurait
/// pas. Un autre type n'est listé que tant que son rapport est gardé, sans code propre.
const ALWAYS_REPORTED: [(&str, &str); 5] = [
    (KIND_IMPACT, event_keys::REPORT_IMPACT),
    (KIND_TIDAL_WARNING, event_keys::REPORT_TIDAL),
    (kinds::SPAWN_BODY, event_keys::REPORT_SPAWN),
    (kinds::CREATE_BODY, event_keys::REPORT_SPAWN),
    (kinds::CREATE_SYSTEM, event_keys::REPORT_SPAWN),
];
/// Hauteur minimale de la liste, points.
const MIN_LIST_HEIGHT: f32 = 120.0;
/// Place du titre, du filtre et du séparateur au-dessus de la liste, points.
const HEADER_HEIGHT: f32 = 64.0;

/// Une ligne mise en forme.
#[derive(Debug, Clone, PartialEq)]
pub struct ReportEntry {
    /// Événement dont le rapport s'ouvre.
    pub event: EventId,
    pub title: String,
    pub bodies: String,
    pub date: String,
    pub available: bool,
}

#[derive(Debug, Clone, PartialEq)]
struct Item {
    epoch_tdb_s: f64,
    event: EventId,
    title: String,
}

#[derive(Debug, Clone, PartialEq)]
struct Key {
    builds: u32,
    held: u64,
    skipped: usize,
    filter: Option<String>,
}

/// Les impacts du catalogue d'un astre jusqu'à la date affichée.
#[derive(Debug, Clone, PartialEq)]
struct Absorbed {
    target: u64,
    count: usize,
    epoch_tdb_s: f64,
    last: EventId,
    /// Rang de la ligne dans la liste affichée.
    at: usize,
}

/// La liste à la date affichée : les événements atteints et une ligne par astre touché par le catalogue.
#[derive(Debug, Clone, PartialEq)]
pub struct Listing {
    reached: usize,
    absorbed: Vec<Absorbed>,
}

impl Listing {
    pub fn len(&self) -> usize {
        self.reached + self.absorbed.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct ReportsPanelState {
    open: bool,
    filter: Option<String>,
    key: Option<Key>,
    /// Par date croissante, filtre appliqué.
    items: Vec<Item>,
    /// Types présents et date de leur premier rapport.
    types: BTreeMap<String, f64>,
    /// Astres nommés des lignes déjà montrées.
    bodies: BTreeMap<EventId, String>,
    names_of: Option<(Lang, usize)>,
    builds: u32,
}

impl ReportsPanelState {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn close(&mut self) {
        self.open = false;
    }

    /// Ne montre que les rapports de ce titre ; `None` : tous.
    pub fn set_filter(&mut self, filter: Option<String>) {
        self.filter = filter;
    }

    /// Nombre de constructions de la liste depuis la création (test de coût).
    pub fn builds(&self) -> u32 {
        self.builds
    }

    fn rebuild(&mut self, view: &UiView<'_>, index: &EventIndex, held: &ReportsState) {
        let mut items = Vec::new();
        let mut types: BTreeMap<String, f64> = BTreeMap::new();
        let skipped = &view.event_statuses.skipped;
        for (id, facts) in index.iter() {
            if facts.catalog_projectile {
                continue;
            }
            let title = match held.report(id) {
                Some(report) => report.title.0.to_string(),
                None if skipped.contains_key(&id) => continue,
                None => match ALWAYS_REPORTED.iter().find(|(k, _)| *k == facts.kind) {
                    Some((_, title)) => (*title).to_owned(),
                    None => continue,
                },
            };
            let first = types.entry(title.clone()).or_insert(facts.epoch_tdb_s);
            *first = first.min(facts.epoch_tdb_s);
            if self.filter.as_ref().is_none_or(|f| *f == title) {
                items.push(Item {
                    epoch_tdb_s: facts.epoch_tdb_s,
                    event: id,
                    title,
                });
            }
        }
        items.sort_by(|a, b| {
            a.epoch_tdb_s
                .total_cmp(&b.epoch_tdb_s)
                .then_with(|| index.rank_of(a.event).cmp(&index.rank_of(b.event)))
        });
        self.items = items;
        self.types = types;
        self.bodies.clear();
        self.builds += 1;
    }

    /// La liste à la date de `view`.
    pub fn listing(
        &mut self,
        view: &UiView<'_>,
        index: &EventIndex,
        held: &ReportsState,
    ) -> Listing {
        let key = Key {
            builds: index.builds(),
            held: held.fingerprint(),
            skipped: view.event_statuses.skipped.len(),
            filter: self.filter.clone(),
        };
        if self.key.as_ref() != Some(&key) {
            self.rebuild(view, index, held);
            self.key = Some(key);
        }
        let t = view.t_tdb_s;
        let reached = self.items.partition_point(|i| i.epoch_tdb_s <= t);
        let impacts_shown = self
            .filter
            .as_ref()
            .is_none_or(|f| f == event_keys::REPORT_IMPACT);
        let mut absorbed: Vec<Absorbed> = index
            .absorbing_bodies()
            .filter(|_| impacts_shown)
            .filter_map(|target| {
                let (count, epoch_tdb_s, last) = index.absorbed_until(target, t)?;
                Some(Absorbed {
                    target,
                    count,
                    epoch_tdb_s,
                    last,
                    at: 0,
                })
            })
            .collect();
        absorbed.sort_by(|a, b| b.epoch_tdb_s.total_cmp(&a.epoch_tdb_s));
        for (k, group) in absorbed.iter_mut().enumerate() {
            let older =
                self.items[..reached].partition_point(|i| i.epoch_tdb_s <= group.epoch_tdb_s);
            group.at = reached - older + k;
        }
        Listing { reached, absorbed }
    }

    /// Les types présents à la date de `view`, et ceux du catalogue.
    fn present_types(&self, view: &UiView<'_>, index: &EventIndex) -> Vec<String> {
        let t = view.t_tdb_s;
        let mut types: Vec<String> = self
            .types
            .iter()
            .filter(|(_, first)| **first <= t)
            .map(|(title, _)| title.clone())
            .collect();
        let impact = event_keys::REPORT_IMPACT;
        let catalogue = index
            .absorbing_bodies()
            .any(|target| index.absorbed_until(target, t).is_some());
        if catalogue && !types.iter().any(|title| title == impact) {
            types.push(impact.to_owned());
        }
        types
    }

    /// La ligne `at` de `listing`, mise en forme.
    pub fn entry(
        &mut self,
        listing: &Listing,
        at: usize,
        view: &UiView<'_>,
        held: &ReportsState,
        catalog: &Catalog,
    ) -> ReportEntry {
        let names_of = Some((catalog.lang(), view.objects.table_id()));
        if self.names_of != names_of {
            self.bodies.clear();
            self.names_of = names_of;
        }
        if let Some(group) = listing.absorbed.iter().find(|g| g.at == at) {
            let body = shown_name(view, catalog, group.target);
            let count = i64::try_from(group.count).unwrap_or(i64::MAX);
            return ReportEntry {
                event: group.last,
                title: catalog.tr(event_keys::REPORT_IMPACT, &[]),
                bodies: catalog.tr(
                    ui::REPORTS_ABSORBED,
                    &[("body", Arg::Str(&body)), ("count", Arg::Int(count))],
                ),
                date: utc_text(view, group.epoch_tdb_s),
                available: held.is_held(group.last),
            };
        }
        let before = listing.absorbed.iter().filter(|g| g.at < at).count();
        let item = self.items[listing.reached - 1 - (at - before)].clone();
        let bodies = self
            .bodies
            .entry(item.event)
            .or_insert_with(|| bodies_of(item.event, view, catalog))
            .clone();
        ReportEntry {
            event: item.event,
            title: catalog.tr(&item.title, &[]),
            bodies,
            date: utc_text(view, item.epoch_tdb_s),
            available: held.is_held(item.event),
        }
    }
}

/// Les astres d'un événement, nommés comme au bandeau.
fn bodies_of(event: EventId, view: &UiView<'_>, catalog: &Catalog) -> String {
    view.event_log
        .get(event)
        .and_then(|e| {
            parties(e, view, catalog)
                .or_else(|| pair_text(e, view, catalog))
                .or_else(|| single_body(e, view, catalog))
        })
        .unwrap_or_else(|| MISSING.to_owned())
}

fn pair_text(envelope: &EventEnvelope, view: &UiView<'_>, catalog: &Catalog) -> Option<String> {
    let (primary, secondary) = tidal_pair(envelope)?;
    let first = party_name(view, catalog, secondary);
    let second = party_name(view, catalog, primary);
    Some(catalog.tr(
        ui::JOURNAL_OBJECT_PAIR,
        &[("first", Arg::Str(&first)), ("second", Arg::Str(&second))],
    ))
}

fn single_body(envelope: &EventEnvelope, view: &UiView<'_>, catalog: &Catalog) -> Option<String> {
    let id = |field: &str| envelope.payload.get(field).and_then(Value::as_u64);
    // Un corps encore au monde porte son nom courant ; disparu, celui de sa création.
    let present = id("object").filter(|i| view.objects.get(pandora_model::ObjectId(*i)).is_some());
    present
        .map(|i| party_name(view, catalog, i))
        .or_else(|| {
            envelope
                .payload
                .get("name")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .or_else(|| {
            id("object")
                .or_else(|| id("target"))
                .map(|i| party_name(view, catalog, i))
        })
}

/// Bouton « Rapports » de la barre du haut.
pub fn top_button(ui: &mut egui::Ui, state: &mut ReportsPanelState, catalog: &Catalog) {
    let button = ui
        .selectable_label(state.open, catalog.tr(ui::REPORTS_BUTTON, &[]))
        .on_hover_text(catalog.tr(ui::REPORTS_BUTTON_HINT, &[]));
    if button.clicked() {
        state.open = !state.open;
    }
}

fn header(ui: &mut egui::Ui, state: &mut ReportsPanelState, types: &[String], catalog: &Catalog) {
    ui.horizontal(|ui| {
        ui.heading(catalog.tr(ui::REPORTS_TITLE, &[]));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button(catalog.tr(ui::EVENTS_CLOSE, &[])).clicked() {
                state.open = false;
            }
        });
    });
    let all = catalog.tr(ui::REPORTS_ALL_TYPES, &[]);
    let shown = state
        .filter
        .as_ref()
        .map_or_else(|| all.clone(), |title| catalog.tr(title, &[]));
    ui.horizontal(|ui| {
        let label = ui.label(catalog.tr(ui::REPORTS_FILTER, &[]));
        egui::ComboBox::from_id_salt("ui-reports-filter")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut state.filter, None, &all);
                for title in types {
                    let name = catalog.tr(title, &[]);
                    ui.selectable_value(&mut state.filter, Some(title.clone()), name);
                }
            })
            .response
            .labelled_by(label.id);
    });
}

/// Une ligne : un bouton sur deux lignes ; inactif et dit comme tel sans rapport.
fn line(ui: &mut egui::Ui, entry: &ReportEntry, height: f32, catalog: &Catalog) {
    let head = catalog.tr(
        ui::REPORTS_ROW,
        &[
            ("type", Arg::Str(&entry.title)),
            ("date", Arg::Str(&entry.date)),
        ],
    );
    let bodies = if entry.available {
        entry.bodies.clone()
    } else {
        catalog.tr(
            ui::REPORTS_UNAVAILABLE,
            &[("bodies", Arg::Str(&entry.bodies))],
        )
    };
    let button = egui::Button::new(format!("{head}\n{bodies}"))
        .wrap_mode(egui::TextWrapMode::Truncate)
        .min_size(egui::vec2(ui.available_width(), height));
    if ui.add_enabled(entry.available, button).clicked() {
        events::request_report(ui.ctx(), entry.event);
    }
}

/// Panneau de gauche, à la place de celui des événements.
pub fn show(
    ctx: &egui::Context,
    state: &mut ReportsPanelState,
    view: &UiView<'_>,
    index: &EventIndex,
    held: &ReportsState,
    catalog: &Catalog,
) {
    if !state.open {
        return;
    }
    let listing = state.listing(view, index, held);
    let types = state.present_types(view, index);
    let max_height =
        (ctx.content_rect().height() - TOP_OFFSET - BOTTOM_RESERVE - HEADER_HEIGHT - 2.0 * MARGIN)
            .max(MIN_LIST_HEIGHT);
    egui::Area::new(egui::Id::new("ui-reports"))
        .anchor(egui::Align2::LEFT_TOP, [MARGIN, TOP_OFFSET])
        .movable(false)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::window(ui.style()).show(ui, |ui| {
                ui.set_width(PANEL_WIDTH);
                header(ui, state, &types, catalog);
                ui.separator();
                if listing.is_empty() {
                    ui.label(catalog.tr(ui::REPORTS_EMPTY, &[]));
                    return;
                }
                let height = 2.0 * ui.text_style_height(&egui::TextStyle::Button)
                    + 2.0 * ui.spacing().button_padding.y;
                egui::ScrollArea::vertical()
                    .id_salt("ui-reports-list")
                    .max_height(max_height)
                    .auto_shrink([false, true])
                    .show_rows(ui, height, listing.len(), |ui, range| {
                        for at in range {
                            let entry = state.entry(&listing, at, view, held, catalog);
                            line(ui, &entry, height, catalog);
                        }
                    });
            });
        });
}
