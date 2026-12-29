//! Journal des événements (lot U3e, plan U3 § 2.5, EF-14, EF-15, EF-29b, D54, D75) : modèle pur (`JournalIndex`,
//! `row_text`, `status_of`), puis dessin egui des lignes visibles seulement.
//!
//! L'index (noms, groupes) est recalculé seulement quand le journal change : longueur, dernier `EventId`, langue ou
//! table d'objets. Le curseur n'en fait pas partie (revue U3, M1) : il avance à chaque événement appliqué, et l'index
//! n'en dépend pas. Le statut et la date, eux, sont jugés à l'image sur les lignes visibles : ils dépendent de
//! la date affichée (e2).

use std::collections::BTreeSet;

use pandora_events::{EventEnvelope, EventKey, EventOrigin};
use pandora_i18n::keys::visitor as visitor_tx;
use pandora_i18n::keys::{disruption, events as ev, supernova as sn, ui};
use pandora_i18n::{Arg, Catalog, Lang};
use pandora_model::{BadgeKind, EventId, ObjectId};
use serde_json::Value;

use crate::advance::tx29;
use crate::command::UiCommand;
use crate::disruption::is_body_limit;
use crate::event_index::{
    KIND_DISSOLVE, KIND_IMPACT, KIND_MOON_UNBOUND_NOTICE, KIND_TIDAL_WARNING, is_moon_notice,
    tidal_pair,
};
use crate::format::translate_if_known;
use crate::panels::event_form::kinds;
use crate::panels::inspector::badge_color;
use crate::ui::UiView;
use crate::visitor::is_visitor_payload;

/// Valeur affichée quand un champ n'existe pas.
const MISSING: &str = "—";
/// Hauteur d'une ligne : deux lignes de texte, en points d'interaction.
const LINES_PER_ROW: f32 = 2.0;
/// Retrait d'une entrée dépliée d'un groupe, points.
const MEMBER_INDENT: f32 = 16.0;
const STAR_CATEGORY: &str = "star";

/// Une paire de marée : (primaire, secondaire), identifiants d'objet.
pub type Pair = (u64, u64);

/// Une ligne du journal : ce qui ne dépend ni de la date affichée ni du statut.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub id: EventId,
    /// Numéro, à partir de 1, dans l'ordre du journal.
    pub number: usize,
    pub epoch_tdb_s: f64,
    pub key: EventKey,
    /// `EventKind` brut (`ui-event-kind-<kind>` quand la clé existe).
    pub kind: String,
    /// Libellé d'une création qui nomme ce qui est créé, quand la charge utile le dit.
    pub creation: Option<&'static str>,
    /// Nom de la cible, du corps créé, ou couple pour une marée.
    pub object: String,
    pub origin: EventOrigin,
    /// Objet vers lequel « Aller à » vole, s'il existe encore à l'affichage.
    pub goto: Option<ObjectId>,
}

/// Avertissements de marée d'une même paire (D75).
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub pair: Pair,
    /// Nom du corps qui entre sous la limite (le secondaire).
    pub body: String,
    /// Nom du corps dont la limite est franchie (le primaire).
    pub primary: String,
    /// Le corps sous la limite est une étoile : son propre texte.
    pub star: bool,
    /// Entrées de la paire, dans l'ordre du journal ; jamais vide.
    pub members: Vec<Row>,
}

impl Group {
    /// Dernière entrée de la paire.
    pub fn last(&self) -> &Row {
        self.members.last().unwrap_or_else(|| {
            unreachable!("un groupe est créé avec sa première entrée");
        })
    }

    /// Texte d'une ligne de groupe : « … (entrées : 439, dernière le … UTC) ». Le compte et la dernière date ne
    /// retiennent que les entrées d'époque `<=` la date affichée, comme le bandeau (revue U3, mineur 2) ; le journal
    /// est trié par époque.
    pub fn text(&self, view: &UiView<'_>, catalog: &Catalog) -> GroupText {
        let until = self
            .members
            .partition_point(|m| m.epoch_tdb_s <= view.t_tdb_s);
        let date = until.checked_sub(1).map_or_else(
            || MISSING.to_owned(),
            |i| utc_text(view, self.members[i].epoch_tdb_s),
        );
        let count = i64::try_from(until).unwrap_or(i64::MAX);
        GroupText {
            summary: catalog.tr(
                if self.star {
                    ui::JOURNAL_TIDAL_STAR_GROUP
                } else {
                    ui::JOURNAL_TIDAL_GROUP
                },
                &[
                    ("body", Arg::Str(&self.body)),
                    ("primary", Arg::Str(&self.primary)),
                    ("count", Arg::Int(count)),
                    ("date", Arg::Str(&date)),
                ],
            ),
            report_event: until
                .checked_sub(1)
                .map_or_else(|| self.last().id, |i| self.members[i].id),
        }
    }
}

/// Texte d'une ligne de groupe.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupText {
    pub summary: String,
    /// Événement dont le rapport s'ouvre (la dernière entrée jusqu'à la date affichée).
    pub report_event: EventId,
}

/// Une entrée de l'index : un événement ou un groupe de marées.
#[derive(Debug, Clone, PartialEq)]
pub enum Entry {
    Single(Row),
    Group(Group),
}

#[derive(Debug, Clone, PartialEq)]
struct IndexKey {
    len: usize,
    /// Condensé des `(id, seq)` de tout le journal (un rejeu remplace des événements du milieu).
    digest: u64,
    lang: Lang,
    objects: crate::names::KeptTable,
}

/// Index des lignes, reconstruit seulement quand `IndexKey` change (règle du cache de recherche d'U2).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct JournalIndex {
    key: Option<IndexKey>,
    entries: Vec<Entry>,
    builds: u32,
}

impl JournalIndex {
    /// Index à jour pour `view` : gardé s'il est valide, reconstruit sinon. Valeur remplacée, jamais mutée.
    pub fn refreshed(self, view: &UiView<'_>, catalog: &Catalog) -> Self {
        let key = IndexKey {
            len: view.event_log.len(),
            digest: crate::event_index::log_digest(view.event_log),
            lang: catalog.lang(),
            objects: crate::names::KeptTable::of(view.objects),
        };
        if self.key.as_ref() == Some(&key) {
            return self;
        }
        Self {
            entries: build(view, catalog),
            key: Some(key),
            builds: self.builds + 1,
        }
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Nombre de reconstructions depuis la création (test e6).
    pub fn builds(&self) -> u32 {
        self.builds
    }
}

fn u64_field(payload: &Value, name: &str) -> Option<u64> {
    payload.get(name).and_then(Value::as_u64)
}

fn object_name(view: &UiView<'_>, catalog: &Catalog, id: u64) -> String {
    crate::names::shown_name(view, catalog, id)
}

fn region_name(view: &UiView<'_>, id: u64) -> String {
    view.regions
        .iter()
        .find(|r| u64::from(r.id.0) == id)
        .map_or_else(|| format!("#{id}"), |r| r.name.clone())
}

/// Clé « Création : <type> » d'un événement de création ; `None` pour un autre événement ou un type illisible, qui
/// gardent le libellé de leur `EventKind`.
pub(crate) fn creation_key(env: &EventEnvelope) -> Option<&'static str> {
    let field = match env.kind.0.as_str() {
        kinds::SPAWN_BODY => "kind",
        kinds::CREATE_BODY => "body",
        _ => return None,
    };
    if env.kind.0 == kinds::SPAWN_BODY && is_visitor_payload(&env.payload) {
        return Some(visitor_tx::JOURNAL_CREATION);
    }
    match env.payload.get(field).and_then(Value::as_str)? {
        "star" => Some(ui::JOURNAL_CREATION_STAR),
        "planet" => Some(ui::JOURNAL_CREATION_PLANET),
        "asteroid" => Some(ui::JOURNAL_CREATION_ASTEROID),
        "meteor" => Some(ui::JOURNAL_CREATION_METEOR),
        _ => None,
    }
}

/// Étoile par sa catégorie au monde ; disparue, par sa création.
pub(crate) fn is_star(view: &UiView<'_>, id: u64) -> bool {
    match view.objects.get(ObjectId(id)) {
        Some(o) => o.category.0 == STAR_CATEGORY,
        None => view.event_log.iter().any(|e| {
            u64_field(&e.payload, "object") == Some(id)
                && creation_key(e) == Some(ui::JOURNAL_CREATION_STAR)
        }),
    }
}

/// Ce que dit une ligne : l'objet, vers où voler, et la paire si c'est une marée.
struct Subject {
    object: String,
    goto: Option<ObjectId>,
    pair: Option<Pair>,
}

fn subject(env: &EventEnvelope, view: &UiView<'_>, catalog: &Catalog) -> Subject {
    let p = &env.payload;
    let named = |id: Option<u64>| match id {
        Some(id) => Subject {
            object: object_name(view, catalog, id),
            goto: Some(ObjectId(id)),
            pair: None,
        },
        None => Subject {
            object: MISSING.to_owned(),
            goto: None,
            pair: None,
        },
    };
    match env.kind.0.as_str() {
        kinds::MODIFY_BODY | kinds::REMOVE_BODY | kinds::DISRUPTION | kinds::SUPERNOVA => {
            named(u64_field(p, "object"))
        }
        KIND_IMPACT => named(u64_field(p, "target")),
        KIND_DISSOLVE => dissolve_subject(p, view, catalog),
        kinds::SPAWN_BODY | kinds::CREATE_BODY | kinds::CREATE_SYSTEM => Subject {
            object: p
                .get("name")
                .and_then(Value::as_str)
                .map_or_else(|| MISSING.to_owned(), str::to_owned),
            goto: u64_field(p, "object").map(ObjectId),
            pair: None,
        },
        kinds::SET_FIDELITY => Subject {
            object: u64_field(p, "region")
                .map_or_else(|| MISSING.to_owned(), |r| region_name(view, r)),
            goto: None,
            pair: None,
        },
        KIND_TIDAL_WARNING => match tidal_pair(env) {
            Some((primary, secondary)) => {
                let first = object_name(view, catalog, secondary);
                let second = object_name(view, catalog, primary);
                Subject {
                    object: catalog.tr(
                        ui::JOURNAL_OBJECT_PAIR,
                        &[("first", Arg::Str(&first)), ("second", Arg::Str(&second))],
                    ),
                    goto: Some(ObjectId(secondary)),
                    pair: Some((primary, secondary)),
                }
            }
            None => named(None),
        },
        _ => named(None),
    }
}

/// Dissolution d'un système de lunes : planète, lune en cause s'il y en a une, motif traduit (un motif inconnu reste brut).
fn dissolve_subject(p: &Value, view: &UiView<'_>, catalog: &Catalog) -> Subject {
    let planet_id = u64_field(p, "system");
    let planet = planet_id.map_or_else(|| MISSING.to_owned(), |id| object_name(view, catalog, id));
    let raw = p.get("motif").and_then(Value::as_str).unwrap_or(MISSING);
    let motif = ui::DISSOLVE_MOTIF_VALUES
        .contains(&raw)
        .then(|| translate_if_known(catalog, &format!("ui-dissolve-motif-{raw}")))
        .flatten()
        .unwrap_or_else(|| raw.to_owned());
    let motif = Arg::Str(&motif);
    let object = match u64_field(p, "member") {
        Some(moon) => {
            let moon = object_name(view, catalog, moon);
            catalog.tr(
                ui::JOURNAL_DISSOLVE_MOON,
                &[
                    ("planet", Arg::Str(&planet)),
                    ("moon", Arg::Str(&moon)),
                    ("motif", motif),
                ],
            )
        }
        None => catalog.tr(
            ui::JOURNAL_DISSOLVE,
            &[("planet", Arg::Str(&planet)), ("motif", motif)],
        ),
    };
    Subject {
        object,
        goto: planet_id.map(ObjectId),
        pair: None,
    }
}

fn build(view: &UiView<'_>, catalog: &Catalog) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();
    let mut groups: std::collections::BTreeMap<Pair, usize> = std::collections::BTreeMap::new();
    for (index, env) in view.event_log.iter().enumerate() {
        let subject = subject(env, view, catalog);
        let row = Row {
            id: env.id,
            number: index + 1,
            epoch_tdb_s: env.epoch_tdb_s,
            key: EventKey::from(env),
            // Une notification de lune libérée (lot 3h) ne replie aucun système : son propre libellé.
            kind: if is_moon_notice(env) {
                KIND_MOON_UNBOUND_NOTICE.to_owned()
            } else {
                env.kind.0.clone()
            },
            creation: creation_key(env),
            object: subject.object,
            origin: env.origin,
            goto: subject.goto,
        };
        let Some(pair) = subject.pair else {
            entries.push(Entry::Single(row));
            continue;
        };
        match groups.get(&pair) {
            Some(&at) => {
                if let Entry::Group(group) = &mut entries[at] {
                    group.members.push(row);
                }
            }
            None => {
                groups.insert(pair, entries.len());
                entries.push(Entry::Group(Group {
                    pair,
                    body: object_name(view, catalog, pair.1),
                    primary: object_name(view, catalog, pair.0),
                    star: is_star(view, pair.1),
                    members: vec![row],
                }));
            }
        }
    }
    entries
}

/// Statut d'un événement à la date affichée.
#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Scheduled,
    Applied,
    Skipped,
}

/// e2 : jugé à la date affichée. Une époque postérieure est « planifié », même si le monde a déjà traité l'événement
/// (il calcule jusqu'à 32 jours d'avance). Sinon : ignoré s'il est dans `skipped`, appliqué si le curseur l'a atteint.
pub fn status_of(row: &Row, view: &UiView<'_>) -> Status {
    if row.epoch_tdb_s > view.t_tdb_s {
        return Status::Scheduled;
    }
    let statuses = view.event_statuses;
    if statuses.skipped.contains_key(&row.id) {
        Status::Skipped
    } else if statuses.applied.is_some_and(|cursor| row.key <= cursor) {
        Status::Applied
    } else {
        Status::Scheduled
    }
}

/// Date UTC à la seconde, sans suffixe (la colonne porte l'unité) ; « — » si la conversion échoue.
pub fn utc_text(view: &UiView<'_>, t_tdb_s: f64) -> String {
    match (view.utc_of)(t_tdb_s) {
        Some(u) => format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            u.year,
            u.month,
            u.day,
            u.hour,
            u.minute,
            u.second.floor() as u32
        ),
        None => MISSING.to_owned(),
    }
}

/// Textes d'une ligne, à la date affichée de `view`.
#[derive(Debug, Clone, PartialEq)]
pub struct RowText {
    pub number: String,
    pub date: String,
    pub kind: String,
    pub object: String,
    pub origin: String,
    pub status: String,
    /// Motif brut d'un événement ignoré, précédé de son libellé traduit.
    pub detail: Option<String>,
    /// D54, EF-15 : seuls les événements de l'utilisateur s'annulent ; D82 : pas un événement historique.
    pub can_cancel: bool,
    /// EF-31b, A-44 : badge d'un événement antérieur à la partie chargée, qui remplace « Annuler ».
    pub historical: Option<String>,
    /// Aide du badge.
    pub historical_hint: Option<String>,
    /// Bulle d'aide d'un événement de la simulation, qui renvoie à sa cause.
    pub cancel_hint: Option<String>,
    /// Rupture ou supernova appliquée et marquée (TX-44, TX-45) : marque courte et sa phrase.
    pub off_model: Option<(String, String)>,
}

/// Le moteur écrit `record` à l'application : il ne se lit que pour un événement appliqué, et à l'image, car la charge
/// utile change sans que l'identité de l'événement change. Rupture « hors modèle » ; supernova « hors modèle » ou
/// « avancée par vous » (EF-59) : la marque courte et sa phrase.
fn model_mark(row: &Row, view: &UiView<'_>, catalog: &Catalog) -> Option<(String, String)> {
    let supernova = row.kind == kinds::SUPERNOVA;
    if !(supernova || row.kind == kinds::DISRUPTION) || status_of(row, view) != Status::Applied {
        return None;
    }
    let envelope = view.event_log.iter().nth(row.number.checked_sub(1)?)?;
    let field = |path: &str| envelope.payload.pointer(path);
    let (short, long) = if supernova {
        match field("/record/mark").and_then(Value::as_str)? {
            "off-model" => (disruption::OFF_MODEL_SHORT, sn::OFF_MODEL),
            "advanced-by-you" => (sn::ADVANCED_SHORT, sn::ADVANCED),
            _ => return None,
        }
    } else {
        field("/record/off_model")
            .and_then(Value::as_bool)
            .filter(|off| *off)?;
        (
            disruption::OFF_MODEL_SHORT,
            ev::WARNING_DISRUPTION_OFF_MODEL,
        )
    };
    Some((catalog.tr(short, &[]), catalog.tr(long, &[])))
}

fn skip_texts(row: &Row, view: &UiView<'_>, catalog: &Catalog) -> (String, Option<String>) {
    let Some(skip) = view.event_statuses.skipped.get(&row.id) else {
        return (catalog.tr(ui::EVENT_STATUS_SKIPPED, &[]), None);
    };
    if row.kind == kinds::DISRUPTION && is_body_limit(&skip.key.0, &skip.args) {
        let reason = catalog.tr(disruption::TOO_MANY_BODIES, &[]);
        let status = catalog.tr(ui::JOURNAL_SKIP_REASON, &[("reason", Arg::Str(&reason))]);
        return (status, None);
    }
    let args: Vec<(&str, Arg<'_>)> = skip
        .args
        .iter()
        .map(|(name, value)| (name.as_str(), Arg::Str(value)))
        .collect();
    let reason = catalog.tr(&skip.key.0, &args);
    let status = catalog.tr(ui::JOURNAL_SKIP_REASON, &[("reason", Arg::Str(&reason))]);
    let detail = skip
        .args
        .iter()
        .find(|(name, _)| name == "reason")
        .map(|(_, raw)| catalog.tr(ui::JOURNAL_RAW_REASON, &[("reason", Arg::Str(raw))]));
    (status, detail)
}

pub fn row_text(row: &Row, view: &UiView<'_>, catalog: &Catalog) -> RowText {
    let (status, detail) = match status_of(row, view) {
        Status::Scheduled => (catalog.tr(ui::EVENT_STATUS_SCHEDULED, &[]), None),
        Status::Applied => (catalog.tr(ui::EVENT_STATUS_APPLIED, &[]), None),
        Status::Skipped => skip_texts(row, view, catalog),
    };
    let user = row.origin == EventOrigin::User;
    let historical = view.event_statuses.is_historical(row.key);
    RowText {
        number: row.number.to_string(),
        date: utc_text(view, row.epoch_tdb_s),
        kind: row.creation.map_or_else(
            || {
                translate_if_known(catalog, &format!("ui-event-kind-{}", row.kind))
                    .unwrap_or_else(|| row.kind.clone())
            },
            |key| catalog.tr(key, &[]),
        ),
        object: row.object.clone(),
        origin: catalog.tr(
            if user {
                ui::EVENT_ORIGIN_USER
            } else {
                ui::EVENT_ORIGIN_SIMULATION
            },
            &[],
        ),
        status,
        detail,
        can_cancel: user && !historical,
        historical: historical.then(|| catalog.tr(ui::EVENT_HISTORICAL, &[])),
        historical_hint: historical.then(|| catalog.tr(ui::EVENT_HISTORICAL_HINT, &[])),
        cancel_hint: (!user).then(|| catalog.tr(ui::JOURNAL_CANCEL_CAUSE_HINT, &[])),
        off_model: model_mark(row, view, catalog),
    }
}

/// Une ligne affichée : un événement, un groupe, ou une entrée dépliée d'un groupe.
enum Line<'a> {
    Event { row: &'a Row, nested: bool },
    Group(&'a Group),
}

fn lines<'a>(entries: &'a [Entry], expanded: &BTreeSet<Pair>) -> Vec<Line<'a>> {
    let mut lines = Vec::with_capacity(entries.len());
    for entry in entries {
        match entry {
            Entry::Single(row) => lines.push(Line::Event { row, nested: false }),
            Entry::Group(group) => {
                lines.push(Line::Group(group));
                if expanded.contains(&group.pair) {
                    lines.extend(
                        group
                            .members
                            .iter()
                            .map(|row| Line::Event { row, nested: true }),
                    );
                }
            }
        }
    }
    lines
}

fn event_line(
    ui: &mut egui::Ui,
    row: &Row,
    view: &UiView<'_>,
    reports: &BTreeSet<EventId>,
    catalog: &Catalog,
) -> Option<UiCommand> {
    let text = row_text(row, view, catalog);
    let mut command = None;
    ui.horizontal(|ui| {
        ui.weak(format!("{}.", text.number));
        ui.monospace(&text.date);
        ui.strong(&text.kind);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if text.can_cancel
                && tx29(
                    ui.add_enabled(
                        !crate::advance::locked(ui.ctx()),
                        egui::Button::new(catalog.tr(ui::JOURNAL_CANCEL, &[])),
                    )
                    .on_hover_text(catalog.tr(ui::JOURNAL_CANCEL_HINT, &[])),
                    catalog,
                )
                .clicked()
            {
                command = Some(UiCommand::Cancel(row.id));
            }
            if let Some(badge) = &text.historical {
                let badge = ui.weak(badge);
                if let Some(hint) = &text.historical_hint {
                    badge.on_hover_text(hint);
                }
            }
            report_button(ui, row.id, reports, catalog);
            if let Some(object) = row.goto.filter(|id| view.objects.get(*id).is_some())
                && ui.button(catalog.tr(ui::JOURNAL_GOTO, &[])).clicked()
            {
                command = Some(UiCommand::FlyTo(object));
            }
        });
    });
    ui.horizontal(|ui| {
        ui.label(&text.object);
        let origin = ui.weak(&text.origin);
        if let Some(hint) = &text.cancel_hint {
            origin.on_hover_text(hint);
        }
        let status = ui.label(&text.status);
        if let Some((mark, hint)) = &text.off_model {
            ui.label(egui::RichText::new(mark).color(badge_color(BadgeKind::Modified)))
                .on_hover_text(hint);
        }
        if let Some(detail) = &text.detail {
            status.on_hover_text(detail);
            ui.add(egui::Label::new(egui::RichText::new(detail).weak().small()).truncate());
        }
    });
    command
}

fn report_button(ui: &mut egui::Ui, id: EventId, reports: &BTreeSet<EventId>, catalog: &Catalog) {
    if reports.contains(&id) && ui.button(catalog.tr(ui::JOURNAL_REPORT, &[])).clicked() {
        super::request_report(ui.ctx(), id);
    }
}

fn group_line(
    ui: &mut egui::Ui,
    group: &Group,
    expanded: &mut BTreeSet<Pair>,
    view: &UiView<'_>,
    reports: &BTreeSet<EventId>,
    catalog: &Catalog,
) {
    let text = group.text(view, catalog);
    ui.add(egui::Label::new(text.summary).truncate());
    ui.horizontal(|ui| {
        let open = expanded.contains(&group.pair);
        let key = if open {
            ui::JOURNAL_GROUP_COLLAPSE
        } else {
            ui::JOURNAL_GROUP_EXPAND
        };
        if ui.button(catalog.tr(key, &[])).clicked() {
            if open {
                expanded.remove(&group.pair);
            } else {
                expanded.insert(group.pair);
            }
        }
        report_button(ui, text.report_event, reports, catalog);
    });
}

/// Dessine les lignes visibles du journal ; rend les commandes de l'utilisateur (annuler, aller à).
pub fn show(
    ui: &mut egui::Ui,
    index: &JournalIndex,
    expanded: &mut BTreeSet<Pair>,
    reports: &BTreeSet<EventId>,
    view: &UiView<'_>,
    catalog: &Catalog,
    max_height: f32,
) -> Vec<UiCommand> {
    if index.entries().is_empty() {
        ui.label(catalog.tr(ui::JOURNAL_EMPTY, &[]));
        return Vec::new();
    }
    let all = lines(index.entries(), expanded);
    let row_height = ui.spacing().interact_size.y * LINES_PER_ROW + ui.spacing().item_spacing.y;
    let mut commands = Vec::new();
    egui::ScrollArea::vertical()
        .id_salt("ui-journal-rows")
        .max_height(max_height)
        .auto_shrink([false, true])
        .show_rows(ui, row_height, all.len(), |ui, range| {
            for line in &all[range] {
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), row_height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| match line {
                        Line::Event { row, nested } => {
                            if *nested {
                                ui.indent("ui-journal-member", |ui| {
                                    ui.set_max_width(ui.available_width() - MEMBER_INDENT);
                                    commands.extend(event_line(ui, row, view, reports, catalog));
                                });
                            } else {
                                commands.extend(event_line(ui, row, view, reports, catalog));
                            }
                        }
                        Line::Group(group) => {
                            group_line(ui, group, expanded, view, reports, catalog);
                        }
                    },
                );
            }
        });
    commands
}
